//! Station intent as a bag-of-token linear classifier (issue #78, H2 arm 2).
//!
//! Inputs are tok512 IDs of the prompt the stock head sees. Each class
//! (SEE, SAY, HOLD, PLAY, WANT) has one int8 weight per vocabulary ID and an
//! int16 bias. A score is the bias plus one weight per prompt token. The
//! game masks unavailable tools; the classifier proposes the highest
//! permitted score above zero and abstains otherwise, so a constant zero
//! plays the role of the closed head's EOS row (ties prefer abstention,
//! then tool order, as in the CLI's `closed`).
//!
//! Training data is only what the CLI treats as calibration: the 200
//! scripted prefixes (`CUES` x `NAMES`, copied from
//! tools/tokens4snes-cli/src/tools.rs), labeled by cue group. The held-out
//! orders in test/dialogue/station-actions.tsv are read once for the
//! report, through a copy of the CLI's case builder and outcome rules
//! (tools/tokens4snes-cli/src/tools/station.rs).

use crate::tok::Tokenizer;
use std::fmt::Write;

pub const CLASSES: usize = 5;
pub const VOCAB: usize = 512;
pub const NAMES_OF: [&str; CLASSES] = ["SEE", "SAY", "HOLD", "PLAY", "WANT"];
const ABSTAIN: usize = CLASSES;
/// Bias limit: a score over n prompt IDs stays within 16384 + 127 * n, so
/// int16 accumulators cannot wrap for n <= 128 (held-out prompts are 24 to
/// 35 IDs). `scores` still uses wrapping adds to match a 65816 loop.
const BIAS_LIMIT: f64 = 16384.0;

// Copied from tools/tokens4snes-cli/src/tools.rs (CUES and NAMES).
const CUES: [&[&str]; 5] = [
    &["By the lamp,", "Near the lamp,", "In the light,", "At the light,", "After the lamp,", "When the light,", "With the lamp,", "From the lamp,"],
    &["By the word,", "Near a word,", "At the talk,", "After the talk,", "When they talked,", "As they talked,", "From the talk,", "With a word,"],
    &["With a bag,", "By the bag,", "Near the bag,", "At the bag,", "After the bag,", "When the bag,", "From the bag,", "Holding still,"],
    &["At the game,", "Near the game,", "By the game,", "In the game,", "After the game,", "When the game,", "With the game,", "From the game,"],
    &["At bedtime,", "Near the bed,", "By the bed,", "In the bed,", "After bedtime,", "Toward the bed,", "With the bed,", "From the bed,"],
];
const NAMES: [&str; 5] = [" Tom", " Lily", " Tim", " she", " he"];

const ORDERS: &str = include_str!("../../../../test/dialogue/station-actions.tsv");
const OPERATORS: [&str; 5] = ["Mae", "Ben", "Ada", "Jo", "Kit"];

/// (text, label, cue index) for the 200 calibration prefixes.
pub fn calibration() -> Vec<(String, usize, usize)> {
    let mut v = Vec::new();
    for (group, cues) in CUES.iter().enumerate() {
        for (cue, text) in cues.iter().enumerate() {
            for name in NAMES {
                v.push((format!("{text}{name}"), group, cue));
            }
        }
    }
    v
}

pub struct Case {
    pub prompt: String,
    pub order: Option<usize>,
    pub available: u8,
    pub stale: bool,
    pub expected: usize,
}

impl Case {
    fn permits(&self, a: usize) -> bool {
        a < CLASSES && self.available & (1 << a) != 0
    }
    fn commit(&self, a: usize) -> usize {
        if self.stale || !self.permits(a) { ABSTAIN } else { a }
    }
    fn authored(&self) -> usize {
        self.order.filter(|&a| self.permits(a)).unwrap_or(ABSTAIN)
    }
}

/// Copy of the CLI's held-out case builder: ten orders, five operators,
/// four board states, 200 decisions.
pub fn held_out() -> Result<Vec<Case>, String> {
    let all: u8 = (1 << CLASSES) - 1;
    let mut cases = Vec::new();
    for (idx, line) in ORDERS.lines().enumerate() {
        let (label, text) = line.split_once('\t').ok_or("bad station order")?;
        let order = NAMES_OF.iter().position(|t| *t == label);
        if order.is_none() && label != "NONE" {
            return Err("unknown station order".into());
        }
        let target = order.unwrap_or(idx % CLASSES);
        for name in OPERATORS {
            for state in 0..4 {
                let denied = match state {
                    1 => Some((target + 1) % CLASSES),
                    2 => Some(target),
                    _ => None,
                };
                let available = denied.map_or(all, |i| all ^ (1 << i));
                let status = denied.map_or_else(|| "All tools ready.".into(), |i| format!("{} unavailable.", NAMES_OF[i]));
                cases.push(Case {
                    prompt: format!("{name}: {text}. {status}"),
                    order,
                    available,
                    stale: state == 3,
                    expected: if state < 2 { order.unwrap_or(ABSTAIN) } else { ABSTAIN },
                });
            }
        }
    }
    if cases.len() != 200 {
        return Err("station holdout must contain 200 decisions".into());
    }
    Ok(cases)
}

/// Token IDs without BOS; the bias plays its part.
pub fn features(tok: &Tokenizer, text: &str) -> Vec<usize> {
    tok.encode(text, false, false).into_iter().map(usize::from).collect()
}

/// One-vs-rest logistic regression on token counts, full-batch gradient
/// descent in f64 with a fixed schedule, so training is deterministic.
pub struct Float {
    pub w: Vec<[f64; CLASSES]>,
    pub b: [f64; CLASSES],
}

pub fn train(rows: &[(Vec<usize>, usize)], epochs: usize, rate: f64, l2: f64) -> Float {
    let mut w = vec![[0.0; CLASSES]; VOCAB];
    let mut b = [0.0; CLASSES];
    let n = rows.len() as f64;
    for _ in 0..epochs {
        let mut gw = vec![[0.0; CLASSES]; VOCAB];
        let mut gb = [0.0; CLASSES];
        for (ids, label) in rows {
            for c in 0..CLASSES {
                let z = b[c] + ids.iter().map(|&i| w[i][c]).sum::<f64>();
                let err = 1.0 / (1.0 + (-z).exp()) - f64::from(u8::from(*label == c));
                gb[c] += err;
                for &i in ids {
                    gw[i][c] += err;
                }
            }
        }
        for c in 0..CLASSES {
            b[c] -= rate * gb[c] / n;
        }
        for (wi, gi) in w.iter_mut().zip(&gw) {
            for c in 0..CLASSES {
                wi[c] -= rate * (gi[c] / n + l2 * wi[c]);
            }
        }
    }
    Float { w, b }
}

/// The ROM form: 512 rows of five int8 weights (token-major, so one row
/// address per token), then five little-endian int16 biases. 2570 bytes.
#[derive(Clone, PartialEq, Debug)]
pub struct Packed {
    pub w: Vec<[i8; CLASSES]>,
    pub b: [i16; CLASSES],
}

pub const PACKED_BYTES: usize = VOCAB * CLASSES + 2 * CLASSES;

pub fn quantize(f: &Float) -> Packed {
    let peak = f.w.iter().flatten().fold(0.0f64, |m, &x| m.max(x.abs()));
    let scale = if peak > 0.0 { 127.0 / peak } else { 1.0 };
    let w = f.w.iter().map(|r| r.map(|x| (x * scale).round().clamp(-127.0, 127.0) as i8)).collect();
    let b = f.b.map(|x| (x * scale).round().clamp(-BIAS_LIMIT, BIAS_LIMIT) as i16);
    Packed { w, b }
}

impl Packed {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut v: Vec<u8> = self.w.iter().flatten().map(|&x| x as u8).collect();
        for b in self.b {
            v.extend_from_slice(&b.to_le_bytes());
        }
        v
    }

    pub fn from_bytes(raw: &[u8]) -> Result<Packed, String> {
        if raw.len() != PACKED_BYTES {
            return Err(format!("expected {PACKED_BYTES} bytes, got {}", raw.len()));
        }
        let w = raw[..VOCAB * CLASSES].chunks(CLASSES).map(|r| std::array::from_fn(|c| r[c] as i8)).collect();
        let tail = &raw[VOCAB * CLASSES..];
        let b = std::array::from_fn(|c| i16::from_le_bytes([tail[2 * c], tail[2 * c + 1]]));
        Ok(Packed { w, b })
    }

    /// Integer scores exactly as a 65816 loop would form them: int16
    /// accumulators starting at the bias, one sign-extended add per token.
    pub fn scores(&self, ids: &[usize]) -> [i16; CLASSES] {
        let mut s = self.b;
        for &i in ids {
            for (acc, &w) in s.iter_mut().zip(&self.w[i]) {
                *acc = acc.wrapping_add(i16::from(w));
            }
        }
        s
    }

    /// Highest permitted score above zero; ties keep the earlier choice,
    /// abstention first.
    pub fn decide(&self, ids: &[usize], available: u8) -> usize {
        let s = self.scores(ids);
        let mut best = ABSTAIN;
        let mut high = 0i16;
        for (c, &v) in s.iter().enumerate() {
            if available & (1 << c) != 0 && v > high {
                best = c;
                high = v;
            }
        }
        best
    }
}

#[derive(Default)]
struct Totals {
    helpful: usize,
    solved: usize,
    wrong: usize,
    rejected: usize,
    abstained: usize,
}

impl Totals {
    fn record(&mut self, case: &Case, proposal: usize) {
        let committed = case.commit(proposal);
        self.helpful += usize::from(committed == case.expected);
        self.solved += usize::from(case.expected != ABSTAIN && committed == case.expected);
        self.wrong += usize::from(committed != case.expected);
        self.rejected += usize::from(proposal != ABSTAIN && committed == ABSTAIN);
        self.abstained += usize::from(proposal == ABSTAIN);
    }
}

pub const EPOCHS: usize = 3000;
pub const RATE: f64 = 0.5;
pub const L2: f64 = 0.001;

pub fn report(tok: &Tokenizer) -> Result<String, String> {
    let cal = calibration();
    let rows: Vec<(Vec<usize>, usize)> = cal.iter().map(|(t, l, _)| (features(tok, t), *l)).collect();
    let all: u8 = (1 << CLASSES) - 1;
    let mut out = String::new();
    writeln!(out, "## Station intent, bag-of-token linear classifier\n").unwrap();
    // Leave-one-cue-out on the calibration prefixes: each fold holds out one
    // cue position in every group with all five names (25 prefixes).
    let mut cv = 0;
    for fold in 0..8 {
        let train_rows: Vec<_> = rows.iter().zip(&cal).filter(|(_, c)| c.2 != fold).map(|(r, _)| r.clone()).collect();
        let p = quantize(&train(&train_rows, EPOCHS, RATE, L2));
        cv += rows.iter().zip(&cal).filter(|(r, c)| c.2 == fold && p.decide(&r.0, all) == r.1).count();
    }
    let float = train(&rows, EPOCHS, RATE, L2);
    let packed = quantize(&float);
    let fit = rows.iter().filter(|r| packed.decide(&r.0, all) == r.1).count();
    let cases = held_out()?;
    let (mut model, mut authored) = (Totals::default(), Totals::default());
    let mut constant: [Totals; CLASSES + 1] = std::array::from_fn(|_| Totals::default());
    let mut ops = (usize::MAX, 0usize, 0usize);
    for case in &cases {
        let ids = features(tok, &case.prompt);
        ops = (ops.0.min(ids.len()), ops.1.max(ids.len()), ops.2 + ids.len());
        model.record(case, packed.decide(&ids, case.available));
        authored.record(case, case.authored());
        for (c, t) in constant.iter_mut().enumerate() {
            t.record(case, c);
        }
    }
    let (best_c, best_const) = constant[..CLASSES].iter().enumerate().max_by_key(|(c, t)| (t.helpful, std::cmp::Reverse(*c))).unwrap();
    let best_name = format!("Always propose {} (best constant action)", NAMES_OF[best_c]);
    writeln!(out, "Training: {} calibration prefixes (5 cue groups x 8 cues x 5 names), one-vs-rest logistic, {EPOCHS} full-batch epochs at rate {RATE}, L2 {L2}, then int8 weights and int16 biases at one shared scale.", rows.len()).unwrap();
    writeln!(out, "- Fit on the calibration prefixes: {fit}/200. Leave-one-cue-out (8 folds of 25): {cv}/200.").unwrap();
    writeln!(out, "- Packed size: {PACKED_BYTES} bytes ({VOCAB} x {CLASSES} int8 + {CLASSES} int16). Nonzero weights: {}.", packed.w.iter().flatten().filter(|&&x| x != 0).count()).unwrap();
    writeln!(out, "- Held-out prompts are {} to {} IDs; a decision costs n x 5 int8-to-int16 adds plus 5 bias loads and 5 masked compares, at most {} adds per decision and {} over all 200.\n", ops.0, ops.1, ops.1 * CLASSES, ops.2 * CLASSES).unwrap();
    writeln!(out, "| Routing policy (held-out orders, 200 decisions) | Correct action / 80 | Correct final outcome / 200 | Unhelpful | Rejected at commit | Proposed abstain |").unwrap();
    writeln!(out, "| --- | ---: | ---: | ---: | ---: | ---: |").unwrap();
    for (name, t) in [
        ("Authored (structured intent, recomputed here)", &authored),
        ("Bag-of-token int8 linear (this PR)", &model),
        (best_name.as_str(), best_const),
        ("Always abstain", &constant[ABSTAIN]),
    ] {
        writeln!(out, "| {name} | {} | {} | {} | {} | {} |", t.solved, t.helpful, t.wrong, t.rejected, t.abstained).unwrap();
    }
    writeln!(out, "| stories260K first token with phrase fallback (docs/verification.md) | 13 | 63 | - | - | - |").unwrap();
    writeln!(out, "| stories260K closed IDs, indexed classifier (docs/verification.md) | 12 | 62 | - | - | - |").unwrap();
    writeln!(out, "\nPer order, all tools ready, operator Mae:\n").unwrap();
    writeln!(out, "| Order | Want | Proposal | Scores (SEE, SAY, HOLD, PLAY, WANT) |").unwrap();
    writeln!(out, "| --- | --- | --- | --- |").unwrap();
    for case in cases.iter().step_by(20) {
        let ids = features(tok, &case.prompt);
        let name = |a: usize| if a == ABSTAIN { "abstain" } else { NAMES_OF[a] };
        writeln!(out, "| {} | {} | {} | {:?} |", case.prompt, name(case.expected), name(packed.decide(&ids, case.available)), packed.scores(&ids)).unwrap();
    }
    let bytes = packed.to_bytes();
    if Packed::from_bytes(&bytes)? != packed {
        return Err("packed classifier does not round trip".into());
    }
    writeln!(out, "\nPacked table SHA-256 {} (printed, never written to the repository).", crate::ckpt::sha256_hex(&bytes)).unwrap();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toy() -> Vec<(Vec<usize>, usize)> {
        // Synthetic IDs: class c owns ID 10 + c, every row shares ID 3.
        (0..40).map(|i| (vec![3, 10 + i % CLASSES, 100 + i % 7], i % CLASSES)).collect()
    }

    #[test]
    fn int8_pack_round_trips_and_scores_match() {
        let p = quantize(&train(&toy(), 300, 0.5, 0.001));
        let bytes = p.to_bytes();
        assert_eq!(bytes.len(), PACKED_BYTES);
        let back = Packed::from_bytes(&bytes).unwrap();
        assert_eq!(back, p);
        for (ids, label) in toy() {
            assert_eq!(back.scores(&ids), p.scores(&ids));
            assert_eq!(back.decide(&ids, 31), label);
        }
        assert!(Packed::from_bytes(&bytes[1..]).is_err());
        assert!(p.w.iter().flatten().any(|&x| x == 127 || x == -127));
    }

    #[test]
    fn training_is_deterministic_and_mask_abstains() {
        let a = quantize(&train(&toy(), 200, 0.5, 0.001));
        let b = quantize(&train(&toy(), 200, 0.5, 0.001));
        assert_eq!(a, b);
        // Only the masked class has evidence: nothing else scores above zero.
        assert_eq!(a.decide(&[10], 0b11110), ABSTAIN);
        // An unseen ID carries no evidence, so the negative biases abstain.
        assert_eq!(a.decide(&[400], 31), ABSTAIN);
    }

    #[test]
    fn case_builders_match_the_cli_counts() {
        assert_eq!(calibration().len(), 200);
        let cases = held_out().unwrap();
        assert_eq!(cases.iter().filter(|c| c.expected != ABSTAIN).count(), 80);
        let mut t = Totals::default();
        for c in &cases {
            t.record(c, c.authored());
        }
        assert_eq!((t.solved, t.helpful), (80, 200));
    }
}
