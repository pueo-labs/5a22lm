//! Assemble the attention bench and check it against the integer reference.
//!
//! The length-8 dot uses the textbook PPU form. That is not a choice of the
//! packed-ROM kernel. One head is walked at positions 1, 50, and 255. The
//! bytes come from the same LFSR on both sides. Clock totals are the host
//! bus model, not a seconds-per-token figure.

use crate::macbench::run_tool;
use std::fs;
use std::path::Path;

use crate::convert;
use crate::cpu::{Cpu, RunOptions};
use crate::ref_model::{HeadIn, attend_head, lfsr16_next, qk_score_q6};
use crate::sfc;

const MARKER: &[u8] = b"5A22LM-ATTN\0";
const RESULT: usize = 0x1200;
/// 128 KiB WRAM minus the 16 KiB reserve in math.md section 3.
const WRAM_BUDGET: usize = 114_688;
const PACKED_BYTES: usize = 340;
const WORD_BYTES: usize = 660;

pub fn check(repo: &Path) -> Result<String, String> {
    let luts = convert::build_luts();
    let rom = link_bench(repo, &luts)?;
    sfc::inspect(&rom)?;
    let cpu = Cpu::run(
        &rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    if cpu.wram[0x0010] != 1 {
        return Err(format!(
            "attn bench did not finish (fault {})",
            cpu.wram[0x0011]
        ));
    }
    if cpu.wram[0x0011] != 0 {
        return Err("attn bench set the fault flag".to_string());
    }
    let exp = exp_table(&luts);
    let n = check_results(&cpu.wram, &exp)?;
    let controls = mix_image(rom)?;
    let control_cpu = Cpu::run(
        &controls,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    prove_mix(&controls, &control_cpu.wram)?;
    let packed_pos = WRAM_BUDGET / PACKED_BYTES;
    let word_pos = WRAM_BUDGET / WORD_BYTES;
    if packed_pos < 256 || word_pos >= 256 {
        return Err(format!(
            "KV budget changed: packed {packed_pos}, words {word_pos}"
        ));
    }
    Ok(format!(
        "attn-check: {n} kernel results match the integer reference on the 65816 core (textbook qk, one head at positions 1, 50, and 255, SlowROM {} host clocks, bus model only). Separate 256-key width and exponent controls match. Packed int8 holds {packed_pos} positions in the 112 KiB budget. Word KV holds {word_pos} and is not chosen",
        cpu.clocks
    ))
}

fn exp_table(luts: &[u8]) -> Vec<u16> {
    let start = 2048;
    (0..768)
        .map(|i| u16::from_le_bytes([luts[start + 2 * i], luts[start + 2 * i + 1]]))
        .collect()
}

pub(crate) fn linked_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo, &convert::build_luts())
}

/// Word count at `$1200` once this WRAM matches `attend_head`.
pub(crate) fn prove(_rom: &[u8], wram: &[u8]) -> Result<usize, String> {
    let luts = convert::build_luts();
    check_results(wram, &exp_table(&luts))
}

fn link_bench(repo: &Path, luts: &[u8]) -> Result<Vec<u8>, String> {
    let ca65 = crate::audit::find_tool("ca65")?;
    let ld65 = crate::audit::find_tool("ld65")?;
    let temp = crate::scratch::Scratch::new("attn")?;
    let scratch = temp.path();
    fs::write(scratch.join("luts.bin"), luts).map_err(|e| format!("write luts: {e}"))?;
    fs::write(
        scratch.join("attn_luts.inc"),
        "luts:\n.incbin \"luts.bin\"\n",
    )
    .map_err(|e| format!("write lut include: {e}"))?;
    let src = repo.join("src/bench_attn.s");
    let obj = scratch.join("bench_attn.o");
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
    let scratch_s = scratch.to_str().ok_or("scratch path is not UTF-8")?;
    run_tool(
        &ca65,
        &[
            "--cpu", "65816", "-I", scratch_s, "-I", inc_s, "-o", obj_s, src_s,
        ],
    )?;
    let link_s = linked.to_str().ok_or("link path is not UTF-8")?;
    run_tool(&ld65, &["-C", &cfg_s, "-o", link_s, obj_s])?;
    let mut rom = fs::read(&linked).map_err(|e| format!("read linked bench: {e}"))?;
    if !rom.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err("linked bench ROM is missing the 5A22LM-ATTN marker".to_string());
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    Ok(rom)
}

fn word(wram: &[u8], off: usize) -> Result<u16, String> {
    let lo = *wram.get(off).ok_or("attn result is outside WRAM")?;
    let hi = *wram.get(off + 1).ok_or("attn result is outside WRAM")?;
    Ok(u16::from_le_bytes([lo, hi]))
}

fn check_results(wram: &[u8], exp: &[u16]) -> Result<usize, String> {
    let mut expect = Vec::new();
    expect.extend(fixed_row(&[127; 8], &[127; 8]));
    let mut q = [0_i8; 8];
    let mut k = [0_i8; 8];
    q[0] = 1;
    k[0] = 1;
    expect.extend(fixed_row(&q, &k));
    for pos in [1_usize, 50, 255] {
        let head = synth_head(pos);
        let out = attend_head(
            &HeadIn {
                q: &head.q,
                mq: head.mq,
                eq: head.eq,
                keys: &head.keys,
                mk: &head.mk,
                ek: &head.ek,
                vals: &head.vals,
                mv: &head.mv,
                ev: &head.ev,
            },
            exp,
        );
        for lane in out {
            expect.push(lane as u16);
        }
    }
    for (i, want) in expect.iter().enumerate() {
        let got = word(wram, RESULT + 2 * i)?;
        if got != *want {
            return Err(format!(
                "attn result {i}: core ${got:04X}, reference ${want:04X}"
            ));
        }
    }
    let cursor = usize::from(wram[0x0018]);
    if cursor != expect.len() * 2 {
        return Err(format!(
            "attn cursor {cursor} does not match {} result bytes",
            expect.len() * 2
        ));
    }
    Ok(expect.len())
}

fn mix_image(mut rom: Vec<u8>) -> Result<Vec<u8>, String> {
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing attention marker")?;
    rom[at + MARKER.len()] = 1;
    sfc::fix_lorom_checksum(&mut rom)?;
    Ok(rom)
}

pub(crate) fn linked_mix(repo: &Path) -> Result<Vec<u8>, String> {
    mix_image(linked_rom(repo)?)
}

pub(crate) fn prove_mix(_rom: &[u8], wram: &[u8]) -> Result<usize, String> {
    if wram.get(0x10..0x12) != Some(&[1, 0]) || wram.get(0x18) != Some(&32) {
        return Err("AV control failed to finish both rows".into());
    }
    let mut expect = Vec::new();
    expect.extend([130; 8]);
    expect.extend([24_257; 8]);
    let acc = i32::from_le_bytes(
        wram.get(0x1400..0x1404)
            .ok_or("missing AV accumulator")?
            .try_into()
            .unwrap(),
    );
    if acc != 48_514 {
        return Err(format!("AV width witness: accumulator {acc}"));
    }
    for (i, want) in expect.iter().enumerate() {
        if word(wram, RESULT + 2 * i)? != *want {
            return Err(format!("AV control word {i} disagrees with {want}"));
        }
    }
    Ok(expect.len())
}

fn fixed_row(q: &[i8], k: &[i8]) -> [u16; 3] {
    let mut dot = 0_i64;
    for d in 0..8 {
        dot += i64::from(q[d]) * i64::from(k[d]);
    }
    let mut sat = 0_usize;
    let score = qk_score_q6(dot, 128, 8, 128, 8, &mut sat) as u16;
    let bits = dot as u32;
    [bits as u16, (bits >> 16) as u16, score]
}

struct SynthHead {
    q: [i8; 8],
    mq: u8,
    eq: u8,
    keys: Vec<[i8; 8]>,
    mk: Vec<u8>,
    ek: Vec<u8>,
    vals: Vec<[i8; 8]>,
    mv: Vec<u8>,
    ev: Vec<u8>,
}

fn lfsr_byte(state: &mut u16) -> u8 {
    *state = lfsr16_next(*state);
    *state as u8
}

fn exp_byte(state: &mut u16) -> u8 {
    (lfsr_byte(state) & 7) + 6
}

/// Same stream the ROM consumes. Each head starts from LFSR state 0.
fn synth_head(pos: usize) -> SynthHead {
    let mut state = 0_u16;
    let mut q = [0_i8; 8];
    for b in &mut q {
        *b = lfsr_byte(&mut state) as i8;
    }
    let mq = lfsr_byte(&mut state);
    let eq = exp_byte(&mut state);
    let n = pos + 1;
    let mut keys = Vec::with_capacity(n);
    let mut mk = Vec::with_capacity(n);
    let mut ek = Vec::with_capacity(n);
    let mut vals = Vec::with_capacity(n);
    let mut mv = Vec::with_capacity(n);
    let mut ev = Vec::with_capacity(n);
    for _ in 0..n {
        let mut key = [0_i8; 8];
        for b in &mut key {
            *b = lfsr_byte(&mut state) as i8;
        }
        keys.push(key);
        mk.push(lfsr_byte(&mut state));
        ek.push(exp_byte(&mut state));
        let mut val = [0_i8; 8];
        for b in &mut val {
            *b = lfsr_byte(&mut state) as i8;
        }
        vals.push(val);
        mv.push(lfsr_byte(&mut state));
        ev.push(exp_byte(&mut state));
    }
    SynthHead {
        q,
        mq,
        eq,
        keys,
        mk,
        ek,
        vals,
        mv,
        ev,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rombuild::repo_root_from_manifest;

    #[test]
    fn fixed_rows_and_the_wram_budget() {
        let mut sat = 0_usize;
        assert_eq!(qk_score_q6(8 * 127 * 127, 128, 8, 128, 8, &mut sat), 32767);
        assert_eq!(qk_score_q6(1, 128, 8, 128, 8, &mut sat), 6);
        assert_eq!(qk_score_q6(40, 0, 8, 128, 8, &mut sat), 0);
        assert_eq!(crate::ref_model::av_pw(10, 0, 8, 6), 0);
        assert_eq!(crate::ref_model::av_pw(10, 20, 30, 6), 0);
        assert_eq!(WRAM_BUDGET / PACKED_BYTES, 337);
        assert_eq!(WRAM_BUDGET / WORD_BYTES, 173);
        const {
            assert!(256 * PACKED_BYTES <= WRAM_BUDGET);
            assert!(256 * WORD_BYTES > WRAM_BUDGET);
        }
    }

    #[test]
    fn attn_bench_matches_the_integer_reference() {
        let repo = repo_root_from_manifest();
        let msg = check(&repo).unwrap();
        assert!(msg.contains("attn-check:"), "{msg}");
        assert!(msg.contains("positions 1, 50, and 255"), "{msg}");
        assert!(msg.contains("bus model only"), "{msg}");
    }
}

#[cfg(test)]
mod arithmetic_controls {
    use super::*;
    use crate::ref_model::{av_pw, softmax_u8_lut};

    #[test]
    fn exhaustive_byte_weights_keep_halfway_products() {
        for gap in 0..32 {
            let divisor = 256_u64 << gap;
            for p in 0..=255 {
                for m in 0..=255 {
                    let product = p * m;
                    let quotient = product / divisor;
                    let round_up = 2 * (product % divisor) >= divisor;
                    let want = quotient + u64::from(round_up);
                    let got = av_pw(p as i64, m as u8, gap, 0);
                    assert_eq!(got, want as i64);
                    assert_eq!(got == 0, 2 * product < divisor);
                }
            }
        }
    }

    #[test]
    fn quantized_attention_controls_match_converter_lut() {
        let exp = exp_table(&convert::build_luts());
        assert_eq!((exp[0], exp[354]), (65_535, 260));
        assert_eq!(softmax_u8_lut(&[0, 768], &exp), [0, 255]);
        assert_eq!(av_pw(255, 130, 11, 10) * 2, 130);
        assert_eq!(av_pw(255, 130, 11, 11), 129);
        let mut scores = [-354; 256];
        scores[0] = 0;
        let p = softmax_u8_lut(&scores, &exp);
        assert_eq!(p[0], 127);
        assert!(p[1..].iter().all(|&v| v == 1));
        let sum: i64 = p
            .into_iter()
            .map(|v| av_pw(i64::from(v), 255, 12, 12) * 127)
            .sum();
        assert_eq!(sum, 48_514);
        assert_eq!(sum / 2, 24_257);
    }
}
