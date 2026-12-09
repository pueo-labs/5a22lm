//! Assemble the model-free tool loop and run it on the small 65816 core.
//!
//! The ROM script is the only copy of the cases. This module parses that
//! script and calls `agent::run`. The core's records must match, including a
//! planted round that changes one token. The model is not in the ROM. The
//! core's bus clocks are not read and are not a console time.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::agent::{self, Proposal, Stop, Trace};
use crate::cpu::{Cpu, RunOptions};
use crate::sfc;

const MARKER: &[u8] = b"5A22LM-AGENTLOOP\0";
const STRIDE: usize = 96;
const REC0: usize = 0x0400;
const HV_TAIL: usize = 0x07B8;
const HV_ZERO: usize = 0x07C0;
const HV_PRE: usize = 0x07D0;
const HV_STEP0: usize = 0x07E0;
const HV_AT: usize = 0x07F0;
const MAX_TOKENS: usize = 32;

const LATCH_TAIL: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xB8, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xB9, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xBA, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xBB, 0x07,
];
const LATCH_FILL: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xBC, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xBD, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xBE, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xBF, 0x07,
];
const LATCH_ZERO: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xC0, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xC1, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xC2, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xC3, 0x07,
];
const LATCH_LOAD: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xC4, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xC5, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xC6, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xC7, 0x07,
];
const LATCH_PRE: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xD0, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xD1, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xD2, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xD3, 0x07,
];
const LATCH_APP: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xD4, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xD5, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xD6, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xD7, 0x07,
];
const LATCH_ASM: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xD8, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xD9, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xDA, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xDB, 0x07,
];
const LATCH_STEP0: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xE0, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xE1, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xE2, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xE3, 0x07,
];
const LATCH_STEP1: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xE4, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xE5, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xE6, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xE7, 0x07,
];
const LATCH_BODY: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xE8, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xE9, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xEA, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xEB, 0x07,
];
const LATCH_BODY_END: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xEC, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xED, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xEE, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xEF, 0x07,
];
const LATCH_OPEN: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xF0, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xF1, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xF2, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xF3, 0x07,
];
const LATCH_CLOSE: &[u8] = &[
    0xAD, 0x37, 0x21, 0xAD, 0x3C, 0x21, 0x8D, 0xF4, 0x07, 0xAD, 0x3C, 0x21, 0x8D, 0xF5, 0x07, 0xAD,
    0x3D, 0x21, 0x8D, 0xF6, 0x07, 0xAD, 0x3D, 0x21, 0x8D, 0xF7, 0x07,
];
const MAX_STEPS: usize = 4;

struct Case {
    budget: usize,
    cap: usize,
    rounds: usize,
    diverge: bool,
    prefix: Vec<usize>,
    card: Vec<usize>,
    props: Vec<Proposal>,
}

struct StepRec {
    tool: usize,
    by_phrase: bool,
    gap: i32,
    len: usize,
}

struct Rec {
    status: u8,
    stop: u8,
    nsteps: usize,
    pad: u8,
    tok_len: usize,
    crc: u16,
    steps: Vec<StepRec>,
    tokens: Vec<usize>,
    raw: [u8; STRIDE],
}

pub fn check(repo: &Path) -> Result<String, String> {
    let rom = linked_rom(repo)?;
    sfc::inspect(&rom)?;
    let cpu = Cpu::run(
        &rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    let cases = parse_script(&rom)?;
    if cases.len() != 8 {
        return Err(format!("agent loop script has {} cases, expected 8", cases.len()));
    }
    let end = REC0 + cases.len() * STRIDE;
    if cpu.wram.get(end).copied().unwrap_or(1) != 0 || cpu.wram.get(end + 1).copied().unwrap_or(1) != 0
    {
        return Err("agent loop wrote a record past the script".to_string());
    }
    let mut agree_crc = 0_u16;
    for (i, case) in cases.iter().enumerate() {
        let rec = read_rec(&cpu.wram, i)?;
        expect_known(i, &rec)?;
        let want = reference(case)?;
        match want {
            Want::Fault => {
                if rec.status != 2 || rec.raw[1..].iter().any(|b| *b != 0) {
                    return Err(format!("case {i}: a rejected script did not stay a zero fault record"));
                }
            }
            Want::Trace { status, trace } => {
                if rec.status != status {
                    return Err(format!(
                        "case {i}: status {} , reference {status}",
                        rec.status
                    ));
                }
                compare_trace(i, &rec, &trace)?;
                if i == 0 {
                    agree_crc = rec.crc;
                }
            }
        }
    }
    expect_latch_program(&rom)?;
    if cpu.wram[HV_TAIL..HV_TAIL + 8] != [0; 8] {
        return Err(format!(
            "agent loop H/V bytes at $07B8 are {:02X?}. This core reads $2137, $213C, and $213D as 0.",
            &cpu.wram[HV_TAIL..HV_TAIL + 8]
        ));
    }
    if cpu.wram[HV_ZERO..HV_ZERO + 8] != [0; 8] {
        return Err(format!(
            "agent loop H/V bytes at $07C0 are {:02X?}. This core reads $2137, $213C, and $213D as 0.",
            &cpu.wram[HV_ZERO..HV_ZERO + 8]
        ));
    }
    if cpu.wram[HV_PRE..HV_PRE + 12] != [0; 12] {
        return Err(format!(
            "agent loop H/V bytes at $07D0 are {:02X?}. This core reads $2137, $213C, and $213D as 0.",
            &cpu.wram[HV_PRE..HV_PRE + 12]
        ));
    }
    if cpu.wram[HV_STEP0..HV_AT + 8] != [0; 24] {
        return Err(format!(
            "agent loop H/V bytes at $07E0 are {:02X?}. This core reads $2137, $213C, and $213D as 0.",
            &cpu.wram[HV_STEP0..HV_AT + 8]
        ));
    }
    Ok(format!(
        "agent-loop: 8 scripted cases on the 65816. The fixed script agrees across 3 rounds. Token CRC-16 is {agree_crc:04X}. A gap of 256 keeps the first token. A smaller gap keeps the phrase. A negative gap keeps the phrase. The step cap stops after one step. An observation that does not fit beside the prefix and the card is not appended. A turn that crosses the room keeps its tail. A newer turn that fills the room drops the older turn. A second round that changes a token is marked diverged. An empty observation is a fault. This is a cartridge trace of the script. It is not a model trace. It is not a console time. The pad screen is not in this run. The cartridge strobes $2137 and stores $213C and $213D around the first round of the first case. The inner pair brackets the round procedure. The first step is split into the preamble, the append, the assemble, and the note. The preamble is split into the clear, the load, and the choice. The clear is split into the opening latch, the 48-word zero, and the init. Step marks split its first two steps. The outer pair includes the calls around it. This core reads those registers as 0, so the stored bytes are not a latch and not a console time. That round is not the five-station model round."
    ))
}

fn expect_latch_program(rom: &[u8]) -> Result<(), String> {
    if !rom.windows(LATCH_TAIL.len()).any(|window| window == LATCH_TAIL) {
        return Err("agent loop ROM is missing the $2137 bookend at $07B8".to_string());
    }
    if !rom.windows(LATCH_FILL.len()).any(|window| window == LATCH_FILL) {
        return Err("agent loop ROM is missing the $2137 bookend at $07BC".to_string());
    }
    if !rom.windows(LATCH_ZERO.len()).any(|window| window == LATCH_ZERO) {
        return Err("agent loop ROM is missing the $2137 bookend at $07C0".to_string());
    }
    if !rom.windows(LATCH_LOAD.len()).any(|window| window == LATCH_LOAD) {
        return Err("agent loop ROM is missing the $2137 bookend at $07C4".to_string());
    }
    if !rom.windows(LATCH_PRE.len()).any(|window| window == LATCH_PRE) {
        return Err("agent loop ROM is missing the $2137 bookend at $07D0".to_string());
    }
    if !rom.windows(LATCH_APP.len()).any(|window| window == LATCH_APP) {
        return Err("agent loop ROM is missing the $2137 bookend at $07D4".to_string());
    }
    if !rom.windows(LATCH_ASM.len()).any(|window| window == LATCH_ASM) {
        return Err("agent loop ROM is missing the $2137 bookend at $07D8".to_string());
    }
    if !rom.windows(LATCH_STEP0.len()).any(|window| window == LATCH_STEP0) {
        return Err("agent loop ROM is missing the $2137 bookend at $07E0".to_string());
    }
    if !rom.windows(LATCH_STEP1.len()).any(|window| window == LATCH_STEP1) {
        return Err("agent loop ROM is missing the $2137 bookend at $07E4".to_string());
    }
    if !rom.windows(LATCH_BODY.len()).any(|window| window == LATCH_BODY) {
        return Err("agent loop ROM is missing the $2137 bookend at $07E8".to_string());
    }
    if !rom.windows(LATCH_BODY_END.len()).any(|window| window == LATCH_BODY_END) {
        return Err("agent loop ROM is missing the $2137 bookend at $07EC".to_string());
    }
    if !rom.windows(LATCH_OPEN.len()).any(|window| window == LATCH_OPEN) {
        return Err("agent loop ROM is missing the $2137 bookend at $07F0".to_string());
    }
    if !rom.windows(LATCH_CLOSE.len()).any(|window| window == LATCH_CLOSE) {
        return Err("agent loop ROM is missing the $2137 bookend at $07F4".to_string());
    }
    Ok(())
}

enum Want {
    Fault,
    Trace { status: u8, trace: Trace },
}

fn reference(case: &Case) -> Result<Want, String> {
    if case.cap == 0 || case.cap > MAX_STEPS || case.rounds == 0 || case.rounds > 3 {
        return Ok(Want::Fault);
    }
    let mut traces = Vec::new();
    for round in 0..case.rounds {
        let mut props = case.props.clone();
        if case.diverge && round > 0 {
            let Some(token) = props.first_mut().and_then(|p| p.observation.first_mut()) else {
                return Ok(Want::Fault);
            };
            *token = token.saturating_add(1);
        }
        match agent::run(&case.prefix, &case.card, &props, case.budget, case.cap) {
            Ok(trace) => traces.push(trace),
            Err(_) => return Ok(Want::Fault),
        }
    }
    if traces.iter().any(|t| t.tokens.len() > MAX_TOKENS || t.steps.len() > MAX_STEPS) {
        return Ok(Want::Fault);
    }
    let status = if traces.len() >= 2 && agent::require_same(&traces).is_err() {
        1
    } else {
        0
    };
    Ok(Want::Trace {
        status,
        trace: traces.remove(0),
    })
}

fn compare_trace(index: usize, rec: &Rec, trace: &Trace) -> Result<(), String> {
    let stop = match trace.stop {
        Stop::Done => 0,
        Stop::ContextFull => 1,
        Stop::StepCap => 2,
    };
    if rec.stop != stop {
        return Err(format!("case {index}: stop {} , reference {stop}", rec.stop));
    }
    if rec.nsteps != trace.steps.len() || rec.pad != 0 {
        return Err(format!(
            "case {index}: steps {} pad {}",
            rec.nsteps, rec.pad
        ));
    }
    if rec.tokens.len() != trace.tokens.len() || rec.tokens != trace.tokens {
        return Err(format!(
            "case {index}: tokens {:?} , reference {:?}",
            rec.tokens, trace.tokens
        ));
    }
    let crc = agent::token_crc(&trace.tokens)?;
    if rec.crc != crc {
        return Err(format!("case {index}: CRC {rec_crc:04X} , reference {crc:04X}", rec_crc = rec.crc));
    }
    if rec.steps.len() != trace.steps.len() {
        return Err(format!("case {index}: step record length"));
    }
    for (n, (got, want)) in rec.steps.iter().zip(trace.steps.iter()).enumerate() {
        if got.tool != want.tool
            || got.by_phrase != want.by_phrase
            || got.gap != want.gap
            || got.len != want.len
        {
            return Err(format!("case {index} step {n} does not match the reference"));
        }
    }
    let step_end = 8 + rec.nsteps * 6;
    if rec.raw[step_end..32].iter().any(|b| *b != 0) {
        return Err(format!("case {index}: unused step bytes are not zero"));
    }
    let tok_end = 32 + rec.tok_len * 2;
    if rec.raw[tok_end..].iter().any(|b| *b != 0) {
        return Err(format!("case {index}: unused token bytes are not zero"));
    }
    Ok(())
}

fn expect_known(index: usize, rec: &Rec) -> Result<(), String> {
    let (status, stop, tokens, tools, phrases): (u8, u8, &[usize], &[usize], &[u8]) = match index {
        0 => (0, 0, &[1, 2, 3, 9, 10, 11, 12, 13], &[0, 2, 4], &[0, 1, 0]),
        1 => (0, 2, &[1, 2, 3, 9, 10], &[0], &[0]),
        2 => (0, 1, &[1], &[], &[]),
        3 => (1, 0, &[1, 2, 3], &[4], &[0]),
        4 => (0, 0, &[1, 2, 3, 12, 13, 20, 21, 22], &[0, 4], &[0, 0]),
        5 => (0, 0, &[1, 2, 3, 20, 21, 22, 23, 24], &[0, 4], &[0, 0]),
        6 => (0, 0, &[1, 5], &[4], &[1]),
        7 => {
            if rec.status != 2 || rec.raw[1..].iter().any(|b| *b != 0) {
                return Err("empty observation was not a zero fault record".to_string());
            }
            return Ok(());
        }
        _ => return Err(format!("no known shape for case {index}")),
    };
    if rec.status != status || rec.stop != stop || rec.tokens != tokens {
        return Err(format!(
            "case {index}: status {} stop {} tokens {:?}, known status {status} stop {stop} tokens {tokens:?}",
            rec.status, rec.stop, rec.tokens
        ));
    }
    if rec.steps.len() != tools.len() {
        return Err(format!("case {index}: tool count {}", rec.steps.len()));
    }
    for (n, step) in rec.steps.iter().enumerate() {
        let phrase = phrases[n] != 0;
        if step.tool != tools[n] || step.by_phrase != phrase {
            return Err(format!("case {index} step {n}: tool {} phrase {}", step.tool, step.by_phrase));
        }
    }
    Ok(())
}

fn read_rec(wram: &[u8], index: usize) -> Result<Rec, String> {
    let at = REC0 + index * STRIDE;
    let raw_slice = wram.get(at..at + STRIDE).ok_or("agent loop record is outside WRAM")?;
    let mut raw = [0_u8; STRIDE];
    raw.copy_from_slice(raw_slice);
    let nsteps = usize::from(raw[2]);
    if nsteps > MAX_STEPS {
        return Err(format!("case {index}: step count {nsteps} is above {MAX_STEPS}"));
    }
    let tok_len = usize::from(u16::from_le_bytes([raw[4], raw[5]]));
    if tok_len > MAX_TOKENS {
        return Err(format!("case {index}: token count {tok_len} is above {MAX_TOKENS}"));
    }
    let mut steps = Vec::with_capacity(nsteps);
    for n in 0..nsteps {
        let o = 8 + n * 6;
        steps.push(StepRec {
            tool: usize::from(raw[o]),
            by_phrase: raw[o + 1] != 0,
            gap: i32::from(i16::from_le_bytes([raw[o + 2], raw[o + 3]])),
            len: usize::from(u16::from_le_bytes([raw[o + 4], raw[o + 5]])),
        });
    }
    let mut tokens = Vec::with_capacity(tok_len);
    for n in 0..tok_len {
        let o = 32 + n * 2;
        tokens.push(usize::from(u16::from_le_bytes([raw[o], raw[o + 1]])));
    }
    Ok(Rec {
        status: raw[0],
        stop: raw[1],
        nsteps,
        pad: raw[3],
        tok_len,
        crc: u16::from_le_bytes([raw[6], raw[7]]),
        steps,
        tokens,
        raw,
    })
}

fn parse_script(rom: &[u8]) -> Result<Vec<Case>, String> {
    let hits = rom.windows(MARKER.len()).filter(|w| *w == MARKER).count();
    if hits != 1 {
        return Err(format!("agent loop marker appears {hits} times"));
    }
    let at = rom.windows(MARKER.len()).position(|w| w == MARKER).ok_or("agent loop marker missing")?;
    let mut rest = &rom[at + MARKER.len()..];
    let n = usize::from(take(&mut rest)?);
    let mut cases = Vec::with_capacity(n);
    for _ in 0..n {
        cases.push(parse_case(&mut rest)?);
    }
    Ok(cases)
}

fn parse_case(rest: &mut &[u8]) -> Result<Case, String> {
    let budget = usize::from(take16(rest)?);
    let cap = usize::from(take(rest)?);
    let rounds = usize::from(take(rest)?);
    let diverge = take(rest)? != 0;
    let plen = usize::from(take(rest)?);
    let clen = usize::from(take(rest)?);
    let nprop = usize::from(take(rest)?);
    if plen > 16 || clen > 16 || nprop > 8 {
        return Err("agent loop case is outside the bench limits".to_string());
    }
    let mut prefix = Vec::with_capacity(plen);
    for _ in 0..plen {
        prefix.push(usize::from(take16(rest)?));
    }
    let mut card = Vec::with_capacity(clen);
    for _ in 0..clen {
        card.push(usize::from(take16(rest)?));
    }
    let mut props = Vec::with_capacity(nprop);
    for _ in 0..nprop {
        let gap = i32::from(take_i16(rest)?);
        let first = usize::from(take(rest)?);
        let phrase = usize::from(take(rest)?);
        let olen = usize::from(take(rest)?);
        if olen > 6 {
            return Err("agent loop observation is outside the bench limit".to_string());
        }
        let mut observation = Vec::with_capacity(olen);
        for _ in 0..olen {
            observation.push(usize::from(take16(rest)?));
        }
        props.push(Proposal {
            gap,
            first,
            phrase,
            observation,
        });
    }
    Ok(Case {
        budget,
        cap,
        rounds,
        diverge,
        prefix,
        card,
        props,
    })
}

pub fn linked_rom(repo: &Path) -> Result<Vec<u8>, String> {
    let ca65 = crate::audit::find_tool("ca65")?;
    let ld65 = crate::audit::find_tool("ld65")?;
    let scratch = std::env::temp_dir().join(format!("a22lm-agent-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| format!("scratch dir: {e}"))?;
    let src = repo.join("src/bench_agent.s");
    let obj = scratch.join("bench_agent.o");
    let linked = scratch.join("bench.sfc");
    let src_s = src.to_str().ok_or("source path is not UTF-8")?;
    let obj_s = obj.to_str().ok_or("object path is not UTF-8")?;
    let cfg_s = repo
        .join("cfg/lorom32.cfg")
        .to_str()
        .ok_or("cfg path is not UTF-8")?
        .to_string();
    let inc = repo.join("src");
    let inc_s = inc.to_str().ok_or("src path is not UTF-8")?;
    run_tool(&ca65, &["--cpu", "65816", "-I", inc_s, "-o", obj_s, src_s])?;
    let link_s = linked.to_str().ok_or("link path is not UTF-8")?;
    run_tool(&ld65, &["-C", &cfg_s, "-o", link_s, obj_s])?;
    let mut rom = fs::read(&linked).map_err(|e| format!("read linked bench: {e}"))?;
    let _ = fs::remove_dir_all(&scratch);
    if !rom.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err("linked bench ROM is missing the 5A22LM-AGENTLOOP marker".to_string());
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    Ok(rom)
}

fn run_tool(bin: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(bin)
        .args(args)
        .output()
        .map_err(|e| format!("spawn {}: {e}", bin.display()))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    Err(format!("{} failed:\n{stdout}{err}", bin.display()))
}

fn take(rest: &mut &[u8]) -> Result<u8, String> {
    if rest.is_empty() {
        return Err("agent loop script truncated".to_string());
    }
    let b = rest[0];
    *rest = &rest[1..];
    Ok(b)
}

fn take16(rest: &mut &[u8]) -> Result<u16, String> {
    let lo = take(rest)?;
    let hi = take(rest)?;
    Ok(u16::from_le_bytes([lo, hi]))
}

fn take_i16(rest: &mut &[u8]) -> Result<i16, String> {
    let lo = take(rest)?;
    let hi = take(rest)?;
    Ok(i16::from_le_bytes([lo, hi]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rombuild::repo_root_from_manifest;

    #[test]
    fn scripted_loop_matches_the_integer_reference() {
        let repo = repo_root_from_manifest();
        let msg = check(&repo).expect("agent loop");
        assert!(msg.contains("8 scripted cases"), "{msg}");
        assert!(msg.contains("cartridge trace of the script"), "{msg}");
        assert!(msg.contains("not a model trace"), "{msg}");
        assert!(msg.contains("not a console time"), "{msg}");
        assert!(msg.contains("pad screen is not in this run"), "{msg}");
        assert!(msg.contains("first round of the first case"), "{msg}");
        assert!(msg.contains("inner pair brackets the round procedure"), "{msg}");
        assert!(msg.contains("split into the preamble, the append, the assemble, and the note"), "{msg}");
        assert!(msg.contains("split into the clear, the load, and the choice"), "{msg}");
        assert!(msg.contains("split into the opening latch, the 48-word zero, and the init"), "{msg}");
        assert!(msg.contains("Step marks split its first two steps"), "{msg}");
        assert!(msg.contains("outer pair includes the calls"), "{msg}");
        assert!(msg.contains("stored bytes are not a latch"), "{msg}");
        assert!(msg.contains("not the five-station model round"), "{msg}");
        assert!(!msg.contains("master clocks"), "{msg}");
    }
}
