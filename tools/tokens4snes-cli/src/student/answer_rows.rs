//! Fit two tied vocabulary rows at the first differing answer token.
use super::{FAMILIES, reply_loss};
use crate::convert::{self, DIM};
use crate::ref_model::{AttentionWindow, FloatTransformer, IntTransformer, Tokenizer};
use crate::{rombuild, scratch::Scratch, sfc};
use std::{collections::BTreeMap, fmt::Write, path::Path};

const HOLDOUT: &str = include_str!("../../../../test/dialogue/answer-row-holdout.tsv");
const ANSWERS: [&str; 2] = ["Yes.", "No."];

struct Sample {
    hidden: Vec<f64>,
    target: usize,
    other_mass: f64,
}

fn objective(samples: &[Sample], rows: &[Vec<f64>; 2]) -> (f64, [Vec<f64>; 2]) {
    let mut grad = [vec![0.0; rows[0].len()], vec![0.0; rows[1].len()]];
    let mut loss = 0.0;
    for s in samples {
        let z = rows
            .each_ref()
            .map(|row| row.iter().zip(&s.hidden).map(|(w, h)| w * h).sum::<f64>());
        let peak = z[0].max(z[1]).max(s.other_mass);
        let log_sum =
            peak + ((z[0] - peak).exp() + (z[1] - peak).exp() + (s.other_mass - peak).exp()).ln();
        loss += (log_sum - z[s.target]) / samples.len() as f64;
        for (k, g) in grad.iter_mut().enumerate() {
            let err = ((z[k] - log_sum).exp() - f64::from(k == s.target)) / samples.len() as f64;
            for (d, h) in g.iter_mut().zip(&s.hidden) {
                *d += err * h;
            }
        }
    }
    (loss, grad)
}

type Pairs<'a> = Vec<(&'a str, [&'a str; 2])>;

struct Score {
    whole_reply_pairs: usize,
    first_difference_pairs: usize,
    reply_loss: f64,
}

fn score(
    dir: &Path,
    tok: &Tokenizer,
    pairs: &Pairs<'_>,
    common: &[usize],
    ids: [usize; 2],
) -> Result<Score, String> {
    let mut model = IntTransformer::load(dir)?;
    let mut whole_reply_pairs = 0;
    let mut first_difference_pairs = 0;
    let mut cases = String::new();
    for (_, prompts) in pairs {
        let mut good = true;
        let mut first_good = true;
        for (i, q) in prompts.iter().enumerate() {
            let mut prefix = tok.encode(q, true, false);
            prefix.extend_from_slice(common);
            let (logits, _) = crate::tools::prefill(&mut model, &prefix)?;
            first_good &= logits[ids[i]] > logits[ids[1 - i]];
            let correct = format!("{q}\t{}", ANSWERS[i]);
            let swapped = format!("{q}\t{}", ANSWERS[1 - i]);
            good &= reply_loss(&mut model, tok, &correct)? < reply_loss(&mut model, tok, &swapped)?;
            writeln!(cases, "{correct}").unwrap();
        }
        whole_reply_pairs += usize::from(good);
        first_difference_pairs += usize::from(first_good);
    }
    Ok(Score {
        whole_reply_pairs,
        first_difference_pairs,
        reply_loss: reply_loss(&mut model, tok, &cases)?,
    })
}

pub(super) fn run(repo: &Path, parent: &[u8], out: &Path, keep: bool) -> Result<String, String> {
    let scratch = Scratch::new("answer-rows")?;
    let path = scratch.path().join("model.bin");
    std::fs::write(&path, parent).map_err(|e| e.to_string())?;
    let tokenizer = repo.join("models/tok512.bin");
    let tables = scratch.path().join("parent");
    let parent_hash = sfc::sha256_hex(parent);
    convert::convert_candidate(&path, &tokenizer, &tables, &parent_hash)?;
    let tok = Tokenizer::load(&tables.join("tokenizer.bin"))?;
    let replies = ANSWERS.map(|a| tok.encode(a, false, true));
    let at = replies[0]
        .iter()
        .zip(&replies[1])
        .position(|(a, b)| a != b)
        .ok_or("identical choices")?;
    let ids = [replies[0][at], replies[1][at]];
    let mut model = FloatTransformer::load(&path)?;
    let head = model.output_matrix().to_vec();
    let mut rows = ids.map(|id| {
        head[id * DIM..(id + 1) * DIM]
            .iter()
            .map(|&x| f64::from(x))
            .collect()
    });
    let mut families = BTreeMap::new();
    let mut samples = Vec::new();
    for line in FAMILIES.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [split, family, prompt, answer] = fields.as_slice() else {
            return Err("invalid family row".into());
        };
        let target = ANSWERS
            .iter()
            .position(|a| a == answer)
            .ok_or("unexpected choice")?;
        let (old_split, questions) = families.entry(*family).or_insert((*split, [""; 2]));
        if old_split != split || !questions[target].is_empty() {
            return Err("repeated family or answer".into());
        }
        questions[target] = prompt;
        match *split {
            "dev" => continue,
            "train" => (),
            _ => return Err("invalid split".into()),
        }
        let mut prefix = tok.encode(prompt, true, false);
        prefix.extend_from_slice(&replies[target][..at]);
        if prefix.iter().any(|id| ids.contains(id)) {
            return Err("trainable tied rows occur in a training prefix".into());
        }
        model.reset_cache();
        let mut h = Vec::new();
        for (pos, id) in prefix.into_iter().enumerate() {
            h = model.classifier_input(id, pos, AttentionWindow::FULL);
        }
        let hidden: Vec<_> = h.into_iter().map(f64::from).collect();
        let logits: Vec<f64> = head
            .as_chunks::<DIM>()
            .0
            .iter()
            .enumerate()
            .filter(|(i, _)| !ids.contains(i))
            .map(|(_, row)| {
                row.iter()
                    .zip(&hidden)
                    .map(|(&w, x)| f64::from(w) * x)
                    .sum()
            })
            .collect();
        let peak = logits.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let other_mass = peak + logits.iter().map(|x| (x - peak).exp()).sum::<f64>().ln();
        samples.push(Sample {
            hidden,
            target,
            other_mass,
        });
    }
    if samples.is_empty() || families.values().any(|(_, q)| q.contains(&"")) {
        return Err("incomplete family".into());
    }
    let dev: Pairs = families
        .iter()
        .filter(|(_, (split, _))| *split == "dev")
        .map(|(&name, (_, q))| (name, *q))
        .collect();
    let mut holdout = Pairs::new();
    for line in HOLDOUT.lines() {
        let fields: Vec<_> = line.split('\t').collect();
        let [family, yes, no] = fields.as_slice() else {
            return Err("invalid holdout".into());
        };
        if families.contains_key(family)
            || holdout.iter().any(|(seen, _)| seen == family)
            || yes == no
        {
            return Err("overlapping holdout".into());
        }
        holdout.push((*family, [*yes, *no]));
    }
    let start = objective(&samples, &rows).0;
    for _ in 0..24 {
        let (_, grad) = objective(&samples, &rows);
        for (row, g) in rows.iter_mut().zip(grad) {
            for (w, d) in row.iter_mut().zip(g) {
                *w -= 0.01 * d;
            }
        }
    }
    let end = objective(&samples, &rows).0;
    if !end.is_finite() || end >= start {
        return Err("training did not reduce loss".into());
    }
    let mut bytes = parent.to_vec();
    for (id, row) in ids.into_iter().zip(rows) {
        let offset = 28 + 4 * DIM * id;
        for (dest, w) in bytes[offset..offset + 4 * DIM]
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(row)
        {
            dest.copy_from_slice(&(w as f32).to_le_bytes());
        }
    }
    let hash = sfc::sha256_hex(&bytes);
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    let fit = scratch.path().join("fit");
    convert::convert_candidate(&path, &tokenizer, &fit, &hash)?;
    let mut report = format!(
        "Parent {parent_hash}, train/dev {}, holdout {}, rows {ids:?}, {} differing checkpoint bytes, float cross entropy {start:.6} -> {end:.6}.",
        sfc::sha256_hex(FAMILIES.as_bytes()),
        sfc::sha256_hex(HOLDOUT.as_bytes()),
        parent.iter().zip(&bytes).filter(|(a, b)| a != b).count()
    );
    for (label, pairs) in [("development", &dev), ("holdout", &holdout)] {
        let a = score(&tables, &tok, pairs, &replies[0][..at], ids)?;
        let b = score(&fit, &tok, pairs, &replies[0][..at], ids)?;
        write!(
            report,
            " {label} both swaps {}/{} -> {}/{}, first-difference pairs {} -> {}, integer reply loss {:.6} -> {:.6}.",
            a.whole_reply_pairs,
            pairs.len(),
            b.whole_reply_pairs,
            pairs.len(),
            a.first_difference_pairs,
            b.first_difference_pairs,
            a.reply_loss,
            b.reply_loss
        )
        .unwrap();
    }
    if keep {
        rombuild::publish_file(out, &bytes, false)?;
    }
    write!(report, " Diagnostic trial {hash}. Parent retained.").unwrap();
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_row_gradients_match_finite_difference() {
        let samples = [Sample {
            hidden: vec![1.5, -0.75],
            target: 1,
            other_mass: 2.0,
        }];
        let mut rows = [vec![0.3, 0.6], vec![-0.4, 0.1]];
        let grad = objective(&samples, &rows).1;
        for (k, g) in grad.iter().enumerate() {
            for (i, d) in g.iter().enumerate() {
                let step = 1e-5;
                rows[k][i] += step;
                let plus = objective(&samples, &rows).0;
                rows[k][i] -= 2.0 * step;
                let minus = objective(&samples, &rows).0;
                rows[k][i] += step;
                assert!(((plus - minus) / (2.0 * step) - d).abs() < 1e-8);
            }
        }
    }
}
