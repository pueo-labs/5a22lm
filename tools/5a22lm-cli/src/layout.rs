//! Check a compact stock LoROM allocation entirely in memory.
use crate::{convert, flag_path, scratch::Scratch, sfc};
use std::{collections::BTreeMap, fmt::Write, path::Path};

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
    report: String,
}

pub fn check(repo: &Path, args: &[String]) -> Result<String, String> {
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
    let offsets = pieces.into_iter().map(|p| (p.name, p.offset)).collect();
    Ok(Packed {
        image: packed,
        offsets,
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
