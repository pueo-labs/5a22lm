//! Original dusk room for the independent story ABI consumer.
use crate::{emu, rombuild, scene_tiles, sfc};
use std::{collections::BTreeMap, path::Path};

#[path = "notice_pin.rs"]
pub(crate) mod pin;

const MARKER: &[u8] = b"TOKENS4SNES-NOTICES\0";
const POSTINGS: [&str; 3] = [
    "POSTING   LOST KETTLE",
    "POSTING   EVENING LAMP",
    "POSTING   RETURN TO MIRA",
];
const OWNER_REPLY: &str = "MIRA WAITS BY THE DOOR";
const COLORS: [[u16; 3]; 16] = [
    [4, 4, 6],
    [31, 28, 21],
    [7, 6, 7],
    [11, 8, 8],
    [15, 10, 9],
    [19, 13, 10],
    [24, 17, 11],
    [28, 22, 14],
    [12, 17, 20],
    [7, 11, 15],
    [19, 19, 17],
    [11, 13, 12],
    [26, 16, 9],
    [30, 24, 12],
    [15, 10, 14],
    [21, 14, 16],
];

struct Room(Vec<u8>);
impl Room {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, color: u8) {
        for yy in y..y + h {
            self.0[yy * 256 + x..yy * 256 + x + w].fill(color);
        }
    }
    fn paint() -> Self {
        let mut r = Self(vec![4; 256 * 128]);
        // Horizontal planks, occasional nail heads, floor and baseboard.
        for y in (0..96).step_by(12) {
            r.rect(0, y, 256, 2, 3);
            r.rect(0, y + 2, 256, 1, 5);
            for x in (y % 24..252).step_by(48) {
                r.rect(x, y + 5, 2, 1, 3);
            }
        }
        r.rect(0, 94, 256, 4, 2);
        r.rect(0, 98, 256, 30, 3);
        for y in [100, 110, 123] {
            r.rect(0, y, 256, 1, 5);
        }
        // Window onto the last light and a winding headland.
        r.rect(9, 13, 51, 65, 2);
        r.rect(12, 16, 45, 58, 6);
        r.rect(15, 19, 39, 52, 8);
        r.rect(15, 41, 39, 20, 10);
        for x in 15usize..54 {
            let ridge = 51 + x.abs_diff(32) / 3;
            r.rect(x, ridge, 1, 71 - ridge, 9);
        }
        r.rect(33, 18, 3, 54, 3);
        r.rect(14, 44, 41, 3, 3);
        r.rect(6, 75, 57, 4, 6);
        // Three differently shaped paper postings under a wooden frame.
        r.rect(70, 16, 119, 63, 2);
        r.rect(68, 13, 119, 63, 6);
        r.rect(71, 16, 113, 57, 3);
        r.rect(73, 18, 109, 53, 5);
        for (x, y, w, h, c) in [
            (78, 26, 29, 37, 7),
            (114, 22, 25, 39, 10),
            (146, 29, 29, 37, 7),
        ] {
            r.rect(x + 2, y + 2, w, h, 4);
            r.rect(x, y, w, h, c);
            r.rect(x + w / 2, y + 1, 2, 3, 3);
            r.rect(x + 4, y + 9, w - 8, 2, 4);
            for (row, less) in [(15, 9), (19, 13), (25, 11)] {
                r.rect(x + 4, y + row, w - less, 1, 5);
            }
        }
        // Low counter, hammered copper kettle and the light above the handle.
        r.rect(35, 102, 125, 6, 2);
        r.rect(34, 98, 126, 4, 6);
        r.rect(42, 108, 7, 19, 4);
        r.rect(146, 108, 7, 19, 4);
        r.rect(55, 84, 25, 11, 2);
        r.rect(58, 81, 18, 15, 12);
        r.rect(54, 87, 25, 7, 12);
        r.rect(60, 83, 4, 8, 7);
        r.rect(59, 76, 2, 7, 3);
        r.rect(61, 74, 12, 2, 3);
        r.rect(73, 76, 2, 6, 3);
        r.rect(77, 85, 7, 3, 12);
        r.rect(82, 82, 4, 4, 6);
        r.rect(56, 95, 22, 2, 2);
        r.rect(120, 82, 3, 15, 3);
        r.rect(114, 95, 15, 3, 3);
        r.rect(109, 81, 25, 2, 2);
        for j in 0..11 {
            r.rect(114 - j / 2, 70 + j, 15 + j, 1, if j < 8 { 7 } else { 13 });
        }
        // Mira in a shawl, next to the open doorway.
        r.rect(198, 12, 49, 88, 2);
        r.rect(201, 15, 43, 81, 9);
        r.rect(235, 17, 6, 80, 4);
        r.rect(207, 53, 14, 16, 2);
        r.rect(209, 55, 10, 11, 6);
        r.rect(207, 53, 13, 4, 3);
        r.rect(218, 59, 3, 4, 6);
        r.rect(206, 67, 16, 7, 14);
        r.rect(204, 71, 19, 15, 15);
        r.rect(202, 84, 22, 12, 14);
        r.rect(205, 96, 6, 8, 2);
        r.rect(216, 96, 6, 8, 2);
        r.rect(220, 75, 5, 6, 6);
        r.rect(224, 72, 3, 5, 7);
        r
    }
}

pub(crate) fn image(repo: &Path, bad: bool) -> Result<Vec<u8>, String> {
    let defs = if bad { &["BAD_POST"][..] } else { &[] };
    board_image(repo, defs)
}

pub(crate) fn board_image(repo: &Path, defs: &[&str]) -> Result<Vec<u8>, String> {
    let labels = pin::load(repo)?;
    let mut defines = defs.to_vec();
    if labels.is_some() {
        defines.push("NOTICE_PIN=1");
    }
    let mut rom = rombuild::diagnostic(repo, "examples/notice_board/notice.s", &defines, MARKER)?;
    if let Some(labels) = labels {
        pin::install(&mut rom, &labels)?;
    }
    let at = rom
        .windows(MARKER.len())
        .position(|b| b == MARKER)
        .ok_or("missing notice board assets")?
        + MARKER.len();
    if at + 32 + 1024 + 8192 > 0x7fc0 || rom.len() != 0x8000 {
        return Err("notice assets must fit below the 32 KiB LoROM header".into());
    }
    let mut bytes = Vec::new();
    let mut ids = BTreeMap::new();
    for (id, glyph) in scene_tiles::lettering().iter().enumerate() {
        let mut tile = [0; 32];
        tile[..16].copy_from_slice(glyph);
        ids.insert(tile, id as u16);
        bytes.extend_from_slice(&tile);
    }
    let mut period = [0; 32];
    period[10] = 0x60;
    period[12] = 0x60;
    ids.insert(period, 27);
    bytes.extend_from_slice(&period);
    for (i, [r, g, b]) in COLORS.into_iter().enumerate() {
        rom[at + 2 * i..at + 2 * i + 2].copy_from_slice(&(r | g << 5 | b << 10).to_le_bytes());
    }
    let room = Room::paint();
    for y in 0..16 {
        for x in 0..32 {
            let id = scene_tiles::tile_id(&mut ids, &mut bytes, |x, y| room.0[y * 256 + x], x, y);
            let off = at + 32 + (y * 32 + x) * 2;
            rom[off..off + 2].copy_from_slice(&id.to_le_bytes());
        }
    }
    if bytes.len() > 8192 {
        return Err(format!("notice room needs {} tile bytes", bytes.len()));
    }
    let off = at + 32 + 1024;
    rom[off..off + bytes.len()].copy_from_slice(&bytes);
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}

pub(crate) fn build(repo: &Path, args: &[String]) -> Result<String, String> {
    let live = args.iter().any(|s| s == "--model-on");
    let out = crate::flag_path(args, "--out").unwrap_or_else(|| {
        repo.join(if live { "build/notice-live.sfc" } else { "build/notice-board.sfc" })
    });
    if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
        return Err("expected .sfc output".into());
    }
    let rom = if live { crate::projection::notice_live::build(repo, args)? } else { image(repo, false)? };
    if !args.iter().any(|s| s == "--dry-run") {
        rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
    }
    Ok(format!(
        "{}: {} notice board {}",
        out.display(),
        if live { "live" } else { "authored" },
        sfc::sha256_hex(&rom)
    ))
}

fn buttons(f: u32) -> u16 {
    match f {
        10..=14 | 40..=44 | 70..=74 => 1 << 8,
        25..=29 | 55..=59 => 1 << 7,
        85..=89 => 1,
        _ => 0,
    }
}
pub(crate) fn verify(repo: &Path, core: &Path, capture: Option<&Path>) -> Result<String, String> {
    let rom = image(repo, false)?;
    let captures: Vec<_> = capture.map(|path| (48, path)).into_iter().collect();
    let receipt = verify_image(repo, core, &captures, &rom)?;
    let banked = board_image(repo, &["BANKED_POST"])?;
    let moved = emu::drive(core, &banked, None, 48, false, Some(buttons))?;
    let wram = moved.wram_prefix(0x11781)?;
    if wram[0x1780] != 255 || wram[0x11780] != 1 || wram[0x1214] != 0x7f {
        return Err("banked notice source was not relocated".into());
    }
    let picture = emu::crop_black(moved.frame.as_ref().ok_or("missing banked posting")?);
    let original = emu::drive(core, &rom, None, 48, false, Some(buttons))?;
    let expected = emu::crop_black(original.frame.as_ref().ok_or("missing reference posting")?);
    if picture.rgb != expected.rgb {
        return Err("banked prompt did not reproduce the verified posting".into());
    }
    Ok(receipt)
}

fn replay_press(presses: &[u16], frame: u32) -> u16 {
    let Some(tick) = frame.checked_sub(10) else { return 0 };
    if tick % 8 < 4 {
        presses.get((tick / 8) as usize).copied().unwrap_or(0)
    } else {
        0
    }
}

// The reference observes released-to-held edges in libretro button order.
// Keep four held fields and four released fields so repaint can span VBlank.
fn verify_pad_mix(core: &Path, rom: &[u8], captions: &[&str]) -> Result<(), String> {
    const B: u16 = 1;
    const START: u16 = 1 << 3;
    const LEFT: u16 = 1 << 6;
    const RIGHT: u16 = 1 << 7;
    const A: u16 = 1 << 8;
    const SEED: u16 = 0x5a22;
    let mut presses: Vec<u16> = (0..12).map(|button| 1 << button).collect();
    presses.extend([B | A, RIGHT | A, START | LEFT]);
    let mut random = SEED;
    for _ in 0..16 {
        random ^= random << 7;
        random ^= random >> 9;
        random ^= random << 8;
        let mut mask = random & 0xfff;
        if mask & RIGHT != 0 { mask &= !LEFT; }
        if mask & (1 << 4) != 0 { mask &= !(1 << 5); }
        presses.push(mask);
    }

    let replies = [captions[1], captions[2], OWNER_REPLY];
    let mut focus = 0;
    let mut seen = 0;
    let mut filed = false;
    let mut open = false;
    let fields: Vec<u32> = (0..presses.len()).map(|index| 16 + index as u32 * 8).collect();
    let mut masks = presses.iter();
    emu::drive_pad_checkpoints(core, rom, |f| replay_press(&presses, f), &fields, 0x1249, |run| {
        let frame = run.frames;
        let &mask = masks.next().ok_or("unexpected extra pad checkpoint")?;
        if mask & B != 0 {
            open = false;
        } else if mask & (LEFT | RIGHT) != 0 {
            focus = (focus + if mask & RIGHT != 0 { 1 } else { 2 }) % 3;
            open = false;
        } else if mask & (A | START) != 0 {
            open = true;
            if focus == 2 {
                filed |= seen == 3;
            } else {
                seen |= 1 << focus;
            }
        }
        let image = emu::crop_black(run.frame.as_ref().ok_or("missing mixed pad screen")?);
        let context = |why: String| format!("notice pad seed {SEED:04X}, frame {frame}, mask {mask:03X}: {why}");
        let wram = run.wram_prefix(0x1249)?;
        if wram[0x1242] != seen || wram[0x1248] != u8::from(filed) {
            return Err(context("wrong evidence or ending".into()));
        }
        for (row, text) in [(19, POSTINGS[focus]), (21, if open { replies[focus] } else { captions[4] }),
                            (23, if filed { captions[3] } else { "" })] {
            crate::scene_tiles::verify_caption(&image, row, text).map_err(context)?;
        }
        Ok(())
    })?;
    if masks.next().is_some() {
        return Err("missing mixed pad checkpoint".into());
    }
    Ok(())
}

// Walk every read edge in the evidence graph from a cold boot. Each prefix
// collects exactly the requested clues via ordinary button presses.
fn verify_posting_graph(core: &Path, rom: &[u8], captions: &[&str]) -> Result<(), String> {
    const LEFT: u16 = 1 << 6;
    const RIGHT: u16 = 1 << 7;
    const READ: u16 = 1 << 8;
    let replies = [captions[1], captions[2], OWNER_REPLY];
    for evidence in 0u8..4 {
        for posting in 0usize..3 {
            let mut route = Vec::new();
            if evidence & 1 != 0 {
                route.push(READ);
            }
            let at_lamp = evidence & 2 != 0;
            if at_lamp {
                route.extend([RIGHT, READ]);
            }
            let distance = (posting + 3 - usize::from(at_lamp)) % 3;
            match distance {
                1 => route.push(RIGHT),
                2 => route.push(LEFT),
                _ => (),
            }
            route.push(READ);
            let frame = 16 + 8 * (route.len() as u32 - 1);
            let run = emu::drive_pad(core, rom, None, frame, |f| replay_press(&route, f))?;
            let filed = posting == 2 && evidence == 3;
            let seen = evidence | [1, 2, 0][posting];
            let context = |why: String| format!("notice graph: evidence {evidence}, posting {posting}, frame {frame}: {why}");
            let wram = run.wram_prefix(0x1249)?;
            if wram[0x1242] != seen || wram[0x1248] != u8::from(filed) {
                return Err(context("wrong clue bits or ending".into()));
            }
            let image = emu::crop_black(run.frame.as_ref().ok_or("missing notice graph screen")?);
            for (row, text) in [(19, POSTINGS[posting]), (21, replies[posting]),
                                (23, if filed { captions[3] } else { "" })] {
                scene_tiles::verify_caption(&image, row, text).map_err(context)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn caption_source(repo: &Path) -> Result<String, String> {
    let bytes = sfc::read_capped(&repo.join("test/notice/captions.txt"), 256)?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub(crate) fn captions(source: &str) -> Result<Vec<&str>, String> {
    let captions: Vec<_> = source.lines().collect();
    if captions.len() != 5
        || captions.iter().any(|s| {
            s.is_empty()
                || s.len() > 28
                || !s
                    .bytes()
                    .all(|c| c.is_ascii_uppercase() || c == b' ' || c == b'.')
        })
    {
        return Err(
            "expected five captions of 1 to 28 uppercase letters, spaces or periods".into(),
        );
    }
    Ok(captions)
}

pub(crate) fn verify_image(
    repo: &Path,
    core: &Path,
    captures: &[(u32, &Path)],
    rom: &[u8],
) -> Result<String, String> {
    let source = caption_source(repo)?;
    let captions = captions(&source)?;
    let room = Room::paint();
    let prompt = captions[4];
    let [missing, lamp, door] = POSTINGS;
    let mut previous = [missing, prompt, ""];
    let mut peak = 0;
    let mut samples = Vec::new();
    for (f, seen, filed, hud) in [
        (7, 0, 0, previous),
        (20, 1, 0, [missing, captions[1], ""]),
        (35, 1, 0, [lamp, prompt, ""]),
        (48, 3, 0, [lamp, captions[2], ""]),
        (65, 3, 0, [door, prompt, ""]),
        (80, 3, 1, [door, OWNER_REPLY, captions[3]]),
        (100, 3, 1, [door, prompt, captions[3]]),
    ] {
        let run = emu::drive(core, rom, None, f, false, Some(buttons))?;
        let wram = run.wram_prefix(if f == 7 { 0x1250 } else { 0x1380 })?;
        if wram[0x1242] != seen || wram[0x1248] != filed {
            return Err(format!("notice route mismatch at frame {f}"));
        }
        let frame = emu::crop_black(run.frame.as_ref().ok_or("missing notice screen")?);
        crate::scene_tiles::verify_caption(&frame, 16, captions[0])?;
        let mut bytes = 0;
        for ((row, old), text) in [19, 21, 23].into_iter().zip(previous).zip(hud) {
            crate::scene_tiles::verify_caption(&frame, row, text)?;
            let mut changed = (0..28).filter(|&i| {
                old.as_bytes().get(i).copied().unwrap_or(b' ')
                    != text.as_bytes().get(i).copied().unwrap_or(b' ')
            });
            if let Some(first) = changed.next() {
                bytes += 2 * (changed.next_back().unwrap_or(first) - first + 1) as u16;
            }
        }
        peak = peak.max(bytes);
        if wram[0x124c..0x124e] != bytes.to_le_bytes()
            || wram[0x124e..0x1250] != peak.to_le_bytes()
        {
            return Err(format!(
                "notice frame {f} expected {bytes} DMA bytes, peak {peak}"
            ));
        }
        if f != 7 {
            let word = |a: usize| u16::from_le_bytes([wram[a], wram[a + 1]]);
            let (h0, v0, h1, v1) = (word(0x1378), word(0x137a), word(0x137c), word(0x137e));
            if !(225..=260).contains(&v0)
                || !(v0..=260).contains(&v1)
                || h0 > 340
                || h1 > 340
                || (v0, h0) >= (v1, h1)
            {
                return Err(format!(
                    "HUD upload outside NTSC VBlank at frame {f}: {v0},{h0} to {v1},{h1}"
                ));
            }
            samples.push(format!("{f}={bytes}B {v0},{h0}..{v1},{h1}"));
        }
        previous = hud;
        for (i, &color) in room.0.iter().enumerate() {
            let expected = COLORS[color as usize].map(|c| (c * 255 / 31) as u8);
            if frame.rgb[i]
                .into_iter()
                .zip(expected)
                .any(|(a, b)| a.abs_diff(b) > 8)
            {
                return Err(format!("notice room pixel {i} differs"));
            }
        }
        for (_, path) in captures.iter().filter(|(requested, _)| *requested == f) {
            crate::scene_tiles::publish_capture(&frame, path)?;
        }
    }
    verify_posting_graph(core, rom, &captions)?;
    verify_pad_mix(core, rom, &captions)?;
    let bad = image(repo, true)?;
    for (f, row, text) in [(48, 21, "NO SUCH POSTING"), (80, 23, "")] {
        let run = emu::drive(core, &bad, None, f, false, Some(buttons))?;
        if run.wram.get(0x1242) != Some(&1) || run.wram.get(0x1248) != Some(&0) {
            return Err("foreign posting granted a return".into());
        }
        crate::scene_tiles::verify_caption(
            &emu::crop_black(run.frame.as_ref().ok_or("missing archive refusal")?),
            row,
            text,
        )?;
    }
    Ok(format!(
        "Notice Board {}: three postings, two evidence IDs, returned kettle, closed fragment, bogus source, 12 evidence/posting graph edges and 31 mixed pad checkpoints (seed 5A22) checked, peak active HUD DMA {peak} bytes. Frame=bytes and latched V,H: {}",
        sfc::sha256_hex(rom),
        samples.join(" / ")
    ))
}
