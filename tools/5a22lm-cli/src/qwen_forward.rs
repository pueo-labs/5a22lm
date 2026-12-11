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

struct Session<'a> {
    model: &'a Model,
    cache: [LayerCache; 8],
    pos: usize,
}
impl<'a> Session<'a> {
    fn new(model: &'a Model) -> Self {
        Self {
            model,
            cache: Default::default(),
            pos: 0,
        }
    }
    fn step(&mut self, token: usize) -> Result<Vec<f32>, String> {
        if token >= 1024 || self.pos >= 256 {
            return Err("Qwen2 token or position outside pinned configuration".into());
        }
        let mut x = self.model.embedding[token * 128..(token + 1) * 128].to_vec();
        for (layer, cache) in self.model.layers.iter().zip(&mut self.cache) {
            let input = norm(&x, &layer.input);
            let mut q = layer.q.apply(&input);
            let mut key: [f32; 32] = layer.k.apply(&input).try_into().unwrap();
            let value = layer.v.apply(&input).try_into().unwrap();
            rotate(&mut key, self.pos);
            cache.keys.push(key);
            cache.values.push(value);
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

pub(super) fn corpus_quality(
    dir: &Path,
    tok: &Tokenizer,
    records: &[&str],
) -> Result<String, String> {
    let model = Model::load(dir)?;
    let mut bits = 0.;
    let mut count = 0;
    let mut correct = 0;
    let mut bytes = 0;
    for &text in records {
        let mut session = Session::new(&model);
        let mut prev = 1000;
        for id in tok.encode(text)? {
            let target = usize::from(id);
            let logits = session.step(prev)?;
            let max = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            let denominator = logits
                .iter()
                .map(|&v| (f64::from(v) - f64::from(max)).exp())
                .sum::<f64>();
            bits += (denominator.ln() + f64::from(max) - f64::from(logits[target]))
                / std::f64::consts::LN_2;
            correct += usize::from(logits.iter().position(|&v| v == max) == Some(target));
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
    Ok(format!(
        "300 validation excerpts, float32, BOS and no EOS: {count} targets, {bytes} bytes, {correct} top-one, {:.8} bits/byte; upstream full-prefix {:.8}.",
        bits / bytes as f64,
        76829.32334651297 / 141668.
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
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
