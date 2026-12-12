//! An optional, consumer-owned cosmetic action with a two-value allowlist.
use crate::{emu, scene_tiles, sfc};
use std::{fs, path::Path};

pub(crate) const FILE: &str = "test/notice/pin-action.txt";
const MARKER: &[u8] = b"NOTICE-PIN-LABELS\0";
const Y: u16 = 1 << 1;
pub(crate) type Labels = [String; 2];

pub(crate) fn load(project: &Path) -> Result<Option<Labels>, String> {
    let path = project.join(FILE);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("inspect {}: {e}", path.display())),
        Ok(_) => {}
    }
    let bytes = sfc::read_capped(&path, 64)?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "pin names must be UTF-8")?;
    let lines: Vec<_> = text.lines().collect();
    let [first, second] = lines.as_slice() else {
        return Err("expected two pin names".into());
    };
    if first == second
        || lines.iter().any(|name| {
            name.is_empty()
                || name.len() > 16
                || *name != name.trim()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b == b' ' || b == b'.')
        })
    {
        return Err(
            "expected distinct pin names of 1 to 16 uppercase letters, spaces or periods".into(),
        );
    }
    Ok(Some([first.to_string(), second.to_string()]))
}
pub(super) fn install(rom: &mut [u8], labels: &Labels) -> Result<(), String> {
    let end = sfc::LOROM_HEADER;
    let code = rom.get_mut(..end).ok_or("truncated pin cartridge")?;
    let at = code
        .windows(MARKER.len())
        .position(|bytes| bytes == MARKER)
        .ok_or("pin action requested but this scaffold lacks its native action include")?
        + MARKER.len();
    let data = code.get_mut(at..at + 34).ok_or("truncated pin labels")?;
    for (slot, label) in data.as_chunks_mut::<17>().0.iter_mut().zip(labels) {
        slot.fill(0);
        slot[..label.len()].copy_from_slice(label.as_bytes());
    }
    Ok(())
}

struct State {
    offered: usize,
    kept: usize,
    seen: u8,
}

fn check(run: &emu::EmuRun, labels: &Labels, want: State) -> Result<emu::RgbImage, String> {
    let w = run.wram_prefix(0x3578)?;
    let image = emu::crop_black(run.frame.as_ref().ok_or("missing pin picture")?);
    let field = run.frames;
    let read = |off| u16::from_le_bytes([w[off], w[off + 1]]) as usize;
    if (read(0x3570), read(0x3572), w[0x1242], w[0x1248]) != (want.offered, want.kept, want.seen, 0)
    {
        return Err(format!(
            "pin action state mismatch at field {field}: offer {}, kept {}, clues {}, ending {}",
            read(0x3570),
            read(0x3572),
            w[0x1242],
            w[0x1248]
        ));
    }
    if want.offered != 0 && (read(0x3574) != read(0x1202) || read(0x3576) != read(0x1240)) {
        return Err(format!(
            "pin ticket belongs to another job or posting at field {field}"
        ));
    }
    let row = if want.offered != 0 {
        format!("OFFER   {}", labels[want.offered - 1])
    } else if want.kept != 0 {
        format!("PINNED  {}", labels[want.kept - 1])
    } else {
        String::new()
    };
    scene_tiles::verify_caption(&image, 22, &row)?;
    scene_tiles::verify_caption(&image, 24, "Y OFFER OR KEEP   B FOLD")?;
    Ok(image)
}

pub(crate) fn authored(
    project: &Path,
    core: &Path,
    rom: &[u8],
    labels: &Labels,
) -> Result<String, String> {
    let buttons = |f| match f {
        10..=12 | 48..=50 | 99..=101 => 1 << 8,
        18..=20 | 40..=42 | 58..=60 | 68..=70 | 110..=112 => Y,
        28..=30 | 80..=82 | 120..=122 => 1,
        90..=92 => 1 << 7,
        _ => 0,
    };
    let events = [
        (16, 0, 0, 1),
        (24, 1, 0, 1),
        (34, 0, 0, 1),
        (46, 0, 0, 1),
        (64, 1, 0, 1),
        (76, 0, 1, 1),
        (86, 0, 1, 1),
        (106, 0, 1, 3),
        (116, 2, 1, 3),
        (128, 0, 1, 3),
    ];
    let fields: Vec<_> = events.iter().map(|v| v.0).collect();
    let mut expected = events.into_iter();
    emu::drive_pad_checkpoints(core, rom, buttons, &fields, 0x3578, |run| {
        let (_, offered, kept, seen) = expected.next().ok_or("extra pin field")?;
        check(
            run,
            labels,
            State {
                offered,
                kept,
                seen,
            },
        )?;
        Ok(())
    })?;
    let forged = super::board_image(project, &["FORGED_PIN"])?;
    let run = emu::drive_pad(core, &forged, None, 76, buttons)?;
    check(
        &run,
        labels,
        State {
            offered: 0,
            kept: 0,
            seen: 1,
        },
    )?;
    Ok(format!(
        "Authored pin: preview, cancel, explicit keep, second offer and rollback passed. Out-of-domain action 3 refused by ROM {}.",
        sfc::sha256_hex(&forged)
    ))
}

pub(crate) struct Proposal {
    pub complete: u32,
    pub pair: usize,
    pub id: usize,
}

pub(crate) fn live(
    core: &Path,
    rom: &[u8],
    labels: &Labels,
    answer: Proposal,
    route: impl Fn(u32) -> u16,
    captures: Option<&Path>,
) -> Result<String, String> {
    let Proposal {
        complete,
        pair,
        id: proposal,
    } = answer;
    let accept = pair == 0;
    let buttons = |f: u32| match f.checked_sub(complete) {
        Some(8..=10) => Y,
        Some(24..=26) => {
            if accept {
                Y
            } else {
                1
            }
        }
        Some(40..=42) => 1,
        _ => route(f),
    };
    let mut peak = 0;
    let fields = [complete + 6, complete + 16, complete + 32, complete + 50];
    emu::drive_pad_checkpoints(core, rom, buttons, &fields, 0x3578, |run| {
        let offset = run.frames - complete;
        let offered = if offset == 16 { proposal } else { 0 };
        let kept = if accept && offset >= 32 { proposal } else { 0 };
        let image = check(
            run,
            labels,
            State {
                offered,
                kept,
                seen: 1 << pair,
            },
        )?;
        let w = run.wram_prefix(0x1380)?;
        let word = |off| u16::from_le_bytes([w[off], w[off + 1]]);
        // The restored room at +6 uses the full cold upload. Only later
        // input-triggered repaints write the dirty-transfer H/V stamps.
        if offset > 6 {
            peak = peak.max(word(0x124c));
            let (h0, v0, h1, v1) = (word(0x1378), word(0x137a), word(0x137c), word(0x137e));
            if word(0x124c) > 4 * 64
                || !(225..=260).contains(&v0)
                || !(v0..=260).contains(&v1)
                || h0 > 340
                || h1 > 340
                || (v0, h0) >= (v1, h1)
            {
                return Err(format!(
                    "pin DMA at field {}: {} bytes, {v0},{h0} to {v1},{h1}",
                    run.frames,
                    word(0x124c)
                ));
            }
        }
        if let Some(dir) = captures {
            let file = match (accept, offset) {
                (true, 16) => Some("pin-offer.png"),
                (true, 32) => Some("pin-kept.png"),
                (false, 32) => Some("pin-cancelled.png"),
                _ => None,
            };
            if let Some(file) = file {
                scene_tiles::publish_capture(&image, &dir.join(file))?;
            }
        }
        Ok(())
    })?;
    Ok(format!(
        "Y offered {} at field {}. {} at field {}. Largest sampled dirty update {peak} bytes.",
        labels[proposal - 1],
        complete + 16,
        if accept {
            "Y kept the pin"
        } else {
            "B cancelled the offer"
        },
        complete + 32
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn optional_names_fit_native_slots_and_use_visible_glyphs() {
        let dir = crate::scratch::Scratch::new("pin-names").unwrap();
        let path = dir.path().join(FILE);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        assert_eq!(load(dir.path()).unwrap(), None);
        for invalid in [
            "ONLY ONE",
            "PIN\nPIN",
            "PIN\n RIM",
            "PIN\nÉ",
            "A\nSEVENTEEN LETTERS.",
            "PIN\nRIM\nTAIL",
            "PIN\n   ",
        ] {
            fs::write(&path, invalid).unwrap();
            assert!(load(dir.path()).is_err(), "{invalid:?}");
        }
        fs::write(&path, "ABCDEFGHIJKLMNOP\nSPOTTED.\n").unwrap();
        let labels = load(dir.path()).unwrap().unwrap();
        let mut image = vec![0u8; sfc::LOROM_HEADER];
        assert!(install(&mut image, &labels).is_err());
        image[..MARKER.len()].copy_from_slice(MARKER);
        install(&mut image, &labels).unwrap();
        assert_eq!(
            &image[MARKER.len()..MARKER.len() + 26],
            b"ABCDEFGHIJKLMNOP\0SPOTTED.\0"
        );
    }
}
