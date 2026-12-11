//! Room-owned five-slot decoder. Each tail choice is a whole pinned word.
use crate::ref_model::Tokenizer;
use std::path::Path;
const IDS: [[usize; 6]; 2] = [
    [381, 394, 345, 311, 357, 374],
    [336, 395, 265, 351, 328, 378],
];
const TAIL: [&[&str; 6]; 2] = [
    &["had", "saw", "his", "her", "mom", "friend"],
    &["said", "named", "the", "that", "day", "time"],
];
const HEAD: [&[&str; 4]; 2] = [
    &["big", "little", "snail", "moth"],
    &["The", "One", "bag", "clock"],
];
pub(super) fn install(bank: &mut [u8], tables: Option<&Path>) -> Result<(), String> {
    let tok = tables
        .map(|d| Tokenizer::load(&d.join("tokenizer.bin")))
        .transpose()?;
    for (room, mark) in [b"CLUB-LONG-FAMILY\0".as_slice(), b"CLUB-LONG-LATE\0"]
        .into_iter()
        .enumerate()
    {
        let at = bank
            .windows(mark.len())
            .position(|s| s == mark)
            .ok_or("missing long grammar")?
            + mark.len();
        for (i, &id) in IDS[room].iter().enumerate() {
            if !(256..512).contains(&id)
                || tok
                    .as_ref()
                    .is_some_and(|t| t.encode(TAIL[room][i], false, false) != [id])
            {
                return Err(format!("long-set vocabulary differs at {}", TAIL[room][i]));
            }
            bank[at + 2 * i..at + 2 * i + 2].copy_from_slice(&(id as u16).to_le_bytes());
        }
    }
    Ok(())
}
pub(super) fn pairs(head: &[usize; 4], room: usize, long: bool) -> Vec<[usize; 2]> {
    let mut result = head.as_chunks::<2>().0.to_vec();
    if long {
        result.extend(IDS[room].as_chunks::<2>().0);
    }
    result
}
pub(super) fn caption(room: usize, ids: &[usize], pairs: &[[usize; 2]]) -> String {
    let mut words = Vec::new();
    for (i, (&id, pair)) in ids.iter().zip(pairs).enumerate() {
        let pick = usize::from(id == pair[1]);
        words.push(if i < 2 {
            HEAD[room][2 * i + pick]
        } else {
            TAIL[room][2 * (i - 2) + pick]
        });
    }
    words.join(" ").to_ascii_uppercase()
}

pub(super) fn verify_short(
    core: &Path,
    short: &[u8],
    long: &[u8],
    long_save: &[u8],
    done: u32,
    head: [u8; 4],
) -> Result<(), String> {
    use super::{A, RESPONSE, RIGHT, emu, frame, pad, scene_tiles};
    let short_line = RESPONSE[2 * usize::from(u16::from_le_bytes([head[0], head[1]]) == 376)
        + usize::from(u16::from_le_bytes([head[2], head[3]]) == 284)];
    let read = |rom: &[u8], save: &[u8]| -> Result<(), String> {
        let mut cold = save.to_vec();
        let run = emu::drive_battery(
            core,
            rom,
            52,
            |f| if f == 36 { 1 << 9 } else { 0 },
            &mut cold,
        )?;
        let w = run.wram_prefix(0x36ac)?;
        if cold != save || w[0x60] != 2 || w[0x36a0..0x36a4] != head {
            return Err("cross-edition set lost fact or token pair".into());
        }
        scene_tiles::verify_caption(&frame(&run)?, 24, short_line)
    };
    read(short, long_save)?;
    let mut short_save = vec![255; 2048];
    emu::drive_battery(
        core,
        short,
        done + 90,
        |f| {
            if f == done + 40 {
                RIGHT
            } else if f == done + 44 {
                A
            } else if f == done + 64 {
                1 << 3
            } else {
                pad(f, 0)
            }
        },
        &mut short_save,
    )?;
    read(long, &short_save)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_legal_long_caption_fits_one_native_row() {
        for (room, head) in [[370, 376, 262, 284], [291, 385, 268, 280]]
            .iter()
            .enumerate()
        {
            let grammar = pairs(head, room, true);
            let mut text = std::collections::BTreeSet::new();
            for choices in 0..32 {
                let ids: Vec<_> = grammar
                    .iter()
                    .enumerate()
                    .map(|(i, row)| row[(choices >> i) & 1])
                    .collect();
                let line = caption(room, &ids, &grammar);
                assert!(
                    line.len() <= 30 && line.bytes().all(|b| b == b' ' || b.is_ascii_uppercase())
                );
                assert!(text.insert(line));
            }
            assert_eq!(text.len(), 32);
        }
    }
}
