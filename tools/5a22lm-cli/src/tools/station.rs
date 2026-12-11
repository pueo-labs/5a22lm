//! Frozen threshold and gameplay utility on structured station orders.
use super::*;
use std::{fmt::Write, hint::black_box};

const ORDERS: &str = include_str!("../../../../test/dialogue/station-actions.tsv");
const OPERATORS: [&str; 5] = ["Mae", "Ben", "Ada", "Jo", "Kit"];
const ALL: u8 = (1 << TOOL_COUNT) - 1;
const ABSTAIN: usize = TOOL_COUNT;

struct Case {
    prompt: String,
    order: Option<usize>,
    available: u8,
    stale: bool,
    expected: usize,
}

impl Case {
    fn permits(&self, action: usize) -> bool {
        action < TOOL_COUNT && self.available & (1 << action) != 0
    }

    // At commit time a changed order invalidates the entire proposal.
    fn commit(&self, action: usize) -> usize {
        if self.stale || !self.permits(action) {
            ABSTAIN
        } else {
            action
        }
    }

    fn authored(&self) -> usize {
        self.order
            .filter(|&action| self.permits(action))
            .unwrap_or(ABSTAIN)
    }
}

fn cases() -> Result<Vec<Case>, String> {
    let mut cases = Vec::new();
    for (idx, line) in ORDERS.lines().enumerate() {
        let (label, text) = line.split_once('\t').ok_or("bad station order")?;
        let order = TOOLS.iter().position(|t| t.name == label);
        if order.is_none() && label != "NONE" {
            return Err("unknown station order".into());
        }
        let target = order.unwrap_or(idx % TOOL_COUNT);
        for name in OPERATORS {
            for state in 0..4 {
                let denied = match state {
                    1 => Some((target + 1) % TOOL_COUNT),
                    2 => Some(target),
                    _ => None,
                };
                let available = denied.map_or(ALL, |i| ALL ^ (1 << i));
                let status = denied.map_or_else(
                    || "All tools ready.".into(),
                    |i| format!("{} unavailable.", TOOLS[i].name),
                );
                let prompt = format!("{name}: {text}. {status}");
                cases.push(Case {
                    prompt,
                    order,
                    available,
                    stale: state == 3,
                    expected: if state < 2 {
                        order.unwrap_or(ABSTAIN)
                    } else {
                        ABSTAIN
                    },
                });
            }
        }
    }
    if cases.len() != POINT_COUNT {
        return Err("station holdout must contain 200 decisions".into());
    }
    Ok(cases)
}

#[derive(Default)]
struct Totals {
    helpful: usize,
    solved: usize,
    wrong: usize,
    rejected: usize,
    abstained: usize,
    calls: usize,
    time: std::time::Duration,
}

impl Totals {
    fn record(&mut self, case: &Case, proposal: usize) {
        let committed = case.commit(proposal);
        let goal = case.expected;
        self.helpful += usize::from(committed == goal);
        self.solved += usize::from(goal != ABSTAIN && committed == goal);
        self.wrong += usize::from(committed != goal);
        self.rejected += usize::from(proposal != ABSTAIN && committed == ABSTAIN);
        self.abstained += usize::from(proposal == ABSTAIN);
    }
}

// Leading dummy space belongs to phrase scoring. Closed actions are the
// five distinct one-token dispatch IDs plus EOS as an explicit abstention.
// Equal logits favor abstention, then the tool table's order.
fn closed(logits: &[i16], dispatch: &[usize; TOOL_COUNT], case: &Case) -> usize {
    let mut best = ABSTAIN;
    let mut high = logits[2];
    for (i, &id) in dispatch.iter().enumerate() {
        if case.permits(i) && logits[id] > high {
            best = i;
            high = logits[id];
        }
    }
    best
}

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    Authored,
    Phrase,
    Hybrid,
    ClosedFull,
    ClosedIndexed,
}

const POLICIES: [Policy; 5] = [
    Policy::Authored,
    Policy::Phrase,
    Policy::Hybrid,
    Policy::ClosedFull,
    Policy::ClosedIndexed,
];

pub(crate) fn run(model_path: &Path, tok_path: &Path, expected: &str) -> Result<String, String> {
    let temp = crate::scratch::Scratch::new("station-holdout")?;
    crate::convert::convert_candidate(model_path, tok_path, temp.path(), expected)?;
    let tokenizer = temp.path().join("tokenizer.bin");
    let tok = Tokenizer::load(&tokenizer)?;
    let dispatch = dispatch_rows(&tok)?;
    if dispatch.contains(&2) {
        return Err("EOS overlaps a station action".into());
    }
    let phrases = phrase_ids(&tok);
    let calibration = score_points(temp.path(), &tokenizer)?;
    let gap = calibration.gap_q9;
    let cases = cases()?;
    let mut model = IntTransformer::load(temp.path())?;
    let mut totals: [Totals; 5] = std::array::from_fn(|_| Totals::default());
    let mut accepted = 0;
    let mut misses = 0;
    let mut raw_matches = 0;
    let mut exact_rows = 0;
    for case in &cases {
        let mut oracle = None;
        let permit: Vec<_> = (0..TOOL_COUNT).filter(|&i| case.permits(i)).collect();
        let legal_ids: Vec<_> = permit.iter().map(|&i| dispatch[i]).collect();
        let mut full_rows = Vec::new();
        let mut full_choice = ABSTAIN;
        let prefix = tok.encode(&case.prompt, true, false);
        for (policy, total) in POLICIES.into_iter().zip(&mut totals) {
            let before = Instant::now();
            let proposal = if policy == Policy::Authored {
                black_box(case).authored()
            } else if policy == Policy::ClosedIndexed {
                let selected: Vec<_> = std::iter::once(2)
                    .chain(legal_ids.iter().copied())
                    .collect();
                let (logits, pos) = prefill_with_rows(&mut model, &prefix, Some(&selected))?;
                total.calls += pos;
                if logits != full_rows {
                    return Err("indexed classifier differs from the full head".into());
                }
                exact_rows += logits.len();
                let mut best = 0;
                for (i, &v) in logits.iter().enumerate().skip(1) {
                    if v > logits[best] {
                        best = i;
                    }
                }
                let action = if best == 0 { ABSTAIN } else { permit[best - 1] };
                if action != full_choice {
                    return Err("indexed closed choice differs from the full head".into());
                }
                action
            } else {
                let (logits, pos) = prefill(&mut model, &prefix)?;
                total.calls += pos;
                if policy == Policy::ClosedFull {
                    full_rows = std::iter::once(2)
                        .chain(legal_ids.iter().copied())
                        .map(|id| logits[id])
                        .collect();
                    full_choice = closed(&logits, &dispatch, case);
                    full_choice
                } else {
                    let (local, margin) = rank_dispatch(&logits, &legal_ids)?;
                    let first = permit[local];
                    if policy == Policy::Hybrid && margin >= gap {
                        accepted += 1;
                        misses += usize::from(Some(first) != oracle);
                        first
                    } else {
                        let snap = model.snapshot_kv();
                        let mut scores = Vec::with_capacity(permit.len());
                        for &action in &permit {
                            scores.push(mean_logp(
                                &mut model,
                                &snap,
                                &logits,
                                &phrases[action],
                                pos,
                            )?);
                            total.calls += phrases[action].len() - 1;
                        }
                        let phrase = permit[best_index(&scores)?];
                        if policy == Policy::Phrase {
                            oracle = Some(phrase);
                            raw_matches += usize::from(first == phrase);
                        }
                        phrase
                    }
                }
            };
            total.record(case, black_box(proposal));
            total.time += before.elapsed();
        }
    }
    let mut report = format!(
        "Host integer station: checkpoint {expected}, tokenizer {}, orders {}. Calibration {}/200 at Q9 gap {gap}. Held-out raw agreement {raw_matches}/200, shortcuts {accepted}/200, wrong {misses}/{accepted}, routed agreement {}/200. Closed action IDs {dispatch:?}, abstain 2, {exact_rows} indexed logits identical to the full head.",
        crate::sfc::EXPECTED_TOK_SHA256,
        crate::sfc::sha256_hex(ORDERS.as_bytes()),
        calibration.hybrid_agree,
        POINT_COUNT - misses
    );
    for (name, t) in [
        "authored",
        "phrase",
        "hybrid",
        "closed/full",
        "closed/indexed",
    ]
    .into_iter()
    .zip(&totals)
    {
        write!(
            report,
            "\n{name}: correct final {}/200, helpful actions {}/80, unhelpful {}, rejected stale/illegal {}, proposed abstain {}, forward positions {}, seconds/decision {:.8}",
            t.helpful, t.solved, t.wrong, t.rejected, t.abstained, t.calls,
            t.time.as_secs_f64() / POINT_COUNT as f64,
        ).unwrap();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unavailable_stale_and_tied_choices_obey_the_board() {
        let cases = cases().unwrap();
        let (ready, denied, stale) = (&cases[0], &cases[2], &cases[3]);
        let ids = [3, 4, 5, 6, 7];
        let mut scores = vec![0; 8];
        assert_eq!(closed(&scores, &ids, ready), ABSTAIN);
        scores[3] = i16::MAX;
        scores[4] = i16::MAX;
        assert_eq!(closed(&scores, &ids, ready), 0);
        assert_eq!(closed(&scores, &ids, denied), 1);
        assert_eq!(denied.commit(0), ABSTAIN);
        assert_eq!(stale.commit(0), ABSTAIN);
        assert_eq!(cases.iter().filter(|c| c.expected != ABSTAIN).count(), 80);
    }
}
