//! Incremental float32 inference for the single pinned tinyqwen2m configuration.
use super::{Linear, Model, tokenizer::Tokenizer};
use std::path::Path;

const ORACLE: &str = include_str!("../../../test/qwen2/once-logits.tsv");
const LOGIT_TOLERANCE: f32 = 0.0001;

fn project(weights: &[f32], input: &[f32]) -> Vec<f32> {
    weights
        .chunks_exact(input.len())
        .map(|row| row.iter().zip(input).map(|(a, b)| a * b).sum())
        .collect()
}

impl Linear {
    fn apply(&self, input: &[f32]) -> Vec<f32> {
        let mut result = project(&self.weights, input);
        for (v, bias) in result.iter_mut().zip(&self.bias) {
            *v += bias;
        }
        result
    }
}

fn norm(input: &[f32], gain: &[f32]) -> Vec<f32> {
    let mean = input.iter().map(|v| v * v).sum::<f32>() / input.len() as f32;
    let inverse = (mean + 1e-6).sqrt().recip();
    input
        .iter()
        .zip(gain)
        .map(|(v, g)| (v * inverse) * g)
        .collect()
}

fn rotate(head: &mut [f32; 32], pos: usize) {
    let (real, imag) = head.split_at_mut(16);
    for (i, (a, b)) in real.iter_mut().zip(imag).enumerate() {
        let angle = pos as f32 / 1_000_000f32.powf(i as f32 / 16.);
        let (sin, cos) = angle.sin_cos();
        (*a, *b) = (*a * cos - *b * sin, *b * cos + *a * sin);
    }
}

#[derive(Default)]
struct LayerCache {
    keys: Vec<[f32; 32]>,
    values: Vec<[f32; 32]>,
}

impl LayerCache {
    fn attend(&self, q: &[f32; 32]) -> [f32; 32] {
        let mut scores: Vec<_> = self
            .keys
            .iter()
            .map(|k| q.iter().zip(k).map(|(a, b)| a * b).sum::<f32>() * 32f32.sqrt().recip())
            .collect();
        let max = scores.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        for score in &mut scores {
            *score = (*score - max).exp();
        }
        let denom: f32 = scores.iter().sum();
        let mut weighted = [0.; 32];
        for (weight, row) in scores.into_iter().zip(&self.values) {
            let p = weight / denom;
            for (out, value) in weighted.iter_mut().zip(row) {
                *out += p * value;
            }
        }
        weighted
    }
}

const STOCK_POSITIONS: usize = 192;

struct PackedRow {
    codes: [i8; 32],
    mantissa: u8,
    exponent: u8,
}

impl PackedRow {
    fn encode(values: &[f32; 32]) -> Result<Self, String> {
        let row = crate::convert::quantize_matrix(values, 1, 32)?;
        Ok(Self {
            codes: row
                .w
                .try_into()
                .map_err(|_| "wrong packed Qwen head width")?,
            mantissa: row.sm[0],
            exponent: row.se[0],
        })
    }
    fn values(&self) -> [f32; 32] {
        let scale = f32::from(self.mantissa) * 2.0f32.powi(-i32::from(self.exponent));
        self.codes.map(|v| f32::from(v) * scale)
    }
}

struct PackedPair {
    key: PackedRow,
    value: PackedRow,
}
const _: () = assert!(std::mem::size_of::<PackedPair>() == 68);

struct StockCache {
    capacity: usize,
    keep_first: usize,
    rows: std::collections::VecDeque<PackedPair>,
}

impl StockCache {
    fn new(capacity: usize, keep_first: usize) -> Self {
        assert!(keep_first < capacity);
        Self {
            capacity,
            keep_first,
            rows: std::collections::VecDeque::with_capacity(capacity),
        }
    }
    fn append(&mut self, key: &[f32; 32], value: &[f32; 32]) -> Result<(), String> {
        let pair = PackedPair {
            key: PackedRow::encode(key)?,
            value: PackedRow::encode(value)?,
        };
        if self.rows.len() == self.capacity {
            self.rows.remove(self.keep_first);
        }
        self.rows.push_back(pair);
        Ok(())
    }
    fn unpack(&self) -> LayerCache {
        // Floating attention is the arithmetic control. Expand one layer
        // transiently on the host; only the encoded rows carry between steps.
        LayerCache {
            keys: self.rows.iter().map(|r| r.key.values()).collect(),
            values: self.rows.iter().map(|r| r.value.values()).collect(),
        }
    }
}

struct Session<'a> {
    model: &'a Model,
    cache: [LayerCache; 8],
    pos: usize,
    stock_cache: Option<[StockCache; 8]>,
}
impl<'a> Session<'a> {
    fn new(model: &'a Model) -> Self {
        Self {
            model,
            cache: Default::default(),
            pos: 0,
            stock_cache: None,
        }
    }
    fn with_stock_cache(model: &'a Model) -> Self {
        Self::with_cache_policy(model, STOCK_POSITIONS, 0)
    }
    fn with_cache_policy(model: &'a Model, capacity: usize, keep_first: usize) -> Self {
        Self {
            stock_cache: Some(std::array::from_fn(|_| StockCache::new(capacity, keep_first))),
            ..Self::new(model)
        }
    }
    fn step(&mut self, token: usize) -> Result<Vec<f32>, String> {
        if token >= 1024 || self.pos >= 256 {
            return Err("Qwen2 token or position outside pinned configuration".into());
        }
        let mut x = self.model.embedding[token * 128..(token + 1) * 128].to_vec();
        for (layer_id, (layer, cache)) in self.model.layers.iter().zip(&mut self.cache).enumerate()
        {
            let input = norm(&x, &layer.input);
            let mut q = layer.q.apply(&input);
            let mut key: [f32; 32] = layer.k.apply(&input).try_into().unwrap();
            let value = layer.v.apply(&input).try_into().unwrap();
            rotate(&mut key, self.pos);
            let expanded;
            let cache = if let Some(packed) = &mut self.stock_cache {
                packed[layer_id].append(&key, &value)?;
                expanded = packed[layer_id].unpack();
                &expanded
            } else {
                cache.keys.push(key);
                cache.values.push(value);
                &*cache
            };
            let mut mixed = Vec::with_capacity(128);
            for head in q.as_chunks_mut::<32>().0 {
                rotate(head, self.pos);
                mixed.extend(cache.attend(head));
            }
            for (v, att) in x.iter_mut().zip(layer.o.apply(&mixed)) {
                *v += att;
            }
            let mlp_in = norm(&x, &layer.post);
            let mut gated = layer.gate.apply(&mlp_in);
            for (g, u) in gated.iter_mut().zip(layer.up.apply(&mlp_in)) {
                *g = (*g / (1. + (-*g).exp())) * u;
            }
            for (v, ff) in x.iter_mut().zip(layer.down.apply(&gated)) {
                *v += ff;
            }
        }
        self.pos += 1;
        Ok(project(&self.model.embedding, &norm(&x, &self.model.norm)))
    }
}

fn compare(got: &[f32], expected: &[f32]) -> Result<(f32, f64, usize), String> {
    if got.len() != 1024 || expected.len() != 1024 {
        return Err("Qwen2 oracle needs 1024 logits".into());
    }
    let mut peak = 0f32;
    let mut squared = 0f64;
    let mut winner = 0;
    let mut upstream = 0;
    for (id, (&a, &b)) in got.iter().zip(expected).enumerate() {
        let delta = (a - b).abs();
        if !delta.is_finite() || delta > LOGIT_TOLERANCE {
            return Err(format!(
                "Qwen2 logit {id}: {a} vs upstream {b}, tolerance {LOGIT_TOLERANCE}"
            ));
        }
        peak = peak.max(delta);
        squared += f64::from(delta).powi(2);
        if a > got[winner] {
            winner = id;
        }
        if b > expected[upstream] {
            upstream = id;
        }
    }
    if winner != upstream {
        return Err("Qwen2 top-one differs".into());
    }
    Ok((peak, squared, winner))
}

pub(crate) fn validate(dir: &Path) -> Result<String, String> {
    let model = Model::load(dir)?;
    let mut session = Session::new(&model);
    let mut ids = Vec::new();
    let mut tops = Vec::new();
    let mut peak = 0f32;
    let mut squared = 0.;
    for row in ORACLE.lines() {
        let (id, logits) = row.split_once('\t').ok_or("invalid Qwen2 oracle line")?;
        let id = id
            .parse::<usize>()
            .map_err(|_| "invalid Qwen2 oracle token")?;
        let expected = logits
            .split_ascii_whitespace()
            .map(str::parse::<f32>)
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| "invalid reference logit")?;
        let got = session.step(id)?;
        let (max, error, winner) =
            compare(&got, &expected).map_err(|e| format!("position {}: {e}", ids.len()))?;
        ids.push(id);
        tops.push(winner);
        peak = peak.max(max);
        squared += error;
    }
    let mut encoded = vec![1000];
    encoded.extend(
        Tokenizer::load(dir)?
            .encode("Once upon a time")?
            .into_iter()
            .map(usize::from),
    );
    if ids != encoded || ids != [1000, 430, 446, 258, 395] {
        return Err("missing or reordered Qwen2 reference prefix".into());
    }
    let total = 1024 * ids.len();
    Ok(format!(
        "Pinned tinyqwen2m CPU float32, incremental KV vs upstream full prefix. Input {ids:?}, top IDs {tops:?}, {total} logits, maximum absolute error {peak:.8}, RMS {:.8}, absolute tolerance {LOGIT_TOLERANCE}.",
        (squared / total as f64).sqrt()
    ))
}

/// Store the canonical signed-byte codes and two scale bytes per row, then
/// reconstruct the matrix in float32 for the weight-only forward pass.
fn round_matrix(weights: &mut [f32], width: usize) -> Result<usize, String> {
    let rows = weights.len() / width;
    let q = super::quantize_projection(weights, rows, width)?;
    for (row, (values, codes)) in weights
        .chunks_exact_mut(width)
        .zip(q.w.chunks_exact(width))
        .enumerate()
    {
        let scale = f32::from(q.sm[row]) * 2.0f32.powi(-i32::from(q.se[row]));
        for (value, &code) in values.iter_mut().zip(codes) {
            *value = f32::from(code) * scale;
        }
    }
    Ok(q.w.len() + q.sm.len() + q.se.len())
}

impl Model {
    fn round_matrix_weights(&mut self) -> Result<usize, String> {
        // The output projection reads this same embedding.
        let mut bytes = round_matrix(&mut self.embedding, 128)?;
        for layer in &mut self.layers {
            for matrix in [
                &mut layer.down,
                &mut layer.gate,
                &mut layer.up,
                &mut layer.k,
                &mut layer.o,
                &mut layer.q,
                &mut layer.v,
            ] {
                bytes += round_matrix(&mut matrix.weights, matrix.cols)?;
            }
        }
        Ok(bytes)
    }
}

#[path = "qwen_window.rs"]
pub(super) mod window;

struct Distribution {
    top: usize,
    logp: Vec<f64>,
}

impl Distribution {
    fn new(logits: &[f32]) -> Self {
        let top = (0..logits.len())
            .max_by(|&a, &b| logits[a].total_cmp(&logits[b]).then(b.cmp(&a)))
            .unwrap();
        let peak = f64::from(logits[top]);
        let log_z = logits
            .iter()
            .map(|&v| (f64::from(v) - peak).exp())
            .sum::<f64>()
            .ln();
        let logp = logits
            .iter()
            .map(|&v| (f64::from(v) - peak) - log_z)
            .collect();
        Self { top, logp }
    }
}

#[derive(Default)]
struct Comparison {
    bits: f64,
    correct: usize,
    top1: usize,
    top5: usize,
    kl: f64,
}

impl Comparison {
    fn score(&mut self, float: &Distribution, approx: &Distribution, target: usize) {
        self.bits -= approx.logp[target] / std::f64::consts::LN_2;
        self.correct += usize::from(approx.top == target);
        self.top1 += usize::from(approx.top == float.top);
        let winner = approx.logp[float.top];
        let rank = approx
            .logp
            .iter()
            .enumerate()
            .filter(|&(id, &p)| p > winner || (p == winner && id < float.top))
            .count();
        self.top5 += usize::from(rank < 5);
        self.kl += float
            .logp
            .iter()
            .zip(&approx.logp)
            .map(|(&p, &q)| p.exp() * (p - q))
            .sum::<f64>();
    }
}

pub(super) fn corpus_quality(
    dir: &Path,
    tok: &Tokenizer,
    records: &[&str],
    weight_only: bool,
    packed_kv: bool,
) -> Result<String, String> {
    use std::fmt::Write;
    let model = Model::load(dir)?;
    let mut matrix_bytes = 0;
    let rounded = if weight_only {
        let mut other = Model::load(dir)?;
        matrix_bytes = other.round_matrix_weights()?;
        Some(other)
    } else {
        None
    };
    let mut bits = 0.;
    let mut count = 0;
    let mut correct = 0;
    let mut bytes = 0;
    let mut comparison = Comparison::default();
    let mut packed = Comparison::default();
    let mut evictions = 0usize;
    let mut peak = 0usize;
    for &text in records {
        let mut session = Session::new(&model);
        let mut approximate = rounded.as_ref().map(Session::new);
        let mut stock = rounded
            .as_ref()
            .filter(|_| packed_kv)
            .map(Session::with_stock_cache);
        let mut prev = 1000;
        for id in tok.encode(text)? {
            let target = usize::from(id);
            let float = Distribution::new(&session.step(prev)?);
            bits -= float.logp[target] / std::f64::consts::LN_2;
            correct += usize::from(float.top == target);
            if let Some(q) = &mut approximate {
                comparison.score(&float, &Distribution::new(&q.step(prev)?), target);
            }
            if let Some(q) = &mut stock {
                packed.score(&float, &Distribution::new(&q.step(prev)?), target);
                evictions += usize::from(q.pos > STOCK_POSITIONS);
                peak = peak.max(q.pos.min(STOCK_POSITIONS));
            }
            count += 1;
            prev = target;
        }
        bytes += text.len();
    }
    if (records.len(), count, bytes, correct) != (300, 45172, 141668, 31780)
        || !bits.is_finite()
        || (bits - 76829.32334651297).abs() > 0.1
    {
        return Err(format!(
            "Qwen2 corpus upstream receipt differs: {count} targets, {bytes} bytes, {correct} top-one, {bits:.8} bits"
        ));
    }
    let mut report = format!(
        "300 validation excerpts, float32, BOS and no EOS: {count} targets, {bytes} bytes, {correct} top-one, {:.8} bits/byte; upstream full-prefix {:.8}.",
        bits / bytes as f64,
        76829.32334651297 / 141668.
    );
    if weight_only {
        // Independent eager full-sequence PyTorch replay on the same pinned IDs.
        // Incremental float32 dot products can change a close argmax.
        let mean_kl = comparison.kl / count as f64;
        if matrix_bytes != 2_057_216
            || !comparison.bits.is_finite()
            || (comparison.bits - 76_778.1833330602).abs() > 0.1
            || comparison.correct != 31_767
            || comparison.top1.abs_diff(44_761) > 1
            || comparison.top5 != count
            || !mean_kl.is_finite()
            || (mean_kl - 0.00043954196866946587).abs() > 0.000001
        {
            return Err(format!(
                "Qwen2 weight-only corpus differs from upstream: {matrix_bytes} matrix bytes, {:.8} bits, {} correct, top-one/top-five agreement {}/{}, KL {mean_kl:.8}",
                comparison.bits, comparison.correct, comparison.top1, comparison.top5
            ));
        }
        write!(report, "\nWeight-only int8: {matrix_bytes} bytes of signed matrix weights and row scales, float bias/gains and float KV. {:.8} bits/byte ({:+.8} vs float), {}/{} correct target top-one, float top-one in weight-only top-one/top-five {}/{count} and {}/{count}, mean KL(float || weight-only) {:.8} nats.",
            comparison.bits / bytes as f64, (comparison.bits - bits) / bytes as f64,
            comparison.correct, count, comparison.top1, comparison.top5, mean_kl).unwrap();
    }
    if packed_kv {
        // The independent float32 full-prefix run rounds post-RoPE K and V
        // for each token and masks out keys older than the same 192 positions.
        let mean_kl = packed.kl / count as f64;
        if (peak, evictions) != (192, 15)
            || !packed.bits.is_finite()
            || (packed.bits - 76_797.66365200153).abs() > 1.
            || packed.correct.abs_diff(31_756) > 10
            || packed.top1.abs_diff(44_710) > 10
            || packed.top5 != count
            || !mean_kl.is_finite()
            || (mean_kl - 0.000575516907231889).abs() > 0.000001
        {
            return Err(format!(
                "Qwen2 packed-cache replay differs from upstream: peak {peak}, evicted {evictions}, {} bits, {} correct, {} top-one, {} top-five, KL {mean_kl}",
                packed.bits, packed.correct, packed.top1, packed.top5
            ));
        }
        write!(report, "\nWeight and KV int8, newest {STOCK_POSITIONS} positions: {:.8} bits/byte ({:+.8} vs weight-only), {}/{count} correct, float top-one in packed top-one/top-five {}/{count} and {}/{count}, mean KL(float || packed) {:.8} nats; peak {peak} positions, {} persistent KV bytes, {evictions} evicted positions across the corpus. Host floating attention and residuals.",
            packed.bits / bytes as f64, (packed.bits - comparison.bits) / bytes as f64, packed.correct,
            packed.top1, packed.top5, mean_kl, peak * 8 * std::mem::size_of::<PackedPair>()).unwrap();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stock_cache_evicts_whole_pairs_and_keeps_independent_scales() {
        let mut cache = StockCache::new(STOCK_POSITIONS, 0);
        let zeros = PackedRow::encode(&[0.; 32]).unwrap();
        assert_eq!(
            (zeros.mantissa, zeros.exponent, zeros.values()),
            (0, 0, [0.; 32])
        );
        for pos in 0..=STOCK_POSITIONS {
            cache
                .append(&[pos as f32; 32], &[-(pos as f32) / 64.; 32])
                .unwrap();
        }
        assert_eq!(cache.rows.len(), STOCK_POSITIONS);
        let decoded = cache.unpack();
        assert!((decoded.keys[0][0] - 1.).abs() < 0.01);
        assert!((decoded.values[0][0] + 1. / 64.).abs() < 0.0002);
        assert!((decoded.keys[191][0] - 192.).abs() < 1.);
        assert!((decoded.values[191][0] + 3.).abs() < 0.02);
    }

    #[test]
    fn weight_only_rows_keep_separate_scales_and_round_ties_even() {
        let mut weights = [127., 0.5, -1.5, 63.5, 0.25, -0.75, 0., 0., 0.];
        assert_eq!(round_matrix(&mut weights, 3).unwrap(), 15);
        assert_eq!(weights, [127., 0., -2., 63.5, 0., -1., 0., 0., 0.]);
    }

    #[test]
    fn comparison_counts_reference_agreement_separately_from_target_accuracy() {
        let reference = Distribution::new(&[0., 0., 0., 0., 0., 1.]);
        let same = Distribution::new(&[0., 0., 0., 0., 0., 1.]);
        let mut measure = Comparison::default();
        measure.score(&reference, &same, 0);
        assert_eq!((measure.top1, measure.top5, measure.correct), (1, 1, 0));
        assert_eq!(measure.kl, 0.0);
        let tied = Distribution::new(&[0.; 6]);
        measure.score(&reference, &tied, 0);
        assert_eq!((measure.top1, measure.top5, measure.correct), (1, 1, 1));
        assert!(measure.kl > 0.0);
    }
    #[test]
    fn nonzero_position_rotates_split_halves_and_each_query_reads_earlier_values() {
        let mut head = [0.; 32];
        head[0] = 1.;
        head[16] = 2.;
        rotate(&mut head, 1);
        let (s, c) = 1f32.sin_cos();
        assert!((head[0] - (c - 2. * s)).abs() < 1e-6 && (head[16] - (2. * c + s)).abs() < 1e-6);
        let cache = LayerCache {
            keys: vec![[0.; 32]; 2],
            values: vec![[2.; 32], [8.; 32]],
        };
        assert_eq!(cache.attend(&head), [5.; 32]);
    }
    #[test]
    fn comparison_rejects_nonwinning_logit_changes_and_nonfinite_results() {
        let mut expected = [0.; 1024];
        expected[42] = 3.;
        let mut result = expected;
        result[1] = 0.01;
        assert!(compare(&result, &expected).is_err());
        result[1] = f32::NAN;
        assert!(compare(&result, &expected).is_err());
    }
}
