//! Offline preparation of complete TinyStories records for causal warmup.
use crate::{flag_path, flag_value, ref_model::Tokenizer, rombuild, sfc};
use std::fmt::Write;
use std::path::Path;

const END: &str = "<|endoftext|>";
const CONTEXT: usize = 64;
const SOURCE: &str = "roneneldan/TinyStories/TinyStoriesV2-GPT4-train.txt";

/// Repeat the boundary token as context so every transition is learned once.
fn windows(tokens: &[usize]) -> impl Iterator<Item = &[usize]> {
    (0..tokens.len().saturating_sub(1))
        .step_by(CONTEXT - 1)
        .map(|start| &tokens[start..tokens.len().min(start + CONTEXT)])
}

fn records(text: &str) -> Result<Vec<&str>, String> {
    let mut stories: Vec<_> = text.split(END).map(str::trim).collect();
    if stories.pop() != Some("") {
        return Err("incomplete final story (expected <|endoftext|>)".into());
    }
    if stories.is_empty() || stories.iter().any(|s| s.is_empty() || s.len() > 16384) {
        return Err("shard needs complete, nonempty stories up to 16384 bytes each".into());
    }
    Ok(stories)
}

pub(crate) fn prepare(repo: &Path, args: &[String]) -> Result<String, String> {
    let input = flag_path(args, "--input").ok_or("missing --input")?;
    let out = flag_path(args, "--out").ok_or("missing --out")?;
    let revision = flag_value(args, "--revision").ok_or("missing --revision")?;
    if revision.len() != 40 || !revision.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("--revision needs a full dataset git commit".into());
    }
    let raw = sfc::read_capped(&input, 1024 * 1024)?;
    let hash = sfc::sha256_hex(&raw);
    if flag_value(args, "--sha256").as_deref() != Some(hash.as_str()) {
        return Err(format!("input shard SHA-256 mismatch (read {hash})"));
    }
    let tok = sfc::read_capped(
        &repo.join("models/tok512.bin"),
        crate::convert::TOK_READ_CAP,
    )?;
    if sfc::sha256_hex(&tok) != sfc::EXPECTED_TOK_SHA256 {
        return Err("stock tokenizer SHA-256 mismatch".into());
    }
    let encoder = Tokenizer::from_bytes(&tok)?;
    let stories = records(std::str::from_utf8(&raw).map_err(|_| "shard needs UTF-8")?)?;
    let mut corpus = format!(
        "t4s-warmup-v1\ttrain\t{SOURCE}\t{revision}\t{hash}\t{}\n",
        sfc::EXPECTED_TOK_SHA256
    );
    let mut sequences = 0;
    let mut targets = 0;
    for (id, story) in stories.iter().enumerate() {
        let tokens = encoder.encode(story, true, true);
        for (index, context) in windows(&tokens).enumerate() {
            write!(corpus, "{id}\t{index}").unwrap();
            for token in context {
                write!(corpus, "\t{token}").unwrap();
            }
            corpus.push('\n');
            sequences += 1;
            targets += context.len() - 1;
        }
    }
    rombuild::publish_file(&out, corpus.as_bytes(), false)?;
    Ok(format!(
        "{} stories, {sequences} sequences, {targets} causal targets, SHA-256 {}",
        stories.len(),
        sfc::sha256_hex(corpus.as_bytes())
    ))
}

mod answer_rows;

const TRAIN: &str = include_str!("../../../test/dialogue/refinement-train.tsv");
const DEV: &str = include_str!("../../../test/dialogue/refinement-dev.tsv");

/// Compare modest changes to the final gain on the exact int8 forward path.
/// Scaling all 64 channels is a one-parameter fit, with zero extra cart work.
pub(crate) fn refine(repo: &Path, args: &[String]) -> Result<String, String> {
    use crate::convert::{self, DIM, NORM_BYTES, WEIGHT_BYTES};
    let out = flag_path(args, "--out").ok_or("missing --out")?;
    let input = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let expected =
        flag_value(args, "--model-sha256").unwrap_or_else(|| sfc::EXPECTED_MODEL_SHA256.into());
    let parent = sfc::read_capped(&input, convert::MODEL_READ_CAP)?;
    if sfc::sha256_hex(&parent) != expected {
        return Err("parent checkpoint SHA-256 mismatch".into());
    }
    if args.iter().any(|s| s == "--answer-rows") {
        if args.iter().any(|s| {
            matches!(
                s.as_str(),
                "--fact-contrast" | "--per-channel" | "--pause-after" | "--resume"
            )
        }) {
            return Err("answer-row fitting takes a fresh parent and one fixed schedule".into());
        }
        return answer_rows::run(
            repo,
            &parent,
            &out,
            args.iter().any(|s| s == "--keep-trial"),
        );
    }
    let contrast = args.iter().any(|s| s == "--fact-contrast");
    if contrast || args.iter().any(|s| s == "--per-channel") {
        return train_gains(repo, &parent, &out, args, contrast);
    }
    if args
        .iter()
        .any(|s| matches!(s.as_str(), "--keep-trial" | "--pause-after" | "--resume"))
    {
        return Err("trial and optimizer options require --per-channel or --fact-contrast".into());
    }
    // Canonical checkpoint order puts every matrix and preceding norm before this gain.
    let offset = 28 + 4 * (WEIGHT_BYTES + NORM_BYTES / 2 - DIM);
    let scratch = crate::scratch::Scratch::new("gain-search")?;
    let tokenizer = repo.join("models/tok512.bin");
    let mut winner = None;
    let mut baseline_dev = None;
    let mut log = format!(
        "Parent {expected}; train {} dev {}\n",
        sfc::sha256_hex(TRAIN.as_bytes()),
        sfc::sha256_hex(DEV.as_bytes())
    );
    for scale in [1.0_f32, 0.875, 1.125] {
        let mut bytes = parent.clone();
        let gain = bytes
            .get_mut(offset..offset + 4 * DIM)
            .ok_or("truncated checkpoint")?;
        for raw in gain.as_chunks_mut::<4>().0 {
            let value = f32::from_le_bytes(*raw);
            raw.copy_from_slice(&(value * scale).to_le_bytes());
        }
        let path = scratch.path().join("candidate.bin");
        std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
        let tables = scratch.path().join(format!("tables-{}", scale.to_bits()));
        convert::convert_candidate(&path, &tokenizer, &tables, &sfc::sha256_hex(&bytes))?;
        let tok = Tokenizer::load(&tables.join("tokenizer.bin"))?;
        let mut model = crate::ref_model::IntTransformer::load(&tables)?;
        let loss = reply_loss(&mut model, &tok, TRAIN)?;
        writeln!(log, "gain x{scale}: train {loss:.6} nats/target").unwrap();
        if baseline_dev.is_none() {
            baseline_dev = Some(reply_loss(&mut model, &tok, DEV)?);
        }
        if winner.as_ref().is_none_or(|(best, _, _)| loss < *best) {
            winner = Some((loss, bytes, tables));
        }
    }
    let (_, bytes, tables) = winner.ok_or("empty gain search")?;
    let tok = Tokenizer::load(&tables.join("tokenizer.bin"))?;
    let mut model = crate::ref_model::IntTransformer::load(&tables)?;
    let dev = reply_loss(&mut model, &tok, DEV)?;
    let initial = baseline_dev.unwrap();
    writeln!(log, "development {initial:.6} -> {dev:.6} nats/target").unwrap();
    if dev < initial {
        rombuild::publish_file(&out, &bytes, false)?;
        write!(
            log,
            "candidate {} written to {}",
            sfc::sha256_hex(&bytes),
            out.display()
        )
        .unwrap();
    } else {
        log.push_str("Parent retained. No candidate met the development gate.");
    }
    Ok(log)
}

fn reply_loss(
    model: &mut crate::ref_model::IntTransformer,
    tok: &Tokenizer,
    cases: &str,
) -> Result<f64, String> {
    let mut loss = 0.0;
    let mut count = 0;
    for line in cases.lines() {
        let (prompt, reply) = line.split_once('\t').ok_or("invalid refinement row")?;
        let prompt = tok.encode(prompt, true, false);
        let reply = tok.encode(reply, false, true);
        if prompt.len() > 24 || reply.len() > 12 {
            return Err(format!("refinement row exceeds console budget: {line}"));
        }
        let (logits, pos) = crate::tools::prefill(model, &prompt)?;
        let snap = model.snapshot_kv();
        loss -= crate::tools::mean_logp(model, &snap, &logits, &reply, pos)? * reply.len() as f64;
        count += reply.len();
    }
    Ok(loss / count as f64)
}

const FAMILIES: &str = include_str!("../../../test/dialogue/gain-families.tsv");

/// Cross entropy and its derivative for a frozen classifier and independent
/// final RMS gains. A sample is the unit-gain residual at the preceding token.
fn gain_objective(samples: &[(Vec<f64>, usize)], head: &[f32], gains: &[f64]) -> (f64, Vec<f64>) {
    let mut grad = vec![0.0; gains.len()];
    let mut loss = 0.0;
    for (hidden, target) in samples {
        let features: Vec<_> = hidden.iter().zip(gains).map(|(h, g)| h * g).collect();
        let logits: Vec<f64> = head
            .chunks_exact(gains.len())
            .map(|row| {
                row.iter()
                    .zip(&features)
                    .map(|(&w, f)| f64::from(w) * f)
                    .sum()
            })
            .collect();
        let mut probs = crate::ref_model::softmax_f64(&logits);
        loss -= probs[*target].ln();
        probs[*target] -= 1.0;
        for (p, row) in probs.iter().zip(head.chunks_exact(gains.len())) {
            for ((d, h), w) in grad.iter_mut().zip(hidden).zip(row) {
                *d += p * h * f64::from(*w);
            }
        }
    }
    let n = samples.len() as f64;
    for d in &mut grad {
        *d /= n;
    }
    (loss / n, grad)
}

fn paired_loss_gradient(differences: &[Vec<f64>], gains: &[f64], gradient: &mut [f64]) -> f64 {
    let mut loss = 0.0;
    for diff in differences {
        let margin: f64 = diff.iter().zip(gains).map(|(v, g)| v * g).sum();
        let wrong = 1.0 / (1.0 + margin.exp());
        let n = differences.len() as f64;
        loss += ((-margin).max(0.0) + (-margin.abs()).exp().ln_1p()) / n;
        for (d, v) in gradient.iter_mut().zip(diff) {
            *d -= wrong * v / n;
        }
    }
    loss
}

const GAIN_UPDATES: usize = 24;

fn valid_gain(gain: f64) -> bool {
    // The deployed checkpoint stores these channels as finite float32.
    (gain as f32).is_finite()
}

fn save_gain_state(out: &Path, identity: &str, step: usize, gains: &[f64]) -> Result<(), String> {
    if !(1..GAIN_UPDATES).contains(&step)
        || gains.len() != crate::convert::DIM
        || !gains.iter().copied().all(valid_gain)
    {
        return Err("invalid optimizer state for publication".into());
    }
    let mut state = format!("{identity}\n{step}\n");
    for gain in gains {
        writeln!(state, "{:016x}", gain.to_bits()).unwrap();
    }
    let checksum = sfc::sha256_hex(state.as_bytes());
    writeln!(state, "{checksum}").unwrap();
    rombuild::publish_file(out, state.as_bytes(), false)
}

fn load_gain_state(path: &Path, identity: &str) -> Result<(usize, Vec<f64>), String> {
    let bytes = sfc::read_capped(path, 4096)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "invalid optimizer state text")?;
    let (payload, check) = text
        .strip_suffix('\n')
        .and_then(|s| s.rsplit_once('\n'))
        .ok_or("incomplete optimizer state")?;
    if sfc::sha256_hex(format!("{payload}\n").as_bytes()) != check {
        return Err("optimizer state checksum mismatch".into());
    }
    let mut rows = payload.lines();
    if rows.next() != Some(identity) {
        return Err("optimizer state requires the same parent, corpus and objective".into());
    }
    let step = rows
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|n| (1..GAIN_UPDATES).contains(n))
        .ok_or("invalid saved update count")?;
    let gains: Vec<_> = rows
        .map(|s| {
            u64::from_str_radix(s, 16)
                .ok()
                .filter(|_| s.len() == 16)
                .map(f64::from_bits)
                .filter(|&g| valid_gain(g))
                .ok_or("invalid saved gain")
        })
        .collect::<Result<_, _>>()?;
    if gains.len() != crate::convert::DIM {
        return Err("wrong number of saved optimizer gains".into());
    }
    Ok((step, gains))
}

fn train_gains(
    repo: &Path,
    parent: &[u8],
    out: &Path,
    args: &[String],
    contrast: bool,
) -> Result<String, String> {
    use crate::convert::{self, DIM, NORM_BYTES, WEIGHT_BYTES};
    use crate::ref_model::{AttentionWindow, FloatTransformer, IntTransformer};
    use std::collections::BTreeMap;

    let keep_trial = args.iter().any(|s| s == "--keep-trial");
    let pause = if args.iter().any(|s| s == "--pause-after") {
        let step = flag_value(args, "--pause-after")
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|n| (1..GAIN_UPDATES).contains(n))
            .ok_or("pause after 1 through 23 completed updates")?;
        if keep_trial {
            return Err("a paused output contains optimizer state only".into());
        }
        Some(step)
    } else {
        None
    };
    let scratch = crate::scratch::Scratch::new("supervised-gains")?;
    let path = scratch.path().join("model.bin");
    std::fs::write(&path, parent).map_err(|e| e.to_string())?;
    let tables = scratch.path().join("parent");
    let tokenizer = repo.join("models/tok512.bin");
    let digest = sfc::sha256_hex(parent);
    convert::convert_candidate(&path, &tokenizer, &tables, &digest)?;
    let tok = Tokenizer::load(&tables.join("tokenizer.bin"))?;
    let mut float = FloatTransformer::load(&path)?;
    let mut families = BTreeMap::new();
    let mut samples: Vec<(Vec<f64>, usize)> = Vec::new();
    let mut train_pairs = BTreeMap::<&str, Vec<(std::ops::Range<usize>, Vec<usize>)>>::new();
    let mut dev = String::new();
    let mut dev_pairs = BTreeMap::<&str, Vec<(&str, &str)>>::new();
    for line in FAMILIES.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [split, family, question, answer] = fields.as_slice() else {
            return Err("bad gain family".into());
        };
        if families
            .insert(*family, *split)
            .is_some_and(|old| old != *split)
        {
            return Err(format!("family crosses splits: {family}"));
        }
        if *split == "dev" {
            dev_pairs
                .entry(family)
                .or_default()
                .push((question, answer));
            writeln!(dev, "{question}\t{answer}").unwrap();
            continue;
        }
        if *split != "train" {
            return Err("unknown gain split".into());
        }
        let prompt = tok.encode(question, true, false);
        let reply = tok.encode(answer, false, true);
        if prompt.len() > 24 || reply.len() > 12 {
            return Err(format!("row exceeds stock budget: {family}"));
        }
        // The last prompt ID predicts the first reply ID. EOS is a target.
        let first = prompt.len() - 1;
        let begin = samples.len();
        train_pairs
            .entry(family)
            .or_default()
            .push((begin..begin + reply.len(), reply.clone()));
        let ids: Vec<_> = prompt.into_iter().chain(reply).collect();
        float.reset_cache();
        for (pos, pair) in ids.windows(2).enumerate() {
            let residual = float.final_residual(pair[0], pos, AttentionWindow::FULL);
            if pos >= first {
                let ss: f64 = residual.iter().map(|&v| f64::from(v).powi(2)).sum();
                let rms = (ss / DIM as f64 + 1e-5).sqrt();
                samples.push((
                    residual.iter().map(|&v| f64::from(v) / rms).collect(),
                    pair[1],
                ));
            }
        }
    }

    let offset = 28 + 4 * (WEIGHT_BYTES + NORM_BYTES / 2 - DIM);
    let mut candidate = parent.to_vec();
    let bytes = &mut candidate[offset..offset + DIM * 4];
    let mut gains: Vec<_> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| f64::from(f32::from_le_bytes(*b)))
        .collect();
    let head = float.output_matrix();
    // At the first differing token, both completions have exactly the same
    // preceding text. Log odds reduce to the difference of two classifier rows.
    let mut differences = Vec::new();
    if contrast {
        for (family, pair) in &train_pairs {
            let [a, b] = pair.as_slice() else {
                return Err(format!("expected two training cases for {family}"));
            };
            let at =
                a.1.iter()
                    .zip(&b.1)
                    .position(|(l, r)| l != r)
                    .ok_or("indistinguishable training answers")?;
            for (good, other) in [(a, b), (b, a)] {
                let h = &samples[good.0.start + at].0;
                let pos = good.1[at] * DIM;
                let neg = other.1[at] * DIM;
                differences.push(
                    (0..DIM)
                        .map(|i| h[i] * (f64::from(head[pos + i]) - f64::from(head[neg + i])))
                        .collect::<Vec<_>>(),
                );
            }
        }
    }
    let objective = |gains: &[f64]| {
        let (nll, mut grad) = gain_objective(&samples, head, gains);
        let paired = paired_loss_gradient(&differences, gains, &mut grad);
        (nll, paired, grad)
    };
    let (start, paired_start, _) = objective(&gains);
    let identity = format!(
        "t4s-gain-v1 {digest} {} contrast={contrast}",
        sfc::sha256_hex(FAMILIES.as_bytes())
    );
    let mut completed = 0;
    if args.iter().any(|s| s == "--resume") {
        let resume = flag_path(args, "--resume").ok_or("missing optimizer state path")?;
        (completed, gains) = load_gain_state(&resume, &identity)?;
    }
    let stop = pause.unwrap_or(GAIN_UPDATES);
    if stop <= completed {
        return Err("pause must follow the saved update".into());
    }
    for _ in completed..stop {
        let (_, _, grad) = objective(&gains);
        for (g, d) in gains.iter_mut().zip(grad) {
            *g -= 0.15 * d;
            if !valid_gain(*g) {
                return Err("gain update exceeds the finite checkpoint range".into());
            }
        }
    }
    if pause.is_some() {
        save_gain_state(out, &identity, stop, &gains)?;
        return Ok(format!(
            "Saved optimizer state after {stop}/{GAIN_UPDATES} updates to {}.",
            out.display()
        ));
    }
    let (end, paired_end, _) = objective(&gains);
    let final_loss = end + paired_end;
    if !final_loss.is_finite() || final_loss >= start + paired_start {
        return Err("gain training failed to reduce loss".into());
    }
    for (b, g) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(gains) {
        *b = (g as f32).to_le_bytes();
    }
    let development = |dir: &Path| -> Result<(f64, usize), String> {
        let mut model = IntTransformer::load(dir)?;
        let loss = reply_loss(&mut model, &tok, &dev)?;
        let mut correct = 0;
        for (family, pair) in &dev_pairs {
            let &[(q1, a1), (q2, a2)] = pair.as_slice() else {
                return Err(format!("expected two counterfactuals for {family}"));
            };
            let mut prefers = |q, good, wrong| -> Result<bool, String> {
                let positive = reply_loss(&mut model, &tok, &format!("{q}\t{good}"))?;
                let negative = reply_loss(&mut model, &tok, &format!("{q}\t{wrong}"))?;
                Ok(positive < negative)
            };
            correct += usize::from(prefers(q1, a1, a2)? && prefers(q2, a2, a1)?);
        }
        Ok((loss, correct))
    };
    let (base_loss, base_pairs) = development(&tables)?;
    std::fs::write(&path, &candidate).map_err(|e| e.to_string())?;
    let hash = sfc::sha256_hex(&candidate);
    let fitted = scratch.path().join("fit");
    convert::convert_candidate(&path, &tokenizer, &fitted, &hash)?;
    let (dev_loss, fitted_pairs) = development(&fitted)?;
    let mut report = format!(
        "Parent {digest}, corpus {}, {} completion targets, 24 updates. Float training {start:.6} -> {end:.6}; integer development {base_loss:.6} -> {dev_loss:.6} nats/target.",
        sfc::sha256_hex(FAMILIES.as_bytes()),
        samples.len()
    );
    write!(report, " Both fact swaps preferred on {base_pairs}/{} parent and {fitted_pairs}/{} candidate development pairs.", dev_pairs.len(), dev_pairs.len()).unwrap();
    let accepted = dev_loss < base_loss && fitted_pairs >= base_pairs;
    write!(
        report,
        " Paired log-odds loss {paired_start:.6} -> {paired_end:.6} on {} terms per update.",
        differences.len()
    )
    .unwrap();
    if accepted || keep_trial {
        rombuild::publish_file(out, &candidate, false)?;
        let label = if accepted {
            "Candidate"
        } else {
            "Rejected trial"
        };
        write!(report, " {label} {hash} written to {}.", out.display()).unwrap();
    }
    if !accepted {
        report.push_str(" Parent retained.");
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gain_state_preserves_bits_and_rejects_corruption_or_a_different_training_run() {
        let dir = crate::scratch::Scratch::new("gain-state").unwrap();
        let file = dir.path().join("step.state");
        let gains: Vec<_> = (0..crate::convert::DIM)
            .map(|i| (i as f64 - 13.0) / 11.0)
            .collect();
        save_gain_state(&file, "first objective", 7, &gains).unwrap();
        assert_eq!(
            load_gain_state(&file, "first objective").unwrap(),
            (7, gains.clone())
        );
        assert!(
            load_gain_state(&file, "different objective")
                .unwrap_err()
                .contains("same parent")
        );
        assert!(save_gain_state(&file, "first objective", 8, &gains).is_err());
        let mut altered = std::fs::read(&file).unwrap();
        altered[0] ^= 1;
        std::fs::write(&file, altered).unwrap();
        assert!(
            load_gain_state(&file, "first objective")
                .unwrap_err()
                .contains("checksum")
        );
    }

    #[test]
    fn invalid_channels_are_neither_published_nor_resumed_with_a_valid_checksum() {
        let dir = crate::scratch::Scratch::new("gain-range").unwrap();
        let out = dir.path().join("paused");
        let input = dir.path().join("resumed");
        for invalid in [f64::NAN, f64::INFINITY, f64::MAX, -f64::MAX] {
            let mut gains = vec![1.0; crate::convert::DIM];
            gains[0] = invalid;
            assert!(save_gain_state(&out, "same", 1, &gains).is_err());
            assert!(!out.exists());
            let mut body = String::from("same\n1\n");
            for g in gains {
                writeln!(body, "{:016x}", g.to_bits()).unwrap();
            }
            let hash = sfc::sha256_hex(body.as_bytes());
            writeln!(body, "{hash}").unwrap();
            std::fs::write(&input, body).unwrap();
            assert!(load_gain_state(&input, "same").unwrap_err().contains("gain"));
        }
    }

    #[test]
    fn supervised_gain_gradient_matches_central_difference() {
        let head = [0.3, -0.8, 0.1, 0.7, -0.6, 0.2];
        let samples = [(vec![0.3, -1.5], 1), (vec![-0.8, 1.2], 2)];
        let gains = [1.1, -0.4];
        let (_, grad) = gain_objective(&samples, &head, &gains);
        for i in 0..2 {
            let mut plus = gains;
            let mut minus = gains;
            plus[i] += 1e-5;
            minus[i] -= 1e-5;
            let numeric = (gain_objective(&samples, &head, &plus).0
                - gain_objective(&samples, &head, &minus).0)
                / 2e-5;
            assert!((grad[i] - numeric).abs() < 1e-8);
        }
    }

    #[test]
    fn paired_gradient_matches_central_difference_and_stays_finite_at_extremes() {
        let diffs = vec![vec![-1.0, 0.5], vec![0.3, 0.8]];
        let gains = [1.4, -0.2];
        let mut gradient = [0.0; 2];
        paired_loss_gradient(&diffs, &gains, &mut gradient);
        for i in 0..2 {
            let mut plus = gains;
            let mut minus = gains;
            plus[i] += 1e-5;
            minus[i] -= 1e-5;
            let numeric = (paired_loss_gradient(&diffs, &plus, &mut [0.0; 2])
                - paired_loss_gradient(&diffs, &minus, &mut [0.0; 2]))
                / 2e-5;
            assert!((gradient[i] - numeric).abs() < 1e-8);
        }
        assert!(paired_loss_gradient(&diffs, &[1e5, -1e5], &mut gradient).is_finite());
    }

    #[test]
    fn each_transition_occurs_once_including_boundaries() {
        for length in 2..=200 {
            let tokens: Vec<_> = (0..length).collect();
            let mut pairs = Vec::new();
            for window in windows(&tokens) {
                assert!((2..=64).contains(&window.len()));
                pairs.extend(window.windows(2).map(|p| (p[0], p[1])));
            }
            assert_eq!(pairs, (1..length).map(|i| (i - 1, i)).collect::<Vec<_>>());
        }
    }

    #[test]
    fn reject_partial_empty_and_oversize_records() {
        assert!(records("One<|endoftext|>Two").is_err());
        assert!(records("One<|endoftext|><|endoftext|>").is_err());
        assert!(records("").is_err());
        assert!(records(&format!("{}{END}", "a".repeat(16385))).is_err());
        assert_eq!(
            records("One<|endoftext|>\nTwo<|endoftext|>\n").unwrap(),
            ["One", "Two"]
        );
    }
}
