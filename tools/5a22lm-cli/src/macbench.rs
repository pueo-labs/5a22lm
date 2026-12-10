//! Assemble the matrix bench and run it on the small 65816 core.
//!
//! The pass condition is the integer dot product, including the overflow
//! fix-up count. Clock totals are the host bus model (each access charged at
//! 6 or 8 master clocks). They are not an emulator measurement and they are
//! not a seconds-per-token figure. The ROM stores an H/V latch with no row
//! between the first pair, after each of the ten rows, and at the end.
//! The host core reads those counter bytes as zero. That zero is not a duration.
//! The width-172 zero-latch row is a counted loop. The 32 KiB bank cannot hold
//! that row unrolled. Its result is still the integer dot product.
//! `FASTPATH` builds a second image that always jumps to bank $80 and stores
//! that bank at `$0014`. The default image does not write `$0014`.
//! `SPIN` builds an image that counts down from that value before the first
//! latch. The default image has no countdown. Each count is one start phase.
//! `FIELD` builds an image that reads `$213F` after each latch's four counter
//! bytes and stores that byte beside the latch. The default image does not
//! read `$213F`. The host core returns 0 for that register.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::audit::find_tool;
use crate::cpu::{Cpu, RunOptions};
use crate::mac::{self, decode_acc};
use crate::sfc;

const MARKER: &[u8] = b"5A22LM-MACBENCH\0";
static LINK_SEQ: AtomicU64 = AtomicU64::new(0);
/// Counted delays before the first latch. Each value is one slow-path start
/// phase. The reset image has no delay.
pub(crate) const SPIN_COUNTS: [u16; 2] = [2_000, 7_000];
/// Latch addresses whose `$213F` byte is stored at `$0040` plus the address.
/// `$0020` lands at `$0060`. `$0050` lands at `$0090`. The counter bytes stay
/// at the latch address. `$0054` through `$0059` stay the width-172 scratch.
pub(crate) const FIELD_LATCHES: [usize; 13] = [
    0x0020, 0x0024, 0x0028, 0x002C, 0x0030, 0x0034, 0x0038, 0x003C, 0x0040, 0x0044, 0x0048, 0x004C,
    0x0050,
];

pub(crate) fn field_addr(latch: usize) -> usize {
    0x0040 + latch
}

#[derive(Clone, Copy)]
struct Case {
    form: u8,
    width: u8,
    pattern: u8,
}

struct Pass {
    value: i32,
    fixups: u8,
}

pub fn check(repo: &Path) -> Result<String, String> {
    let rom = link_bench(repo, false, None, false)?;
    sfc::inspect(&rom)?;
    let nmi = sfc::preflight(&rom).err().unwrap_or_default();
    if !nmi.contains("$211B") {
        return Err(format!(
            "mac bench NMI stores to $211B and preflight did not report it: {nmi}"
        ));
    }
    let cases = directory(&rom)?;
    let slow = run(&rom, false)?;
    let fast = run(&rom, true)?;
    if fast.clocks >= slow.clocks {
        return Err(format!(
            "FastROM host clocks {} are not below SlowROM {}",
            fast.clocks, slow.clocks
        ));
    }
    check_rows(&cases, &slow.wram)?;
    check_nmi(&rom)?;
    Ok(format!(
        "mac-check: {} rows match the integer dot product on the 65816 core (SlowROM {} host clocks, FastROM {} host clocks, bus model only); a flag-only NMI preserved them and a latch write in NMI changed a row",
        cases.len(),
        slow.clocks,
        fast.clocks
    ))
}

pub(crate) fn linked_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo, false, None, false)
}

pub(crate) fn linked_fast_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo, true, None, false)
}

pub(crate) fn linked_spin_rom(repo: &Path, spin: u16) -> Result<Vec<u8>, String> {
    link_bench(repo, false, Some(spin), false)
}

pub(crate) fn linked_field_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo, false, None, true)
}

fn link_bench(
    repo: &Path,
    fast_path: bool,
    spin: Option<u16>,
    field: bool,
) -> Result<Vec<u8>, String> {
    if u8::from(fast_path) + u8::from(spin.is_some()) + u8::from(field) > 1 {
        return Err("FASTPATH, SPIN, and FIELD are separate images".to_string());
    }
    let ca65 = find_tool("ca65")?;
    let ld65 = find_tool("ld65")?;
    let seq = LINK_SEQ.fetch_add(1, Ordering::Relaxed);
    let scratch = std::env::temp_dir().join(format!("a22lm-mac-{}-{seq}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| format!("scratch dir: {e}"))?;
    let src = repo.join("src/bench_mac.s");
    let obj = scratch.join("bench_mac.o");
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
    let spin_def = spin.map(|count| format!("SPIN={count}"));
    if fast_path {
        run_tool(
            &ca65,
            &[
                "--cpu", "65816", "-D", "FASTPATH", "-I", inc_s, "-o", obj_s, src_s,
            ],
        )?;
    } else if let Some(def) = spin_def.as_deref() {
        run_tool(
            &ca65,
            &["--cpu", "65816", "-D", def, "-I", inc_s, "-o", obj_s, src_s],
        )?;
    } else if field {
        run_tool(
            &ca65,
            &[
                "--cpu", "65816", "-D", "FIELD", "-I", inc_s, "-o", obj_s, src_s,
            ],
        )?;
    } else {
        run_tool(&ca65, &["--cpu", "65816", "-I", inc_s, "-o", obj_s, src_s])?;
    }
    let link_s = linked.to_str().ok_or("link path is not UTF-8")?;
    run_tool(&ld65, &["-C", &cfg_s, "-o", link_s, obj_s])?;
    let mut rom = fs::read(&linked).map_err(|e| format!("read linked bench: {e}"))?;
    let _ = fs::remove_dir_all(&scratch);
    if !rom.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err("linked bench ROM is missing the 5A22LM-MACBENCH marker".to_string());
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

fn directory(rom: &[u8]) -> Result<Vec<Case>, String> {
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("bench marker missing")?;
    let rest = &rom[at + MARKER.len()..];
    if rest.is_empty() {
        return Err("bench directory is empty".to_string());
    }
    let n = rest[0] as usize;
    let body = rest.get(1..1 + n * 3).ok_or("bench directory truncated")?;
    let mut cases = Vec::with_capacity(n);
    for chunk in body.chunks(3) {
        cases.push(Case {
            form: chunk[0],
            width: chunk[1],
            pattern: chunk[2],
        });
    }
    if cases.is_empty() {
        return Err("bench directory has no rows".to_string());
    }
    Ok(cases)
}

fn run(rom: &[u8], fast: bool) -> Result<Cpu, String> {
    Cpu::run(
        rom,
        &RunOptions {
            fast,
            nmi_at: None,
            bad_nmi: false,
        },
    )
}

fn check_rows(cases: &[Case], wram: &[u8]) -> Result<(), String> {
    for (i, case) in cases.iter().enumerate() {
        let (w, x) = mac::row_pattern(case.pattern, case.width as usize)?;
        let expect = mac::dot(&w, &x);
        let base = 0x0400 + i * 8;
        let first = pass_at(wram, base)?;
        let second = pass_at(wram, base + 4)?;
        match case.form {
            0 => {
                let acc = mac::textbook(&w, &x);
                expect_pass(i, "textbook", &first, acc.value(), acc.fixups)?;
                expect_unused(i, &second)?;
            }
            1 => {
                let acc = mac::zero_latch(&w, &x);
                expect_pass(i, "zero-latch", &first, acc.value(), acc.fixups)?;
                expect_unused(i, &second)?;
            }
            2 => {
                let raw = mac::latch_chain_raw(&w, &x);
                let err = mac::latch_chain_e(&x);
                expect_pass(i, "latch E", &first, err.value(), err.fixups)?;
                expect_pass(i, "latch raw", &second, raw.value(), raw.fixups)?;
                let got = second.value - first.value;
                if got != expect {
                    return Err(format!("row {i} latch-chain {got} != dot product {expect}"));
                }
            }
            other => return Err(format!("row {i} has unknown form {other}")),
        }
    }
    Ok(())
}

fn pass_at(wram: &[u8], at: usize) -> Result<Pass, String> {
    let bytes = wram.get(at..at + 4).ok_or("result table is outside WRAM")?;
    Ok(Pass {
        value: decode_acc(u16::from_le_bytes([bytes[0], bytes[1]]), bytes[2]),
        fixups: bytes[3],
    })
}

fn expect_pass(
    index: usize,
    name: &str,
    got: &Pass,
    value: i32,
    fixups: u32,
) -> Result<(), String> {
    if got.value != value || u32::from(got.fixups) != fixups {
        return Err(format!(
            "row {index} {name}: core value {} fixups {}, host value {value} fixups {fixups}",
            got.value, got.fixups
        ));
    }
    Ok(())
}

fn expect_unused(index: usize, got: &Pass) -> Result<(), String> {
    if got.value != 0 || got.fixups != 0 {
        return Err(format!(
            "row {index} wrote a second pass (value {} fixups {})",
            got.value, got.fixups
        ));
    }
    Ok(())
}

fn check_nmi(rom: &[u8]) -> Result<(), String> {
    let cases = directory(rom)?;
    let mut diverged = false;
    for step in [400u32, 2_000, 8_000, 20_000] {
        let good = Cpu::run(
            rom,
            &RunOptions {
                fast: false,
                nmi_at: Some(step),
                bad_nmi: false,
            },
        )?;
        check_rows(&cases, &good.wram)?;
        let bad = Cpu::run(
            rom,
            &RunOptions {
                fast: false,
                nmi_at: Some(step),
                bad_nmi: true,
            },
        )?;
        if row_bytes(&bad.wram) != row_bytes(&good.wram) {
            diverged = true;
        }
    }
    if !diverged {
        return Err(
            "an NMI that writes $211B did not change any row; the latch hazard was not observed"
                .to_string(),
        );
    }
    Ok(())
}

fn row_bytes(wram: &[u8]) -> &[u8] {
    &wram[0x0400..0x0400 + 10 * 8]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rombuild::repo_root_from_manifest;

    #[test]
    fn bench_rom_matches_the_dot_product() {
        let repo = repo_root_from_manifest();
        let detail = check(&repo).unwrap();
        assert!(detail.contains("10 rows"));
    }

    #[test]
    fn fast_path_image_stores_bank_80_and_matches_the_dot_product() {
        let repo = repo_root_from_manifest();
        let slow = link_bench(&repo, false, None, false).unwrap();
        let fast = link_bench(&repo, true, None, false).unwrap();
        let slow_run = run(&slow, false).unwrap();
        let fast_run = run(&fast, false).unwrap();
        assert_eq!(slow_run.wram[0x0014], 0);
        assert_eq!(slow_run.wram[0x0010], 1);
        assert_eq!(fast_run.wram[0x0014], 0x80);
        assert_eq!(fast_run.wram[0x000E], 0);
        assert_eq!(fast_run.wram[0x0010], 1);
        assert!(fast_run.clocks < slow_run.clocks);
        let cases = directory(&fast).unwrap();
        check_rows(&cases, &fast_run.wram).unwrap();
        assert_eq!(cases.len(), 10);
    }

    #[test]
    fn spin_images_match_the_dot_product_and_take_longer() {
        let repo = repo_root_from_manifest();
        let slow = link_bench(&repo, false, None, false).unwrap();
        let slow_run = run(&slow, false).unwrap();
        assert_eq!(slow_run.wram[0x0014], 0);
        assert_eq!(slow_run.wram[0x0010], 1);
        let mut previous = slow_run.clocks;
        for &spin in &SPIN_COUNTS {
            let rom = link_bench(&repo, false, Some(spin), false).unwrap();
            let spun = run(&rom, false).unwrap();
            assert_eq!(spun.wram[0x0014], 0);
            assert_eq!(spun.wram[0x000E], 0);
            assert_eq!(spun.wram[0x0010], 1);
            assert!(spun.clocks > previous);
            previous = spun.clocks;
            let cases = directory(&rom).unwrap();
            check_rows(&cases, &spun.wram).unwrap();
            assert_eq!(cases.len(), 10);
        }
        assert!(link_bench(&repo, true, Some(SPIN_COUNTS[0]), false).is_err());
    }

    #[test]
    fn field_image_matches_the_dot_product_and_stores_zero() {
        let repo = repo_root_from_manifest();
        let slow = link_bench(&repo, false, None, false).unwrap();
        let field = link_bench(&repo, false, None, true).unwrap();
        let slow_run = run(&slow, false).unwrap();
        let field_run = run(&field, false).unwrap();
        assert_eq!(field_run.wram[0x0014], 0);
        assert_eq!(field_run.wram[0x000E], 0);
        assert_eq!(field_run.wram[0x0010], 1);
        assert!(field_run.clocks > slow_run.clocks);
        assert_eq!(FIELD_LATCHES.len(), 13);
        assert_eq!(field_addr(0x0020), 0x0060);
        assert_eq!(field_addr(0x0050), 0x0090);
        for latch in FIELD_LATCHES {
            let at = field_addr(latch);
            assert!(!(0x0020..0x005A).contains(&at));
            assert_eq!(slow_run.wram[at], 0);
            assert_eq!(field_run.wram[at], 0);
        }
        let cases = directory(&field).unwrap();
        check_rows(&cases, &field_run.wram).unwrap();
        assert_eq!(cases.len(), 10);
        assert!(link_bench(&repo, true, None, true).is_err());
        assert!(link_bench(&repo, false, Some(SPIN_COUNTS[0]), true).is_err());
    }
}
