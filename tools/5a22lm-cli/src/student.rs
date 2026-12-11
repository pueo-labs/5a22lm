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
        let meta = convert::convert_stock(&path, &tokenizer, &tables, true, false)?;
        if meta.tok_sha256 != sfc::EXPECTED_TOK_SHA256 {
            return Err("stock tokenizer hash differs".into());
        }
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

#[cfg(test)]
mod tests {
    use super::*;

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
