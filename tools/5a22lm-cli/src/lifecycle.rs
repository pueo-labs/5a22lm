//! Check the released version-one lifecycle case bytes with two direct pages.
use crate::{
    cpu::{Cpu, RunOptions},
    emu, rombuild, sfc,
};
use std::path::Path;

const CASES: &str = include_str!("../../../test/abi/lifecycle-v1.txt");
const EXPECTED: [(&str, usize); 8] = [
    ("not-ready", 3),
    ("bad-argument", 3),
    ("context-full", 3),
    ("admit", 2),
    ("busy-preserved", 5),
    ("read-once", 3),
    ("cancel", 1),
    ("epoch-wrap", 2),
];

fn compare(wram: &[u8]) -> Result<(), String> {
    let mut lines = CASES
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    if lines.next() != Some("lifecycle 1 8") {
        return Err("unsupported lifecycle cases".into());
    }
    let mut offset = 0x400;
    for (name, len) in EXPECTED {
        let mut row = lines
            .next()
            .ok_or("missing lifecycle case")?
            .split_whitespace();
        if row.next() != Some(name) {
            return Err(format!("missing lifecycle case {name}"));
        }
        for _ in 0..len {
            let expected = u8::from_str_radix(row.next().ok_or("short lifecycle case")?, 16)
                .map_err(|e| e.to_string())?;
            if wram.get(offset..offset + 2) != Some(&[expected, 0]) {
                return Err(format!("lifecycle {name} at WRAM ${offset:04X} differs"));
            }
            offset += 2;
        }
        if row.next().is_some() {
            return Err("trailing lifecycle case bytes".into());
        }
    }
    if lines.next().is_some()
        || wram.get(0x10) != Some(&1)
        || wram.get(0x18..0x1a) != Some(&((offset - 0x400) as u16).to_le_bytes())
    {
        return Err("incomplete or surplus lifecycle output".into());
    }
    Ok(())
}

pub(crate) fn check(repo: &Path, core: Option<&Path>) -> Result<String, String> {
    let mut reports = Vec::new();
    for (page, defs) in [(0x600, &[][..]), (0x1200, &["ALT_PAGE"][..])] {
        let rom =
            rombuild::diagnostic(repo, "bench_lifecycle.s", defs, b"TOKENS4SNES-LIFECYCLE\0")?;
        sfc::preflight(&rom)?;
        let wram = match core {
            Some(path) => emu::drive(path, &rom, Some((0x10, 1)), 12, false, None)?.wram,
            None => {
                Cpu::run(
                    &rom,
                    &RunOptions {
                        fast: false,
                        nmi_at: None,
                        bad_nmi: false,
                    },
                )?
                .wram
            }
        };
        compare(&wram)?;
        reports.push(format!("D=${page:04X} {}", sfc::sha256_hex(&rom)));
    }
    if let Some(core) = core {
        let rom = rombuild::diagnostic_layout(
            repo, "bench_lifecycle.s", &["ALT_PAGE", "BANKED_KIT"], b"TOKENS4SNES-LIFECYCLE\0",
            None, "cfg/lifecycle64.cfg",
        )?;
        sfc::preflight(&rom)?;
        let run = emu::drive(core, &rom, Some((0x10, 1)), 12, false, None)?;
        compare(&run.wram)?;
        if run.wram.get(0x22) != Some(&1) {
            return Err("lifecycle backend did not execute in program bank 01".into());
        }
        reports.push(format!("cross-bank JSL, D=$1200 PBR=$01 {}", sfc::sha256_hex(&rom)));
    }
    Ok(format!(
        "8 lifecycle cases match with two direct pages: {}",
        reports.join(", ")
    ))
}
