//! The stock stories260K forward pass as batched tensors. It follows the
//! CLI's float reference (`ref_model::FloatTransformer`): RMSNorm with
//! epsilon 1e-5, adjacent-pair RoPE with base 10000, grouped-query attention
//! (two query heads per key/value head), SwiGLU and a tied classifier.
//! Weights keep the file's row-major [out, in] layout.

use crate::ckpt::{CONTEXT, DIM, HEAD, HEADS, HIDDEN, KV, KV_HEADS, LAYERS, VOCAB};
use burn::tensor::activation::{log_softmax, silu, softmax};
use burn::tensor::{Bool, Device, Int, Tensor, TensorData};

pub struct Params {
    pub emb: Tensor<2>,
    pub rms_att: Tensor<2>,
    pub wq: Tensor<3>,
    pub wk: Tensor<3>,
    pub wv: Tensor<3>,
    pub wo: Tensor<3>,
    pub rms_ffn: Tensor<2>,
    pub w1: Tensor<3>,
    pub w2: Tensor<3>,
    pub w3: Tensor<3>,
    pub rms_final: Tensor<1>,
}

/// Shapes of the eleven families in file order.
#[cfg(test)]
pub const SHAPES: [&[usize]; 11] = [
    &[VOCAB, DIM],
    &[LAYERS, DIM],
    &[LAYERS, DIM, DIM],
    &[LAYERS, KV, DIM],
    &[LAYERS, KV, DIM],
    &[LAYERS, DIM, DIM],
    &[LAYERS, DIM],
    &[LAYERS, HIDDEN, DIM],
    &[LAYERS, DIM, HIDDEN],
    &[LAYERS, HIDDEN, DIM],
    &[DIM],
];

/// Which families are matrices (weight decay applies) rather than gains.
pub const IS_MATRIX: [bool; 11] =
    [true, false, true, true, true, true, false, true, true, true, false];

/// A family held as a flat tensor; reshaped views feed the forward pass.
pub type Flat = Tensor<1>;

pub fn upload(families: &[Vec<f32>], device: &Device) -> Vec<Flat> {
    families
        .iter()
        .map(|v| Tensor::<1>::from_data(TensorData::new(v.clone(), [v.len()]), device))
        .collect()
}

pub fn download(flat: &[Flat]) -> Vec<Vec<f32>> {
    flat.iter().map(|t| t.clone().into_data().try_to_vec::<f32>().unwrap()).collect()
}

impl Params {
    pub fn view(flat: &[Flat]) -> Self {
        let s = |i: usize| flat[i].clone();
        Self {
            emb: s(0).reshape([VOCAB, DIM]),
            rms_att: s(1).reshape([LAYERS, DIM]),
            wq: s(2).reshape([LAYERS, DIM, DIM]),
            wk: s(3).reshape([LAYERS, KV, DIM]),
            wv: s(4).reshape([LAYERS, KV, DIM]),
            wo: s(5).reshape([LAYERS, DIM, DIM]),
            rms_ffn: s(6).reshape([LAYERS, DIM]),
            w1: s(7).reshape([LAYERS, HIDDEN, DIM]),
            w2: s(8).reshape([LAYERS, DIM, HIDDEN]),
            w3: s(9).reshape([LAYERS, HIDDEN, DIM]),
            rms_final: s(10),
        }
    }
}

fn layer(w: &Tensor<3>, l: usize, rows: usize, cols: usize) -> Tensor<2> {
    // Transposed so that x [N, cols] @ W^T [cols, rows] gives [N, rows].
    w.clone().slice(l..l + 1).reshape([rows, cols]).transpose()
}

fn gain(g: &Tensor<2>, l: usize) -> Tensor<2> {
    g.clone().slice(l..l + 1)
}

fn rmsnorm(x: Tensor<2>, g: Tensor<2>) -> Tensor<2> {
    let ms = x.clone().powf_scalar(2.0).mean_dim(1);
    x * (ms + 1e-5).sqrt().recip() * g
}

/// cos and sin for adjacent-pair RoPE at positions 0..t, shape [t, DIM/2].
pub struct Rope {
    cos: Tensor<2>,
    sin: Tensor<2>,
}

impl Rope {
    pub fn new(t: usize, device: &Device) -> Self {
        assert!(t <= CONTEXT);
        let half = DIM / 2;
        let mut c = Vec::with_capacity(t * half);
        let mut s = Vec::with_capacity(t * half);
        for pos in 0..t {
            for pair in 0..half {
                let head_dim = (2 * pair) % HEAD;
                let freq = 1.0_f64 / 10000.0_f64.powf(head_dim as f64 / HEAD as f64);
                let val = pos as f64 * freq;
                c.push(val.cos() as f32);
                s.push(val.sin() as f32);
            }
        }
        Self {
            cos: Tensor::from_data(TensorData::new(c, [t, half]), device),
            sin: Tensor::from_data(TensorData::new(s, [t, half]), device),
        }
    }

    /// Rotate [b, t, width] where width is DIM (queries) or KV (keys).
    fn apply(&self, x: Tensor<3>) -> Tensor<3> {
        let [b, t, width] = x.dims();
        let half = width / 2;
        let cos = self.cos.clone().slice([0..t, 0..half]).reshape([1, t, half, 1]);
        let sin = self.sin.clone().slice([0..t, 0..half]).reshape([1, t, half, 1]);
        let pairs = x.reshape([b, t, half, 2]);
        let x0 = pairs.clone().slice([0..b, 0..t, 0..half, 0..1]);
        let x1 = pairs.slice([0..b, 0..t, 0..half, 1..2]);
        let r0 = x0.clone() * cos.clone() - x1.clone() * sin.clone();
        let r1 = x0 * sin + x1 * cos;
        Tensor::cat(vec![r0, r1], 3).reshape([b, t, width])
    }
}

/// Logits [b*t, VOCAB] for token IDs [b, t], every row starting at position 0.
pub fn forward(p: &Params, tokens: Tensor<2, Int>, rope: &Rope) -> Tensor<2> {
    let [b, t] = tokens.dims();
    let n = b * t;
    let device = tokens.device();
    let mut x = p.emb.clone().select(0, tokens.reshape([n]));
    let rep = HEADS / KV_HEADS;
    let scale = 1.0 / (HEAD as f64).sqrt();
    // Burn's tril_mask is true outside the lower triangle: exactly the future keys.
    let future: Tensor<4, Bool> = Tensor::<2, Bool>::tril_mask([t, t], 0, &device).reshape([1, 1, t, t]);
    for l in 0..LAYERS {
        let h = rmsnorm(x.clone(), gain(&p.rms_att, l));
        let q = h.clone().matmul(layer(&p.wq, l, DIM, DIM)).reshape([b, t, DIM]);
        let k = h.clone().matmul(layer(&p.wk, l, KV, DIM)).reshape([b, t, KV]);
        let v = h.matmul(layer(&p.wv, l, KV, DIM));
        let q = rope.apply(q).reshape([b, t, HEADS, HEAD]).swap_dims(1, 2);
        let k = rope.apply(k).reshape([b, t, KV_HEADS, HEAD]).swap_dims(1, 2);
        let v = v.reshape([b, t, KV_HEADS, HEAD]).swap_dims(1, 2);
        // Query head h reads key/value head h / rep.
        let widen = |m: Tensor<4>| {
            m.unsqueeze_dim::<5>(2).repeat_dim(2, rep).reshape([b, HEADS, t, HEAD])
        };
        let (k, v) = (widen(k), widen(v));
        let scores = q.matmul(k.swap_dims(2, 3)) * scale;
        let scores = scores.mask_fill(future.clone().expand([b, HEADS, t, t]), -1.0e9);
        let att = softmax(scores, 3).matmul(v).swap_dims(1, 2).reshape([n, DIM]);
        x = x + att.matmul(layer(&p.wo, l, DIM, DIM));
        let h = rmsnorm(x.clone(), gain(&p.rms_ffn, l));
        let a = h.clone().matmul(layer(&p.w1, l, HIDDEN, DIM));
        let g = h.matmul(layer(&p.w3, l, HIDDEN, DIM));
        x = x + (silu(a) * g).matmul(layer(&p.w2, l, DIM, HIDDEN));
    }
    let xf = rmsnorm(x, p.rms_final.clone().reshape([1, DIM]));
    xf.matmul(p.emb.clone().transpose())
}

/// Weighted negative log-likelihood: sum over rows of -w * log p(target).
/// The caller sets each target's weight; padding and context get 0.
pub fn loss(logits: Tensor<2>, targets: Tensor<1, Int>, weights: Tensor<1>) -> Tensor<1> {
    let n = targets.dims()[0];
    let logp = log_softmax(logits, 1).gather(1, targets.reshape([n, 1])).reshape([n]);
    (logp * weights).sum().neg()
}

#[cfg(test)]
mod tests {
    #[test]
    fn shapes_match_the_checkpoint_families() {
        for (shape, (name, n)) in super::SHAPES.iter().zip(crate::ckpt::FAMILIES.iter()) {
            assert_eq!(shape.iter().product::<usize>(), *n, "{name}");
        }
    }
}
