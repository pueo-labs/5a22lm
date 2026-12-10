//! Deterministic decoding comparison on stock logits and disjoint validation text.
use crate::ref_model::{IntTransformer, Tokenizer, lfsr16_next};
use std::{
    collections::{HashMap, HashSet},
    fmt::Write,
};

fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|ch: char| !(ch.is_ascii_alphabetic() || ch == '\''))
        .map(|w| w.trim_matches('\''))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
}

#[derive(Default)]
struct WordModel {
    ids: HashMap<String, u32>,
    pairs: HashMap<(u32, u32), u32>,
    triples: HashMap<(u32, u32, u32), u32>,
}
impl WordModel {
    fn train(source: &str) -> Self {
        let mut db = Self::default();
        for record in source.split("<|endoftext|>").skip(2000) {
            let mut prev = (0, 0);
            for word in words(record) {
                let next = db.ids.len() as u32 + 2;
                let id = *db.ids.entry(word).or_insert(next);
                *db.pairs.entry(prev).or_default() += 1;
                *db.triples.entry((prev.0, prev.1, id)).or_default() += 1;
                prev = (prev.1, id);
            }
        }
        db
    }

    fn loss(&self, prompt: &str, text: &str) -> (usize, usize, f64) {
        let mut prev = (0, 0);
        let mut known = 0;
        let mut count = 0;
        let mut nll = 0.0;
        for word in words(prompt) {
            prev = (prev.1, *self.ids.get(&word).unwrap_or(&1));
        }
        for word in words(text) {
            let id = *self.ids.get(&word).unwrap_or(&1);
            known += usize::from(id != 1);
            count += 1;
            let hits = *self.triples.get(&(prev.0, prev.1, id)).unwrap_or(&0);
            let total = *self.pairs.get(&prev).unwrap_or(&0);
            nll -=
                ((f64::from(hits) + 1.0) / (f64::from(total) + self.ids.len() as f64 + 1.0)).ln();
            prev = (prev.1, id);
        }
        (known, count, nll)
    }
}

pub(crate) fn dry(logits: &mut [i16], history: &[usize]) {
    let mut longest = [0u8; 512];
    for next in 2..history.len() {
        let limit = next.min(history.len() - next).min(6);
        let matched = (1..=limit)
            .take_while(|&back| history[next - back] == history[history.len() - back])
            .count();
        let length = &mut longest[history[next]];
        *length = (*length).max(matched as u8);
    }
    for (score, length) in logits.iter_mut().zip(longest) {
        if length >= 2 {
            *score = score.saturating_sub(420 << (length - 2));
        }
    }
}

fn min_p(logits: &[i16], lut: &[u16], seed: u16) -> (usize, u16) {
    let best = i32::from(*logits.iter().max().unwrap());
    // round(-ln(0.08)*512) at temperature one. Sampling order is token ID.
    let weights = logits.iter().map(|&score| {
        let gap = best - i32::from(score);
        if gap > 1293 {
            0
        } else {
            u32::from(lut[((gap + 4) >> 3) as usize])
        }
    });
    let seed = lfsr16_next(seed);
    let threshold = (u64::from(weights.clone().sum::<u32>()) * u64::from(seed)) >> 16;
    let mut cumulative = 0u64;
    for (id, w) in weights.enumerate() {
        cumulative += u64::from(w);
        if cumulative > threshold {
            return (id, seed);
        }
    }
    unreachable!("the maximum logit has positive weight")
}

#[derive(Clone, Copy)]
enum Sampler {
    Greedy,
    Dry,
    Top4Rep,
    Top4,
    MinDry,
}

pub(crate) fn study(
    source: &str,
    records: &[&str],
    tables: &std::path::Path,
    tok: &Tokenizer,
) -> Result<String, String> {
    let db = WordModel::train(source);
    let mut model = IntTransformer::load(tables)?;
    let mut report = String::from(
        "stories260K host sampler comparison, 20 prompts, at most 96 new tokens, seed 1234 hex",
    );
    for (label, sampler) in [
        ("greedy", Sampler::Greedy),
        ("greedy+DRY", Sampler::Dry),
        ("top4 t0.7+rep", Sampler::Top4Rep),
        ("top4 t1.0", Sampler::Top4),
        ("MinP0.08+DRY", Sampler::MinDry),
    ] {
        let (mut d2, mut repeat) = (0.0, 0.0);
        let (mut known, mut word_count, mut complete, mut sentences) = (0, 0, 0, 0);
        let (mut nll, mut generated) = (0.0, 0);
        let mut trace = Vec::new();
        for record in records.iter().step_by(15) {
            let prompt = record
                .split_whitespace()
                .take(4)
                .collect::<Vec<_>>()
                .join(" ");
            let mut ids = tok.encode(&prompt, true, false);
            let start = ids.len();
            let mut seed = 0x1234;
            model.reset_cache();
            let mut text = String::new();
            for pos in 0..start + 95 {
                let mut logits = model.forward(ids[pos], pos);
                if pos + 1 < start {
                    continue;
                }
                if matches!(sampler, Sampler::Dry | Sampler::MinDry) {
                    dry(&mut logits, &ids);
                }
                let (id, state) = match sampler {
                    Sampler::Greedy | Sampler::Dry => {
                        model.sample_next(&logits, 1, 16, seed, &[], false)
                    }
                    Sampler::Top4Rep => {
                        model.sample_next(&logits, 4, 23, seed, &ids[start..], true)
                    }
                    Sampler::Top4 => model.sample_next(&logits, 4, 16, seed, &[], false),
                    Sampler::MinDry => min_p(&logits, &model.exp_lut, seed),
                };
                seed = state;
                trace.extend_from_slice(&(id as u16).to_le_bytes());
                if id == 2 {
                    break;
                }
                text.push_str(&tok.decode(ids[pos], id));
                ids.push(id);
            }
            trace.extend_from_slice(&u16::MAX.to_le_bytes());
            let continuation = &ids[start..];
            generated += continuation.len();
            let distinct = |n| {
                let total = continuation.windows(n).count();
                if total == 0 {
                    return 1.0;
                }
                continuation.windows(n).collect::<HashSet<_>>().len() as f64 / total as f64
            };
            d2 += distinct(2);
            repeat += 1.0 - distinct(3);
            let (k, n, loss) = db.loss(&prompt, &text);
            known += k;
            word_count += n;
            nll += loss;
            let whole = format!("{prompt}{text}");
            for sentence in whole.split_inclusive(['.', '!', '?']) {
                if let Some(initial) = sentence.chars().find(char::is_ascii_alphabetic) {
                    sentences += 1;
                    complete += usize::from(
                        initial.is_ascii_uppercase() && sentence.ends_with(['.', '!', '?']),
                    );
                }
            }
        }
        let distinct = d2 / 20.0;
        let repeats = repeat / 20.0;
        let real = known as f64 / word_count.max(1) as f64;
        let formed = complete as f64 / sentences.max(1) as f64;
        let score = (1.0 - repeats + real + formed) / 3.0;
        writeln!(report).unwrap();
        write!(report,"{label}: generated {generated}, distinct2 {distinct:.4}, repeat3 {repeats:.4}, dictionary {real:.4}, sentence {formed:.4}, word trigram PPL {:.2}, rubric {score:.4}, ID hash {}",(nll/word_count.max(1) as f64).exp(),crate::sfc::sha256_hex(&trace)).unwrap();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dry_penalizes_only_a_matching_continuation_and_saturates() {
        let mut logits = [0; 8];
        logits[3] = i16::MIN + 10;
        dry(&mut logits, &[1, 2, 3, 1, 2, 4, 1, 2]);
        assert_eq!(logits, [0, 0, 0, i16::MIN, -420, 0, 0, 0]);
    }
}
