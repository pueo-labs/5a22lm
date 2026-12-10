//! One-bank probe of two layer-zero matrix products at the BOS position.
use crate::{
    audit::find_tool,
    convert,
    cpu::{Cpu, RunOptions},
    emu, flag_path, layout, mac,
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
    let packed = if args.iter().any(|a| a == "--banked") {
        if kernel == Kernel::Word {
            return Err("word weights exceed the compact allocation".into());
        }
        Some(layout::from_tables(temp.path())?)
    } else {
        None
    };
    for fast in [false, true] {
        let (rom, sums) = build(
            repo,
            temp.path(),
            &Build {
                fast,
                timed,
                phase,
                kernel,
                packed: packed.as_ref(),
            },
            matrices,
        )?;
        let opts = RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        };
        let cpu = if let Some(pack) = &packed {
            let traced = Cpu::run_traced(&rom, &opts)?;
            check_banks(&traced, pack, fast)?;
            traced
        } else {
            Cpu::run(&rom, &opts)?
        };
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

fn check_banks(cpu: &Cpu, pack: &layout::Packed, fast: bool) -> Result<(), String> {
    let mirror = if fast { 0x80 } else { 0 };
    let mut reads = cpu.rom_reads.iter().filter(|r| r.op == 0xbd);
    for (key, len) in [("l0_wq weights", 64 * 64), ("l0_w2 weights", 64 * 172)] {
        let base = *pack.offsets.get(key).ok_or("missing weight range")?;
        for off in base..base + len {
            let read = reads.next().ok_or("missing indexed weight read")?;
            let bank = mirror + (off / 32768) as u8;
            let addr = 0x8000 + (off % 32768) as u16;
            if (read.op_bank, read.bank, read.addr) != (mirror, bank, addr) {
                return Err(format!(
                    "{key}: expected data at ${bank:02X}:${addr:04X}, got {read:?}"
                ));
            }
        }
    }
    if reads.next().is_some() {
        return Err("extra indexed weight read".into());
    }
    Ok(())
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

struct Build<'a> {
    fast: bool,
    timed: bool,
    phase: Option<u16>,
    kernel: Kernel,
    packed: Option<&'a layout::Packed>,
}

fn build(
    repo: &Path,
    scratch: &Path,
    options: &Build<'_>,
    matrices: [(&[i8], &[i8]); 2],
) -> Result<(Vec<u8>, Vec<i32>), String> {
    let Build {
        fast,
        timed,
        phase,
        kernel,
        packed,
    } = *options;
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
    let mut bank_defs = Vec::new();
    if let Some(pack) = packed {
        bank_defs.push("BANKED".to_string());
        for (name, key) in [("WQ", "l0_wq weights"), ("W2", "l0_w2 weights")] {
            let off = *pack.offsets.get(key).ok_or("missing packed projection")?;
            bank_defs.push(format!(
                "{name}_BANK={}",
                off / 32768 + if fast { 128 } else { 0 }
            ));
            bank_defs.push(format!("{name}_ADDR={}", 32768 + off % 32768));
        }
    }
    for def in &bank_defs {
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
        for (index, (data, stride)) in [
            (weights, if kernel == Kernel::Word { 2 } else { 1 }),
            (input, 1),
        ]
        .into_iter()
        .enumerate()
        {
            if packed.is_some() && index == 0 {
                continue;
            }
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
    if let Some(pack) = packed {
        rom.extend_from_slice(&pack.image[32768..]);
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
    fn both_mirrors_read_the_complete_packed_weight_ranges() {
        let dir = Scratch::new("projection-banks").unwrap();
        let repo = crate::rombuild::repo_root_from_manifest();
        let weights = (0..convert::WEIGHT_BYTES)
            .map(|n| (n ^ (n >> 8)) as u8)
            .collect::<Vec<_>>();
        let pack = layout::plan(
            &weights,
            &vec![1; convert::SCALE_BYTES],
            &[2; convert::NORM_BYTES],
            &[3; convert::LUT_BYTES],
            &[4; 6227],
        )
        .unwrap();
        let wq: Vec<i8> = weights[32768..32768 + 4096]
            .iter()
            .map(|&x| x as i8)
            .collect();
        let w2_start = 32768 + 4096 + 2048 + 2048 + 4096 + 11008 + 11008;
        let w2: Vec<i8> = weights[w2_start..w2_start + 11008]
            .iter()
            .map(|&x| x as i8)
            .collect();
        for fast in [false, true] {
            let opts = Build {
                fast,
                timed: true,
                phase: None,
                kernel: Kernel::Chain,
                packed: Some(&pack),
            };
            let (rom, sums) = build(
                &repo,
                dir.path(),
                &opts,
                [(&wq, &[17; 64]), (&w2, &[-29; 172])],
            )
            .unwrap();
            let cpu = Cpu::run_traced(
                &rom,
                &RunOptions {
                    fast: false,
                    nmi_at: None,
                    bad_nmi: false,
                },
            )
            .unwrap();
            check_banks(&cpu, &pack, fast).unwrap();
            assert!(check_banks(&cpu, &pack, !fast).is_err());
            compare(&cpu.wram, &sums).unwrap();
        }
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
                &Build {
                    fast,
                    timed: false,
                    phase: None,
                    kernel,
                    packed: None,
                },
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
