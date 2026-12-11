//! Replay gallery controls on one cartridge and power-cycle its actual SRAM.
use super::{Path, check_view, check_display, emu, features, fit_lighting, postcard, score};
const PAGE: usize = 1024;
const BODY: usize = 4 + 3 * 258;
const NEXT: u16 = 1 << 11;
const PREVIOUS: u16 = 1 << 10;
const OPEN: u16 = 1 << 1;
const SAVE: u16 = 1 << 9;
const START: u16 = 1 << 3;
const CLEAR: u16 = 1 << 2;
const A: u16 = 1 << 8;
const RIGHT: u16 = 1 << 7;

fn play(
    core: &Path,
    rom: &[u8],
    save: &mut [u8],
    frames: u32,
    edges: &[(u32, u16)],
) -> Result<emu::EmuRun, String> {
    emu::drive_battery(
        core,
        rom,
        frames,
        |frame| {
            edges
                .iter()
                .find(|(at, _)| (*at..*at + 3).contains(&frame))
                .map_or(0, |&(_, key)| key)
        },
        save,
    )
}

fn check(
    run: &emu::EmuRun,
    weights: &super::ShapeModel,
    text: &str,
    position: Option<(u8, u8)>,
    turn: bool,
) -> Result<(), String> {
    let cells = postcard(weights, text);
    let cool = u8::from(score(&fit_lighting(), &features(text)) >= 0);
    if run.wram.get(0x500..0x500 + 192) != Some(cells.as_slice())
        || run.wram.get(0x36) != Some(&cool)
    {
        return Err(format!(
            "gallery postcard cells or lighting differ for {text:?}"
        ));
    }
    let frame = emu::crop_black(run.frame.as_ref().ok_or("missing postcard frame")?);
    if let Some((index, count)) = position {
        let numbers = ["ONE", "TWO", "THREE"];
        let label = format!(
            "CARD {} OF {}",
            numbers[usize::from(index)],
            numbers[usize::from(count - 1)]
        );
        check_display(
            &frame,
            &cells,
            cool,
            &[
                (0, 0, text.as_bytes()),
                (26, 1, b"L NEWER  R OLDER  B RETURN"),
                (27, 1, label.as_bytes()),
            ],
        )
    } else {
        check_view(&frame, &cells, cool, turn)
    }
}

fn verify_record(page: &[u8], seq: u16, prompts: &[&str], weights: &super::ShapeModel) -> Result<(), String> {
    let crc = crate::ref_model::crc16_ccitt(&page[1..1 + BODY], 0xffff);
    if page[0] != 0xa7
        || page[1] != 1
        || page[2..4] != seq.to_le_bytes()
        || usize::from(page[4]) != prompts.len()
        || page[1 + BODY..3 + BODY] != crc.to_le_bytes()
    {
        return Err("postcard page header or CRC differs from host".into());
    }
    for (i, prompt) in prompts.iter().enumerate() {
        let at = 5 + 258 * i;
        let cells = postcard(weights, prompt);
        let cool = u8::from(score(&fit_lighting(), &features(prompt)) >= 0);
        if usize::from(page[at]) != prompt.len()
            || page[at + 1] != cool
            || page[at + 2..at + 2 + prompt.len()] != *prompt.as_bytes()
            || page[at + 66..at + 258] != *cells
        {
            return Err(format!("postcard record {i} differs from {prompt:?}"));
        }
    }
    Ok(())
}

pub(super) fn gallery_replay(
    core: &Path,
    rom: &[u8],
    weights: &super::ShapeModel,
    prompt: &str,
    turn: bool,
) -> Result<(), String> {
    let mut battery = vec![0xff; 2 * PAGE];
    play(core, rom, &mut battery, 70, &[(20, SAVE)])?;
    verify_record(&battery, 1, &[prompt], weights)?;
    let first = play(core, rom, &mut battery, 78, &[(24, OPEN)])?;
    check(&first, weights, prompt, Some((0, 1)), turn)?;
    // Each fresh boot types a single letter, prints and saves it. The
    // opening print is unchanged by loading the battery.
    for (letter, page, seq) in [(0, PAGE, 2), (1, 0, 3), (2, PAGE, 4)] {
        let mut keys = vec![(24, START), (38, CLEAR)];
        for i in 0..letter {
            keys.push((50 + 12 * i, RIGHT));
        }
        keys.extend([(82, A), (96, START), (114, SAVE)]);
        play(core, rom, &mut battery, 146, &keys)?;
        let cards: &[&str] = match letter {
            0 => &["A", prompt],
            1 => &["B", "A", prompt],
            _ => &["C", "B", "A"],
        };
        verify_record(&battery[page..], seq, cards, weights)?;
    }

    let clean = battery.clone();
    for (keys, text, index) in [
        (vec![(24, OPEN)], "C", 0),
        (vec![(24, OPEN), (40, NEXT)], "B", 1),
        (vec![(24, OPEN), (40, NEXT), (57, NEXT), (75, NEXT)], "A", 2),
        (
            vec![(24, OPEN), (40, NEXT), (57, PREVIOUS), (75, PREVIOUS)],
            "C",
            0,
        ),
    ] {
        let run = play(core, rom, &mut battery, 94, &keys)?;
        check(&run, weights, text, Some((index, 3)), turn)?;
    }
    let closed = play(
        core,
        rom,
        &mut battery,
        85,
        &[(24, OPEN), (40, NEXT), (57, 1)],
    )?;
    check(&closed, weights, prompt, None, turn)?;
    if battery != clean {
        return Err("gallery browsing modified battery".into());
    }

    // Cut a real native save at a video-frame boundary after its first
    // store invalidates the older page. Reboot using the bytes exported by
    // the emulator while the cartridge was still writing.
    let mut interrupted = None;
    for frame in 29..44 {
        let mut candidate = clean.clone();
        play(core, rom, &mut candidate, frame, &[(28, SAVE)])?;
        if candidate[0] == 0 && candidate[PAGE..] == clean[PAGE..] {
            interrupted = Some(candidate);
            break;
        }
    }
    let mut interrupted = interrupted.ok_or("missed native postcard save interruption")?;
    let recovered = play(core, rom, &mut interrupted, 76, &[(24, OPEN)])?;
    check(&recovered, weights, "C", Some((0, 3)), turn)?;

    // Images model a power loss after invalidation, and after copying a
    // prefix. The final marker is a single byte; either cut must select
    // the older valid page. A committed page with a damaged cell must too.
    for fault in 0..4 {
        let mut broken = clean.clone();
        match fault {
            0 => broken[PAGE] = 0,
            1 => {
                broken[PAGE] = 0;
                broken[PAGE + 101..PAGE + 1 + BODY].fill(0xff);
            }
            2 => broken[PAGE + 71] ^= 1,
            _ => {
                broken[PAGE + 5] = 65;
                let crc = crate::ref_model::crc16_ccitt(&broken[PAGE + 1..PAGE + 1 + BODY], 0xffff);
                broken[PAGE + 1 + BODY..PAGE + 3 + BODY].copy_from_slice(&crc.to_le_bytes());
            }
        }
        let loaded = play(core, rom, &mut broken, 60, &[(24, OPEN)])?;
        check(&loaded, weights, "B", Some((0, 3)), turn)?;
    }
    Ok(())
}
