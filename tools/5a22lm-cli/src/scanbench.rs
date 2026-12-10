//! Assemble the 512-logit sampler scan and check it against `sample_next`.
//!
//! Each row is the vocabulary length. The kept top-k list is at most 8, which
//! is the draw width. The scan that fills that list walks all 512 logits.
//! This is not the production matrix product.

use std::fs;
use std::path::Path;
use std::process::Command;

use crate::convert;
use crate::cpu::{Cpu, RunOptions};
use crate::ref_model::IntTransformer;
use crate::sfc;

const MARKER: &[u8] = b"5A22LM-SCANBENCH\0";
const ROW: usize = 512;

/// Greedy rows have a traced id. Stochastic rows are checked only against
/// `sample_next`, because the draw depends on the exp table.
const TRACED: [Option<u16>; 9] = [
    Some(256),
    Some(511),
    Some(0),
    Some(511),
    Some(511),
    Some(510),
    Some(400),
    None,
    None,
];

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
    let n = check_results(&rom, &cpu.wram, &luts)?;
    Ok(format!(
        "scan-check: {n} kernel results match the integer reference on the 65816 core (512-logit sampler)"
    ))
}

fn scratch_dir() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("a22lm-scan-{}-{n}", std::process::id()))
}

pub(crate) fn linked_rom(repo: &Path) -> Result<Vec<u8>, String> {
    link_bench(repo, &convert::build_luts())
}

/// Word count at `$0400` once this WRAM matches the integer sampler.
pub(crate) fn prove(rom: &[u8], wram: &[u8]) -> Result<usize, String> {
    check_results(rom, wram, &convert::build_luts())
}

fn link_bench(repo: &Path, luts: &[u8]) -> Result<Vec<u8>, String> {
    let ca65 = crate::audit::find_tool("ca65")?;
    let ld65 = crate::audit::find_tool("ld65")?;
    let scratch = scratch_dir();
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| format!("scratch dir: {e}"))?;
    fs::write(scratch.join("luts.bin"), luts).map_err(|e| format!("write luts: {e}"))?;
    fs::write(
        scratch.join("scan_luts.inc"),
        "luts:\n.incbin \"luts.bin\"\n",
    )
    .map_err(|e| format!("write lut include: {e}"))?;
    let src = repo.join("src/bench_scan.s");
    let obj = scratch.join("bench_scan.o");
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
    let _ = fs::remove_dir_all(&scratch);
    if !rom.windows(MARKER.len()).any(|w| w == MARKER) {
        return Err("linked bench ROM is missing the 5A22LM-SCANBENCH marker".to_string());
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

fn check_results(rom: &[u8], wram: &[u8], luts: &[u8]) -> Result<usize, String> {
    if wram[0x0011] != 0 {
        return Err("scan bench set the fault flag".to_string());
    }
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("scan marker missing")?;
    let mut rest = &rom[at + MARKER.len()..];
    let model = IntTransformer::from_luts(luts)?;
    let n_cases = usize::from(take(&mut rest)?);
    if n_cases != TRACED.len() {
        return Err(format!("scan directory has {n_cases} cases"));
    }
    let mut expect = Vec::new();
    let mut saw_last = false;
    for (case_i, traced) in TRACED.iter().enumerate() {
        let n = usize::from(take16(&mut rest)?);
        if n != ROW {
            return Err(format!("scan case {case_i} has length {n}, want {ROW}"));
        }
        let top_k = usize::from(take(&mut rest)?);
        let inv = i32::from(take16(&mut rest)? as i16);
        let lfsr = take16(&mut rest)?;
        let rep = take(&mut rest)? != 0;
        let n_recent = usize::from(take(&mut rest)?);
        if top_k > 8 || n_recent > 4 {
            return Err(format!("scan case {case_i} exceeds the kept-list caps"));
        }
        let mut recent = Vec::with_capacity(n_recent);
        for _ in 0..n_recent {
            recent.push(usize::from(take16(&mut rest)?));
        }
        let fill = take16(&mut rest)? as i16;
        let n_over = usize::from(take(&mut rest)?);
        if n_over > 8 {
            return Err(format!("scan case {case_i} has {n_over} overrides"));
        }
        let mut row = vec![fill; n];
        for _ in 0..n_over {
            let idx = usize::from(take16(&mut rest)?);
            let val = take16(&mut rest)? as i16;
            if idx >= n {
                return Err(format!("scan case {case_i} override {idx} is past the row"));
            }
            if idx == ROW - 1 {
                saw_last = true;
            }
            row[idx] = val;
        }
        let (id, state) = model.sample_next(&row, top_k, inv, lfsr, &recent, rep);
        if let Some(want) = traced
            && id != usize::from(*want)
        {
            return Err(format!(
                "scan case {case_i} reference {id} is not the traced {want}"
            ));
        }
        let id = u16::try_from(id).map_err(|_| format!("scan id {id} does not fit in u16"))?;
        expect.push(id);
        expect.push(state);
    }
    if !saw_last {
        return Err("scan directory never touches logit 511".to_string());
    }
    let mut off = 0x0400_usize;
    for (i, &want) in expect.iter().enumerate() {
        let lo = *wram.get(off).ok_or("scan result is outside WRAM")?;
        let hi = *wram.get(off + 1).ok_or("scan result is outside WRAM")?;
        let got = u16::from_le_bytes([lo, hi]);
        if got != want {
            return Err(format!(
                "scan result {i}: core ${got:04X}, reference ${want:04X}"
            ));
        }
        off += 2;
    }
    let cursor = usize::from(wram[0x0018]);
    if cursor != expect.len() * 2 {
        return Err(format!(
            "scan cursor {cursor} does not match {} result bytes",
            expect.len() * 2
        ));
    }
    Ok(expect.len())
}

fn take(rest: &mut &[u8]) -> Result<u8, String> {
    if rest.is_empty() {
        return Err("scan directory truncated".to_string());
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rombuild::repo_root_from_manifest;

    #[test]
    fn traced_greedy_rows_match_sample_next() {
        let model = IntTransformer::from_luts(&convert::build_luts()).unwrap();
        let mut row = vec![0_i16; ROW];
        row[0] = 5;
        row[256] = 9;
        row[511] = 9;
        assert_eq!(model.sample_next(&row, 0, 16, 0xACE1, &[], false).0, 256);
        row = vec![1_i16; ROW];
        row[511] = 100;
        assert_eq!(model.sample_next(&row, 1, 16, 0xACE1, &[], false).0, 511);
        row = vec![0_i16; ROW];
        row[0] = 50;
        row[400] = 40;
        assert_eq!(model.sample_next(&row, 1, 16, 0xACE1, &[], false).0, 0);
        row[0] = 0;
        row[400] = 0;
        row[510] = 80;
        row[511] = 100;
        assert_eq!(model.sample_next(&row, 1, 16, 0xACE1, &[511], true).0, 511);
        assert_eq!(
            model.sample_next(&row, 1, 16, 0xACE1, &[511, 511], true).0,
            511
        );
        row[510] = 90;
        assert_eq!(model.sample_next(&row, 1, 16, 0xACE1, &[511], true).0, 510);
        row = vec![-200_i16; ROW];
        row[400] = -90;
        row[511] = -100;
        assert_eq!(model.sample_next(&row, 1, 16, 0xACE1, &[511], true).0, 400);
    }

    #[test]
    fn scan_bench_matches_the_integer_reference() {
        let repo = repo_root_from_manifest();
        let msg = check(&repo).unwrap();
        assert!(msg.contains("scan-check:"), "{msg}");
        assert!(msg.contains("512-logit"), "{msg}");
    }
}
