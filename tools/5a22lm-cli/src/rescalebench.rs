//! Assemble the rescale bench and check it against `rescale_acc`.
//!
//! The dot product uses the textbook PPU form. That is not a choice of the
//! packed-ROM kernel. The kept result is the combined-mantissa rescale.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::cpu::{Cpu, RunOptions};
use crate::mac;
use crate::ref_model::rescale_acc;
use crate::sfc;

const MARKER: &[u8] = b"5A22LM-RESCALE\0";

pub fn check(repo: &Path) -> Result<String, String> {
    let rom = link_bench(repo)?;
    sfc::inspect(&rom)?;
    let cpu = Cpu::run(
        &rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    let n = check_results(&rom, &cpu.wram)?;
    Ok(format!(
        "rescale-check: {n} kernel results match the integer reference on the 65816 core (textbook dot, rescale)"
    ))
}

fn scratch_dir() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("a22lm-rescale-{}-{n}", std::process::id()))
}

pub(crate) fn linked_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo)
}

/// Word count at `$0400` once this WRAM matches `rescale_acc`.
pub(crate) fn prove(rom: &[u8], wram: &[u8]) -> Result<usize, String> {
    check_results(rom, wram)
}

fn link_bench(repo: &Path) -> Result<Vec<u8>, String> {
    let ca65 = crate::audit::find_tool("ca65")?;
    let ld65 = crate::audit::find_tool("ld65")?;
    let scratch = scratch_dir();
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| format!("scratch dir: {e}"))?;
    let src = repo.join("src/bench_rescale.s");
    let obj = scratch.join("bench_rescale.o");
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
        return Err("linked bench ROM is missing the 5A22LM-RESCALE marker".to_string());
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

fn check_results(rom: &[u8], wram: &[u8]) -> Result<usize, String> {
    if wram[0x0011] != 0 {
        return Err("rescale bench set the fault flag".to_string());
    }
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("rescale marker missing")?;
    let mut rest = &rom[at + MARKER.len()..];
    let n_cases = usize::from(take(&mut rest)?);
    if n_cases == 0 {
        return Err("rescale directory is empty".to_string());
    }
    let mut expect = Vec::new();
    let mut sat = 0_usize;
    let mut saw_zero_mx = false;
    let mut saw_zero_mw = false;
    let mut saw_two = false;
    for case_i in 0..n_cases {
        let n_out = usize::from(take(&mut rest)?);
        let n_in = usize::from(take(&mut rest)?);
        if !(1..=4).contains(&n_out) || !(1..=4).contains(&n_in) {
            return Err(format!("rescale case {case_i} is outside the 4 by 4 cap"));
        }
        if n_out >= 2 {
            saw_two = true;
        }
        let m_x = take(&mut rest)?;
        let e_x = take(&mut rest)?;
        let out_q = take(&mut rest)?;
        if m_x == 0 {
            saw_zero_mx = true;
        }
        let mut x = Vec::with_capacity(n_in);
        for _ in 0..n_in {
            x.push(take(&mut rest)? as i8);
        }
        for _ in 0..n_out {
            let m_w = take(&mut rest)?;
            let e_w = take(&mut rest)?;
            if m_w == 0 {
                saw_zero_mw = true;
            }
            let mut w = Vec::with_capacity(n_in);
            for _ in 0..n_in {
                w.push(take(&mut rest)? as i8);
            }
            let shift = i32::from(e_x) + i32::from(e_w) - 8 - i32::from(out_q);
            if !(-8..=15).contains(&shift) {
                return Err(format!(
                    "rescale case {case_i} shift {shift} is outside -8..15"
                ));
            }
            let acc = mac::dot(&w, &x);
            if mac::textbook(&w, &x).value() != acc {
                return Err(format!(
                    "rescale case {case_i} textbook dot disagrees with the integer dot"
                ));
            }
            let mut row_sat = 0_usize;
            let y = rescale_acc(
                i64::from(acc),
                m_x,
                e_x,
                m_w,
                e_w,
                i32::from(out_q),
                &mut row_sat,
            );
            sat += row_sat;
            expect.push(y as u16);
        }
    }
    if !saw_zero_mx || !saw_zero_mw || !saw_two {
        return Err("rescale directory is missing a zero mantissa or a second row".to_string());
    }
    let sat_u =
        u16::try_from(sat).map_err(|_| "rescale saturation count does not fit".to_string())?;
    expect.push(sat_u);
    for needle in [10240_u16, 32767, (-32768_i16) as u16, 16129] {
        if !expect.contains(&needle) {
            return Err(format!("rescale directory never produces ${needle:04X}"));
        }
    }
    let mut off = 0x0400_usize;
    for (i, &want) in expect.iter().enumerate() {
        let lo = *wram.get(off).ok_or("rescale result is outside WRAM")?;
        let hi = *wram.get(off + 1).ok_or("rescale result is outside WRAM")?;
        let got = u16::from_le_bytes([lo, hi]);
        if got != want {
            return Err(format!(
                "rescale result {i}: core ${got:04X}, reference ${want:04X}"
            ));
        }
        off += 2;
    }
    let cursor = usize::from(wram[0x0018]);
    if cursor != expect.len() * 2 {
        return Err(format!(
            "rescale cursor {cursor} does not match {} result bytes",
            expect.len() * 2
        ));
    }
    Ok(expect.len())
}

fn take(rest: &mut &[u8]) -> Result<u8, String> {
    if rest.is_empty() {
        return Err("rescale directory truncated".to_string());
    }
    let b = rest[0];
    *rest = &rest[1..];
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rombuild::repo_root_from_manifest;

    #[test]
    fn rescale_edges_match_the_formula() {
        let mut sat = 0_usize;
        assert_eq!(rescale_acc(5, 0, 7, 128, 7, 11, &mut sat), 0);
        assert_eq!(rescale_acc(5, 128, 7, 0, 7, 11, &mut sat), 0);
        assert_eq!(rescale_acc(0, 128, 7, 128, 7, 11, &mut sat), 0);
        assert_eq!(rescale_acc(5, 128, 7, 128, 7, 11, &mut sat), 10240);
        assert_eq!(rescale_acc(3, 16, 10, 8, 10, 11, &mut sat), 2);
        assert_eq!(rescale_acc(-5, 128, 7, 128, 7, 11, &mut sat), -10240);
        assert_eq!(rescale_acc(200, 226, 10, 226, 9, 11, &mut sat), 32767);
        assert_eq!(sat, 1);
        assert_eq!(rescale_acc(-200, 226, 10, 226, 9, 11, &mut sat), -32768);
        assert_eq!(sat, 2);
        assert_eq!(rescale_acc(64516, 16, 11, 8, 10, 11, &mut sat), 16129);
        assert_eq!(rescale_acc(-2, 128, 8, 128, 8, 11, &mut sat), -1024);
        assert_eq!(rescale_acc(5, 16, 9, 8, 10, 11, &mut sat), 5);
        assert_eq!(rescale_acc(8, 128, 7, 128, 7, 11, &mut sat), 16384);
        assert_eq!(rescale_acc(3, 128, 7, 128, 7, 11, &mut sat), 6144);
        assert_eq!(sat, 2);
    }

    #[test]
    fn rescale_bench_matches_the_integer_reference() {
        let repo = repo_root_from_manifest();
        let msg = check(&repo).unwrap();
        assert!(msg.contains("rescale-check:"), "{msg}");
        assert!(msg.contains("textbook dot"), "{msg}");
    }
}
