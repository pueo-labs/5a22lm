//! Optional GPU trainer for stock-fit Tokens4SNES students (decision D21).
//!
//! Its output is the same llama2.c float file the CLI already converts,
//! evaluates and replays, so every native parity gate applies unchanged.
//! Parity with the CLI's CPU reference is checked by `check` and `smoke`.

mod ckpt;
mod corpus;
mod decide;
mod g2p;
mod judge;
mod model;
mod teach;
mod tok;
mod train;

use burn::tensor::{Device, Int, Tensor, TensorData};
use ckpt::Checkpoint;
use model::{Flat, Params, Rope};
use std::path::PathBuf;
use std::time::Instant;

pub(crate) fn device(name: &str) -> Result<Device, String> {
    let base = match name {
        #[cfg(feature = "cuda")]
        "cuda" => Device::cuda(0),
        #[cfg(feature = "rocm")]
        "rocm" => Device::rocm(0),
        #[cfg(feature = "vulkan")]
        "vulkan" => Device::vulkan(burn::tensor::DeviceKind::DefaultDevice),
        #[cfg(feature = "metal")]
        "metal" => Device::metal(burn::tensor::DeviceKind::DefaultDevice),
        #[cfg(feature = "flex")]
        "cpu" => Device::flex(),
        _ => return Err(format!("backend {name} is not compiled in")),
    };
    Ok(base.autodiff())
}

pub(crate) fn default_backend() -> &'static str {
    if cfg!(feature = "cuda") {
        "cuda"
    } else if cfg!(feature = "rocm") {
        "rocm"
    } else if cfg!(feature = "metal") {
        "metal"
    } else if cfg!(feature = "vulkan") {
        "vulkan"
    } else {
        "cpu"
    }
}

pub(crate) fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

pub(crate) fn load_parent(args: &[String]) -> Result<Checkpoint, String> {
    let path = PathBuf::from(flag(args, "--parent").unwrap_or("models/stories260K.bin".into()));
    let raw = std::fs::read(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    Checkpoint::parse(raw)
}

/// One batch of equal-length rows: token IDs [b, t], targets and weights [b*t].
pub(crate) struct Batch {
    tokens: Tensor<2, Int>,
    targets: Tensor<1, Int>,
    weights: Tensor<1>,
}

/// Rows of IDs with the first scored transition index: row r position p
/// predicts ids[p + 1] when p + 1 >= first. Each scored target gets
/// weight `norm`; shorter rows pad with ID 0 at weight 0.
pub(crate) fn batch(rows: &[(&[usize], usize)], norm: f32, device: &Device) -> Batch {
    let t = rows.iter().map(|r| r.0.len() - 1).max().unwrap();
    let (mut tok, mut tgt, mut w) = (Vec::new(), Vec::new(), Vec::new());
    for (ids, first) in rows {
        for p in 0..t {
            let scored = p + 1 < ids.len() && p + 1 >= *first;
            tok.push(*ids.get(p).unwrap_or(&0) as i32);
            tgt.push(*ids.get(p + 1).unwrap_or(&0) as i32);
            w.push(if scored { norm } else { 0.0 });
        }
    }
    let b = rows.len();
    Batch {
        tokens: Tensor::from_data(TensorData::new(tok, [b, t]), device),
        targets: Tensor::from_data(TensorData::new(tgt, [b * t]), device),
        weights: Tensor::from_data(TensorData::new(w, [b * t]), device),
    }
}

pub(crate) fn loss_of(flat: &[Flat], b: &Batch, rope: &Rope) -> Tensor<1> {
    let logits = model::forward(&Params::view(flat), b.tokens.clone(), rope);
    model::loss(logits, b.targets.clone(), b.weights.clone())
}

fn leaves(families: &[Vec<f32>], device: &Device) -> Vec<Flat> {
    model::upload(families, device).into_iter().map(|t| t.require_grad()).collect()
}

/// The gradient fixture documented in docs/model-lab.md and checked by
/// the CLI's `student-gradient` against an independent PyTorch reference.
// `!(d <= tol)` is deliberate: a NaN difference must fail, never pass.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn check(args: &[String]) -> Result<String, String> {
    let backend = flag(args, "--backend").unwrap_or(default_backend().into());
    let dev = device(&backend)?;
    let parent = load_parent(args)?;
    let flat = leaves(&parent.families(), &dev);
    let ids = [1, 410, 447, 343, 269, 410, 447];
    let b = batch(&[(&ids, 3)], 0.25, &dev);
    let rope = Rope::new(ids.len(), &dev);
    let loss = loss_of(&flat, &b, &rope);
    let value = loss.clone().into_scalar::<f32>() as f64;
    let grads = loss.backward();
    let g = |family: usize| -> Vec<f32> {
        flat[family].grad(&grads).unwrap().into_data().try_to_vec::<f32>().unwrap()
    };
    // (label, family, index, independent derivative, tolerance)
    let cases = [
        ("tied token 410 channel 15", 0, 410 * 64 + 15, 0.598670, 0.002),
        ("layer 0 attention norm channel 34", 1, 34, 0.088887, 0.002),
        ("layer 0 query row 47 col 18", 2, 47 * 64 + 18, 0.185136, 0.002),
        ("layer 0 FFN down row 36 col 66", 8, 36 * 172 + 66, 0.849055, 0.002),
    ];
    // CubeCL stages f32 matmuls through TF32 tensor cores on CUDA, so the
    // GPU gate allows TF32 rounding; the CPU backend keeps the CLI's 3e-5.
    let loss_tol = if backend == "cpu" { 0.00003 } else { 0.0005 };
    let mut report = format!("backend {backend}: fixture mean completion loss {value:.8} nats");
    // Written as !(d <= tol) so that NaN fails.
    let mut fail = !((value - 0.88755338).abs() <= loss_tol);
    for (label, family, index, want, tol) in cases {
        let got = g(family)[index] as f64;
        fail |= !((got - want).abs() <= tol);
        report.push_str(&format!("\n  {label}: {got:.6} vs {want:.6}"));
    }
    if fail {
        return Err(format!("{report}\nparity FAILED"));
    }
    Ok(format!("{report}\nparity passed (loss {loss_tol}, gradients 0.002)"))
}

/// Global-norm clip to 1, then step: p -= lr * g / max(|g|, 1).
fn sgd_step(flat: Vec<Flat>, loss: Tensor<1>, lr: f64) -> Result<(Vec<Flat>, f64), String> {
    let grads = loss.backward();
    let g: Vec<Tensor<1>> = flat.iter().map(|p| p.grad(&grads).unwrap()).collect();
    let norm = g.iter().map(|x| x.clone().powf_scalar(2.0).sum()).reduce(|a, b| a + b).unwrap();
    let norm = (norm.into_scalar::<f32>() as f64).sqrt();
    if !norm.is_finite() {
        return Err("nonfinite gradient".into());
    }
    let scale = lr / norm.max(1.0);
    let next = flat
        .into_iter()
        .zip(g)
        .map(|(p, g)| Tensor::from_inner(p.inner() - g * scale).require_grad())
        .collect();
    Ok((next, norm))
}

/// The CLI's eight-row wiring run: 100 cyclic SGD updates at 0.01 with
/// clip 1, scoring only the last token of each row.
#[allow(clippy::neg_cmp_op_on_partial_ord)]
fn smoke(args: &[String]) -> Result<String, String> {
    let backend = flag(args, "--backend").unwrap_or(default_backend().into());
    let dev = device(&backend)?;
    let parent = load_parent(args)?;
    let rows: Vec<Vec<usize>> = [
        [1, 410, 447, 343], [1, 410, 269, 447], [1, 447, 343, 269], [1, 447, 410, 343],
        [1, 269, 447, 410], [1, 269, 343, 447], [1, 343, 410, 269], [1, 343, 269, 410],
    ]
    .iter()
    .map(|r| r.to_vec())
    .collect();
    let rope = Rope::new(4, &dev);
    let mut flat = leaves(&parent.families(), &dev);
    let start = Instant::now();
    for step in 0..100 {
        let b = batch(&[(&rows[step % 8], 3)], 1.0, &dev);
        let loss = loss_of(&flat, &b, &rope);
        flat = sgd_step(flat, loss, 0.01)?.0;
    }
    let all: Vec<(&[usize], usize)> = rows.iter().map(|r| (r.as_slice(), 3)).collect();
    let b = batch(&all, 1.0 / 8.0, &dev);
    let logits = model::forward(&Params::view(&flat), b.tokens.clone(), &rope);
    let top: Vec<i64> = logits.clone().argmax(1).into_data().iter::<i64>().collect();
    let correct = (0..8).filter(|&r| top[r * 3 + 2] as usize == rows[r][3]).count();
    let final_loss = model::loss(logits, b.targets, b.weights).into_scalar::<f32>() as f64;
    let elapsed = start.elapsed().as_secs_f64();
    let bytes = parent.with_families(&model::download(&flat))?;
    let mut report = format!(
        "backend {backend}: 100 updates in {elapsed:.2}s, eight-row loss {final_loss:.8} (CPU receipt 0.22628237), correct {correct}/8, checkpoint {}",
        ckpt::sha256_hex(&bytes)
    );
    if let Some(out) = flag(args, "--out") {
        write_new(&out, &bytes)?;
        report.push_str(&format!(", wrote {out}"));
    }
    if correct != 8 || !((final_loss - 0.22628237).abs() <= 0.001) {
        return Err(format!("{report}\nsmoke parity FAILED"));
    }
    Ok(format!("{report}\nsmoke parity passed (loss within 0.001)"))
}


/// Training throughput: full 64-token windows of synthetic IDs, forward,
/// backward and one SGD step per batch. Reports scored tokens per second.
fn bench(args: &[String]) -> Result<String, String> {
    let backend = flag(args, "--backend").unwrap_or(default_backend().into());
    let dev = device(&backend)?;
    let parent = load_parent(args)?;
    let rows: usize = flag(args, "--batch").map_or(Ok(256), |v| v.parse()).map_err(|_| "--batch")?;
    let steps: usize = flag(args, "--steps").map_or(Ok(20), |v| v.parse()).map_err(|_| "--steps")?;
    let t = 64;
    let mut state = 0x2545_f491_u32;
    let ids: Vec<Vec<usize>> = (0..rows)
        .map(|_| {
            (0..t)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    3 + (state as usize) % 509
                })
                .collect()
        })
        .collect();
    let refs: Vec<(&[usize], usize)> = ids.iter().map(|r| (r.as_slice(), 1)).collect();
    let b = batch(&refs, 1.0 / (rows * (t - 1)) as f32, &dev);
    let rope = Rope::new(t - 1, &dev);
    let mut flat = leaves(&parent.families(), &dev);
    // One warm-up step compiles and autotunes the kernels.
    let warm = loss_of(&flat, &b, &rope);
    flat = sgd_step(flat, warm, 0.0)?.0;
    let start = Instant::now();
    let mut last = 0.0;
    for _ in 0..steps {
        let loss = loss_of(&flat, &b, &rope);
        let (next, norm) = sgd_step(flat, loss, 0.0)?;
        flat = next;
        last = norm;
    }
    let s = start.elapsed().as_secs_f64();
    let tokens = (steps * rows * (t - 1)) as f64;
    Ok(format!(
        "backend {backend}: batch {rows}x{t}, {steps} steps in {s:.3}s, {:.0} scored tokens/s, {:.1} ms/step (grad norm {last:.4})",
        tokens / s,
        1000.0 * s / steps as f64
    ))
}

pub(crate) fn write_new(path: &str, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| format!("create {path}: {e} (outputs are never overwritten)"))?;
    f.write_all(bytes).map_err(|e| format!("write {path}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("check") => check(&args),
        Some("smoke") => smoke(&args),
        Some("bench") => bench(&args),
        Some("warmup-tsv") => corpus::warmup_tsv(&args),
        Some("inspect") => corpus::inspect(&args),
        Some("corpus") => corpus::build(&args),
        Some("stats") => corpus::stats(&args),
        Some("train") => train::run(&args),
        Some("teach") => teach::run(&args),
        Some("specs") => teach::specs(&args),
        Some("teach-export") => teach::export(&args),
        Some("g2p") => g2p::run(&args),
        Some("judge") => judge::run(&args),
        Some("judge-report") => judge::report(&args),
        Some("decide") => decide::run(&args),
        _ => Err("usage: tokens4snes-train check|smoke|bench|decide [--backend cuda|cpu] [--parent models/stories260K.bin] [--out file]".into()),
    };
    match result {
        Ok(msg) => println!("{msg}"),
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    }
}
