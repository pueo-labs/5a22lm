//! Cross opcode and weight LoROM mirrors independently for one real row.
use crate::{
    convert,
    cpu::{Cpu, RunOptions},
    emu, flag_path, layout, mac,
    ref_model::IntTransformer,
    rombuild,
    scratch::Scratch,
    sfc,
};
use std::{fmt::Write, path::Path};

const MARKER: &[u8] = b"MAC-ROW-MIRRORS\0";

#[derive(Clone, Copy)]
struct Mirror {
    code: u8,
    data: u8,
}

struct Image {
    rom: Vec<u8>,
    load_pc: u16,
    kernel_sha: String,
    address: u16,
    width: usize,
    mirror: Mirror,
}

fn image(
    repo: &Path,
    pack: &layout::Packed,
    offset: usize,
    input: &[i8],
    mirror: Mirror,
    delay: u16,
) -> Result<Image, String> {
    let address = 0x8000 + (offset % 32768) as u16;
    let defs = format!(
        "ROW_WIDTH={}\nROW_ADDRESS=${address:04x}\nCODE_BANK={}\nWEIGHT_BANK={}\nDELAY={delay}\n",
        input.len(),
        mirror.code,
        mirror.data
    );
    let mut bank = rombuild::diagnostic_with_include(
        repo,
        "bench_mac_bus.s",
        &[],
        MARKER,
        Some(("mac_bus_input.inc", &defs)),
    )?;
    let at = bank
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing row receipt")?
        + MARKER.len();
    let load_pc = u16::from_le_bytes([bank[at], bank[at + 1]]);
    let pc = usize::from(
        load_pc
            .checked_sub(0x8000)
            .ok_or("row load outside LoROM")?,
    );
    let [lo, hi] = address.to_le_bytes();
    if bank.get(pc..pc + 3) != Some(&[0xbd, lo, hi]) {
        return Err(
            "linked weight instruction must be LDA absolute,X at the canonical address".into(),
        );
    }
    for (out, &byte) in bank[at + 2..at + 2 + input.len()].iter_mut().zip(input) {
        *out = byte as u8;
    }
    let extent = at + 2 + input.len();
    let [start, end] = std::array::from_fn(|i| {
        u16::from_le_bytes([bank[extent + 2 * i], bank[extent + 2 * i + 1]])
    });
    if start < 0x8000 || !(start..end).contains(&load_pc) || end > 0xffc0 {
        return Err("invalid signed row code range".into());
    }
    let kernel_sha = sfc::sha256_hex(&bank[usize::from(start - 0x8000)..usize::from(end - 0x8000)]);
    let mut rom = pack.image.clone();
    rom[..32768].copy_from_slice(&bank);
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    pack.verify_cartridge(&rom, true)?;
    Ok(Image {
        rom,
        kernel_sha,
        load_pc,
        address,
        width: input.len(),
        mirror,
    })
}

fn verify_result(w: &[u8], sum: i32, mirror: Mirror) -> Result<(), String> {
    let w = w.get(..0x18).ok_or("missing row result")?;
    let result = mac::decode_acc(u16::from_le_bytes([w[0x12], w[0x13]]), w[0x14]);
    if w[0x10] != 1 || result != sum {
        return Err(format!("row dot product {result}, expected {sum}"));
    }
    if w[0x16..0x18] != [mirror.code, mirror.data] {
        return Err(format!(
            "unexpected opcode/weight banks {:02X?}",
            &w[0x16..0x18]
        ));
    }
    Ok(())
}

fn trace(image: &Image, sum: i32) -> Result<(), String> {
    let cpu = Cpu::run_traced(
        &image.rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    verify_result(&cpu.wram, sum, image.mirror)?;
    if cpu.memsel_writes.len() != 1
        || cpu.memsel_writes[0].value != 1
        || cpu.memsel_writes[0].op_bank != 0
    {
        return Err("wrong MEMSEL setup".into());
    }
    let mut reads = cpu
        .rom_reads
        .iter()
        .filter(|r| r.op_addr == image.load_pc || (1..=9).contains(&(r.bank & 0x7f)));
    for i in 0..image.width {
        let r = reads.next().ok_or("missing packed weight read")?;
        if (r.op_bank, r.op_addr, r.op, r.bank, r.addr)
            != (
                image.mirror.code,
                image.load_pc,
                0xbd,
                image.mirror.data,
                image.address + i as u16,
            )
        {
            return Err(format!("wrong bus transaction for column {i}: {r:?}"));
        }
    }
    if reads.next().is_some() {
        return Err("unexpected extra packed weight read".into());
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark {
    frame: u16,
    field: u8,
    h: u16,
    v: u16,
}

fn read_mark(w: &[u8], at: usize) -> Result<Mark, String> {
    let record = w.get(at..at + 7).ok_or("missing row H/V sample")?;
    let (h, v) = emu::hv_counters(&record[2..6]).ok_or("invalid row H/V sample")?;
    if record[6] & 0x10 != 0 {
        return Err("row comparison requires NTSC".into());
    }
    Ok(Mark {
        frame: u16::from_le_bytes([record[0], record[1]]),
        field: record[6] >> 7,
        h,
        v,
    })
}

fn elapsed(start: Mark, end: Mark, after: u8) -> Result<u32, String> {
    if start.frame != end.frame
        || end.frame != u16::from(after)
        || start.field != end.field
        || start.v >= 224
        || end.v >= 224
    {
        return Err("row interval crosses a field, VBlank, or the safe visible window".into());
    }
    let tick = |m: Mark| u32::from(m.v) * 1364 + u32::from(m.h) * 4;
    tick(end)
        .checked_sub(tick(start))
        .filter(|&n| n > 0)
        .ok_or_else(|| "empty or reversed row interval".into())
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let core =
        flag_path(args, "--core").ok_or("mac-check --bus-split needs --core <libretro.so>")?;
    let dir = Scratch::new("mac-row-mirrors")?;
    let fixture = args.iter().any(|a| a == "--fixture-model");
    let pack = if fixture {
        crate::projection::synthetic_pack(dir.path())?
    } else {
        let model =
            flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
        let vocab =
            flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
        convert::convert_stock(&model, &vocab, dir.path(), false, false)?;
        layout::from_tables(dir.path())?
    };
    let mut reference = IntTransformer::load(dir.path())?;
    let inputs = reference.projection_inputs(1, 0);
    let mut report = format!(
        "{} BOS position zero. Columns (PBR/weight mirror): low/low, low/high, high/low, high/high.\n",
        if fixture {
            "Synthetic fixture"
        } else {
            "Pinned stories260K"
        }
    );
    for (input, name, matrix) in [
        (&inputs[0], "l0_wq", &reference.layers[0].wq),
        (&inputs[1], "l0_w2", &reference.layers[0].w2),
    ] {
        let width = input.bytes.len();
        let offset = pack.offsets[&format!("{name} weights")];
        let data = (offset / 32768) as u8;
        let sum = mac::dot(&matrix.w[..width], &input.bytes);
        let mut kernel_identity = None;
        for delay in [1, 73] {
            let mut matched_start = None;
            let mut clocks = Vec::new();
            let mut ends = Vec::new();
            let mut rom_digests = Vec::new();
            for (code, high_data) in [(0, false), (0, true), (0x80, false), (0x80, true)] {
                let mirror = Mirror {
                    code,
                    data: data | if high_data { 0x80 } else { 0 },
                };
                let image = image(repo, &pack, offset, &input.bytes, mirror, delay)?;
                trace(&image, sum)?;
                let observed = emu::drive(&core, &image.rom, Some((0x10, 1)), 4, false, None)?;
                let w = observed.wram_prefix(0x41)?;
                verify_result(w, sum, mirror)?;
                // The other data mirror aliases exactly the same signed weights.
                // Arithmetic alone cannot catch this wrong bank attribution.
                let wrong = Mirror {
                    code,
                    data: mirror.data ^ 0x80,
                };
                if verify_result(w, sum, wrong).is_ok() {
                    return Err("wrong weight mirror accepted".into());
                }
                let start = read_mark(w, 0x30)?;
                let end = read_mark(w, 0x38)?;
                if matched_start
                    .replace(start)
                    .is_some_and(|other| other != start)
                {
                    return Err(format!("unmatched row start {start:?}"));
                }
                let span = elapsed(start, end, w[0x40])?;
                if elapsed(
                    start,
                    Mark {
                        frame: end.frame.wrapping_add(2),
                        ..end
                    },
                    w[0x40],
                )
                .is_ok()
                {
                    return Err("ambiguous multi-field span accepted".into());
                }
                let identity = (image.load_pc, image.kernel_sha);
                if kernel_identity.get_or_insert_with(|| identity.clone()) != &identity {
                    return Err(
                        "signed row kernel bytes or weight load PC changed between mappings".into(),
                    );
                }
                rom_digests.push(sfc::sha256_hex(&image.rom));
                clocks.push(span);
                ends.push((end.v, end.h));
            }
            let (row_pc, _) = kernel_identity.as_ref().ok_or("missing row code")?;
            writeln!(report,"{name} row 0, width {width}, dot {sum}, LDA abs,X PC ${row_pc:04X}, weight ${data:02X}:${:04X}, delay {delay}, start {:?}, end (V,H) {ends:?}, master clocks {clocks:?}",0x8000+offset%32768,matched_start.unwrap()).unwrap();
            writeln!(report, "ROM SHA256 {}", rom_digests.join(" ")).unwrap();
        }
    }
    Ok(report)
}

/// The same NTSC and single-visible-field gates apply to the layout comparison.
pub(crate) fn row_interval(w: &[u8]) -> Result<(u32, u16, u16), String> {
    let start = read_mark(w, 0x30)?;
    let end = read_mark(w, 0x38)?;
    let after = *w.get(0x40).ok_or("missing row field count")?;
    Ok((elapsed(start, end, after)?, start.v, start.h))
}

pub(super) fn row_endpoint(w: &[u8]) -> Result<(u8, u16, u16), String> {
    let end = read_mark(w, 0x38)?;
    Ok((end.field, end.v, end.h))
}
