//! One-bank probe of two layer-zero matrix products at the BOS position.
use crate::{
    audit::find_tool,
    convert,
    cpu::{Cpu, RunOptions},
    emu, flag_path, mac,
    macbench::run_tool,
    ref_model::IntTransformer,
    scratch::Scratch,
    sfc,
};
use std::{fs, path::Path};

const MARKER: &[u8] = b"5A22LM-PROJECTIONS\0";

pub fn check(repo: &Path, args: &[String]) -> Result<String, String> {
    let temp = Scratch::new("projection")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let tok = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &tok, temp.path(), false, false)?;
    let mut reference = IntTransformer::load(temp.path())?;
    let [xq, x2] = reference.projection_inputs(1);
    let layer = &reference.layers[0];
    let matrices = [(&layer.wq.w[..], &xq[..]), (&layer.w2.w[..], &x2[..])];
    let mut lines = Vec::new();
    for fast in [false, true] {
        let (rom, sums) = build(repo, temp.path(), fast, matrices)?;
        let cpu = Cpu::run(
            &rom,
            &RunOptions {
                fast: false,
                nmi_at: None,
                bad_nmi: false,
            },
        )?;
        compare(&cpu.wram, &sums)?;
        let mode = if fast { "FastROM" } else { "SlowROM" };
        lines.push(format!(
            "{mode} {}: 128 raw projection sums match the Rust reference at BOS",
            sfc::sha256_hex(&rom)
        ));
        if args.iter().any(|arg| arg == "--emu") {
            let mut matches = 0;
            for &(name, path) in emu::CORES {
                if !Path::new(path).is_file() {
                    continue;
                }
                let run = emu::run_core(Path::new(path), &rom, 0x10, 1, 600, name == "snes9x")?;
                if run.wram.is_empty() {
                    continue;
                }
                compare(&run.wram, &sums).map_err(|e| format!("{name} {mode}: {e}"))?;
                matches += 1;
                lines.push(format!("{name} {mode}: all 128 sums match"));
            }
            if matches < 2 {
                return Err(format!(
                    "only {matches} independent cores returned projection results"
                ));
            }
        }
    }
    Ok(lines.join("\n"))
}

fn build(
    repo: &Path,
    scratch: &Path,
    fast: bool,
    matrices: [(&[i8], &[i8]); 2],
) -> Result<(Vec<u8>, Vec<i32>), String> {
    let ca = find_tool("ca65")?;
    let ld = find_tool("ld65")?;
    let src = repo.join("src/bench_projection.s");
    let inc = repo.join("src");
    let cfg = repo.join("cfg/lorom32.cfg");
    let obj = scratch.join("projection.o");
    let out = scratch.join("projection.sfc");
    fn path(p: &Path) -> Result<&str, String> {
        p.to_str()
            .ok_or_else(|| "projection path is not UTF-8".to_string())
    }
    let mut args = vec!["--cpu", "65816", "-I", path(&inc)?, "-o", path(&obj)?];
    if fast {
        args.extend(["-D", "FASTPATH"]);
    }
    args.push(path(&src)?);
    run_tool(&ca, &args)?;
    run_tool(&ld, &["-C", path(&cfg)?, "-o", path(&out)?, path(&obj)?])?;
    let mut rom = fs::read(out).map_err(|e| e.to_string())?;
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing projection directory")?;
    let mut cursor = at + MARKER.len();
    let mut sums = Vec::new();
    for ((weights, input), width) in matrices.into_iter().zip([64, 172]) {
        if weights.len() != 64 * width || input.len() != width {
            return Err("projection shape mismatch".into());
        }
        for data in [weights, input] {
            let end = cursor + data.len();
            if end > 0x7fc0 {
                return Err("projection payload crosses the header".into());
            }
            let dest = rom
                .get_mut(cursor..end)
                .ok_or("projection payload outside ROM")?;
            for (byte, &value) in dest.iter_mut().zip(data) {
                *byte = value as u8;
            }
            cursor = end;
        }
        sums.extend(weights.chunks_exact(width).map(|row| mac::dot(row, input)));
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    if sfc::inspect(&rom)?.fastrom != fast {
        return Err("projection speed header mismatch".into());
    }
    Ok((rom, sums))
}

fn compare(wram: &[u8], sums: &[i32]) -> Result<(), String> {
    if wram.get(0x10) != Some(&1) {
        return Err("projection did not finish".into());
    }
    let result = wram
        .get(0x400..0x400 + 3 * sums.len())
        .ok_or("projection window outside WRAM")?;
    for (i, (bytes, &want)) in result.as_chunks::<3>().0.iter().zip(sums).enumerate() {
        let got = mac::decode_acc(u16::from_le_bytes([bytes[0], bytes[1]]), bytes[2]);
        if got != want {
            return Err(format!("projection sum {i}: got {got}, expected {want}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_mappings_match_positive_and_negative_overflows() {
        let dir = Scratch::new("projection-test").unwrap();
        let repo = crate::rombuild::repo_root_from_manifest();
        let wq = vec![127; 64 * 64];
        let w2 = vec![-127; 64 * 172];
        for fast in [false, true] {
            let (rom, sums) = build(
                &repo,
                dir.path(),
                fast,
                [(&wq, &[127; 64]), (&w2, &[127; 172])],
            )
            .unwrap();
            let mut cpu = Cpu::run(
                &rom,
                &RunOptions {
                    fast: false,
                    nmi_at: None,
                    bad_nmi: false,
                },
            )
            .unwrap();
            compare(&cpu.wram, &sums).unwrap();
            cpu.wram[0x4c0 + 2] ^= 1;
            assert!(compare(&cpu.wram, &sums).unwrap_err().contains("sum 64"));
        }
    }
}
