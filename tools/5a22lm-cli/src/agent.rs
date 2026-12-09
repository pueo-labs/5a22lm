//! Bounded tool loop on the lineage context budget.
//!
//! A step reads a gap and two tool indexes. A gap of at least half a nat keeps
//! the first-token tool. A smaller gap keeps the phrase tool. The observation
//! is appended as a turn. The done tool stops the loop. An observation that
//! cannot fit beside the prefix and the state card stops without that turn.
//! Older turns drop first, which is the same rule as `context::assemble`.
//! This is the host reference for the cartridge loop. It is not a console trace.

use crate::context;
use crate::tools::{DONE_TOOL, HALF_NAT_Q9, TOOL_COUNT};

pub const BUDGET: usize = 256;
pub const STEP_CAP: usize = 4;
/// The assistant benchmark runs the same script this many times.
/// The rounds must agree. Three is enough to catch a leak between runs.
pub const ROUNDS: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Done,
    ContextFull,
    StepCap,
}

#[derive(Clone)]
pub struct Proposal {
    pub gap: i32,
    pub first: usize,
    pub phrase: usize,
    pub observation: Vec<usize>,
}

pub struct Taken {
    pub tool: usize,
    pub gap: i32,
    pub by_phrase: bool,
    pub len: usize,
}

pub struct Trace {
    pub steps: Vec<Taken>,
    pub stop: Stop,
    pub tokens: Vec<usize>,
}

pub fn choose(gap: i32, first: usize, phrase: usize) -> Result<(usize, bool), String> {
    if first >= TOOL_COUNT || phrase >= TOOL_COUNT {
        return Err(format!("tool index is outside 0..{TOOL_COUNT}"));
    }
    if gap >= HALF_NAT_Q9 {
        Ok((first, false))
    } else {
        Ok((phrase, true))
    }
}

/// Walk proposals until the done tool, a context miss, or the step cap.
pub fn run(
    prefix: &[usize],
    card: &[usize],
    proposals: &[Proposal],
    budget: usize,
    cap: usize,
) -> Result<Trace, String> {
    if prefix.len().saturating_add(card.len()) > budget {
        return Err("prefix plus card exceeds the budget".to_string());
    }
    if cap == 0 {
        return Err("step cap is 0".to_string());
    }
    let mut turns: Vec<Vec<usize>> = Vec::new();
    let mut steps = Vec::new();
    for proposal in proposals {
        if steps.len() == cap {
            return Ok(Trace {
                steps,
                stop: Stop::StepCap,
                tokens: assemble(prefix, card, &turns, budget)?,
            });
        }
        let (tool, by_phrase) = choose(proposal.gap, proposal.first, proposal.phrase)?;
        if proposal.observation.is_empty() || proposal.observation.len() > crate::tools::OBSERVATION_CAP
        {
            return Err(format!(
                "observation length {} is outside 1 to {}",
                proposal.observation.len(),
                crate::tools::OBSERVATION_CAP
            ));
        }
        let room = budget - prefix.len() - card.len();
        if proposal.observation.len() > room {
            return Ok(Trace {
                steps,
                stop: Stop::ContextFull,
                tokens: assemble(prefix, card, &turns, budget)?,
            });
        }
        turns.push(proposal.observation.clone());
        let tokens = assemble(prefix, card, &turns, budget)?;
        steps.push(Taken {
            tool,
            gap: proposal.gap,
            by_phrase,
            len: tokens.len(),
        });
        if tool == DONE_TOOL {
            return Ok(Trace {
                steps,
                stop: Stop::Done,
                tokens,
            });
        }
    }
    Ok(Trace {
        steps,
        stop: Stop::StepCap,
        tokens: assemble(prefix, card, &turns, budget)?,
    })
}

fn assemble(
    prefix: &[usize],
    card: &[usize],
    turns: &[Vec<usize>],
    budget: usize,
) -> Result<Vec<usize>, String> {
    let refs: Vec<&[usize]> = turns.iter().map(Vec::as_slice).collect();
    context::assemble(prefix, card, &refs, budget)
}

/// CRC-16/CCITT of the token ids, low byte first, init `0xFFFF`.
/// The cartridge benchmark stores this beside the tool and the length.
pub fn token_crc(tokens: &[usize]) -> Result<u16, String> {
    let mut crc = 0xFFFF_u16;
    for &id in tokens {
        let id = u16::try_from(id).map_err(|_| format!("token id {id} does not fit in u16"))?;
        crc = crate::ref_model::crc16_update_token(crc, id);
    }
    Ok(crc)
}

/// Every round must stop the same way, choose the same tools, and keep the same tokens.
pub fn require_same(rounds: &[Trace]) -> Result<(), String> {
    if rounds.len() < 2 {
        return Err("a benchmark needs at least two rounds".to_string());
    }
    let first = &rounds[0];
    for (i, round) in rounds.iter().enumerate().skip(1) {
        if round.stop != first.stop
            || round.tokens != first.tokens
            || round.steps.len() != first.steps.len()
        {
            return Err(format!("round {i} diverged from round 0"));
        }
        for (n, (a, b)) in first.steps.iter().zip(round.steps.iter()).enumerate() {
            if a.tool != b.tool || a.gap != b.gap || a.by_phrase != b.by_phrase || a.len != b.len {
                return Err(format!("round {i} step {n} diverged"));
            }
        }
    }
    Ok(())
}

pub fn check() -> Result<String, String> {
    let prefix = vec![1, 2, 3];
    let card = vec![9];
    let wide = Proposal {
        gap: HALF_NAT_Q9,
        first: 0,
        phrase: 1,
        observation: vec![10],
    };
    let narrow = Proposal {
        gap: HALF_NAT_Q9 - 1,
        first: 0,
        phrase: 2,
        observation: vec![11, 12],
    };
    let done = Proposal {
        gap: HALF_NAT_Q9 + 10,
        first: DONE_TOOL,
        phrase: 0,
        observation: vec![13],
    };
    let ignored = Proposal {
        gap: HALF_NAT_Q9,
        first: 1,
        phrase: 1,
        observation: vec![14],
    };
    let mut rounds = Vec::with_capacity(ROUNDS);
    for _ in 0..ROUNDS {
        rounds.push(run(
            &prefix,
            &card,
            &[wide.clone(), narrow.clone(), done.clone(), ignored.clone()],
            BUDGET,
            STEP_CAP,
        )?);
    }
    require_same(&rounds)?;
    let trace = &rounds[0];
    let crc = token_crc(&trace.tokens)?;
    if trace.stop != Stop::Done || trace.steps.len() != 3 {
        return Err(format!(
            "done stop took {} steps ({:?})",
            trace.steps.len(),
            trace.stop
        ));
    }
    if trace.steps[0].tool != 0 || trace.steps[0].by_phrase || trace.steps[0].gap != HALF_NAT_Q9 {
        return Err("a half-nat gap did not keep the first token".to_string());
    }
    if trace.steps[0].len != prefix.len() + card.len() + 1 {
        return Err("the first step did not count its token".to_string());
    }
    if trace.steps[1].tool != 2 || !trace.steps[1].by_phrase {
        return Err("a narrow gap did not keep the phrase".to_string());
    }
    if trace.steps[2].tool != DONE_TOOL {
        return Err("the loop did not stop on the done tool".to_string());
    }
    if trace.tokens != [1, 2, 3, 9, 10, 11, 12, 13] {
        return Err("the trace dropped a turn that still fit".to_string());
    }
    let capped = run(&prefix, &card, &[wide.clone(), narrow.clone()], BUDGET, 1)?;
    if capped.stop != Stop::StepCap || capped.steps.len() != 1 {
        return Err("step cap did not stop after one step".to_string());
    }
    let fat = Proposal {
        gap: HALF_NAT_Q9,
        first: 0,
        phrase: 0,
        observation: vec![7; 6],
    };
    let full = run(&[1], &[], &[fat], 4, STEP_CAP)?;
    if full.stop != Stop::ContextFull || !full.steps.is_empty() {
        return Err("an observation past the room was appended".to_string());
    }
    if full.tokens != [1] {
        return Err("context full did not keep the prefix".to_string());
    }
    Ok(format!(
        "agent-check: budget {BUDGET}, step cap {STEP_CAP}, {} tools, {ROUNDS} rounds. A gap of {HALF_NAT_Q9} keeps the first token. A smaller gap keeps the phrase. The done tool stops the loop. An observation that cannot sit beside the prefix and the card is not appended. The rounds agree. Token CRC-16 is {crc:04X}. This is not a cartridge trace. MODEL ON versus MODEL OFF is not in this check.",
        TOOL_COUNT
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loop_stops_on_done_and_on_the_budget() {
        let detail = check().expect("agent rule");
        assert!(detail.contains("256"));
        assert!(detail.contains("3 rounds"));
        assert!(detail.contains("not a cartridge trace"));
    }

    #[test]
    fn a_second_round_that_differs_is_rejected() {
        let prefix = vec![1];
        let card = vec![2];
        let keep = Proposal {
            gap: HALF_NAT_Q9,
            first: 0,
            phrase: 1,
            observation: vec![3],
        };
        let flip = Proposal {
            gap: HALF_NAT_Q9,
            first: 1,
            phrase: 1,
            observation: vec![3],
        };
        let first = run(&prefix, &card, &[keep], BUDGET, STEP_CAP).expect("round");
        let second = run(&prefix, &card, &[flip], BUDGET, STEP_CAP).expect("round");
        let err = require_same(&[first, second]).expect_err("diverged");
        assert!(err.contains("diverged"));
    }
}
