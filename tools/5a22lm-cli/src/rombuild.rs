//! Assemble the blank SlowROM LoROM and patch its checksum.

use std::fs;
use std::path::Path;
#[cfg(test)]
use std::path::PathBuf;
use std::process::Command;

use crate::audit::find_tool;
use crate::sfc::{self, SfcReport};

pub fn build_blank(
    repo: &Path,
    out: &Path,
    force: bool,
    dry_run: bool,
) -> Result<SfcReport, String> {
    if out.extension().and_then(|e| e.to_str()) != Some("sfc") {
        return Err("blank ROM output must end in .sfc".to_string());
    }
    if out.exists() && !force && !dry_run {
        return Err(format!(
            "{} exists; pass --force to replace it",
            out.display()
        ));
    }
    let ca65 = find_tool("ca65")?;
    let ld65 = find_tool("ld65")?;
    let src = repo.join("src/rom_blank.s");
    let cfg = repo.join("cfg/lorom32.cfg");
    if dry_run {
        println!(
            "dry-run: {} --cpu 65816 -I {} -o rom_blank.o {}",
            ca65.display(),
            repo.join("src").display(),
            src.display()
        );
        println!(
            "dry-run: {} -C {} -o {}",
            ld65.display(),
            cfg.display(),
            out.display()
        );
        return Ok(SfcReport {
            title: "5A22LM".to_string(),
            map_mode: 0x20,
            chipset: 0,
            rom_size_byte: 5,
            ram_size_byte: 0,
            country: 1,
            version: 0,
            checksum: 0,
            reset: 0,
            fastrom: false,
            bytes: 0,
        });
    }
    let scratch = std::env::temp_dir().join(format!("a22lm-blank-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).map_err(|e| format!("scratch dir: {e}"))?;
    let obj = scratch.join("rom_blank.o");
    let linked = scratch.join("blank.sfc");
    run(
        &ca65,
        &[
            "--cpu",
            "65816",
            "-I",
            repo.join("src").to_str().ok_or("src path is not UTF-8")?,
            "-o",
            obj.to_str().ok_or("object path is not UTF-8")?,
            src.to_str().ok_or("source path is not UTF-8")?,
        ],
    )?;
    run(
        &ld65,
        &[
            "-C",
            cfg.to_str().ok_or("cfg path is not UTF-8")?,
            "-o",
            linked.to_str().ok_or("link path is not UTF-8")?,
            obj.to_str().ok_or("object path is not UTF-8")?,
        ],
    )?;
    let mut rom = fs::read(&linked).map_err(|e| format!("read linked ROM: {e}"))?;
    let marker: &[u8] = b"5A22LM-BLANK";
    if !rom.windows(marker.len()).any(|w| w == marker) {
        return Err("linked ROM is missing the 5A22LM-BLANK marker".to_string());
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    let report = sfc::inspect(&rom)?;
    sfc::preflight(&rom)?;
    if report.title != "5A22LM" || report.fastrom || report.country != 1 {
        return Err(format!(
            "blank header drifted: title {} fastrom {} country {}",
            report.title, report.fastrom, report.country
        ));
    }
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::write(out, &rom).map_err(|e| format!("write {}: {e}", out.display()))?;
    let _ = fs::remove_dir_all(&scratch);
    Ok(report)
}

pub fn tool_version(name: &str) -> Result<String, String> {
    let bin = find_tool(name)?;
    let out = Command::new(&bin)
        .arg("--version")
        .output()
        .map_err(|e| format!("spawn {name}: {e}"))?;
    if !out.status.success() {
        return Err(format!("{name} --version failed"));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().next().unwrap_or("").trim().to_string())
}

fn run(bin: &Path, args: &[&str]) -> Result<(), String> {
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

#[cfg(test)]
pub fn repo_root_from_manifest() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sfc;

    #[test]
    fn blank_rom_builds_and_passes_rom_check() {
        let repo = repo_root_from_manifest();
        let out = std::env::temp_dir().join(format!("a22lm-blank-test-{}.sfc", std::process::id()));
        let _ = fs::remove_file(&out);
        let report = build_blank(&repo, &out, true, false).unwrap();
        let bytes = fs::read(&out).unwrap();
        let again = sfc::inspect(&bytes).unwrap();
        assert_eq!(again, report);
        let notes = sfc::preflight(&bytes).unwrap();
        assert_eq!(notes.len(), 3);
        assert!(notes.iter().all(|n| n.contains("not checked")));
        assert_eq!(bytes.len(), 32 * 1024);
        assert!(
            bytes
                .windows(b"5A22LM-BLANK".len())
                .any(|w| w == b"5A22LM-BLANK")
        );
        let _ = fs::remove_file(&out);
    }
}
