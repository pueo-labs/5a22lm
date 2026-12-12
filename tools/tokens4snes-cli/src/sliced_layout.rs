//! Compare a 64-bank row-interleaved cartridge to the stock compact placement.
use super::{Packed, BANK};
use crate::{
    convert,
    cpu::{Cpu, RunOptions},
    emu, flag_path, mac,
    ref_model::IntTransformer,
    rombuild,
    scratch::Scratch,
    sfc,
};
use std::{collections::BTreeMap, fmt::Write, path::Path};

const BANK_COUNT: usize = 64;
const DATA_START: usize = 0x3000;
const HEADER: usize = 0x7fc0;
const MARKER: &[u8] = b"MAC-ROW-MIRRORS\0";

/// All offsets are file offsets. A range list reconstructs one canonical tensor
/// in row order, including each row's two scale bytes.
type Ranges = BTreeMap<String, Vec<(usize, usize)>>;
struct Sliced {
    image: Vec<u8>,
    ranges: Ranges,
    payload: [usize; BANK_COUNT],
}

fn check_window(at: usize, len: usize) -> Result<(), String> {
    let last = at
        .checked_add(len)
        .and_then(|end| end.checked_sub(1))
        .ok_or("invalid extent")?;
    if len == 0
        || last / BANK >= BANK_COUNT
        || at / BANK != last / BANK
        || at % BANK < DATA_START
        || (at / BANK == 0 && last >= HEADER)
    {
        return Err(format!(
            "range {at:#x}+{len} crosses a window or reservation"
        ));
    }
    Ok(())
}

fn slice(compact: &Packed) -> Result<Sliced, String> {
    let mut ranges = Ranges::new();
    let mut cursor = DATA_START;
    for matrix in convert::matrix_shapes() {
        for (part, width) in [("weights", matrix.n_in), ("scales", 2)] {
            let name = format!("{} {part}", matrix.name);
            let rows = (0..matrix.n_out)
                .map(|r| {
                    (
                        r % BANK_COUNT * BANK + cursor + r / BANK_COUNT * width,
                        width,
                    )
                })
                .collect();
            ranges.insert(name, rows);
            cursor += matrix.n_out.div_ceil(BANK_COUNT) * width;
        }
    }
    for (bank, name) in [(1, "norms"), (2, "lookup tables"), (3, "tokenizer")] {
        ranges.insert(
            name.into(),
            vec![(bank * BANK + cursor, compact.lengths[name])],
        );
    }
    let mut sliced = Sliced {
        image: vec![0xff; BANK * BANK_COUNT],
        ranges,
        payload: [0; BANK_COUNT],
    };
    let mut occupied = Vec::new();
    for (name, rows) in &sliced.ranges {
        let mut src = compact.offsets[name];
        for &(at, len) in rows {
            check_window(at, len)?;
            sliced.image[at..at + len].copy_from_slice(&compact.image[src..src + len]);
            sliced.payload[at / BANK] += len;
            src += len;
            occupied.push((at, at + len));
        }
    }
    occupied.sort_unstable();
    if occupied.windows(2).any(|r| r[0].1 > r[1].0) {
        return Err("overlapping sliced ranges".into());
    }
    verify(compact, &sliced.ranges, &sliced.image)?;
    Ok(sliced)
}

fn verify(compact: &Packed, ranges: &Ranges, image: &[u8]) -> Result<(), String> {
    if image.len() != BANK * BANK_COUNT || !ranges.keys().eq(compact.offsets.keys()) {
        return Err("wrong sliced image or tensor set".into());
    }
    for (name, &start) in &compact.offsets {
        let mut at = start;
        for &(dst, len) in &ranges[name] {
            check_window(dst, len)?;
            if image.get(dst..dst + len) != compact.image.get(at..at + len) {
                return Err(format!("{name} differs at file {dst:#x}"));
            }
            at += len;
        }
        if at - start != compact.lengths[name] {
            return Err(format!("wrong reconstructed length for {name}"));
        }
    }
    Ok(())
}

/// A canonical operand walk. Bank transitions count only consecutive weight and
/// scale reads, in row order, with no assumed instruction or activation fetches.
fn layer_traffic(
    compact: &Packed,
    sliced: &Sliced,
    layer: usize,
) -> Result<(usize, [usize; 2]), String> {
    let mut last = [None; 2];
    let mut changes = [0; 2];
    let mut bytes = 0;
    for matrix in convert::matrix_shapes()
        .into_iter()
        .filter(|m| m.name.starts_with(&format!("l{layer}_")))
    {
        let weights = format!("{} weights", matrix.name);
        let scales = format!("{} scales", matrix.name);
        let weight_rows = &sliced.ranges[&weights];
        let scale_rows = &sliced.ranges[&scales];
        if weight_rows.len() != matrix.n_out || scale_rows.len() != matrix.n_out {
            return Err(format!("{} has an incomplete row directory", matrix.name));
        }
        for (row, (&weight, &scale)) in weight_rows.iter().zip(scale_rows).enumerate() {
            for (key, width, (sliced_at, sliced_width)) in
                [(&weights, matrix.n_in, weight), (&scales, 2, scale)]
            {
                let packed_at = compact.offsets[key] + row * width;
                if sliced_width != width
                    || compact.image[packed_at..packed_at + width]
                        != sliced.image[sliced_at..sliced_at + width]
                {
                    return Err(format!("layer {layer}, {key} row {row} operand mismatch"));
                }
                let banks = [packed_at / BANK, sliced_at / BANK];
                for i in 0..2 {
                    if last[i].replace(banks[i]).is_some_and(|b| b != banks[i]) {
                        changes[i] += 1;
                    }
                }
                bytes += width;
            }
        }
    }
    Ok((bytes, changes))
}

struct Linked {
    bank: Vec<u8>,
    at: usize,
    first: u16,
    start: u16,
    end: u16,
}

struct Mapping {
    code: usize,
    data: usize,
    kernel: usize,
    capacity: usize,
}
fn link(
    repo: &Path,
    width: usize,
    addr: usize,
    unrolled: bool,
    map: Mapping,
) -> Result<Linked, String> {
    let Mapping {
        code,
        data,
        kernel,
        capacity,
    } = map;
    let specialization = if unrolled { "UNROLLED_ROW=1\n" } else { "" };
    let memsel = usize::from(code != 0);
    let defs = format!("LAYOUT_BENCH=1\nKERNEL_BANK={kernel}\n{specialization}ROW_WIDTH={width}\nROW_ADDRESS=${addr:x}\nCODE_BANK={code}\nWEIGHT_BANK={data}\nDELAY=1\nMEMSEL_VALUE={memsel}\nROM_CAPACITY={capacity}\n");
    let bank = rombuild::diagnostic_with_include(
        repo,
        "bench_mac_bus.s",
        &[],
        MARKER,
        Some(("mac_bus_input.inc", &defs)),
    )?;
    let at = bank
        .windows(MARKER.len())
        .position(|p| p == MARKER)
        .ok_or("missing layout marker")?
        + MARKER.len();
    let first = u16::from_le_bytes([bank[at], bank[at + 1]]);
    let extent = at + 2 + width;
    let word = |i: usize| u16::from_le_bytes([bank[i], bank[i + 1]]);
    let (start, end) = (word(extent), word(extent + 2));
    if !(start..end).contains(&first) || end > 0xa000 || extent + 4 > DATA_START {
        return Err("linked kernel crosses code reservation".into());
    }
    Ok(Linked {
        bank,
        at,
        first,
        start,
        end,
    })
}

/// Each distinct absolute weight address gets one assembled body. Rows 0..63
/// for a slot share that body and select their weight bank with DBR.
type InstalledSlots = (Vec<u8>, BTreeMap<(String, usize), usize>, usize);
fn install_slots(repo: &Path, sliced: &Sliced, fast: bool) -> Result<InstalledSlots, String> {
    let mut image = sliced.image.clone();
    let mut slots = BTreeMap::new();
    let mut total = 0;
    let code = if fast { 0x80 } else { 0 };
    for matrix in convert::matrix_shapes() {
        let key = format!("{} weights", matrix.name);
        for row in (0..matrix.n_out).step_by(BANK_COUNT) {
            let b = slots.len() + 1;
            if b >= BANK_COUNT {
                return Err("too many unrolled code banks".into());
            }
            let addr = 0x8000 + sliced.ranges[&key][row].0 % BANK;
            let body = link(
                repo,
                matrix.n_in,
                addr,
                true,
                Mapping {
                    code,
                    data: code,
                    kernel: code + b,
                    capacity: 11,
                },
            )?;
            let lo = usize::from(body.start) - 0x8000;
            let hi = usize::from(body.end) - 0x8000;
            image[b * BANK + lo..b * BANK + hi].copy_from_slice(&body.bank[lo..hi]);
            slots.insert((key.clone(), row / BANK_COUNT), b);
            total += hi - lo;
        }
    }
    verify_payload_slots(sliced, &image)?;
    Ok((image, slots, total))
}

fn verify_payload_slots(sliced: &Sliced, image: &[u8]) -> Result<(), String> {
    for ranges in sliced.ranges.values() {
        for &(start, len) in ranges {
            if image[start..start + len] != sliced.image[start..start + len] {
                return Err("slot code overwrote payload".into());
            }
        }
    }
    Ok(())
}

struct Sample<'a> {
    base: &'a [u8],
    slot_bank: usize,
    offset: usize,
    input: &'a [i8],
    expected: i32,
    unrolled: bool,
    fast: bool,
}

fn measure(
    repo: &Path,
    core: &Path,
    compact: &Packed,
    sliced: &Sliced,
    s: &Sample<'_>,
) -> Result<((u16, u16), String), String> {
    let code = if s.fast { 0x80 } else { 0 };
    let data = code + s.offset / BANK;
    let addr = 0x8000 + s.offset % BANK;
    let capacity = if s.base.len() == compact.image.len() {
        9
    } else {
        11
    };
    let kernel = code + s.slot_bank;
    let Linked {
        mut bank,
        at,
        first,
        start,
        end,
    } = link(
        repo,
        s.input.len(),
        addr,
        s.unrolled,
        Mapping {
            code,
            data,
            kernel,
            capacity,
        },
    )?;
    for (dst, &x) in bank[at + 2..].iter_mut().zip(s.input) {
        *dst = x as u8;
    }
    let mut rom = s.base.to_vec();
    rom[..DATA_START].copy_from_slice(&bank[..DATA_START]);
    if s.slot_bank != 0 {
        let slot = s.slot_bank * BANK;
        let lo = usize::from(start) - 0x8000;
        let hi = usize::from(end) - 0x8000;
        if rom[slot + lo..slot + hi] != bank[lo..hi] {
            return Err("selected slot differs from linked body".into());
        }
        rom[lo..hi].fill(0xea);
    }
    rom[HEADER..BANK].copy_from_slice(&bank[HEADER..]);
    sfc::fix_lorom_checksum(&mut rom)?;
    let header = sfc::inspect(&rom)?;
    if header.fastrom != s.fast || usize::from(header.rom_size_byte) != capacity {
        return Err("unexpected assembled mapping".into());
    }
    sfc::preflight(&rom)?;
    if capacity == 9 {
        compact.verify_cartridge(&rom, s.fast)?;
    } else {
        verify(compact, &sliced.ranges, &rom)?;
    }
    let cpu = Cpu::run_traced(
        &rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    let mut reads = cpu
        .rom_reads
        .iter()
        .filter(|r| (start..end).contains(&r.op_addr));
    for i in 0..s.input.len() {
        let r = reads.next().ok_or("missing row operand read")?;
        if usize::from(r.op_bank) != kernel
            || usize::from(r.bank) != data
            || usize::from(r.addr) != addr + i
            || r.op != if s.unrolled { 0xad } else { 0xbd }
            || ((i == 0 || !s.unrolled) && r.op_addr != first)
        {
            return Err(format!(
                "row operand {i} read from unexpected address {r:?}"
            ));
        }
    }
    if reads.next().is_some() {
        return Err("extra ROM operand read within row".into());
    }
    let result = emu::drive(core, &rom, Some((0x10, 1)), 4, false, None)?;
    let native = result.wram_prefix(0x41)?;
    for w in [cpu.wram.as_slice(), native] {
        let actual = mac::decode_acc(u16::from_le_bytes([w[0x12], w[0x13]]), w[0x14]);
        if w[0x10] != 1
            || actual != s.expected
            || usize::from(w[0x16]) != kernel
            || usize::from(w[0x17]) != data
        {
            return Err(format!(
                "row parity or bank failed: {actual} vs {}",
                s.expected
            ));
        }
    }
    let (clocks, v, h) = crate::macbench::row_interval(native)?;
    let kib = rom.len() / 1024;
    let speed = if s.fast { "FastROM" } else { "SlowROM" };
    let form = if s.unrolled { "unrolled" } else { "counted" };
    let expected = s.expected;
    let bytes = end - start;
    let receipt = format!("{kib} KiB {speed} {form} ${kernel:02X}:{first:04X} -> ${data:02X}:{addr:04X}, dot {expected}, {bytes} kernel bytes, start (V,H) ({v},{h}), {clocks} master clocks");
    Ok(((v, h), receipt))
}

pub(super) fn compare(repo: &Path, args: &[String]) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("layout --sliced needs --core <libretro.so>")?;
    let scratch = Scratch::new("layout-64")?;
    let compact = if args.iter().any(|a| a == "--fixture-model") {
        crate::projection::synthetic_pack(scratch.path())?
    } else {
        let model =
            flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
        let tok = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
        convert::convert_stock(&model, &tok, scratch.path(), false, false)?;
        super::from_tables(scratch.path())?
    };
    let sliced = slice(&compact)?;
    let mut out = format!(
        "64-bank payload by bank 00..3F: {:?}; {} canonical ranges, {} bytes\n",
        sliced.payload,
        compact.offsets.len(),
        sliced.payload.iter().sum::<usize>()
    );
    for l in 0..convert::N_LAYERS {
        let (bytes, changes) = layer_traffic(&compact, &sliced, l)?;
        writeln!(out,"layer {l} weight+scale walk {bytes} bytes, compact/sliced bank transitions {changes:?}").unwrap();
    }
    let mut reference = IntTransformer::load(scratch.path())?;
    let inputs = reference.projection_inputs(1, 0);
    let slots = [
        install_slots(repo, &sliced, false)?,
        install_slots(repo, &sliced, true)?,
    ];
    writeln!(
        out,
        "{} linked slot kernels, {} bytes",
        slots[0].1.len(),
        slots[0].2
    )
    .unwrap();
    for (name, input, matrix) in [
        ("l0_wq", &inputs[0], &reference.layers[0].wq),
        ("l0_w2", &inputs[1], &reference.layers[0].w2),
    ] {
        let row = 63;
        let width = input.bytes.len();
        let key = format!("{name} weights");
        let expected = mac::dot(&matrix.w[row * width..(row + 1) * width], &input.bytes);
        writeln!(out, "{name} row {row}, {} columns", width).unwrap();
        for fast in [false, true] {
            let (image, code_banks, _) = &slots[usize::from(fast)];
            let compact_row = compact.offsets[&key] + row * width;
            let sliced_row = sliced.ranges[&key][row].0;
            let slot = code_banks[&(key.clone(), row / BANK_COUNT)];
            let mut phase = None;
            for (base, offset, unrolled, slot_bank) in [
                (&compact.image, compact_row, false, 0),
                (image, sliced_row, false, 0),
                (&compact.image, compact_row, true, 0),
                (image, sliced_row, true, slot),
            ] {
                let s = Sample {
                    slot_bank,
                    base,
                    offset,
                    input: &input.bytes,
                    expected,
                    unrolled,
                    fast,
                };
                let (start, receipt) = measure(repo, &core, &compact, &sliced, &s)?;
                if phase.replace(start).is_some_and(|p| p != start) {
                    return Err("layout runs began at different H/V phases".into());
                }
                writeln!(out, "{receipt}").unwrap();
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn damaged_sliced_tied_row_and_assembler_window_fail() {
        let tmp = Scratch::new("sliced-negative").unwrap();
        let compact = crate::projection::synthetic_pack(tmp.path()).unwrap();
        let mut sliced = slice(&compact).unwrap();
        let (at, len) = sliced.ranges["emb weights"][511];
        sliced.image[at + len - 1] ^= 1;
        assert!(verify(&compact, &sliced.ranges, &sliced.image)
            .unwrap_err()
            .contains("emb weights"));
        let repo = rombuild::repo_root_from_manifest();
        let err = link(
            &repo,
            64,
            0xfff0,
            false,
            Mapping {
                code: 0,
                data: 63,
                kernel: 1,
                capacity: 11,
            },
        )
        .err()
        .expect("assembler accepted crossed row");
        assert!(err.contains("row crosses LoROM window"), "{err}");
    }

    #[test]
    fn rejects_crossed_row_and_full_classifier_on_header_bank() {
        assert!(check_window(2 * BANK - 16, 64).is_err());
        assert!(check_window(0, BANK).is_err());
        assert!(check_window(HEADER - 32, 64).is_err());
        assert!(check_window(63 * BANK + DATA_START, 172).is_ok());
    }
}
