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

#[derive(Clone, Copy, PartialEq)]
enum Kernel {
    Textbook,
    Word,
    Chain,
}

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
    let timed = args.iter().any(|arg| arg == "--timing");
    let phase = if let Some(i) = args.iter().position(|a| a == "--phase") {
        if !timed {
            return Err("--phase requires --timing".into());
        }
        Some(
            args.get(i + 1)
                .and_then(|s| s.parse::<u16>().ok())
                .filter(|&n| n > 0 && n <= 4096)
                .ok_or("--phase expects 1 through 4096 delay iterations")?,
        )
    } else {
        None
    };
    let requested = args.iter().position(|a| a == "--kernel");
    let kernel = match requested.map(|i| args.get(i + 1).map(String::as_str)) {
        None | Some(Some("textbook")) => Kernel::Textbook,
        Some(Some("word")) => Kernel::Word,
        Some(Some("chain")) => Kernel::Chain,
        _ => return Err("--kernel requires textbook, word or chain".into()),
    };
    for fast in [false, true] {
        let (rom, sums) = build(repo, temp.path(), fast, timed, phase, kernel, matrices)?;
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
        if timed || args.iter().any(|arg| arg == "--emu") {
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
                if timed {
                    let marks = run.wram.get(0x30..0x45).ok_or("missing projection marks")?;
                    let first = Stamp::decode(&marks[..7])?;
                    let last = Stamp::decode(&marks[14..21])?;
                    // The initial mark is in the reset frame and done is stored
                    // immediately after the last mark. Cores return at a frame
                    // boundary which can precede or follow our VBlank edge.
                    if first.nmi != 0 || u32::from(last.nmi).abs_diff(run.frames) > 1 {
                        return Err(format!(
                            "projection NMI count {} disagrees with {} emulator frames",
                            last.nmi, run.frames
                        ));
                    }
                    for (label, start, end) in [("Wq", 0, 7), ("W2", 7, 14)] {
                        let a = Stamp::decode(&marks[start..start + 7])?;
                        let b = Stamp::decode(&marks[end..end + 7])?;
                        let span = a.span(&b, run.frames)?;
                        lines.push(format!("{name} {mode} {label}: {a:?} to {b:?}, elapsed scanline boundaries {span}"));
                    }
                }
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

// A frame serial referenced to line zero, derived from the VBlank NMI.
#[derive(Debug)]
struct Stamp {
    nmi: u16,
    h: u16,
    v: u16,
    field: u8,
}

impl Stamp {
    fn decode(bytes: &[u8]) -> Result<Self, String> {
        let (h, v) = emu::hv_counters(&bytes[2..6]).ok_or("invalid NTSC projection counters")?;
        if bytes[6] & 0x10 != 0 {
            return Err("projection timing requires NTSC".into());
        }
        if matches!(v, 0 | 224 | 225 | 261) {
            return Err(format!(
                "projection latch at ambiguous field or VBlank edge H{h} V{v}"
            ));
        }
        Ok(Self {
            nmi: u16::from_le_bytes([bytes[0], bytes[1]]),
            h,
            v,
            field: bytes[6] >> 7,
        })
    }

    fn span(&self, end: &Self, max_frames: u32) -> Result<u32, String> {
        let serial = |s: &Self| i32::from(s.nmi) + i32::from(s.v < 225);
        let frames = u32::try_from(serial(end) - serial(self))
            .map_err(|_| "projection frame counter went backwards")?;
        if frames > max_frames || u32::from(self.field ^ end.field) != frames % 2 {
            return Err(format!("frame and field disagree: {self:?} to {end:?}"));
        }
        let lines = (frames * 262 + u32::from(end.v))
            .checked_sub(u32::from(self.v))
            .ok_or("projection latch went backwards")?;
        if lines == 0 && self.h >= end.h {
            return Err("projection interval is empty or reversed".into());
        }
        Ok(lines)
    }
}

fn build(
    repo: &Path,
    scratch: &Path,
    fast: bool,
    timed: bool,
    phase: Option<u16>,
    kernel: Kernel,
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
    if timed {
        args.extend(["-D", "TIMED"]);
    }
    match kernel {
        Kernel::Textbook => {}
        Kernel::Word => args.extend(["-D", "WORDMAC"]),
        Kernel::Chain => args.extend(["-D", "CHAIN"]),
    }
    let delay = phase.map(|n| format!("START_DELAY={n}"));
    if let Some(ref def) = delay {
        args.extend(["-D", def]);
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
        for (data, stride) in [
            (weights, if kernel == Kernel::Word { 2 } else { 1 }),
            (input, 1),
        ] {
            let end = cursor + stride * data.len();
            if end > 0x7fc0 {
                return Err("projection payload crosses the header".into());
            }
            let dest = rom
                .get_mut(cursor..end)
                .ok_or("projection payload outside ROM")?;
            for (item, &value) in dest.chunks_exact_mut(stride).zip(data) {
                item.fill(0);
                item[stride - 1] = value as u8;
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
    fn projection_timing_checks_fields_and_counts_repeated_coordinates() {
        let mut start = Stamp::decode(&[0, 0, 10, 0, 18, 0, 0]).unwrap();
        let mut end = Stamp::decode(&[2, 0, 10, 0, 18, 0, 0]).unwrap();
        assert_eq!(start.span(&end, 3).unwrap(), 524);
        assert!(start.span(&end, 1).is_err());
        end.field = 1;
        assert!(start.span(&end, 3).is_err());
        start.v = 221;
        end.v = 231;
        assert_eq!(start.span(&end, 2).unwrap(), 272);
        assert!(Stamp::decode(&[0, 0, 10, 0, 225, 0, 0]).is_err());
        assert!(Stamp::decode(&[0, 0, 10, 0, 42, 0, 0x10]).is_err());
    }

    #[test]
    fn both_mappings_match_positive_and_negative_overflows() {
        let dir = Scratch::new("projection-test").unwrap();
        let repo = crate::rombuild::repo_root_from_manifest();
        let wq = vec![127; 64 * 64];
        let w2 = vec![-127; 64 * 172];
        for (fast, kernel) in [false, true]
            .into_iter()
            .flat_map(|fast| [Kernel::Textbook, Kernel::Word, Kernel::Chain].map(|k| (fast, k)))
        {
            let (rom, sums) = build(
                &repo,
                dir.path(),
                fast,
                false,
                None,
                kernel,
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
