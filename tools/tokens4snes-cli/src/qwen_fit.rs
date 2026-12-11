//! Board-fit study for one pinned, tied-embedding Qwen2 checkpoint.
use crate::{convert, sfc};
use std::path::Path;

const WEIGHTS: &str = "02c18f551f70348655b9d899a015d6db30b3a71ae4a63e0e6d43c1d5b406382c";
const CONFIG: &str = "cdbb5ba7a8b94e2eae9c96d61a4ab8818efe5718b1040262af258c00b6f93697";
const TOKENIZER: &str = "3771257b3918a4ec233a2ed583601537537596552f54c9bec6ddae01042e98d1";

fn pinned(dir: &Path, file: &str, hash: &str, cap: usize) -> Result<Vec<u8>, String> {
    let bytes = sfc::read_capped(&dir.join(file), cap)?;
    if sfc::sha256_hex(&bytes) != hash {
        return Err(format!("unexpected SHA-256 for {file}"));
    }
    Ok(bytes)
}

struct Tensors<'a> {
    header: &'a str,
    payload: &'a [u8],
    offset: usize,
}

impl Tensors<'_> {
    fn matrix(
        &mut self,
        name: &str,
        rows: usize,
        cols: usize,
        biased: bool,
    ) -> Result<Linear, String> {
        let bias = if biased {
            self.take(&format!("{name}.bias"), rows, None)?
        } else {
            Vec::new()
        };
        let weights = self.take(&format!("{name}.weight"), rows, Some(cols))?;
        Ok(Linear {
            weights,
            bias,
            cols,
        })
    }

    // The upstream file and config are pinned. Match every named descriptor
    // exactly and consume its bytes in order, including the final tensor.
    fn take(&mut self, name: &str, rows: usize, cols: Option<usize>) -> Result<Vec<f32>, String> {
        let end = self.offset + 4 * rows * cols.unwrap_or(1);
        let shape = cols.map_or_else(|| rows.to_string(), |c| format!("{rows},{c}"));
        let descriptor = format!(
            ",\"{name}\":{{\"dtype\":\"F32\",\"shape\":[{shape}],\"data_offsets\":[{},{end}]}}",
            self.offset
        );
        self.header = self
            .header
            .strip_prefix(&descriptor)
            .ok_or_else(|| format!("unexpected descriptor for {name}"))?;
        let bytes = self
            .payload
            .get(self.offset..end)
            .ok_or("truncated tensor payload")?;
        self.offset = end;
        Ok(bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect())
    }
}

#[derive(Default)]
struct Fit {
    matrices: usize,
    weights: usize,
    scales: usize,
    biases: usize,
    bias_clips: usize,
    peak_bias_units: f64,
    biased_weights: usize,
    changed_rows: usize,
    weight_squared_error: [f64; 2],
    bias_squared_error: [f64; 2],
    gains: usize,
    gain_overflow: usize,
    peak_gain: f32,
}

// Both raw operands use symmetric signed bytes from -127 through 127.
fn projection_bound(cols: usize) -> Result<usize, String> {
    const MAX_I24: usize = (1 << 23) - 1;
    cols.checked_mul(127 * 127)
        .filter(|&bound| cols > 0 && bound <= MAX_I24)
        .ok_or_else(|| format!("width {cols} cannot guarantee a signed 24-bit raw projection"))
}

fn quantize_projection(
    data: &[f32],
    rows: usize,
    cols: usize,
) -> Result<convert::Quantized, String> {
    projection_bound(cols)?;
    convert::quantize_matrix(data, rows, cols)
}

impl Fit {
    fn matrix(
        &mut self,
        data: &[f32],
        rows: usize,
        cols: usize,
        bias: &[f32],
    ) -> Result<(), String> {
        let q = quantize_projection(data, rows, cols)?;
        self.matrices += 1;
        self.weights += q.w.len();
        self.scales += q.sm.len() + q.se.len();
        self.biases += bias.len();
        if bias.is_empty() {
            return Ok(());
        }
        if bias.len() != rows {
            return Err("biased matrix has a different row count".into());
        }
        self.biased_weights += data.len();
        for (row, &b) in bias.iter().enumerate() {
            let m = q.sm[row];
            let e = q.se[row];
            let scale = f64::from(m) * 2f64.powi(-i32::from(e));
            if scale == 0.0 {
                return Err("zero row scale on biased projection".into());
            }
            let units = (f64::from(b) / scale).round_ties_even();
            self.peak_bias_units = self.peak_bias_units.max(units.abs());
            self.bias_clips += usize::from(units.abs() > 127.0);

            // Refit just this row with its bias as one more signed value.
            // The model still has the same number of stored scalars and scales.
            let at = row * cols;
            let weights = &data[at..at + cols];
            let mut augmented = weights.to_vec();
            augmented.push(b);
            let joint = convert::quantize_matrix(&augmented, 1, cols + 1)?;
            let new_scale = f64::from(joint.sm[0]) * 2f64.powi(-i32::from(joint.se[0]));
            self.changed_rows += usize::from((joint.sm[0], joint.se[0]) != (m, e));
            for (i, &w) in weights.iter().enumerate() {
                self.weight_squared_error[0] +=
                    (f64::from(w) - f64::from(q.w[at + i]) * scale).powi(2);
                self.weight_squared_error[1] +=
                    (f64::from(w) - f64::from(joint.w[i]) * new_scale).powi(2);
            }
            self.bias_squared_error[0] +=
                (f64::from(b) - units.clamp(-127.0, 127.0) * scale).powi(2);
            self.bias_squared_error[1] +=
                (f64::from(b) - f64::from(joint.w[cols]) * new_scale).powi(2);
        }
        Ok(())
    }

    fn norm(&mut self, gain: &[f32]) {
        self.gains += gain.len();
        for &v in gain {
            self.peak_gain = self.peak_gain.max(v.abs());
            self.gain_overflow += usize::from(convert::quantize_norm_gain(&[v]).is_err());
        }
    }
}

/// Keep each complete layer in one WRAM bank, as the stock KV reader does.
fn bank_local_context(reserve: usize, layers: usize, layer_bytes: usize) -> usize {
    (0..=layers)
        .map(|first| {
            let first_cap = (65536 - reserve)
                .checked_div(first * layer_bytes)
                .unwrap_or(usize::MAX);
            let second_cap = 65536usize
                .checked_div((layers - first) * layer_bytes)
                .unwrap_or(usize::MAX);
            first_cap.min(second_cap)
        })
        .max()
        .unwrap_or(0)
}

struct Linear {
    weights: Vec<f32>,
    bias: Vec<f32>,
    cols: usize,
}
struct Block {
    input: Vec<f32>,
    post: Vec<f32>,
    down: Linear,
    gate: Linear,
    up: Linear,
    k: Linear,
    o: Linear,
    q: Linear,
    v: Linear,
}
struct Model {
    embedding: Vec<f32>,
    layers: Vec<Block>,
    norm: Vec<f32>,
    params: usize,
}

#[path = "qwen_forward.rs"]
mod forward;
#[path = "qwen_tokenizer.rs"]
mod tokenizer;
pub(crate) use forward::validate;
pub(crate) use tokenizer::study as token_study;

impl Model {
    fn load(dir: &Path) -> Result<Self, String> {
        pinned(dir, "config.json", CONFIG, 8192)?;
        pinned(dir, "tokenizer.json", TOKENIZER, 512 * 1024)?;
        let bytes = pinned(dir, "model.safetensors", WEIGHTS, 9 * 1024 * 1024)?;
        let (size, body) = bytes
            .split_first_chunk::<8>()
            .ok_or("missing safetensors header")?;
        let size =
            usize::try_from(u64::from_le_bytes(*size)).map_err(|_| "oversize tensor header")?;
        let (head, payload) = body
            .split_at_checked(size)
            .ok_or("incomplete tensor header")?;
        let header = std::str::from_utf8(head)
            .map_err(|_| "invalid header text")?
            .trim_end()
            .strip_prefix("{\"__metadata__\":{\"format\":\"pt\"}")
            .ok_or("unexpected tensor metadata")?;
        let mut file = Tensors {
            header,
            payload,
            offset: 0,
        };
        let embedding = file.take("model.embed_tokens.weight", 1024, Some(128))?;
        let mut layers = Vec::with_capacity(8);
        for i in 0..8 {
            let prefix = format!("model.layers.{i}");
            let input = file.take(&format!("{prefix}.input_layernorm.weight"), 128, None)?;
            let down = file.matrix(&format!("{prefix}.mlp.down_proj"), 128, 512, false)?;
            let gate = file.matrix(&format!("{prefix}.mlp.gate_proj"), 512, 128, false)?;
            let up = file.matrix(&format!("{prefix}.mlp.up_proj"), 512, 128, false)?;
            let post = file.take(
                &format!("{prefix}.post_attention_layernorm.weight"),
                128,
                None,
            )?;
            let k = file.matrix(&format!("{prefix}.self_attn.k_proj"), 32, 128, true)?;
            let o = file.matrix(&format!("{prefix}.self_attn.o_proj"), 128, 128, false)?;
            let q = file.matrix(&format!("{prefix}.self_attn.q_proj"), 128, 128, true)?;
            let v = file.matrix(&format!("{prefix}.self_attn.v_proj"), 32, 128, true)?;
            layers.push(Block {
                input,
                post,
                down,
                gate,
                up,
                k,
                o,
                q,
                v,
            });
        }
        let norm = file.take("model.norm.weight", 128, None)?;
        if file.header != "}" || file.offset != file.payload.len() {
            return Err("unexpected tensor tail".into());
        }
        Ok(Self {
            embedding,
            layers,
            norm,
            params: file.offset / 4,
        })
    }
}

pub(crate) fn study(dir: &Path) -> Result<String, String> {
    let model = Model::load(dir)?;
    let mut fit = Fit::default();
    fit.matrix(&model.embedding, 1024, 128, &[])?;
    for l in &model.layers {
        fit.norm(&l.input);
        fit.norm(&l.post);
        for m in [&l.down, &l.gate, &l.up, &l.k, &l.o, &l.q, &l.v] {
            fit.matrix(&m.weights, m.weights.len() / m.cols, m.cols, &m.bias)?;
        }
    }
    fit.norm(&model.norm);
    let wrms = fit
        .weight_squared_error
        .map(|s| (s / fit.biased_weights as f64).sqrt());
    let brms = fit
        .bias_squared_error
        .map(|s| (s / fit.biases as f64).sqrt());
    let kv = 8 * (2 * 32 + 4);
    let total = fit.weights + fit.scales + fit.biases + 2 * fit.gains;
    Ok(format!(
        "Pinned tinyqwen2m, {params} float parameters in 98 tensors. {matrices} tied-once matrices, {weights} weight bytes, {scales} scale bytes, {biases} bias bytes, {norms} norm bytes if all fit: {total} bytes before code, LUTs and tokenizer.\nApplying stock row scales directly to Q/K/V biases would clip {clips}/{biases}; peak {peak_bias} rounded units. Q4.11 overflows {over}/{gains} normalization gains; peak magnitude {peak_gain:.6}.\nJoint bias/weight fitting changes {changed} row scales. Weight-only vs joint scale RMSE across biased projection weights {w0:.8}/{w1:.8}; bias RMSE {b0:.8}/{b1:.8}.\nStock-style packed KV: {kv} bytes/position, {full} bytes at 256, {cap} whole positions in 112 KiB before bank padding, {bank_limit} with complete bank-local layers and the low 16 KiB reserved. Width-512 raw sum bound {raw_bound}. Host format study only.",
        params = model.params,
        matrices = fit.matrices,
        weights = fit.weights,
        scales = fit.scales,
        biases = fit.biases,
        norms = 2 * fit.gains,
        clips = fit.bias_clips,
        peak_bias = fit.peak_bias_units,
        over = fit.gain_overflow,
        gains = fit.gains,
        peak_gain = fit.peak_gain,
        changed = fit.changed_rows,
        w0 = wrms[0],
        w1 = wrms[1],
        b0 = brms[0],
        b1 = brms[1],
        full = 256 * kv,
        cap = 112 * 1024 / kv,
        bank_limit = bank_local_context(16384, 8, 68),
        raw_bound = projection_bound(512)?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fitting_the_bias_and_weights_together_prices_both_errors() {
        let mut fit = Fit::default();
        fit.matrix(&[0.125, -0.1875, 0.5, 1.0], 2, 2, &[1.0, 0.125])
            .unwrap();
        assert_eq!((fit.bias_clips, fit.changed_rows), (1, 1));
        assert!(fit.bias_squared_error[1] < fit.bias_squared_error[0]);
        assert!(fit.weight_squared_error[1] >= fit.weight_squared_error[0]);
    }

    #[test]
    fn converter_rejects_the_first_unrepresentable_signed_dot() {
        assert_eq!(projection_bound(512).unwrap(), 8_258_048);
        assert_eq!(projection_bound(520).unwrap(), 8_387_080);
        assert!(
            quantize_projection(&[0.; 521], 1, 521)
                .err()
                .is_some_and(|e| e.contains("24-bit"))
        );
        assert!(projection_bound(usize::MAX).is_err());
        assert!(projection_bound(0).is_err());
    }

    #[test]
    fn whole_layers_limit_the_stock_bank_allocation() {
        assert_eq!(bank_local_context(16384, 8, 68), 192);
        assert_eq!(bank_local_context(16384, 5, 68), 321);
    }

    #[test]
    fn rejects_the_wrong_tensor_shape_and_truncated_payload() {
        let mut input = Tensors {
            header: ",\"v\":{\"dtype\":\"F32\",\"shape\":[2],\"data_offsets\":[0,8]}",
            payload: &[0; 4],
            offset: 0,
        };
        assert!(
            input
                .take("v", 1, Some(2))
                .unwrap_err()
                .contains("descriptor")
        );
        assert!(input.take("v", 2, None).unwrap_err().contains("truncated"));
    }
}
