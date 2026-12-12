//! Check a compact stock LoROM allocation entirely in memory.
use crate::{convert, flag_path, scratch::Scratch, sfc};
use std::{collections::BTreeMap, fmt::Write, path::Path};

#[path = "sliced_layout.rs"]
mod sliced;

const BANK: usize = 32 * 1024;
const BANKS: usize = 16;

struct Piece<'a> {
    name: String,
    data: &'a [u8],
    offset: usize,
}

pub struct Packed {
    pub image: Vec<u8>,
    pub offsets: BTreeMap<String, usize>,
    lengths: BTreeMap<String, usize>,
    report: String,
}

/// Compare the occupied converter ranges against the final linked stock image.
/// Banks 0 and 10..15 contain executable code and cartridge-specific assets.
impl Packed {
    pub fn verify_cartridge(&self, rom: &[u8], fast: bool) -> Result<String, String> {
        if rom.len() != BANK * BANKS {
            return Err("stock packed layout needs a 512 KiB cartridge".into());
        }
        let mut bytes = 0;
        for (name, &offset) in &self.offsets {
            let size = self.lengths[name];
            let bank = offset / BANK;
            let address = 0x8000 + offset % BANK;
            let bus_bank = bank + if fast { 0x80 } else { 0 };
            if !(1..=9).contains(&bank) || size > 0x10000 - address {
                return Err(format!(
                    "{name} at ${bus_bank:02X}:{address:04X} overlaps a reserved bank or exceeds its LoROM window"
                ));
            }
            let expected = &self.image[offset..offset + size];
            if let Some(i) = rom[offset..offset + size]
                .iter()
                .zip(expected)
                .position(|(a, b)| a != b)
            {
                return Err(format!(
                    "{name} differs at ${bus_bank:02X}:{:04X} (file 0x{:05X}): expected ${:02X}, found ${:02X}",
                    address + i,
                    offset + i,
                    expected[i],
                    rom[offset + i]
                ));
            }
            bytes += size;
        }
        Ok(format!(
            "{} complete canonical ranges matched {bytes} cartridge bytes in data banks 01..09",
            self.offsets.len()
        ))
    }
}

pub fn check(repo: &Path, args: &[String]) -> Result<String, String> {
    if args.iter().any(|a| a == "--sliced") {
        return sliced::compare(repo, args);
    }
    let temp = Scratch::new("layout")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let tok = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &tok, temp.path(), false, false)?;
    Ok(from_tables(temp.path())?.report)
}

pub fn from_tables(dir: &Path) -> Result<Packed, String> {
    let read = |name, cap| sfc::read_capped(&dir.join(name), cap);
    let weights = read("weights.i8", convert::WEIGHT_BYTES)?;
    let scales = read("scales.u8", convert::SCALE_BYTES)?;
    let norms = read("norms.i16", convert::NORM_BYTES)?;
    let luts = read("luts.bin", convert::LUT_BYTES)?;
    convert::validate_arithmetic_tables(&scales, &luts)?;
    let tokenizer = read("tokenizer.bin", convert::TOK_READ_CAP)?;
    plan(&weights, &scales, &norms, &luts, &tokenizer)
}

pub(crate) fn plan(
    weights: &[u8],
    scales: &[u8],
    norms: &[u8],
    luts: &[u8],
    tok: &[u8],
) -> Result<Packed, String> {
    if weights.len() != convert::WEIGHT_BYTES
        || scales.len() != convert::SCALE_BYTES
        || norms.len() != convert::NORM_BYTES
        || luts.len() != convert::LUT_BYTES
    {
        return Err("canonical-v1 geometry mismatch".into());
    }
    let mut pieces = Vec::new();
    let mut w = 0;
    let mut s = 0;
    for m in convert::matrix_shapes() {
        let end = w + m.n_in * m.n_out;
        pieces.push(Piece {
            name: format!("{} weights", m.name),
            data: &weights[w..end],
            offset: 0,
        });
        w = end;
        let end = s + 2 * m.n_out;
        pieces.push(Piece {
            name: format!("{} scales", m.name),
            data: &scales[s..end],
            offset: 0,
        });
        s = end;
    }
    for (name, data) in [
        ("norms", norms),
        ("lookup tables", luts),
        ("tokenizer", tok),
    ] {
        pieces.push(Piece {
            name: name.to_string(),
            data,
            offset: 0,
        });
    }

    // Stable order for equal sizes. Leave bank zero to reset, vectors and code.
    pieces.sort_by_key(|p| std::cmp::Reverse(p.data.len()));
    let mut used = [0usize; BANKS];
    let mut packed = vec![0xff; BANK * BANKS];
    for p in &mut pieces {
        let bank = (1..BANKS)
            .find(|&b| p.data.len() <= BANK - used[b])
            .ok_or_else(|| format!("no complete window for {}", p.name))?;
        p.offset = bank * BANK + used[bank];
        let end = p.offset + p.data.len();
        packed[p.offset..end].copy_from_slice(p.data);
        used[bank] += p.data.len();
    }
    verify(&packed, &pieces)?;
    let mut out = String::from(
        "Compact 512 KiB candidate, canonical payload round trip passed. Bank 00 reserved for code, header and vectors.\n",
    );
    for p in &pieces {
        let bank = p.offset / BANK;
        let start = 0x8000 + p.offset % BANK;
        writeln!(
            out,
            "{:02X}:{:04X} ({:02X}:{:04X} fast) {:5} bytes {}",
            bank,
            start,
            bank + 0x80,
            start,
            p.data.len(),
            p.name
        )
        .unwrap();
    }
    for (bank, &bytes) in used.iter().enumerate().skip(1) {
        writeln!(
            out,
            "bank {bank:02X}: {bytes} payload, {} unassigned",
            BANK - bytes
        )
        .unwrap();
    }
    let lengths = pieces
        .iter()
        .map(|p| (p.name.clone(), p.data.len()))
        .collect();
    let offsets = pieces.into_iter().map(|p| (p.name, p.offset)).collect();
    Ok(Packed {
        image: packed,
        offsets,
        lengths,
        report: out,
    })
}

fn verify(image: &[u8], pieces: &[Piece<'_>]) -> Result<(), String> {
    let mut last_end = BANK;
    let mut offsets: Vec<_> = pieces.iter().collect();
    offsets.sort_by_key(|p| p.offset);
    for p in offsets {
        let end = p.offset.checked_add(p.data.len()).ok_or("range overflow")?;
        if p.data.is_empty() || p.offset < last_end || p.offset / BANK != (end - 1) / BANK {
            return Err(format!(
                "{} overlaps a reservation or crosses a bank",
                p.name
            ));
        }
        if image.get(p.offset..end) != Some(p.data) {
            return Err(format!("{} differs from its canonical bytes", p.name));
        }
        last_end = end;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disk_loaders_check_scale_exponents_and_fixed_lookup_tables() {
        let dir = Scratch::new("arithmetic-tables").unwrap();
        let path = dir.path();
        let mut scales = Vec::new();
        for shape in convert::matrix_shapes() {
            scales.extend(std::iter::repeat_n(255, shape.n_out));
            scales.extend(std::iter::repeat_n(31, shape.n_out));
        }
        let mut luts = convert::build_luts();
        for (name, data) in [
            ("weights.i8", vec![0x80; convert::WEIGHT_BYTES]),
            ("norms.i16", vec![0; convert::NORM_BYTES]),
            ("scales.u8", scales.clone()),
            ("luts.bin", luts.clone()),
            ("tokenizer.bin", vec![1]),
        ] {
            std::fs::write(path.join(name), data).unwrap();
        }
        let load_both = || {
            [
                crate::ref_model::IntTransformer::load(path).map(|_| ()),
                from_tables(path).map(|_| ()),
            ]
        };
        for result in load_both() {
            result.unwrap();
        }
        for (index, value, matrix) in [
            (convert::VOCAB, 32, "emb"),
            (convert::SCALE_BYTES - 1, 255, "l4_w2"),
        ] {
            scales[index] = value;
            std::fs::write(path.join("scales.u8"), &scales).unwrap();
            for result in load_both() {
                let error = result.unwrap_err();
                assert!(
                    error.contains(matrix) && error.contains("scale exponent"),
                    "{error}"
                );
            }
            scales[index] = 31;
        }
        std::fs::write(path.join("scales.u8"), &scales).unwrap();
        *luts.last_mut().unwrap() ^= 1;
        std::fs::write(path.join("luts.bin"), luts).unwrap();
        for result in load_both() {
            assert!(result.unwrap_err().contains("canonical-v1 lookup tables"));
        }
    }

    #[test]
    fn complete_stock_shapes_fit_with_code_bank_reserved() {
        let w = (0..convert::WEIGHT_BYTES)
            .map(|n| (n ^ (n >> 8)) as u8)
            .collect::<Vec<_>>();
        let text = plan(
            &w,
            &vec![2; convert::SCALE_BYTES],
            &[3; convert::NORM_BYTES],
            &[4; convert::LUT_BYTES],
            &[5; 6227],
        )
        .unwrap();
        let mut rom = text.image.clone();
        text.verify_cartridge(&rom, true).unwrap();
        rom[2 * BANK - 1] ^= 1;
        let failure = text.verify_cartridge(&rom, true).unwrap_err();
        assert!(
            failure.contains("emb weights differs at $81:FFFF"),
            "{failure}"
        );
        assert!(
            text.verify_cartridge(&rom, false)
                .unwrap_err()
                .contains("$01:FFFF")
        );
        assert!(
            text.report
                .contains("01:8000 (81:8000 fast) 32768 bytes emb weights")
        );
    }
    #[test]
    fn invalid_placements_and_damaged_data_fail() {
        let image = vec![0; BANK * BANKS];
        let full = &image[..BANK];
        let check = |offset, data| {
            verify(
                &image,
                &[Piece {
                    name: "test".into(),
                    offset,
                    data,
                }],
            )
        };
        assert!(check(0, full).is_err());
        assert!(check(BANK + 1, full).is_err());
        assert!(check(BANK, &[1]).is_err());
        assert!(check(BANK, full).is_ok());
    }
}
