//! Independently boot each phase and row so the opening beam position is matched.
use crate::{
    convert,
    cpu::{Cpu, RunOptions},
    emu, flag_path, mac,
    ref_model::IntTransformer,
    rombuild,
    scratch::Scratch,
    sfc,
};
use std::{fmt::Write, path::Path};
const MARKER: &[u8] = b"MAC-COST-ROW\0";
const FORMS: [&str; 3] = ["textbook", "word", "chain"];
const PHASES: [&str; 9] = [
    "wrapper",
    "stage",
    "correct",
    "prime",
    "useful",
    "complete",
    "repair-skipped",
    "repair-positive",
    "repair-negative",
];

struct Case<'a> {
    input: &'a [i8],
    weights: &'a [i8],
    address: u16,
    bank: u8,
}
struct Variant {
    form: usize,
    phase: usize,
    fast: bool,
    delay: u16,
    interrupt: Option<bool>,
}
struct Expected {
    correction: i16,
    acc: i32,
    fixups: u8,
    seed_low: u16,
    seed_correction: u16,
    seed_latch: u8,
}

// With zero weight, middle(product) is floor(prev_unsigned * current / 256).
// Compute the exact corrected sum and count signed low-word carry repairs
// from independent signed math, including the chain's *initial* correction.
fn oracle(row: &Case<'_>, v: &Variant) -> Expected {
    let x = row.input;
    let chain = v.form == 2;
    let mut prev = x[x.len() - 1] as u8;
    let errors: Vec<i32> = x
        .iter()
        .map(|&cur| {
            let e = (i32::from(prev) * i32::from(cur)) >> 8;
            prev = cur as u8;
            e
        })
        .collect();
    let correction = if chain {
        -(errors.iter().sum::<i32>()) as i16
    } else {
        0
    };
    let mut partial = i32::from(correction);
    let mut fixes = 0u8;
    for ((&w, &x), e) in row.weights.iter().zip(x).zip(errors) {
        let p = i32::from(w) * i32::from(x) + if chain { e } else { 0 };
        let low = partial as i16;
        if (i32::from(low) + p) < i32::from(i16::MIN) || (i32::from(low) + p) > i32::from(i16::MAX)
        {
            fixes += 1;
        }
        partial += p;
    }
    let dot = mac::dot(row.weights, x);
    assert_eq!(partial, dot);
    let seed_correction = if chain && matches!(v.phase, 2 | 5) {
        0x5a5a
    } else {
        correction as u16
    };
    let seed_low = if v.phase == 7 {
        0x7fff
    } else if v.phase == 8 {
        0x8000
    } else if matches!(v.phase, 3 | 5) {
        0x5555
    } else if v.phase == 4 {
        correction as u16
    } else {
        0
    };
    Expected {
        correction: if matches!(v.phase, 2 | 5) {
            correction
        } else {
            seed_correction as i16
        },
        acc: match v.phase {
            3 => i32::from(correction),
            4 | 5 => dot,
            6 => 1,
            7 => 32768,
            8 => -32769,
            _ => i32::from(seed_low as i16),
        },
        fixups: match v.phase {
            4 | 5 => fixes,
            7 | 8 => 1,
            _ => 0,
        },
        seed_low,
        seed_correction,
        seed_latch: if chain && v.phase == 4 {
            x[x.len() - 1] as u8
        } else if v.form == 1 && v.phase == 4 {
            0
        } else {
            0x65
        },
    }
}
fn measure(
    repo: &Path,
    core: &Path,
    row: &Case<'_>,
    v: &Variant,
) -> Result<((u16, u16), u32, String), String> {
    let exp = oracle(row, v);
    let width = row.input.len();
    let code = if v.fast { 0x80 } else { 0 };
    let data = code | row.bank;
    let mut defs = format!("WIDTH={width}\nCODE_BANK={code}\nWEIGHT_BANK={data}\n");
    writeln!(defs, "ROW_ADDRESS=${:04x}", row.address).unwrap();
    writeln!(
        defs,
        "FORM={}\nPHASE={}\nDELAY={}",
        v.form, v.phase, v.delay
    )
    .unwrap();
    writeln!(
        defs,
        "SEED_ACC={}\nSEED_CORRECTION={}\nSEED_LATCH={}",
        exp.seed_low, exp.seed_correction, exp.seed_latch
    )
    .unwrap();
    writeln!(
        defs,
        "FAST={}\nNMI_TEST={}\nCLOBBER={}",
        u8::from(v.fast),
        u8::from(v.interrupt.is_some()),
        u8::from(v.interrupt == Some(true))
    )
    .unwrap();
    let bank = rombuild::diagnostic_with_include(
        repo,
        "bench_mac_cost.s",
        &[],
        MARKER,
        Some(("mac_cost_input.inc", &defs)),
    )?;
    let mut rom = vec![0xff; 512 * 1024];
    rom[..32768].copy_from_slice(&bank);
    let at = bank
        .windows(MARKER.len())
        .position(|b| b == MARKER)
        .ok_or("row-cost directory absent")?
        + MARKER.len();
    let load_pc = u16::from_le_bytes([bank[at], bank[at + 1]]);
    let start = at + 2;
    let offset = usize::from(row.bank) * 32768 + usize::from(row.address) - 0x8000;
    let mut staged = Vec::new();
    let mut weights = Vec::new();
    for (&a, &w) in row.input.iter().zip(row.weights) {
        staged.push(a as u8);
        if v.form == 1 {
            staged.push(0);
            weights.push(0);
        }
        weights.push(w as u8);
    }
    if usize::from(row.address) + weights.len() > 65536 {
        return Err("row crosses data bank".into());
    }
    rom[offset..offset + weights.len()].copy_from_slice(&weights);
    for (dst, &x) in rom[start..start + width].iter_mut().zip(row.input) {
        *dst = x as u8;
    }
    let seed = &mut rom[start + width..start + 3 * width];
    seed.fill(0xa5);
    if !matches!(v.phase, 1 | 5) {
        seed[..staged.len()].copy_from_slice(&staged);
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    match (v.interrupt, sfc::preflight(&rom)) {
        (Some(true), Err(reason)) if reason.contains("stores $210D via $00:210D") => {}
        (Some(true), _) => {
            return Err("scroll-alias negative escaped its cartridge preflight".into())
        }
        (_, validation) => {
            validation?;
        }
    }
    if let Some(clobber) = v.interrupt {
        let run = emu::drive(core, &rom, None, 5, false, None)?;
        emu::projection_backdrop(run.frame.as_ref().ok_or("missing Mode 1 backdrop")?)?;
        let w = run.wram_prefix(0x600 + staged.len())?;
        let low = u16::from_le_bytes([w[0x12], w[0x13]]);
        let acc = mac::decode_acc(low, w[0x14]);
        // With x=w=-128, the second textbook operand shifts from -128 to -192.
        // A word carrier's old byte shifts 0->64; a chain carrier's 128->64.
        let delta = if clobber { [8192, -32, 32][v.form] } else { 0 };
        if w[0x10] != 1
            || w[0x30..0x32] != [0, 0]
            || w[0x38..0x3a] != [1, 0]
            || w[0x40..0x44] != [1, 0, 0, 0]
            || w[0x16..0x18] != [data, code]
            || acc != exp.acc + delta
            || w[0x600..0x600 + staged.len()] != staged
        {
            return Err(format!(
                "VBlank {} clobber={clobber}: expected {}, actual {acc}, RAM {:02x?}",
                FORMS[v.form],
                exp.acc + delta,
                &w[0x30..0x44]
            ));
        }
        let receipt = format!(
            "{} fast={} clobber={clobber} sum={acc}, signed oracle {}, one VBlank, blue field, sha256={}",
            FORMS[v.form], v.fast, exp.acc, sfc::sha256_hex(&rom)
        );
        return Ok(((0, 0), 0, receipt));
    }
    let cpu = Cpu::run_traced(
        &rom,
        &RunOptions {
            fast: false,
            nmi_at: None,
            bad_nmi: false,
        },
    )?;
    if cpu.memsel_writes.len() != 1
        || cpu.memsel_writes[0].value != u8::from(v.fast)
        || cpu.memsel_writes[0].op_bank != 0
    {
        return Err("incorrect speed selection".into());
    }
    let actual: Vec<_> = cpu
        .rom_reads
        .iter()
        .filter(|r| r.bank & 0x7f == row.bank || r.op_addr == load_pc)
        .collect();
    let n = if matches!(v.phase, 4 | 5) {
        weights.len()
    } else {
        0
    };
    if actual.len() != n
        || actual.iter().enumerate().any(|(i, r)| {
            r.bank != data
                || r.addr != row.address + i as u16
                || r.op_addr != load_pc
                || r.op_bank != code
                || r.op != 0xbd
        })
    {
        return Err("wrong issuing PC or effective weight address".into());
    }
    let run = emu::drive(core, &rom, Some((0x10, 1)), 4, false, None)?;
    let native = run.wram_prefix(0x600 + staged.len())?;
    for w in [cpu.wram.as_slice(), native] {
        let low = u16::from_le_bytes([w[0x12], w[0x13]]);
        let corr = i16::from_le_bytes([w[0x18], w[0x19]]);
        if w[0x10] != 1
            || mac::decode_acc(low, w[0x14]) != exp.acc
            || w[0x15] != exp.fixups
            || corr != exp.correction
            || w[0x16..0x18] != [data, code]
            || w[0x41..0x44] != [0, 0, 0]
            || w[0x600..0x600 + staged.len()] != staged
        {
            return Err(format!(
                "{} {} parity failed, RAM {:02x?}, expected sum {}, fixes {}, correction {}",
                FORMS[v.form],
                PHASES[v.phase],
                &w[0x10..0x1a],
                exp.acc,
                exp.fixups,
                exp.correction
            ));
        }
    }
    let (clocks, vy, hx) = crate::macbench::row_interval(native)?;
    let (field, ev, eh) = super::bus_mirrors::row_endpoint(native)?;
    let receipt = format!(
        "{}:{clocks}@field{field}:{ev}/{eh} sha256={} weight=${data:02x}:{:04x} pc=${code:02x}:{load_pc:04x} sum={} fixups={} marks={:02x?}/{:02x?}",
        PHASES[v.phase], sfc::sha256_hex(&rom), row.address, exp.acc, exp.fixups,
        &native[0x30..0x37], &native[0x38..0x3f]
    );
    Ok(((vy, hx), clocks, receipt))
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("mac-check --row-costs requires --core")?;
    let dir = Scratch::new("mac-row-cost")?;
    let fixture = args.iter().any(|a| a == "--fixture-model");
    let pack = if fixture {
        crate::projection::synthetic_pack(dir.path())?
    } else {
        let model =
            flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
        let tok = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
        convert::convert_stock(&model, &tok, dir.path(), false, false)?;
        crate::layout::from_tables(dir.path())?
    };
    let mut m = IntTransformer::load(dir.path())?;
    let inputs = m.projection_inputs(1, 0);
    let snapshot = emu::CoreSnapshot::new(&core)?;
    let model = if fixture {
        "Synthetic model"
    } else {
        "Pinned stories260K BOS"
    };
    let mut out = format!(
        "{model}. Columns: wrapper, stage, correction, prime, useful, complete. Each includes the same protected call/return. Separate boots.\nCore {} SHA256 {}. {}, {}.\n",
        core.display(), snapshot.sha256, rombuild::tool_version("ca65")?, rombuild::tool_version("ld65")?
    );
    for ((name, input), matrix) in [("l0_wq", &inputs[0]), ("l0_w2", &inputs[1])]
        .into_iter()
        .zip([&m.layers[0].wq, &m.layers[0].w2])
    {
        let width = input.bytes.len();
        let address = 0x8000 + (pack.offsets[&format!("{name} weights")] % 32768) as u16;
        let bank = pack.offsets[&format!("{name} weights")] / 32768;
        if !(1..16).contains(&bank) {
            return Err("row outside 512 KiB board data banks".into());
        }
        let extreme = vec![-128i8; width];
        for (kind, acts, w) in [
            ("representative", input.bytes.as_slice(), &matrix.w[..width]),
            ("carry", &extreme[..], &extreme[..]),
        ] {
            let row = Case {
                input: acts,
                weights: w,
                address,
                bank: bank as u8,
            };
            if kind == "carry" && width == 172 {
                for fast in [false, true] {
                    for form in 0..FORMS.len() {
                        for clobber in [false, true] {
                            let v = Variant {
                                form,
                                phase: 5,
                                fast,
                                delay: 1,
                                interrupt: Some(clobber),
                            };
                            let (_, _, receipt) = measure(repo, &snapshot.path, &row, &v)?;
                            writeln!(out, "VBlank control: {receipt}").unwrap();
                        }
                    }
                }
            }
            for fast in [false, true] {
                for delay in [1, 73] {
                    let mut common = None;
                    for (form, label) in FORMS.iter().enumerate() {
                        let mut clocks = Vec::new();
                        let mut details = Vec::new();
                        for phase in 0..6 {
                            let v = Variant {
                                fast,
                                delay,
                                form,
                                phase,
                                interrupt: None,
                            };
                            let (start, ticks, receipt) = measure(repo, &snapshot.path, &row, &v)?;
                            if common.replace(start).is_some_and(|p| p != start) {
                                return Err("mismatched opening H/V".into());
                            }
                            clocks.push(ticks);
                            details.push(receipt);
                        }
                        let speed = if fast { "fast" } else { "slow" };
                        writeln!(out, "{name} {kind} {speed} delay={delay} {label} start={common:?} clocks={clocks:?}").unwrap();
                        writeln!(out, "  {}", details.join("\n  ")).unwrap();
                        if kind == "carry" && width == 172 && form == 0 {
                            for phase in 6..9 {
                                let v = Variant {
                                    fast,
                                    delay,
                                    form,
                                    phase,
                                    interrupt: None,
                                };
                                let (start, _, receipt) = measure(repo, &snapshot.path, &row, &v)?;
                                if Some(start) != common {
                                    return Err("mismatched repair start".into());
                                }
                                writeln!(out, "  {receipt}").unwrap();
                            }
                        }
                    }
                }
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_scale_rows_predict_individual_repair_counts_and_cyclic_correction() {
        for width in [64usize, 172] {
            let input = vec![-128; width];
            for (weight, per_column) in [(-128, 16384), (127, -16256)] {
                let weights = vec![weight; width];
                let row = Case {
                    input: &input,
                    weights: &weights,
                    address: 0xab00,
                    bank: 3,
                };
                for form in 0..3 {
                    let v = Variant {
                        form,
                        phase: 5,
                        fast: false,
                        delay: 1,
                        interrupt: None,
                    };
                    let e = oracle(&row, &v);
                    assert_eq!(e.acc, width as i32 * per_column);
                    assert_eq!(e.correction, if form == 2 { width as i16 * 64 } else { 0 });
                    // The signed overflow repair moves the high part by one each time.
                    assert_eq!(
                        i32::from(e.fixups),
                        (e.acc - i32::from(e.acc as i16)).abs() / 65536
                    );
                }
            }
        }
    }
}
