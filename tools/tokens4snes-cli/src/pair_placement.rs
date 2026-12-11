//! Independent byte-level construction of the simultaneously live score
//! rows, shared V scales and both heads' signed pre-shift AV sums.
use crate::{
    ref_model::{av_pw, crc16_ccitt, softmax_u8_lut},
    sfc,
};

pub(super) fn expected(scores: &[Vec<i16>], cache: &[u8], lut: &[u16]) -> Result<Vec<u16>, String> {
    let (records, tail) = cache.as_chunks::<340>();
    if scores.len() != 40
        || !tail.is_empty()
        || !(1..=256).contains(&records.len())
        || scores.iter().any(|s| s.len() != records.len())
    {
        return Err("incomplete paired placement oracle".into());
    }
    let mut receipts = Vec::new();
    for layer in 0..5 {
        for group in 0..4 {
            let mut work = [0u8; 1600];
            for word in work.as_chunks_mut::<2>().0 {
                *word = 0xa55au16.to_le_bytes();
            }
            let base = layer * 68;
            let min = records
                .iter()
                .filter(|r| r[base + 66] != 0)
                .map(|r| r[base + 67])
                .min();
            for (side, row_at) in [0, 512].into_iter().enumerate() {
                let row = &scores[8 * layer + 2 * group + side];
                let probs = softmax_u8_lut(row, lut);
                let mut acc = [0i32; 8];
                for (i, r) in records.iter().enumerate() {
                    let off = row_at + 2 * i;
                    work[off..off + 2].copy_from_slice(&row[i].to_le_bytes());
                    let (mv, ev) = (r[base + 66], r[base + 67]);
                    work[1024 + 2 * i..1026 + 2 * i].copy_from_slice(&[mv, ev]);
                    if let Some(min) = min {
                        let weight = av_pw(i64::from(probs[i]), mv, ev, min) as i32;
                        for (lane, value) in acc.iter_mut().enumerate() {
                            *value += weight * i32::from(r[base + 34 + group * 8 + lane] as i8);
                        }
                    }
                }
                for (lane, value) in acc.into_iter().enumerate() {
                    let off = 1536 + side * 32 + 4 * lane;
                    work[off..off + 4].copy_from_slice(&value.to_le_bytes());
                }
            }
            receipts.push(crc16_ccitt(&work, 0xffff));
        }
    }
    Ok(receipts)
}

pub(super) fn verify(wram: &[u8], expected: &[u16]) -> Result<(), String> {
    let got = wram
        .get(0x1dc40..0x1dc68)
        .ok_or("missing bank 7F placement receipts")?;
    if expected.len() != 20 {
        return Err("missing paired placement checksums".into());
    }
    for (index, (bytes, &want)) in got.as_chunks::<2>().0.iter().zip(expected).enumerate() {
        let actual = u16::from_le_bytes(*bytes);
        if actual != want {
            return Err(format!(
                "layer {} pair {} workspace CRC {actual:04X}, expected {want:04X}",
                index / 4,
                index % 4
            ));
        }
    }
    Ok(())
}

pub(super) fn alias_right(rom: &[u8]) -> Result<Vec<u8>, String> {
    let mut changed = rom.to_vec();
    // Only alter layer zero's long indexed store to the second score row.
    let slot = changed.get_mut(..32768).ok_or("missing first code bank")?;
    let mut found = slot
        .windows(4)
        .enumerate()
        .filter(|(_, b)| *b == [0x9f, 0, 0xd8, 0x7f]);
    let at = found.next().ok_or("missing right score row store")?.0;
    if found.next().is_some() {
        return Err("ambiguous right score row store".into());
    }
    slot[at + 2] = 0xd6;
    sfc::fix_lorom_checksum(&mut changed)?;
    Ok(changed)
}
