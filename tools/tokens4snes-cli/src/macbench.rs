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
//! A traced run records each ROM data read and each `$420D` write. The record
//! does not change the host bus clocks.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::audit::find_tool;
use crate::cpu::{Cpu, RunOptions};
use crate::mac::{self, decode_acc};
use crate::sfc;

const MARKER: &[u8] = b"TOKENS4SNES-MACBENCH\0";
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
    let slow = traced_matrix(&rom, false)?;
    let fast = traced_matrix(&rom, true)?;
    if fast.clocks >= slow.clocks {
        return Err(format!(
            "FastROM host clocks {} are not below SlowROM {}",
            fast.clocks, slow.clocks
        ));
    }
    check_rows(&cases, &slow.wram)?;
    check_rows(&cases, &fast.wram)?;
    check_nmi(&rom, false, slow.steps)?;
    check_nmi(&rom, true, fast.steps)?;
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
    let temp = crate::scratch::Scratch::new("mac")?;
    let scratch = temp.path();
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
    if !rom.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err("linked bench ROM is missing the TOKENS4SNES-MACBENCH marker".to_string());
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    Ok(rom)
}

pub(crate) fn run_tool(bin: &Path, args: &[&str]) -> Result<(), String> {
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

#[cfg(test)]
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

// Verify the bus addresses of the instructions that load the synthetic rows.
fn traced_matrix(rom: &[u8], fast: bool) -> Result<Cpu, String> {
    let cpu = Cpu::run_traced(
        rom,
        &RunOptions {
            fast,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    let bank = if fast { 0x80 } else { 0 };
    if cpu.rom_reads.is_empty() {
        return Err("matrix trace has no ROM data reads".into());
    }
    for read in &cpu.rom_reads {
        if read.op_bank != bank
            || read.bank != bank
            || read.addr < 0x8000
            || !matches!(read.op, 0xAE | 0xAC | 0xB9)
            || read
                .op_addr
                .checked_sub(0x8000)
                .and_then(|pc| rom.get(usize::from(pc)))
                != Some(&read.op)
        {
            return Err(format!("unexpected matrix read {read:?}"));
        }
    }
    if cpu.memsel_writes.len() != usize::from(fast) {
        return Err(format!("unexpected MEMSEL writes {:?}", cpu.memsel_writes));
    }
    for write in &cpu.memsel_writes {
        if write.op != 0x8D || write.op_bank != 0 || write.op_addr < 0x8000 || write.value != 1 {
            return Err(format!("unexpected MEMSEL setup {write:?}"));
        }
    }
    Ok(cpu)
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

fn check_nmi(rom: &[u8], fast: bool, steps: u64) -> Result<(), String> {
    let cases = directory(rom)?;
    let mut diverged = false;
    for step in [400u64, 2_000, 8_000, steps - 1] {
        let good = Cpu::run(
            rom,
            &RunOptions {
                fast,
                nmi_at: Some(step),
                bad_nmi: false,
            },
        )?;
        if good.wram[0x0011] != 1 {
            return Err(format!("injected NMI did not run at step {step}"));
        }
        check_rows(&cases, &good.wram)?;
        let bad = Cpu::run(
            rom,
            &RunOptions {
                fast,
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

/// WAI puts a hardware VBlank between the low and high writes to M7A.
/// Compare the interrupt frame and the product independently: a changed
/// system bank still reaches the PPU mirror and can leave the product exact.
pub(crate) fn vblank_interrupt(repo: &Path, core: &Path) -> Result<String, String> {
    let mut reports = Vec::new();
    for (defines, bad_bank, bad_latch) in [
        (&[][..], false, false),
        (&["BREAK_LATCH"][..], false, true),
        (&["BREAK_BANK"][..], true, false),
        (&["NIGHT_ENTRY"][..], false, false),
    ] {
        let rom =
            crate::rombuild::diagnostic(repo, "bench_mac_nmi.s", defines, b"TOKENS4SNES-MAC-NMI\0")?;
        let flash = defines.contains(&"NIGHT_ENTRY");
        let buttons: Option<fn(u32) -> u16> = flash.then_some(|_| 1 << 1);
        let run = crate::emu::drive(core, &rom, Some((0x10, 1)), 12, false, buttons)?;
        crate::emu::projection_backdrop(run.frame.as_ref().ok_or("missing matrix NMI frame")?)?;
        let stack = run
            .wram
            .get(0x100..0x200)
            .ok_or("missing matrix NMI stack page")?;
        let (bottom, pushed) = if flash { (0xf6, 0x20c2_u16) } else { (0xfa, 0xb681) };
        if stack[..bottom].iter().any(|&byte| byte != 0xa5)
            || stack[bottom..bottom + 2] != pushed.to_le_bytes()
        {
            return Err(format!("matrix NMI stack marker mismatch: {:02X?}", &stack[0xf0..]));
        }
        let records = run
            .wram
            .get(0x400..0x440)
            .ok_or("missing matrix NMI results")?;
        for (i, (record, (lhs, rhs))) in records
            .as_chunks::<16>()
            .0
            .iter()
            .zip([(-128_i16, -128_i8), (127, 127), (-128, 127), (127, -128)])
            .enumerate()
        {
            let word = |at| u16::from_le_bytes([record[at], record[at + 1]]);
            let widths = (i as u8) << 4;
            let index_mask = if widths & 0x10 == 0 { 0xffff } else { 0x00ff };
            let d = if i % 2 == 0 { 0x2100 } else { 0 };
            if (
                word(0),
                word(2),
                word(4),
                word(6),
                record[9] & 0x31,
                word(10),
                record[12],
            ) != (
                0xb681,
                0x3c7a & index_mask,
                0x5bd6 & index_mask,
                d,
                widths | 1,
                0x1ff,
                if flash { 4 } else { 0 },
            ) {
                return Err(format!(
                    "NMI case {i} register, stack or auto-pad mismatch: {record:02X?}"
                ));
            }
            let operand = if bad_latch { lhs & !0xff } else { lhs };
            let product = i32::from(operand) * i32::from(rhs);
            if record[8] != if bad_bank { 0 } else { 0x81 }
                || record[13..16] != product.to_le_bytes()[..3]
            {
                return Err(format!(
                    "NMI case {i} DBR or signed product mismatch: {record:02X?}"
                ));
            }
        }
        reports.push(format!(
            "{}: {} frames, ROM {}",
            defines.first().unwrap_or(&"normal"),
            run.frames,
            sfc::sha256_hex(&rom)
        ));
    }
    Ok(format!(
        "Native VBlank inside M7A: four M/X states, both direct pages, terminal release, radio flash, stack and signed edge products checked; {}",
        reports.join(" / ")
    ))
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

    #[test]
    fn weight_reads_use_the_table_addresses_and_memsel_follows_the_bank() {
        let repo = repo_root_from_manifest();
        let rom = link_bench(&repo, false, None, false).unwrap();
        let fast_rom = link_bench(&repo, true, None, false).unwrap();
        let slow = trace_image(&rom, false, 0x00, 0);
        let mail = trace_image(&rom, true, 0x80, 1);
        let forced = trace_image(&fast_rom, false, 0x80, 1);
        assert_eq!(mail.rom_reads.len(), slow.rom_reads.len());
        for (left, right) in slow.rom_reads.iter().zip(&mail.rom_reads) {
            assert_eq!(left.op, right.op);
            assert_eq!(left.addr, right.addr);
            assert_eq!(right.bank, 0x80);
        }
        assert_eq!(forced.rom_reads.len(), slow.rom_reads.len());
        let moved = i32::from(forced.rom_reads[0].addr) - i32::from(slow.rom_reads[0].addr);
        // The forced image may relocate the same contiguous fixture.
        for (left, right) in slow.rom_reads.iter().zip(&forced.rom_reads) {
            assert_eq!(left.op, right.op);
            assert_eq!(i32::from(right.addr) - i32::from(left.addr), moved);
        }
        assert_eq!(forced.wram[0x0014], 0x80);
        assert_eq!(slow.wram[0x0014], 0);
    }

    #[test]
    fn fast_only_bad_row_is_rejected() {
        let repo = repo_root_from_manifest();
        let rom = linked_rom(&repo).unwrap();
        let cases = directory(&rom).unwrap();
        let mut fast = traced_matrix(&rom, true).unwrap();
        fast.wram[0x0400] ^= 1;
        assert!(check_rows(&cases, &fast.wram)
            .unwrap_err()
            .contains("row 0"));
    }

    fn trace_image(rom: &[u8], fast: bool, bank: u8, memsel_writes: usize) -> crate::cpu::Cpu {
        let opts = RunOptions {
            fast,
            nmi_at: None,
            bad_nmi: false,
        };
        let plain = run(rom, fast).unwrap();
        let traced = crate::cpu::Cpu::run_traced(rom, &opts).unwrap();
        assert!(plain.rom_reads.is_empty());
        assert!(plain.memsel_writes.is_empty());
        assert_eq!(traced.clocks, plain.clocks);
        assert_eq!(traced.steps, plain.steps);
        assert_eq!(traced.wram, plain.wram);
        assert_eq!(traced.wram[0x0010], 1);
        let cases = directory(rom).unwrap();
        check_rows(&cases, &traced.wram).unwrap();
        let tables = locate_tables(rom);
        assert_reads(&traced.rom_reads, rom, bank, &tables);
        assert_eq!(traced.memsel_writes.len(), memsel_writes);
        for write in &traced.memsel_writes {
            assert_eq!(write.value, 1);
            assert_eq!(write.op, 0x8D);
            assert_eq!(write.op_bank, 0);
            let at = usize::from(write.op_addr - 0x8000);
            assert_eq!(&rom[at..at + 3], &[0x8D, 0x0D, 0x42]);
        }
        traced
    }

    struct Tables {
        zpad: usize,
        w64f: usize,
        x64f: usize,
        w172f: usize,
        x172f: usize,
        w64a: usize,
        x64a: usize,
        w64n: usize,
        x64n: usize,
        w64z: usize,
        w172s: usize,
        x172s: usize,
        ww64: usize,
        xw64: usize,
    }

    fn pat_w(i: usize) -> u8 {
        ((i * 17 + 3) & 0xFF) as u8
    }

    fn pat_x(i: usize) -> u8 {
        (i as i32 * 29 - 11).rem_euclid(256) as u8
    }

    fn locate_tables(rom: &[u8]) -> Tables {
        let w64: Vec<u8> = (0..64).map(pat_w).collect();
        let mut hits = Vec::new();
        for i in 0..=rom.len() - 236 {
            if rom[i..i + 172].iter().all(|byte| *byte == 0) && rom[i + 172..i + 236] == w64[..] {
                hits.push(i);
            }
        }
        assert_eq!(hits.len(), 1);
        let zpad = hits[0];
        let w64f = zpad + 172;
        let x64f = w64f + 64;
        let w172f = x64f + 64;
        let x172f = w172f + 172;
        let w64a = x172f + 172;
        let x64a = w64a + 64;
        let w64n = x64a + 64;
        let x64n = w64n + 64;
        let w64z = x64n + 64;
        let w172s = w64z + 64;
        let x172s = w172s + 172;
        let ww64 = x172s + 172;
        let xw64 = ww64 + 128;
        assert!(rom[x64f..x64f + 64]
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == pat_x(i)));
        assert!(rom[w172f..w172f + 172]
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == pat_w(i)));
        assert!(rom[x172f..x172f + 172]
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == pat_x(i)));
        assert!(rom[w64a..w64a + 128].iter().all(|byte| *byte == 127));
        assert!(rom[w64n..w64n + 64].iter().all(|byte| *byte == 0x81));
        assert!(rom[x64n..x64n + 64].iter().all(|byte| *byte == 127));
        assert!(rom[w64z..w64z + 64].iter().all(|byte| *byte == 0));
        assert_eq!(rom[w172s + 100], 1);
        assert!(rom[w172s..w172s + 172]
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == u8::from(i == 100)));
        assert_eq!(rom[x172s + 100], 0xFB);
        assert!(rom[x172s..x172s + 172]
            .iter()
            .enumerate()
            .all(|(i, byte)| *byte == if i == 100 { 0xFB } else { 0 }));
        for i in 0..64 {
            assert_eq!(rom[ww64 + i * 2], 0);
            assert_eq!(rom[ww64 + i * 2 + 1], pat_w(i));
            assert_eq!(rom[xw64 + i * 2], pat_x(i));
            assert_eq!(rom[xw64 + i * 2 + 1], 0);
        }
        Tables {
            zpad,
            w64f,
            x64f,
            w172f,
            x172f,
            w64a,
            x64a,
            w64n,
            x64n,
            w64z,
            w172s,
            x172s,
            ww64,
            xw64,
        }
    }

    fn cpu_addr(file_off: usize) -> u16 {
        u16::try_from(0x8000 + file_off).unwrap()
    }

    fn assert_reads(reads: &[crate::cpu::RomDataRead], rom: &[u8], bank: u8, tables: &Tables) {
        let mut expect = 0_usize;
        // `body` is every byte except the last. `last` is that byte.
        // `run_latch` reads `xlab + (n - 1)` once before each of its two passes.
        let mut one = |off: usize, len: usize, op: u8, body: usize, last: usize| {
            for i in 0..len {
                let addr = cpu_addr(off + i);
                let hits: Vec<u16> = reads
                    .iter()
                    .filter(|read| read.bank == bank && read.addr == addr && read.op == op)
                    .map(|read| read.op_addr)
                    .collect();
                let n = if i + 1 == len { last } else { body };
                assert_eq!(hits.len(), n, "op {op:02X} ${addr:04X} from {hits:04X?}");
                expect += n;
            }
        };
        one(tables.zpad, 64, 0xAE, 6, 6);
        one(tables.zpad + 64, 108, 0xAE, 2, 2);
        one(tables.w64f, 64, 0xAE, 2, 2);
        // Two latch-chain rows and one textbook row. Each latch-chain row adds two seeds.
        one(tables.x64f, 64, 0xAC, 5, 9);
        one(tables.w172f, 172, 0xAE, 2, 2);
        one(tables.w172f, 172, 0xB9, 1, 1);
        one(tables.x172f, 172, 0xAC, 3, 5);
        one(tables.x172f, 172, 0xB9, 1, 1);
        one(tables.w64a, 64, 0xAE, 1, 1);
        one(tables.x64a, 64, 0xAC, 2, 4);
        one(tables.w64n, 64, 0xAE, 1, 1);
        one(tables.x64n, 64, 0xAC, 2, 4);
        one(tables.w64z, 64, 0xAE, 1, 1);
        one(tables.w172s, 172, 0xAE, 1, 1);
        one(tables.x172s, 172, 0xAC, 2, 4);
        one(tables.ww64, 128, 0xAE, 1, 1);
        one(tables.xw64, 128, 0xAC, 1, 1);
        assert_eq!(reads.len(), expect);
        for read in reads {
            assert_eq!(read.bank, bank);
            assert_eq!(read.op_bank, bank);
            assert!(matches!(read.op, 0xAE | 0xAC | 0xB9));
            let at = usize::from(read.op_addr - 0x8000);
            assert_eq!(rom[at], read.op);
            let operand = u16::from_le_bytes([rom[at + 1], rom[at + 2]]);
            if read.op == 0xB9 {
                assert!(read.addr.wrapping_sub(operand) < 172);
            } else {
                assert!(operand == read.addr || operand.wrapping_add(1) == read.addr);
            }
        }
    }
}

#[path = "mac_bus_split.rs"]
mod bus_mirrors;
pub(crate) use bus_mirrors::{row_interval, run as bus_split};

#[path="mac_row_cost.rs"]
mod row_cost;
pub(crate) use row_cost::run as row_costs;
