//! Independent 65816 check of the ASCII basename part of the R5 rule.
#[allow(unused_imports)]
use crate::sfc::PlainCanonical;
use crate::{audit, cpu, emu, rombuild, sfc};
use std::path::Path;

const MARKER: &[u8] = b"T4-NATIVE-NAMES\0";
const CAPACITY: usize = 16 * 1024;
const MAX_NAMES: usize = 512;

fn verify_ram(ram: &[u8], expected: &[u8]) -> Result<(), String> {
    if ram.get(0x10) != Some(&1)
        || ram.get(0x22..0x24) != Some(&(expected.len() as u16).to_le_bytes())
        || ram.get(0x800..0x800 + expected.len()) != Some(expected)
    {
        let actual = ram.get(0x800..0x800 + expected.len()).unwrap_or_default();
        let first = actual.iter().zip(expected).position(|(a, b)| a != b);
        return Err(format!(
            "native filename pass expected {} names, count bytes {:?}, done {:?}, first differing row {first:?}",
            expected.len(),
            ram.get(0x22..0x24),
            ram.get(0x10)
        ));
    }
    Ok(())
}

pub(crate) fn check(repo: &Path, core: Option<&Path>) -> Result<String, String> {
    let source = repo
        .join("tools/audit/auditor.s")
        .plain_canonicalize()
        .map_err(|e| e.to_string())?;
    let base = rombuild::diagnostic(
        repo,
        source.to_str().ok_or("non-UTF-8 source path")?,
        &[],
        MARKER,
    )?;
    let offset = base
        .windows(MARKER.len())
        .position(|s| s == MARKER)
        .ok_or("missing filename buffer")?
        + MARKER.len();
    let mut paths = audit::git_visible(repo)?;
    // Include every rejected extension and controls that only resemble one.
    for ext in [
        "bin",
        "pt",
        "gguf",
        "safetensors",
        "nes",
        "fds",
        "rom",
        "unf",
        "dsk",
        "sav",
        "sfc",
        "smc",
        "gb",
        "gbc",
        "ppm",
    ] {
        paths.extend([
            format!("table.{ext}"),
            format!("upper.{}. ", ext.to_uppercase()),
            format!("prefix.{ext}x"),
        ]);
    }
    paths.extend(
        [
            "dots.bin/notes",
            "data.sfc\nignored",
            ".gguf",
            "two.bin.txt",
            "a.s",
            "no_suffix",
        ]
        .map(str::to_owned),
    );
    let mut checked = 0;
    let mut host_only = 0;
    let mut bytes = Vec::new();
    let mut expected = Vec::new();
    let verify = |bytes: &[u8], expected: &[u8]| -> Result<(), String> {
        let mut rom = base.clone();
        rom[offset..offset + bytes.len()].copy_from_slice(bytes);
        rom[offset + bytes.len()] = 0;
        sfc::fix_lorom_checksum(&mut rom)?;
        sfc::preflight(&rom)?;
        let run = cpu::Cpu::run(
            &rom,
            &cpu::RunOptions {
                fast: false,
                nmi_at: None,
                bad_nmi: false,
            },
        )?;
        verify_ram(&run.wram, expected)?;
        if let Some(core) = core {
            let replay = emu::drive(core, &rom, Some((0x10, 1)), 180, true, None)?;
            verify_ram(&replay.wram, expected)?;
        }
        Ok(())
    };
    for path in paths {
        let name = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("missing basename")?;
        if !name.is_ascii() || name.len() > 255 {
            host_only += 1;
            continue;
        }
        if bytes.len() + name.len() + 2 > CAPACITY || expected.len() == MAX_NAMES {
            verify(&bytes, &expected)?;
            bytes.clear();
            expected.clear();
        }
        bytes.push(name.len() as u8);
        bytes.extend_from_slice(name.as_bytes());
        expected.push(u8::from(audit::forbidden_tracked(&path)));
        checked += 1;
    }
    verify(&bytes, &expected)?;
    Ok(format!(
        "Native R5 filename pass: {checked} ASCII names agree, {host_only} names use the host path rules."
    ))
}

#[cfg(test)]
mod tests {
    use super::verify_ram;

    #[test]
    fn native_filename_receipt_needs_completion_count_and_each_verdict() {
        let expected = [1, 0];
        let mut ram = vec![0; 0x802];
        ram[0x22] = 2;
        ram[0x800] = 1;
        assert!(verify_ram(&ram, &expected).is_err());
        ram[0x10] = 1;
        assert!(verify_ram(&ram, &expected).is_ok());
        ram[0x22] = 1;
        assert!(verify_ram(&ram, &expected).is_err());
        ram[0x22] = 2;
        ram[0x801] = 1;
        assert!(verify_ram(&ram, &expected).is_err());
    }
}
