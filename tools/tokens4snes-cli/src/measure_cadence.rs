//! The 2-bar cadence cartridge: a learned bass answer beside two authored choices.
//! This is the earlier two-room build, kept for the composition comparison in #42.
use crate::{emu, flag_path, rombuild, scene_tiles, sfc, sound};
use std::{collections::BTreeMap, path::Path};
#[path = "measure_cadence_art.rs"]
mod art;
#[path = "measure_listen.rs"]
mod listen;
#[path = "measure_policy.rs"]
mod policy;

const MARKER: &[u8] = b"TOKENS4SNES-MEASURE\0";
const AUDIO: &[u8] = b"TOKENS4SNES-AUDIO\0";
const A: u16 = 1 << 8;
const B: u16 = 1;
const X: u16 = 1 << 9;
const START: u16 = 1 << 3;
const TAKES: [[u8; 12]; 2] = [
    [1, 2, 3, 0, 2, 1, 4, 0, 1, 3, 5, 0],
    [3, 2, 1, 0, 3, 2, 5, 0, 2, 1, 4, 0],
];

// An integer triangle supplies the plucked string and a brighter
// attack. The finite decay and final non-looping BRR block guarantee a tail.
fn triangle(phase: usize, period: usize) -> i32 {
    let p = (phase % period) as i32;
    let n = period as i32;
    if 4 * p < n {
        p * 1024 / n
    } else if 4 * p < 3 * n {
        512 - p * 1024 / n
    } else {
        p * 1024 / n - 1024
    }
}

fn bank(model: Option<&policy::Model>) -> Result<Vec<u8>, String> {
    let base = include_str!("../../../src/audio/measure.spcasm");
    let mut bytes = if model.is_some() {
        let (transport, reader) = base.split_once("\nnext:\n").ok_or("missing score reader")?;
        let (_, events) = reader
            .split_once("\napply_event:\n")
            .ok_or("missing event player")?;
        let feed = include_str!("../../../src/audio/measure_edit_feed.spcasm");
        sound::assemble(&format!("{transport}\nnext:\n{feed}apply_event:\n{events}"))?
    } else {
        sound::assemble(base)?
    };
    if bytes.len() > 0x110 {
        return Err(format!("measure driver is {} bytes and overlaps its take table at $0310", bytes.len()));
    }
    bytes.resize(0x160, 0);
    for (i, notes) in TAKES.iter().enumerate() {
        let begin = 0x110 + i * 16;
        bytes[begin..begin + 12].copy_from_slice(notes);
        bytes[begin + 12] = 255;
    }
    let pitch: [u16; 6] = [0, 1802, 2143, 2700, 1606, 1802];
    for (index, value) in pitch.into_iter().enumerate() {
        let [lo, hi] = value.to_le_bytes();
        bytes[0x130 + index] = lo;
        bytes[0x136 + index] = hi;
        bytes[0x13c + index] = u8::from(index > 3);
    }
    bytes[0x150..0x155].copy_from_slice(&[0, 0, 16, 0, 16]);
    bytes[0x155..0x15a].copy_from_slice(&[0, 84, 84, 64, 64]);
    bytes[0x15a..0x15f].copy_from_slice(&[0, 84, 84, 94, 94]);
    for instrument in 0..2 {
        let addr = (0x200 + bytes.len() as u16).to_le_bytes();
        bytes[0x100 + 4 * instrument..0x104 + 4 * instrument]
            .copy_from_slice(&[addr[0], addr[1], addr[0], addr[1]]);
        let period = 64 * (instrument + 1);
        for start in (0..1536).step_by(16) {
            let pcm: [i16; 16] = std::array::from_fn(|i| {
                let t = start + i;
                let remaining = (1535 - t) as i32;
                let attack = (t as i32).min(15);
                let base = triangle(t, period) * if instrument == 0 { 40 } else { 54 };
                let overtone = triangle(t * 2, period) * if instrument == 0 { 17 } else { 4 }
                    + triangle(t * 3, period) * if instrument == 0 { 11 } else { 2 };
                let bright = overtone * (512 - t.min(512)) as i32 / 512;
                (((base + bright) * remaining / 1536) * remaining / 1536 * attack / 15) as i16
            });
            let (mut block, _) = crate::voice::block(&pcm);
            if start + 16 == 1536 {
                block[0] |= 1;
            }
            bytes.extend(block);
        }
    }
    if bytes.len() != 2080 {
        return Err("unexpected guitar sample bank size".into());
    }
    if let Some(model) = model {
        bytes[0x150..0x155].copy_from_slice(&[0, 0, 32, 0, 32]);
        bytes.resize(2208, 0);
        let read = sound::assemble(include_str!("../../../src/audio/measure_edit_score.spcasm"))?;
        if read.len() > 64 {
            return Err("cadence score reader exceeds its ARAM slot".into());
        }
        bytes[2144..2144 + read.len()].copy_from_slice(&read);
        for i in 0..2 {
            let start = 2080 + i * 32;
            bytes[start..start + 16].copy_from_slice(model.score(i)?);
            bytes[start + 16] = 255;
        }
    }
    Ok(bytes)
}

fn image(
    repo: &Path,
    model: Option<&policy::Model>,
    fault: Option<&str>,
) -> Result<Vec<u8>, String> {
    let bytes = bank(model)?;
    let apu_size = format!("APU_IMAGE_BYTES={}", bytes.len());
    let mut defines = vec![apu_size.as_str()];
    if model.is_some() {
        defines.push("COMPOSITION=1");
    }
    defines.extend(fault);
    let mut rom = rombuild::diagnostic(repo, "examples/good_measure/cadence_room.s", &defines, MARKER)?;
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing room artwork")?
        + MARKER.len();
    for (id, [r, g, b]) in art::RGB.iter().copied().enumerate() {
        rom[at + 2 * id..at + 2 * id + 2].copy_from_slice(&(r | g << 5 | b << 10).to_le_bytes());
    }
    for (id, [r, g, b]) in art::RGB.iter().copied().enumerate() {
        let color = (r * 2 / 5) | (g * 2 / 5) << 5 | (b * 3 / 5) << 10;
        let off = at + 32 + id * 2;
        rom[off..off + 2].copy_from_slice(&color.to_le_bytes());
    }
    let mut tiles = Vec::new();
    for glyph in scene_tiles::lettering() {
        let mut tile = [0; 32];
        for y in 0..8 {
            tile[16 + 2 * y] = glyph[2 * y];
            tile[17 + 2 * y] = glyph[2 * y];
        }
        tiles.extend(tile);
    }
    let mut index = BTreeMap::new();
    let maps = at + 64;
    let patches = maps + 2432;
    let tile_base = patches + 192;
    for venue in 0..2 {
        let idle = art::scene(venue == 1, false);
        let active = art::scene(venue == 1, true);
        let mut motion = Vec::new();
        for y in 0..19 {
            for x in 0..32 {
                let id = |scene: &art::Canvas,
                          ids: &mut BTreeMap<[u8; 32], u16>,
                          data: &mut Vec<u8>| {
                    scene_tiles::tile_id(ids, data, |px, py| scene.0[py * art::WIDTH + px], x, y)
                };
                let before = id(&idle, &mut index, &mut tiles);
                let after = id(&active, &mut index, &mut tiles);
                let address = y * 32 + x;
                let off = maps + venue * 1216 + address * 2;
                rom[off..off + 2].copy_from_slice(&before.to_le_bytes());
                if before != after {
                    motion.extend([address as u16, before, after]);
                }
            }
        }
        motion.push(u16::MAX);
        if motion.len() * 2 > 96 {
            return Err("picking pose exceeds its dirty tile budget".into());
        }
        for (i, word) in motion.into_iter().enumerate() {
            let off = patches + venue * 96 + i * 2;
            rom[off..off + 2].copy_from_slice(&word.to_le_bytes());
        }
    }
    if tiles.len() > 17408 {
        return Err(format!("studio and yard need {} tile bytes", tiles.len()));
    }
    rom[tile_base..tile_base + tiles.len()].copy_from_slice(&tiles);
    let apu = rom
        .windows(AUDIO.len())
        .position(|w| w == AUDIO)
        .ok_or("missing resident music bank")?
        + AUDIO.len();
    rom[apu..apu + bytes.len()].copy_from_slice(&bytes);
    if let Some(model) = model {
        model.install(&mut rom)?;
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}

fn route(f: u32) -> u16 {
    match f {
        40 => A,
        60 | 100 => X,
        250 | 260 => A,
        _ => 0,
    }
}

pub(crate) fn run(repo: &Path, args: &[String], bench: bool) -> Result<String, String> {
    let model = if args.iter().any(|a| a == "--composition") {
        Some(policy::Model::fit()?)
    } else {
        None
    };
    let rom = image(repo, model.as_ref(), None)?;
    if bench && let Some(model) = model.as_ref() {
        return policy::check(repo, args, &rom, model);
    }
    let hash = sfc::sha256_hex(&rom);
    if !bench {
        let out = flag_path(args, "--out").unwrap_or_else(|| {
            repo.join(if model.is_some() {
                "build/good-measure-composition.sfc"
            } else {
                "build/good-measure.sfc"
            })
        });
        if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        if !args.iter().any(|s| s == "--dry-run") {
            rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
        }
        return Ok(format!("A Good Measure, 32 KiB LoROM {hash}"));
    }
    let core = flag_path(args, "--core").ok_or("measure requires --core")?;
    let (end, audio) =
        emu::drive_audio_views(&core, &rom, 500, route, &[55, 75, 245, 255, 310, 480])?;
    let ram = end.wram_prefix(0x630)?;
    let word = |i: usize| u16::from_le_bytes([ram[i], ram[i + 1]]);
    if (word(0x40), word(0x44), word(0x64), word(0x66)) != (1, 1, 2, 12) {
        return Err(format!(
            "missing completed family set: state {:02x?}, trace {:02x?}",
            &ram[0x40..0x68],
            &ram[0x600..0x630]
        ));
    }
    let mut captures = Vec::new();
    for (f, frame) in &audio.views {
        let picture = emu::crop_black(frame);
        let (title, caption) = match f {
            55 => ("A GOOD MEASURE   HOME STUDIO", "GUITAR RIFF   BASS ANSWERS"),
            75 => ("A GOOD MEASURE   HOME STUDIO", "NOTEBOOK   RAIN ON TIN"),
            245 => ("A GOOD MEASURE   HOME STUDIO", "LET THE LAST NOTE SETTLE"),
            255 => ("A GOOD MEASURE   HOME STUDIO", "ONE KEEPER FOR TONIGHT"),
            310 => ("A GOOD MEASURE   BACK YARD", "THE FIRST ROW IS FAMILY"),
            480 => ("A GOOD MEASURE   BACK YARD", "A LITTLE QUIET AFTER THE SET"),
            _ => return Err("unexpected room capture".into()),
        };
        scene_tiles::verify_caption(&picture, 20, title)?;
        scene_tiles::verify_caption(&picture, 22, caption)?;
        let footer = match f {
            55 | 75 => "X NOTEBOOK   START REST",
            245 => "A KEEP   B TRY ANOTHER",
            255 => "A PLAY THE YARD   B CULL",
            310 => "X NOTEBOOK   START REST",
            _ => "A PLAY AGAIN   B GO HOME",
        };
        scene_tiles::verify_caption(&picture, 25, footer)?;
        scene_tiles::verify_caption(&picture, 26, "")?;
        // Compare every scenery pixel independently of the assembled tilemap.
        let yard = *f >= 310;
        let matching = [false, true].iter().any(|&strum| {
            let canvas = art::scene(yard, strum);
            canvas.0.iter().zip(&picture.rgb).all(|(&id, pixel)| {
                art::RGB[id as usize]
                    .iter()
                    .zip(pixel)
                    .all(|(c, &v)| ((*c * 255 / 31) as u8).abs_diff(v) <= 6)
            })
        });
        if !matching {
            return Err(format!("wrong room or picking pose at frame {f}"));
        }
        let path = match f {
            55 => flag_path(args, "--capture"),
            310 => flag_path(args, "--yard-capture"),
            _ => None,
        };
        if let Some(path) = path {
            captures.push((picture, path));
        }
    }
    let notes: Vec<_> = (0..12).map(|i| word(0x602 + i * 4) as u8).collect();
    if notes != TAKES[0] {
        return Err(format!("wrong yard arrangement {notes:?}"));
    }
    let times: Vec<_> = (0..12).map(|i| word(0x600 + i * 4)).collect();
    if !times
        .windows(2)
        .all(|p| matches!(p[1].checked_sub(p[0]), Some(14..=16)))
    {
        return Err(format!("bad SPC spacing {times:?}"));
    }
    let mixes = listen::verify(&audio, &TAKES[0], &[false, true])?;
    let interrupted = |f| match f {
        24 => A,
        35 => START,
        100 => START,
        _ => 0,
    };
    let (rest, quiet) = emu::drive_audio_views(&core, &rom, 85, interrupted, &[70])?;
    let w = rest.wram_prefix(0x68)?;
    if w[0x44] != 0 || w[0x4a] != 1 || w[0x48] != 0 || w[0x64] != 0 {
        return Err("premature keeper or sleeping transport".into());
    }
    scene_tiles::verify_caption(
        &emu::crop_black(&quiet.views[0].1),
        22,
        "THE ROOM IS RESTING",
    )?;
    let resting = emu::crop_black(&quiet.views[0].1);
    for (x, y) in [(31, 76), (130, 57), (24, 19), (210, 94)] {
        let idx = y * art::WIDTH + x;
        let color = art::RGB[art::scene(false, false).0[idx] as usize];
        let dark = [color[0] * 2 / 5, color[1] * 2 / 5, color[2] * 3 / 5];
        if !dark
            .iter()
            .zip(resting.rgb[idx])
            .all(|(v, c)| ((*v * 255 / 31) as u8).abs_diff(c) <= 6)
        {
            return Err(format!("sleep did not darken the room at {x},{y}"));
        }
    }
    if let Some(path) = flag_path(args, "--rest-capture") {
        captures.push((resting, path));
    }
    sound::verify_windows(&quiet, &[(45, 80, 0)])?;
    let wake = emu::drive_pad(&core, &rom, None, 290, interrupted)?;
    let w = wake.wram_prefix(0x68)?;
    if w[0x4a] != 0 || w[0x64] != 1 || w[0x56] != 2 || w[0x44] != 0 {
        return Err("wake did not settle the interrupted studio take".into());
    }
    let cull = |f| match f {
        250 => A | B,
        445 | 455 => A,
        _ => 0,
    };
    let (alternate, alternate_audio) = emu::drive_audio_views(&core, &rom, 445, cull, &[])?;
    let w = alternate.wram_prefix(0x630)?;
    if w[0x42] != 1 || w[0x44] != 0 || w[0x64] != 2 || w[0x66] != 12 {
        return Err(format!("cull/new song state {:?}", &w[0x40..0x68]));
    }
    for (i, &note) in TAKES[1].iter().enumerate() {
        if w[0x602 + 4 * i] != note {
            return Err("alternate hook differs".into());
        }
    }
    // Verify the alternate's sound separately from the earlier take.
    let start = alternate_audio.ends[248];
    let excerpt = emu::AudioTrace {
        sample_rate: alternate_audio.sample_rate,
        samples: alternate_audio.samples[start..].to_vec(),
        ..Default::default()
    };
    listen::verify(&excerpt, &TAKES[1], &[false])?;
    let home = emu::drive_pad(
        &core,
        &rom,
        None,
        500,
        |f| if f == 475 { B } else { route(f) },
    )?;
    let w = home.wram_prefix(0x68)?;
    if w[0x40] != 0 || w[0x44] != 1 || w[0x48] != 0 || w[0x64] != 2 {
        return Err("yard did not return its keeper to the studio".into());
    }
    scene_tiles::verify_caption(
        &emu::crop_black(home.frame.as_ref().ok_or("missing studio return")?),
        22,
        "ONE KEEPER FOR TONIGHT",
    )?;
    // An unattended studio holds the A or B choice after one take. It never
    // replays on its own, and the room stays quiet while it waits.
    let (idle, waiting) = emu::drive_audio_views(&core, &rom, 520, |_| 0, &[515])?;
    let w = idle.wram_prefix(0x68)?;
    if w[0x40] != 0 || w[0x44] != 0 || w[0x48] != 0 || w[0x56] != 1 || w[0x64] != 1 {
        return Err(format!("unattended studio did not hold its choice: {:02x?}", &w[0x40..0x68]));
    }
    let held = emu::crop_black(&waiting.views[0].1);
    scene_tiles::verify_caption(&held, 22, "LET THE LAST NOTE SETTLE")?;
    scene_tiles::verify_caption(&held, 25, "A KEEP   B TRY ANOTHER")?;
    sound::verify_windows(&waiting, &[(330, 515, 0)])?;
    let encore = |f| match f {
        195 | 202 | 398 => A,
        _ => 0,
    };
    let (finish, encore_audio) = emu::drive_audio_views(&core, &rom, 595, encore, &[])?;
    let w = finish.wram_prefix(0x68)?;
    if w[0x40] != 1 || w[0x64] != 3 {
        return Err("family encore failed to finish".into());
    }
    listen::verify(&encore_audio, &TAKES[0], &[false, true, true])?;
    // Wrong note in the resident score, still a valid playable cartridge.
    // The PCM listener must identify the changed pitch independently of WRAM.
    let mut wrong = rom.clone();
    let score = wrong
        .windows(AUDIO.len())
        .position(|w| w == AUDIO)
        .ok_or("missing resident bank")?
        + AUDIO.len()
        + 0x110;
    wrong[score] = 2;
    sfc::fix_lorom_checksum(&mut wrong)?;
    let (_, spoiled) = emu::drive_audio_views(&core, &wrong, 230, |_| 0, &[])?;
    match listen::verify(&spoiled, &TAKES[0], &[false]) {
        Err(e) if e.contains("audible take 0 step 0 closest to 261.63 Hz") => (),
        other => {
            return Err(format!(
                "wrong-note control did not identify C4 in place of A3: {other:?}"
            ));
        }
    }
    for (frame, path) in captures {
        scene_tiles::publish_capture(&frame, &path)?;
    }
    if let Some(out) = flag_path(args, "--wav") {
        sound::publish_wav(&audio, &out)?;
    }
    Ok(format!(
        "A Good Measure {hash}, studio to yard, notes {notes:?}, step frames {times:?}, studio/yard stereo peaks {mixes:?}"
    ))
}
