//! Stock Cape Orion top-two sampling and its bounded tuning-phase study.
use crate::projection::{NIGHT_PROMPT, NIGHT_TOKENS};
use crate::{convert, flag_path, layout, ref_model::IntTransformer, scratch::Scratch};
use std::path::Path;

fn cutoff(best: u16, other: u16) -> u16 {
    // Zero encodes 65536: no 16-bit draw can take the second piece.
    if other == 0 {
        return 0;
    }
    let best = u64::from(best);
    (best << 16).div_ceil(best + u64::from(other)) as u16
}

pub(crate) fn install_thresholds(
    bank: &mut [u8],
    prefix_bytes: usize,
    pack: &layout::Packed,
) -> Result<(), String> {
    const TABLE_AT: usize = 32768 - 2 * 768;
    if bank.len() != 32768 || prefix_bytes > TABLE_AT {
        return Err("resident prefix or bank allocation overlaps the radio sampler table".into());
    }
    let start = pack
        .offsets
        .get("lookup tables")
        .ok_or("missing sampler weights")?
        + 2048;
    let bytes = pack
        .image
        .get(start..start + 2 * 768)
        .ok_or("truncated sampler weights")?;
    let weights = bytes.as_chunks::<2>().0;
    let best = u16::from_le_bytes(weights[0]);
    for (entry, bytes) in bank[TABLE_AT..]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(weights)
    {
        *entry = cutoff(best, u16::from_le_bytes(*bytes)).to_le_bytes();
    }
    Ok(())
}

/// Enumerate the real tuning phases, preserving their relative frequency.
pub(crate) fn study(repo: &Path, args: &[String]) -> Result<String, String> {
    use std::collections::{BTreeMap, BTreeSet};
    let text = crate::flag_value(args, "--prompt").unwrap_or_else(|| NIGHT_PROMPT.to_owned());
    let budget = crate::flag_value(args, "--tokens")
        .map(|n| n.parse::<usize>())
        .transpose()
        .map_err(|_| "expected a token count from 1 to 32")?
        .unwrap_or(NIGHT_TOKENS);
    if text.is_empty() || text.len() > 256 || !(1..=32).contains(&budget) {
        return Err("expected a 1 to 256 byte prompt and a 1 to 32 token host study".into());
    }
    let scratch = Scratch::new("radio-study")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let vocab = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &vocab, scratch.path(), false, false)?;
    let tok = crate::ref_model::Tokenizer::load(&scratch.path().join("tokenizer.bin"))?;
    let prompt = tok.encode(&text, true, false);
    if prompt.len() + budget > 256 {
        return Err("study exceeds 256 model positions".into());
    }
    let mut model = IntTransformer::load(scratch.path())?;
    let (first_logits, _) = crate::tools::prefill(&mut model, &prompt)?;
    let prefix = model.snapshot_kv();
    let mut outputs = BTreeMap::new();
    let mut traces = BTreeSet::new();
    let mut clipped = 0;
    let mut punctuated = 0;
    for phase in 0..128u16 {
        let mut state = (phase | phase << 8) ^ 0xace1;
        let mut logits = first_logits.clone();
        model.restore_kv(&prefix)?;
        let mut ids = Vec::new();
        let mut line = String::new();
        for i in 0..budget {
            let (id, updated) = model.sample_next(&logits, 2, 16, state, &[], false);
            state = updated;
            ids.push(id);
            if id != 1 && id != 2 {
                line.push_str(&tok.decode(0, id));
            }
            if i + 1 < budget {
                logits = model.forward(id, prompt.len() + i);
            }
        }
        traces.insert(ids);
        let tiles: String = line
            .chars()
            .take(24)
            .map(|c| match c.to_ascii_uppercase() {
                letter @ 'A'..='Z' => letter,
                c @ (' ' | '.') => c,
                _ => '?',
            })
            .collect();
        clipped += usize::from(line.chars().count() > 24);
        punctuated += usize::from(tiles.trim_end().ends_with('.'));
        let entry = outputs
            .entry(tiles.trim_end().to_owned())
            .or_insert((0usize, phase));
        entry.0 += 1;
    }
    let mut rows: Vec<_> = outputs.into_iter().collect();
    rows.sort_by(|(a, n), (b, m)| m.0.cmp(&n.0).then_with(|| a.cmp(b)));
    let mut report = format!(
        "Host integer reference, {text:?}, 128 tuning phases, {budget} top-two draws: {} token sequences, {} visible lines. Last visible character is a period on {punctuated}/128 phases. Output exceeds 24 tiles on {clipped}/128.",
        traces.len(),
        rows.len()
    );
    for (line, (count, phase)) in rows {
        report.push_str(&format!("\n{count:3}/128  {line:?}  first phase {phase}"));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::cutoff;

    #[test]
    fn top_two_boundary_matches_the_canonical_integer_draw() {
        for best in [1u16, 255, 32768, 65535] {
            for other in 0..=best {
                let cut = cutoff(best, other);
                for draw in [
                    0,
                    cut.saturating_sub(1),
                    cut,
                    cut.saturating_add(1),
                    u16::MAX,
                ] {
                    let threshold = (u64::from(draw) * (u64::from(best) + u64::from(other))) >> 16;
                    assert_eq!(cut != 0 && draw >= cut, threshold >= u64::from(best));
                }
            }
        }
    }
}
