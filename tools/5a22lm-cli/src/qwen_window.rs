//! Equal-precision cache eviction controls on naturally long held-out stories.
use super::{Distribution, Model, Session, Tokenizer};
use std::{fmt::Write, path::Path};

pub(in crate::qwen_fit) fn study(
    dir: &Path,
    tok: &Tokenizer,
    file: &Path,
) -> Result<String, String> {
    let bytes = crate::sfc::read_capped(file, 20_000_000)?;
    if crate::sfc::sha256_hex(&bytes) != crate::corpus_eval::SOURCE {
        return Err("long-context study needs the complete pinned validation source".into());
    }
    let text = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let mut model = Model::load(dir)?;
    model.round_matrix_weights()?;
    let mut bits = [0.; 3];
    let mut correct = [0usize; 3];
    let mut winners = [0usize; 3];
    let mut first_four_wins = 0;
    let mut selected = Vec::new();
    for (index, story) in text.split("<|endoftext|>").enumerate().skip(300) {
        let ids = tok.encode(story.trim())?;
        if ids.len() < 256 {
            continue;
        }
        selected.push(index);
        let mut sessions = [(256, 0), (192, 0), (192, 4)]
            .map(|(capacity, keep_first)| Session::with_cache_policy(&model, capacity, keep_first));
        let mut previous = 1000;
        let mut tail = [0.; 3];
        for (pos, &target) in ids[..256].iter().enumerate() {
            let mut full_top = 0;
            let mut full = Vec::new();
            for (lane, session) in sessions.iter_mut().enumerate() {
                let logits = session.step(previous)?;
                if pos < 192 {
                    if lane == 0 {
                        full = logits;
                    } else if full != logits {
                        return Err(format!("cache policies diverged before eviction at {pos}"));
                    }
                    continue;
                }
                let distribution = Distribution::new(&logits);
                if lane == 0 {
                    full_top = distribution.top;
                }
                winners[lane] += usize::from(distribution.top == full_top);
                correct[lane] += usize::from(distribution.top == usize::from(target));
                tail[lane] -= distribution.logp[usize::from(target)] / std::f64::consts::LN_2;
            }
            previous = usize::from(target);
        }
        first_four_wins += usize::from(tail[2] < tail[1]);
        for (total, part) in bits.iter_mut().zip(tail) {
            *total += part;
        }
        if selected.len() == 24 {
            break;
        }
    }
    if selected.len() != 24 || bits.iter().any(|b| !b.is_finite()) {
        return Err("incomplete Qwen long-context receipt".into());
    }
    // Independent eager full-prefix replay with absolute-position attention masks.
    let oracle_loss = [2.70113078, 1.94484749, 2.72925796];
    let oracle_correct = [1029usize, 985, 1007];
    let oracle_winners = [1536usize, 1285, 1446];
    if first_four_wins != 0
        || (0..3).any(|i| {
            (bits[i] / 1536. - oracle_loss[i]).abs() > 0.0003
                || correct[i].abs_diff(oracle_correct[i]) > 1
                || winners[i].abs_diff(oracle_winners[i]) > 1
        })
    {
        return Err("Qwen policy comparison differs from upstream long-story receipt".into());
    }
    let mut report = format!(
        "24 validation stories, zero-based source indices {selected:?}. Absolute positions 192..255, 1536 post-eviction targets. All pre-eviction logits identical."
    );
    for (i, label) in ["256 full", "192 recent", "4 initial + 188 recent"]
        .iter()
        .enumerate()
    {
        write!(
            report,
            "\n{label}: {:.8} bits/token, {} correct, {} full winners.",
            bits[i] / 1536.,
            correct[i],
            winners[i]
        )
        .unwrap();
    }
    write!(
        report,
        "\nFirst-four policy lower loss on {first_four_wins}/24 stories."
    )
    .unwrap();
    Ok(report)
}
