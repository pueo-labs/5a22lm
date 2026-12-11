//! Deterministic CPU SGD. Every published file contains a complete update.
use super::{FloatTransformer, backward};
use crate::{convert, flag_path, flag_value, rombuild, sfc};
use std::path::Path;

const HEADER: [i32; 7] = [64, 172, 5, 8, 4, 512, 512];
const SMOKE: &str = "1 410 447 343\n1 410 269 447\n1 447 343 269\n1 447 410 343\n1 269 447 410\n1 269 343 447\n1 343 410 269\n1 343 269 410";
type Example = (Vec<usize>, usize);

fn examples(bytes: &[u8]) -> Result<Vec<Example>, String> {
    let mut lines = std::str::from_utf8(bytes)
        .map_err(|_| "invalid warmup text")?
        .lines();
    let parts: Vec<_> = lines.next().unwrap_or("").split('\t').collect();
    if parts.len() != 6
        || parts[..3]
            != [
                "t4s-warmup-v1",
                "train",
                "roneneldan/TinyStories/TinyStoriesV2-GPT4-train.txt",
            ]
        || parts[3].len() != 40
        || parts[4].len() != 64
        || !parts[3..5]
            .iter()
            .all(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
        || parts[5] != sfc::EXPECTED_TOK_SHA256
    {
        return Err("unexpected warmup format, source, revision or tokenizer".into());
    }
    let mut rows: Vec<Example> = Vec::new();
    let mut last = None;
    for line in lines {
        let mut fields = line
            .split('\t')
            .map(|v| v.parse::<usize>().map_err(|_| "invalid corpus integer"));
        let story = fields.next().ok_or("missing story ID")??;
        let window = fields.next().ok_or("missing window ID")??;
        let ids = fields.collect::<Result<Vec<_>, _>>()?;
        if !(2..=64).contains(&ids.len()) || ids.iter().any(|&id| id >= 512) {
            return Err("invalid window length or ID".into());
        }
        let start = match last {
            None => story == 0 && window == 0,
            Some((prior, index)) if prior == story => {
                window == index + 1
                    && rows.last().unwrap().0.len() == 64
                    && rows.last().unwrap().0.last() == ids.first()
            }
            Some((prior, _)) => {
                story == prior + 1 && window == 0 && rows.last().unwrap().0.last() == Some(&2)
            }
        };
        if !start || (window == 0 && ids[0] != 1) {
            return Err("warmup story/window boundary differs".into());
        }
        rows.push((ids, 1));
        last = Some((story, window));
    }
    if rows.last().and_then(|r| r.0.last()) != Some(&2) {
        return Err("missing final EOS".into());
    }
    Ok(rows)
}
fn scenes(repo: &Path, bytes: &[u8]) -> Result<Vec<Example>, String> {
    let vocabulary = sfc::read_capped(&repo.join("models/tok512.bin"), convert::TOK_READ_CAP)?;
    if sfc::sha256_hex(&vocabulary) != sfc::EXPECTED_TOK_SHA256 {
        return Err("scene training requires the exact stock vocabulary".into());
    }
    let tok = crate::ref_model::Tokenizer::from_bytes(&vocabulary)?;
    let mut rows = Vec::new();
    for line in std::str::from_utf8(bytes)
        .map_err(|_| "invalid scene text")?
        .lines()
    {
        let (prompt, completion) = line
            .split_once('\t')
            .ok_or("expected prompt and completion")?;
        if rows.len() >= 4096
            || prompt.trim().is_empty()
            || completion.trim().is_empty()
            || completion.contains('\t')
            || prompt.len() > 512
            || completion.len() > 128
        {
            return Err("invalid scene example or corpus size".into());
        }
        let mut ids = tok.encode(prompt, true, false);
        let first = ids.len();
        let reply = tok.encode(completion, false, true);
        if first > 24 || reply.len() > 12 {
            return Err("scene exceeds the dialogue bench token budget".into());
        }
        ids.extend(reply);
        rows.push((ids, first));
    }
    if rows.is_empty() {
        return Err("empty scene corpus".into());
    }
    Ok(rows)
}

fn smoke_rows() -> Vec<Example> {
    SMOKE
        .lines()
        .map(|line| {
            (
                line.split_ascii_whitespace()
                    .map(|s| s.parse().unwrap())
                    .collect(),
                3,
            )
        })
        .collect()
}
fn number(args: &[String], field: &str, default: usize) -> Result<usize, String> {
    flag_value(args, field).map_or(Ok(default), |s| {
        s.parse().map_err(|_| format!("invalid {field}"))
    })
}
fn decode(raw: &[u8]) -> Result<FloatTransformer, String> {
    FloatTransformer::decode(raw, HEADER)
}
fn smoke_metrics(raw: &[u8], rows: &[Example]) -> Result<(f64, usize), String> {
    let mut model = decode(raw)?;
    let mut loss = 0.;
    let mut correct = 0;
    for (ids, first) in rows {
        model.reset_cache();
        for (pos, pair) in ids.windows(2).enumerate() {
            let logits = model.forward(pair[0], pos);
            if pos + 1 == *first {
                let top = (0..logits.len())
                    .max_by(|&a, &b| logits[a].total_cmp(&logits[b]).then(b.cmp(&a)))
                    .unwrap();
                let peak = f64::from(logits[top]);
                loss += peak
                    + logits
                        .iter()
                        .map(|&v| (f64::from(v) - peak).exp())
                        .sum::<f64>()
                        .ln()
                    - f64::from(logits[pair[1]]);
                correct += usize::from(top == pair[1]);
            }
        }
    }
    Ok((loss / rows.len() as f64, correct))
}
pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let updates = number(args, "--updates", 100)?;
    let stop = number(args, "--pause-after", updates)?;
    if !(1..=1000).contains(&updates) || !(1..=updates).contains(&stop) {
        return Err("expected 1 to 1000 updates and a valid pause boundary".into());
    }
    let smoke = args.iter().any(|v| v == "--eight-rows");
    let warmup = flag_path(args, "--warmup");
    let scene_file = flag_path(args, "--scenes");
    let (rows, hash) = match (smoke, warmup, scene_file) {
        (true, None, None) => (smoke_rows(), sfc::sha256_hex(SMOKE.as_bytes())),
        (false, warmup, scenes_file) if warmup.is_some() != scenes_file.is_some() => {
            let training_scenes = scenes_file.is_some();
            let path = warmup.or(scenes_file).unwrap();
            let data = sfc::read_capped(&path, 8 * 1024 * 1024)?;
            let hash = sfc::sha256_hex(&data);
            if flag_value(args, "--sha256").as_deref() != Some(&hash) {
                return Err("training corpus SHA-256 differs".into());
            }
            if training_scenes {
                (scenes(repo, &data)?, format!("scenes-v1/{hash}"))
            } else {
                (examples(&data)?, hash)
            }
        }
        _ => return Err("choose --eight-rows, --warmup or --scenes".into()),
    };
    let out = flag_path(args, "--out").ok_or("missing --out")?;
    let ext = if stop < updates { "t4state" } else { "bin" };
    if out.extension().and_then(|s| s.to_str()) != Some(ext) {
        return Err(format!("expected .{ext} output"));
    }
    let mut raw = sfc::read_capped(
        &repo.join("models/stories260K.bin"),
        convert::MODEL_READ_CAP,
    )?;
    if sfc::sha256_hex(&raw) != sfc::EXPECTED_MODEL_SHA256 {
        return Err("expected pinned stock parent".into());
    }
    let prefix = format!(
        "T4SGD1 lr=0.01 clip=1 order=cyclic-v1 updates={updates} parent={} tokenizer={} corpus={hash}\n",
        sfc::EXPECTED_MODEL_SHA256,
        sfc::EXPECTED_TOK_SHA256
    );
    let mut cursor = 0;
    if let Some(path) = flag_path(args, "--resume") {
        let state = sfc::read_capped(&path, raw.len() + 1024)?;
        let body = state
            .strip_prefix(prefix.as_bytes())
            .ok_or("optimizer configuration, parent or corpus differs")?;
        let end = body
            .iter()
            .position(|&b| b == b'\n')
            .ok_or("incomplete update state")?;
        let line = std::str::from_utf8(&body[..end]).map_err(|_| "invalid state")?;
        let (step, digest) = line.split_once(' ').ok_or("invalid state cursor")?;
        cursor = step.parse().map_err(|_| "invalid state cursor")?;
        let weights = &body[end + 1..];
        let protected = [prefix.as_bytes(), step.as_bytes(), b"\n", weights].concat();
        if cursor == 0
            || cursor >= stop
            || weights.len() != raw.len()
            || sfc::sha256_hex(&protected) != digest
        {
            return Err("invalid optimizer boundary or state digest".into());
        }
        raw.copy_from_slice(weights);
    }
    let initial = if smoke {
        Some(smoke_metrics(&raw, &rows)?)
    } else {
        None
    };
    let mut targets = 0;
    let mut last = 0.;
    for step in cursor..stop {
        let (ids, first) = &rows[step % rows.len()];
        let batch = backward::batch(&decode(&raw)?, ids, *first)?;
        let norm = batch.gradient.iter().map(|g| g * g).sum::<f64>().sqrt();
        if !norm.is_finite() {
            return Err("nonfinite training gradient".into());
        }
        let scale = 0.01 / norm.max(1.);
        for (word, g) in raw[28..]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(batch.gradient)
        {
            let old = f32::from_le_bytes(*word);
            let value = (f64::from(old) - scale * g) as f32;
            if !value.is_finite() {
                return Err("nonfinite update".into());
            }
            word.copy_from_slice(&value.to_le_bytes());
        }
        targets += ids.len() - first;
        last = batch.loss;
    }
    let hash = sfc::sha256_hex(&raw);
    let mut report = format!(
        "CPU SGD, {} rows, updates {cursor}..{stop}/{updates}, {targets} completion targets, last pre-update loss {last:.8} nats; checkpoint {hash}.",
        rows.len()
    );
    if let Some((start, before)) = initial {
        let (final_loss, after) = smoke_metrics(&raw, &rows)?;
        if stop == 100 && (after != 8 || (final_loss - 0.22628236657).abs() > 0.00001) {
            return Err(
                "eight-row update 100 differs from the independent optimizer receipt".into(),
            );
        }
        report.push_str(&format!(
            " Eight-row float loss {start:.8} -> {final_loss:.8}, correct {before}/8 -> {after}/8."
        ));
    }
    if stop < updates {
        let step = stop.to_string();
        let protected = [prefix.as_bytes(), step.as_bytes(), b"\n", &raw].concat();
        let header = format!("{prefix}{stop} {}\n", sfc::sha256_hex(&protected));
        rombuild::publish_file(&out, &[header.as_bytes(), &raw].concat(), false)?;
    } else {
        rombuild::publish_file(&out, &raw, false)?;
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corpus_keeps_only_contiguous_windows_within_one_story() {
        let header = format!(
            "t4s-warmup-v1\ttrain\troneneldan/TinyStories/TinyStoriesV2-GPT4-train.txt\t{}\t{}\t{}\n",
            "a".repeat(40),
            "b".repeat(64),
            sfc::EXPECTED_TOK_SHA256
        );
        let parse = |rows: &str| examples(format!("{header}{rows}").as_bytes());
        let long = format!("0\t0\t1{}\n", "\t3".repeat(63));
        assert_eq!(
            parse(&(long.clone() + "0\t1\t3\t2\n1\t0\t1\t2"))
                .unwrap()
                .len(),
            3
        );
        for bad in [
            "0\t1\t4\t2",
            "0\t2\t3\t2",
            "1\t0\t1\t2",
            "0\t1\t3\t512",
            "0\t1\t3\t4",
        ] {
            assert!(parse(&(long.clone() + bad)).is_err(), "{bad}");
        }
    }
}
