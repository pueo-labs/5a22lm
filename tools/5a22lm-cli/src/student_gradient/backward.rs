//! Full causal training graph for the stock five-layer checkpoint.
use super::{FloatTransformer, tape::Tape};
use std::ops::Range;

pub(super) struct Batch {
    pub loss: f64,
    pub gradient: Vec<f64>,
    pub families: Vec<Range<usize>>,
}
/// IDs before first_target condition the completion. No padding or EOS is implied.
pub(super) fn batch(
    model: &FloatTransformer,
    ids: &[usize],
    first_target: usize,
) -> Result<Batch, String> {
    if !(2..=256).contains(&ids.len())
        || first_target == 0
        || first_target >= ids.len()
        || ids.iter().any(|&id| id >= 512)
        || model.classifier.is_some()
    {
        return Err(
            "expected a tied stock checkpoint and a nonempty causal completion within 256 tokens"
                .into(),
        );
    }
    let mut t = Tape::default();
    let emb = t.leaf(&model.emb);
    let mut parameters = Vec::new();
    let mut ranges = Vec::with_capacity(11);
    ranges.push(0..model.emb.len());
    let mut offset = model.emb.len();
    for weights in [
        &model.rms_att,
        &model.wq,
        &model.wk,
        &model.wv,
        &model.wo,
        &model.rms_ffn,
        &model.w1,
        &model.w2,
        &model.w3,
    ] {
        let layers: Vec<_> = weights
            .chunks_exact(weights.len() / 5)
            .map(|values| t.leaf(values))
            .collect();
        parameters.push(layers);
        ranges.push(offset..offset + weights.len());
        offset += weights.len();
    }
    let [att_norm, wq, wk, wv, wo, ff_norm, w1, w2, w3] = parameters.as_slice() else {
        return Err("incomplete stock layer tensors".into());
    };
    let final_norm = t.leaf(&model.rms_final);
    ranges.push(offset..offset + model.rms_final.len());
    let mut keys: [Vec<usize>; 5] = Default::default();
    let mut values: [Vec<usize>; 5] = Default::default();
    let mut loss = 0.;
    for (pos, pair) in ids.windows(2).enumerate() {
        let mut x = t.lookup(emb, pair[0]);
        for layer in 0..5 {
            let input = t.norm(x, att_norm[layer]);
            let q = t.linear(input, wq[layer]);
            let k = t.linear(input, wk[layer]);
            let v = t.linear(input, wv[layer]);
            let q = t.rotate(q, pos);
            keys[layer].push(t.rotate(k, pos));
            values[layer].push(v);
            let mix = t.attention(q, &keys[layer], &values[layer]);
            let projected = t.linear(mix, wo[layer]);
            x = t.add(x, projected);
            let ff = t.norm(x, ff_norm[layer]);
            let gate = t.linear(ff, w1[layer]);
            let up = t.linear(ff, w3[layer]);
            let hidden = t.gate(gate, up);
            let down = t.linear(hidden, w2[layer]);
            x = t.add(x, down);
        }
        if pos + 1 >= first_target {
            let hidden = t.norm(x, final_norm);
            let logits = t.linear(hidden, emb);
            loss += t.seed_loss(logits, pair[1], 1. / (ids.len() - first_target) as f64);
        }
    }
    t.backward();
    let gradient: Vec<f64> = (0..=final_norm)
        .flat_map(|id| t.gradient(id).iter().copied())
        .collect();
    if !loss.is_finite() || gradient.len() != 260032 || gradient.iter().any(|v| !v.is_finite()) {
        return Err("invalid stock training gradient".into());
    }
    Ok(Batch {
        loss,
        gradient,
        families: ranges,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gradients_include_only_shifted_completion_targets() {
        let raw = crate::convert::synthetic_model();
        let mut model = FloatTransformer::decode(&raw, [64, 172, 5, 8, 4, 512, 512]).unwrap();
        let ids = [1, 410, 447, 343];
        let losses = super::super::losses(&mut model, &ids);
        let last = batch(&model, &ids, 3).unwrap();
        let earlier = batch(&model, &ids[..3], 2).unwrap();
        let mean = batch(&model, &ids, 2).unwrap();
        assert!((last.loss - losses[2]).abs() < 1e-5);
        assert!((earlier.loss - losses[1]).abs() < 1e-5);
        assert!((0.5 * (earlier.loss + last.loss) - mean.loss).abs() < 1e-10);
        for ((a, b), g) in earlier
            .gradient
            .iter()
            .zip(last.gradient)
            .zip(mean.gradient)
        {
            assert!((0.5 * (a + b) - g).abs() < 1e-10);
        }
        assert!(batch(&model, &ids, 0).is_err());
        assert!(batch(&model, &ids, ids.len()).is_err());
        assert!(batch(&model, &[1, 512], 1).is_err());
    }
}
