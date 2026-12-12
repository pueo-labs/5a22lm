//! AdamW training of the stock shape on a prepared corpus, with resume.
//!
//! Schedule and optimizer follow the #39 recipe: AdamW betas 0.9/0.95,
//! epsilon 1e-8, weight decay on matrices only, global gradient clip 1.0,
//! linear warmup over the first 5% of updates, then cosine to 10% of peak.
//! Each update normalizes once over all scored targets in the batch.
//! Every `--eval-every` updates it scores the dev split, appends a log row,
//! exports a cartridge-format checkpoint and saves resumable state.

use crate::ckpt::{self, Checkpoint, sha256_hex};
use crate::corpus::Split;
use crate::model::{self, Flat, IS_MATRIX, Params, Rope};
use crate::{batch, device, flag, write_new};
use burn::tensor::{Tensor, TensorData};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

struct Config {
    corpus: PathBuf,
    corpus_sha: String,
    init: String,
    seed: u64,
    steps: usize,
    batch: usize,
    seq: usize,
    lr: f64,
    wd: f64,
    eval_every: usize,
    eval_docs: usize,
}

impl Config {
    fn line(&self) -> String {
        format!(
            "T4SADAMW1 corpus={} init={} seed={} steps={} batch={} seq={} lr={} wd={} beta1=0.9 beta2=0.95 eps=1e-8 clip=1 warmup=0.05 floor=0.1 eval_every={} eval_docs={}",
            self.corpus_sha, self.init, self.seed, self.steps, self.batch, self.seq, self.lr, self.wd, self.eval_every, self.eval_docs
        )
    }

    fn lr_at(&self, step: usize) -> f64 {
        let warm = (self.steps as f64 * 0.05).max(1.0);
        let s = step as f64;
        if s < warm {
            return self.lr * (s + 1.0) / warm;
        }
        let progress = ((s - warm) / (self.steps as f64 - warm).max(1.0)).min(1.0);
        self.lr * (0.1 + 0.9 * 0.5 * (1.0 + (std::f64::consts::PI * progress).cos()))
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn normal(&mut self) -> f64 {
        let u1 = ((self.next() >> 11) as f64 + 0.5) / (1u64 << 53) as f64;
        let u2 = ((self.next() >> 11) as f64) / (1u64 << 53) as f64;
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

/// Document-aligned windows: (doc, start, len). Windows of at most `seq`
/// tokens overlap by one so every transition is scored exactly once.
fn windows(split: &Split, seq: usize, docs: usize) -> Vec<(u32, u32, u16)> {
    let mut out = Vec::new();
    for d in 0..split.starts.len().min(docs) {
        let n = split.doc(d).len();
        let mut s = 0;
        while s + 1 < n {
            out.push((d as u32, s as u32, (n - s).min(seq) as u16));
            s += seq - 1;
        }
    }
    out
}

/// UTF-8 bytes each target token adds to decoded text, as the CLI's
/// decoder prints it: BOS and EOS add none, a byte piece adds one, and a
/// piece right after BOS drops its leading space.
fn piece_bytes(vocab: &[Vec<u8>], prev: u16, tok: u16) -> usize {
    if tok < 3 {
        return 0;
    }
    let p = &vocab[tok as usize];
    if p.len() == 6 && p.starts_with(b"<0x") && p.ends_with(b">") {
        return 1;
    }
    p.len() - usize::from(prev == 1 && p.starts_with(b" "))
}

fn init_scratch(parent: &Checkpoint, seed: u64) -> Vec<Vec<f32>> {
    let mut rng = Rng(seed ^ 0x9e37_79b9_7f4a_7c15);
    let residual = 0.02 / (2.0 * ckpt::LAYERS as f64).sqrt();
    parent
        .families()
        .iter()
        .enumerate()
        .map(|(i, f)| {
            if !IS_MATRIX[i] {
                return vec![1.0; f.len()];
            }
            // wo (5) and w2 (8) feed the residual stream, scaled as in llama2.c.
            let std = if i == 5 || i == 8 { residual } else { 0.02 };
            (0..f.len()).map(|_| (rng.normal() * std) as f32).collect()
        })
        .collect()
}

struct State {
    step: usize,
    params: Vec<Vec<f32>>,
    m: Vec<Vec<f32>>,
    v: Vec<Vec<f32>>,
}

fn save_state(path: &Path, config: &str, s: &State) -> Result<(), String> {
    let mut raw = format!("{config}\nstep={}\n", s.step).into_bytes();
    for group in [&s.params, &s.m, &s.v] {
        for f in group {
            for x in f {
                raw.extend_from_slice(&x.to_le_bytes());
            }
        }
    }
    let digest = sha256_hex(&raw);
    raw.extend_from_slice(digest.as_bytes());
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, &raw).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("publish {}: {e}", path.display()))
}

fn load_state(path: &Path, config: &str) -> Result<State, String> {
    let raw = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let (body, digest) = raw.split_at(raw.len().checked_sub(64).ok_or("state truncated")?);
    if sha256_hex(body).as_bytes() != digest {
        return Err("state checksum mismatch".into());
    }
    let first = body.iter().position(|&b| b == b'\n').ok_or("state header")?;
    if &body[..first] != config.as_bytes() {
        return Err(format!(
            "state was written for a different configuration:\n  {}\n  {config}",
            String::from_utf8_lossy(&body[..first])
        ));
    }
    let rest = &body[first + 1..];
    let second = rest.iter().position(|&b| b == b'\n').ok_or("state step")?;
    let step: usize = std::str::from_utf8(&rest[..second])
        .ok()
        .and_then(|l| l.strip_prefix("step="))
        .and_then(|v| v.parse().ok())
        .ok_or("state step")?;
    let mut floats = rest[second + 1..].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b));
    let mut group = || -> Vec<Vec<f32>> {
        ckpt::FAMILIES[..11].iter().map(|&(_, n)| floats.by_ref().take(n).collect()).collect()
    };
    let (params, m, v) = (group(), group(), group());
    if floats.next().is_some() || v.iter().zip(&ckpt::FAMILIES).any(|(f, &(_, n))| f.len() != n) {
        return Err("state size mismatch".into());
    }
    Ok(State { step, params, m, v })
}

fn upload(v: &[Vec<f32>], dev: &burn::tensor::Device) -> Vec<Tensor<1>> {
    v.iter().map(|f| Tensor::from_data(TensorData::new(f.clone(), [f.len()]), dev)).collect()
}

/// Score windows of the dev split: (nats, scored tokens, decoded bytes).
fn evaluate(
    flat: &[Flat],
    dev_split: &Split,
    wins: &[(u32, u32, u16)],
    vocab: &[Vec<u8>],
    rows: usize,
    seq: usize,
    device: &burn::tensor::Device,
) -> (f64, usize, usize) {
    // Score without building a graph: plain tensors on the base device.
    let inner: Vec<Flat> = flat.iter().map(|t| t.clone().inner()).collect();
    let infer = device.clone().without_autodiff();
    let rope = Rope::new(seq, &infer);
    let (mut nats, mut count, mut bytes) = (0.0, 0, 0);
    for chunk in wins.chunks(rows) {
        let data: Vec<&[u16]> = chunk
            .iter()
            .map(|&(d, s, l)| &dev_split.doc(d as usize)[s as usize..s as usize + l as usize])
            .collect();
        let owned: Vec<Vec<usize>> = data.iter().map(|w| w.iter().map(|&t| t as usize).collect()).collect();
        let refs: Vec<(&[usize], usize)> = owned.iter().map(|w| (w.as_slice(), 1)).collect();
        let b = batch(&refs, 1.0, &infer);
        let logits = model::forward(&Params::view(&inner), b.tokens.clone(), &rope);
        nats += model::loss(logits, b.targets, b.weights).into_scalar::<f32>() as f64;
        for w in &data {
            count += w.len() - 1;
            bytes += w.windows(2).map(|p| piece_bytes(vocab, p[0], p[1])).sum::<usize>();
        }
    }
    (nats, count, bytes)
}

pub fn run(args: &[String]) -> Result<String, String> {
    let backend = flag(args, "--backend").unwrap_or(crate::default_backend().into());
    let dev = device(&backend)?;
    let num = |name: &str, default: f64| -> Result<f64, String> {
        flag(args, name).map_or(Ok(default), |v| v.parse().map_err(|_| format!("invalid {name}")))
    };
    let corpus = PathBuf::from(flag(args, "--corpus").ok_or("missing --corpus directory")?);
    let manifest = std::fs::read(corpus.join("manifest.tsv")).map_err(|e| format!("corpus manifest: {e}"))?;
    let config = Config {
        corpus_sha: sha256_hex(&manifest),
        corpus,
        init: flag(args, "--init").unwrap_or("scratch".into()),
        seed: num("--seed", 1.0)? as u64,
        steps: num("--steps", 10_000.0)? as usize,
        batch: num("--batch", 256.0)? as usize,
        seq: num("--seq", 256.0)? as usize,
        lr: num("--lr", 0.001)?,
        wd: num("--wd", 0.01)?,
        eval_every: num("--eval-every", 1000.0)? as usize,
        eval_docs: num("--eval-docs", 2000.0)? as usize,
    };
    if !(2..=ckpt::CONTEXT).contains(&config.seq) {
        return Err("--seq must be 2 to 512".into());
    }
    let line = config.line();
    let run_dir = PathBuf::from(flag(args, "--run").ok_or("missing --run directory")?);
    std::fs::create_dir_all(&run_dir).map_err(|e| e.to_string())?;
    let state_path = run_dir.join("state.t4s");
    let parent = crate::load_parent(args)?;
    let tok = crate::corpus::tokenizer(args)?;
    let train = Split::read(&config.corpus, "train")?;
    let dev_split = Split::read(&config.corpus, "dev")?;
    let train_w = windows(&train, config.seq, usize::MAX);
    let dev_w = windows(&dev_split, config.seq, config.eval_docs);
    if train_w.is_empty() || dev_w.is_empty() {
        return Err("empty corpus split".into());
    }
    let mut state = if state_path.exists() {
        load_state(&state_path, &line)?
    } else {
        let params = match config.init.as_str() {
            "scratch" => init_scratch(&parent, config.seed),
            "parent" => parent.families(),
            other => return Err(format!("--init {other}: expected scratch or parent")),
        };
        let zeros: Vec<Vec<f32>> = params.iter().map(|f| vec![0.0; f.len()]).collect();
        std::fs::write(run_dir.join("config.txt"), format!("{line}\n")).map_err(|e| e.to_string())?;
        State { step: 0, params, m: zeros.clone(), v: zeros }
    };
    let log_path = run_dir.join("log.tsv");
    if !log_path.exists() {
        std::fs::write(&log_path, "step\tlr\ttrain_nats\tdev_nats\tdev_bpb\ttokens\tseconds\ttokens_per_s\tcheckpoint\n")
            .map_err(|e| e.to_string())?;
    }
    let mut flat: Vec<Flat> = upload(&state.params, &dev).into_iter().map(|t| t.require_grad()).collect();
    let inner_dev = dev.clone().without_autodiff();
    let mut m = upload(&state.m, &inner_dev);
    let mut v = upload(&state.v, &inner_dev);
    let rope = Rope::new(config.seq, &dev);
    // The window order for each epoch is a seeded shuffle, so a resumed run
    // sees the same batches as an uninterrupted one.
    let order_for = |epoch: usize| {
        let mut order: Vec<u32> = (0..train_w.len() as u32).collect();
        let mut rng = Rng(config.seed.wrapping_mul(0x9e37_79b9) ^ (epoch as u64 + 1));
        for i in (1..order.len()).rev() {
            order.swap(i, rng.below(i + 1));
        }
        order
    };
    let per_epoch = train_w.len() / config.batch;
    if per_epoch == 0 {
        return Err("batch larger than the training windows".into());
    }
    let mut epoch = state.step / per_epoch;
    let mut order = order_for(epoch);
    let (mut acc_loss, mut acc_steps, mut seen) = (0.0, 0usize, 0usize);
    let mut clock = Instant::now();
    let mut window_tokens = 0usize;
    let mut summary = String::new();
    // --pause-after N stops after update N and saves resumable state.
    let pause = flag(args, "--pause-after").and_then(|v| v.parse::<usize>().ok());
    while state.step < config.steps {
        if pause == Some(state.step) {
            state.params = model::download(&flat);
            state.m = model::download(&m);
            state.v = model::download(&v);
            save_state(&state_path, &line, &state)?;
            return Ok(format!("paused after update {}; state saved", state.step));
        }
        let step = state.step;
        if step / per_epoch != epoch {
            epoch = step / per_epoch;
            order = order_for(epoch);
        }
        let at = (step % per_epoch) * config.batch;
        let rows: Vec<Vec<usize>> = order[at..at + config.batch]
            .iter()
            .map(|&w| {
                let (d, s, l) = train_w[w as usize];
                train.doc(d as usize)[s as usize..s as usize + l as usize].iter().map(|&t| t as usize).collect()
            })
            .collect();
        let scored: usize = rows.iter().map(|r| r.len() - 1).sum();
        let refs: Vec<(&[usize], usize)> = rows.iter().map(|r| (r.as_slice(), 1)).collect();
        let b = batch(&refs, 1.0 / scored as f32, &dev);
        let loss = crate::loss_of(&flat, &b, &rope);
        let grads = loss.backward();
        let g: Vec<Tensor<1>> = flat.iter().map(|p| p.grad(&grads).unwrap()).collect();
        let sq = g.iter().map(|x| x.clone().powf_scalar(2.0).sum()).reduce(|a, b| a + b).unwrap();
        let (loss_value, norm) = {
            let both = Tensor::cat(vec![loss.inner(), sq], 0).into_data().iter::<f32>().collect::<Vec<_>>();
            (both[0] as f64, (both[1] as f64).sqrt())
        };
        if !loss_value.is_finite() || !norm.is_finite() {
            return Err(format!("nonfinite loss or gradient at step {step}"));
        }
        let clip = 1.0 / norm.max(1.0);
        let lr = config.lr_at(step);
        let t = (step + 1) as i32;
        let (c1, c2) = (1.0 - 0.9f64.powi(t), 1.0 - 0.95f64.powi(t));
        let mut next = Vec::with_capacity(11);
        for (i, ((p, g), (mi, vi))) in flat.into_iter().zip(g).zip(m.iter_mut().zip(v.iter_mut())).enumerate() {
            let g = g * clip;
            *mi = mi.clone() * 0.9 + g.clone() * 0.1;
            *vi = vi.clone() * 0.95 + g.clone() * g * 0.05;
            let update = (mi.clone() / c1) / ((vi.clone() / c2).sqrt() + 1e-8);
            let mut p = p.inner();
            if IS_MATRIX[i] {
                p = p.clone() - p * (lr * config.wd);
            }
            next.push(Tensor::from_inner(p - update * lr).require_grad());
        }
        flat = next;
        state.step += 1;
        acc_loss += loss_value;
        acc_steps += 1;
        seen += scored;
        window_tokens += scored;
        if state.step % config.eval_every == 0 || state.step == config.steps {
            let (nats, count, bytes) = evaluate(&flat, &dev_split, &dev_w, &tok.vocab, config.batch, config.seq, &dev);
            let secs = clock.elapsed().as_secs_f64();
            let rate = window_tokens as f64 / secs;
            state.params = model::download(&flat);
            state.m = model::download(&m);
            state.v = model::download(&v);
            let bin = parent.with_families(&state.params)?;
            let name = format!("step{:07}.bin", state.step);
            let bin_path = run_dir.join(&name);
            if !bin_path.exists() {
                write_new(&bin_path.to_string_lossy(), &bin)?;
            }
            save_state(&state_path, &line, &state)?;
            let row = format!(
                "{}\t{lr:.6}\t{:.5}\t{:.5}\t{:.5}\t{seen}\t{secs:.1}\t{rate:.0}\t{name} {}",
                state.step,
                acc_loss / acc_steps as f64,
                nats / count as f64,
                nats / std::f64::consts::LN_2 / bytes as f64,
                sha256_hex(&bin)
            );
            println!("{row}");
            use std::io::Write;
            std::fs::OpenOptions::new()
                .append(true)
                .open(&log_path)
                .and_then(|mut f| writeln!(f, "{row}"))
                .map_err(|e| e.to_string())?;
            summary = row;
            acc_loss = 0.0;
            acc_steps = 0;
            window_tokens = 0;
            clock = Instant::now();
        }
    }
    let mut out = format!("{line}\n{} train windows, {} dev windows\n", train_w.len(), dev_w.len());
    writeln!(out, "last: {summary}").unwrap();
    Ok(out)
}

/// `score --corpus DIR --models a.bin b.bin ... [--seq 256] [--eval-docs N]
/// [--backend cpu]`: float dev-split bits per byte for any checkpoints on
/// one corpus, the same metric `train` logs, so a parent and its students
/// compare on identical windows. Float only: the integer path is judged by
/// `tokens4snes-cli` and the emulator replay.
pub fn score(args: &[String]) -> Result<String, String> {
    let backend = flag(args, "--backend").unwrap_or(crate::default_backend().into());
    let dev = device(&backend)?;
    let corpus = PathBuf::from(flag(args, "--corpus").ok_or("missing --corpus directory")?);
    let seq: usize = flag(args, "--seq").and_then(|v| v.parse().ok()).unwrap_or(256);
    let docs: usize = flag(args, "--eval-docs").and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
    let models: Vec<&String> = args.iter().skip_while(|a| *a != "--models").skip(1).take_while(|a| !a.starts_with("--")).collect();
    if models.is_empty() {
        return Err("--models <checkpoint>... is required".into());
    }
    let tok = crate::corpus::tokenizer(args)?;
    let dev_split = Split::read(&corpus, "dev")?;
    let wins = windows(&dev_split, seq, docs);
    let mut out = format!("corpus {} dev windows {} seq {seq} backend {backend}\n", corpus.display(), wins.len());
    for path in models {
        let raw = std::fs::read(path).map_err(|e| format!("read {path}: {e}"))?;
        let sha = sha256_hex(&raw);
        let ckpt = crate::ckpt::Checkpoint::parse(raw)?;
        let flat = model::upload(&ckpt.families(), &dev).into_iter().map(|t| t.require_grad()).collect::<Vec<_>>();
        let (nats, count, bytes) = evaluate(&flat, &dev_split, &wins, &tok.vocab, 64, seq, &dev);
        out.push_str(&format!(
            "{path}\tsha256 {sha}\tnats/token {:.5}\tfloat BPB {:.5}\n",
            nats / count as f64,
            nats / std::f64::consts::LN_2 / bytes as f64
        ));
    }
    Ok(out)
}
