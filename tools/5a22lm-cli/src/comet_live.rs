//! A flight log selects the context. The integer model predicts the two radio words.
use super::{ForwardMode, Scratch, emu, flag_path, forward_image, layout, scene_words, sfc};
use crate::ref_model::Tokenizer;
use std::path::Path;

const MARKER: &[u8] = b"COMET-LIVE-PROMPTS\0";
const WORDS: [&str; 4] = ["I", "we", "saw", "had"];
const PROMPTS: [&str; 2] = ["safe", "lost"];
const X: u16 = 1 << 9;
const A: u16 = 1 << 8;
const B: u16 = 1;

fn linked(
    repo: &Path,
    dir: &Path,
    pack: &layout::Packed,
    words: &scene_words::Words,
    dispatch: &[usize; 5],
) -> Result<Vec<u8>, String> {
    let mut scene = crate::comet::image(repo, &["COMET_GAME=1"])?;
    words.install_marked(&mut scene, MARKER)?;
    let at = scene
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing Comet radio")?
        + MARKER.len()
        + 76;
    for (id, glyph) in crate::scene_tiles::lettering().iter().enumerate() {
        for y in 0..8 {
            scene[at + id * 32 + 2 * y + 17] = glyph[2 * y];
        }
    }
    sfc::fix_lorom_checksum(&mut scene)?;
    const FLAGS: &[&str] = &["COMET_LIVE=1", "KEYBOARD_MODEL=1"];
    let mut rom = forward_image(
        repo,
        dir,
        pack,
        true,
        dispatch,
        ForwardMode::CacheReplay {
            positions: 16,
            prompt: &[1],
            flags: FLAGS,
        },
    )?;
    let dest = rom
        .get_mut(15 * 32768..16 * 32768)
        .ok_or("missing Comet game bank")?;
    if dest.iter().any(|&b| b != 0xff) {
        return Err("Comet overlaps packed weights".into());
    }
    dest.copy_from_slice(&scene);
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    if rom.len() != 512 * 1024
        || &rom[0x7fc0..0x7fd5] != b"SUPER COMET DISPATCH "
        || rom[0x7fd5..0x7fd9] != [0x30, 0, 9, 0]
    {
        return Err(
            "expected stock 512 KiB FastROM LoROM without battery or enhancement chip".into(),
        );
    }
    pack.verify_cartridge(&rom, true)?;
    Ok(rom)
}

fn inputs(
    repo: &Path,
    args: &[String],
    fixture: bool,
) -> Result<(Scratch, layout::Packed, scene_words::Words, [usize; 5]), String> {
    if fixture {
        let dir = Scratch::new("dispatch-fixture")?;
        let pack = super::synthetic_pack(dir.path())?;
        let words = scene_words::Words {
            prompts: [vec![1, 31], vec![1, 400]],
            allowed: [359, 382, 394, 381],
        };
        return Ok((dir, pack, words, [0, 7, 511, 200, 4]));
    }
    let dir = scene_words::tables(repo, args)?;
    let tok = Tokenizer::load(&dir.path().join("tokenizer.bin"))?;
    let pack = layout::from_tables(dir.path())?;
    Ok((
        dir,
        pack,
        scene_words::Words::from_labels(&tok, PROMPTS, WORDS)?,
        crate::tools::dispatch_rows(&tok)?,
    ))
}

pub(crate) fn build(repo: &Path, args: &[String]) -> Result<Vec<u8>, String> {
    let (dir, pack, words, dispatch) = inputs(repo, args, false)?;
    linked(repo, dir.path(), &pack, &words, &dispatch)
}

fn buttons(f: u32, perfect: bool) -> u16 {
    if f == 231 {
        X
    } else if perfect {
        crate::comet::perfect(f)
    } else if f == 20 {
        A
    } else {
        0
    }
}

pub(crate) fn check(repo: &Path, args: &[String], fixture: bool) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("comet requires --core")?;
    let (dir, pack, words, dispatch) = inputs(repo, args, fixture)?;
    let rom = linked(repo, dir.path(), &pack, &words, &dispatch)?;
    let tape = crate::comet::image(repo, &[])?;
    // Alternating one-frame turns exercise the actual scanner. Requesting a
    // sign-off in flight must leave all 180 steering edges available.
    let busy = |f| crate::comet::busy(f) | if f == 70 { X } else { 0 };
    for image in [&tape, &rom] {
        let run = emu::drive_pad(&core, image, None, 201, busy)?;
        let ram = run.wram_prefix(0x62)?;
        if ram[0x40] != 1 || ram[0x4e..0x52] != [180, 0, 180, 0] || ram[0x42] != 2 || ram[0x44] != 1
        {
            return Err("radio request interrupted the 180-edge flight replay".into());
        }
    }
    let mut report = Vec::new();
    let mut capture = None;
    let mut late_cancel_frame = 0;
    for (pair, perfect) in [(0, true), (1, false)] {
        let pad = |f| buttons(f, perfect);
        let native = emu::drive_pad(&core, &rom, None, 228, pad)?;
        let authored = emu::drive_pad(&core, &tape, None, 228, pad)?;
        let before = native.wram_prefix(0x62)?;
        let control = authored.wram_prefix(0x62)?;
        for i in [
            0x40, 0x42, 0x44, 0x46, 0x48, 0x4a, 0x4c, 0x4e, 0x50, 0x58, 0x60,
        ] {
            if before[i..i + 2] != control[i..i + 2] {
                return Err(format!(
                    "Comet flight differs at ${i:04x} before inference: {:?}/{:?}",
                    &before[i..i + 2],
                    &control[i..i + 2]
                ));
            }
        }
        if before[0x40] != 2 || before[0x4a] != if perfect { 3 } else { 0 } {
            return Err(format!("unfiled flight {pair}: {:?}", &before[0x40..0x62]));
        }
        let results = emu::crop_black(native.frame.as_ref().ok_or("missing Comet results")?);
        crate::scene_tiles::verify_caption(&results, 25, "A RETRY   X RADIO SIGN OFF")?;
        let prefix = &words.prompts[pair];
        let expected = scene_words::expected(dir.path(), prefix, &words.allowed)?;
        let run = emu::drive_pad(&core, &rom, Some((0x3520, 2)), 16000, pad)?;
        let ram = run.wram_prefix(131072)?;
        if ram[0x3520] != 2 || ram[0x3522] as usize != pair * 34 {
            return Err(format!(
                "Comet radio {pair} incomplete at {} frames: {:?}, seq {:?}, game {:?}",
                run.frames,
                &ram[0x3520..0x352e],
                &ram[0x1f46..0x1f50],
                &ram[0x40..0x62]
            ));
        }
        expected.verify(ram)?;
        let visible = emu::drive_pad(&core, &rom, None, run.frames + 4, pad)?;
        let line = format!(
            "RADIO   {} {} THE SIGNAL",
            WORDS[usize::from(expected.ids[0] == words.allowed[1])].to_uppercase(),
            WORDS[2 + usize::from(expected.ids[1] == words.allowed[3])].to_uppercase()
        );
        let image = emu::crop_black(visible.frame.as_ref().ok_or("missing Comet sign-off")?);
        crate::scene_tiles::verify_caption(&image, 25, &line)?;
        crate::scene_tiles::verify_caption(
            &image,
            23,
            if perfect {
                "ALL SAFE   A TO FLY AGAIN"
            } else {
                "NONE SAVED   A TO RETRY"
            },
        )?;
        if perfect {
            let first = emu::drive_pad(
                &core,
                &rom,
                Some((0x352a, expected.ids[0] as u8)),
                run.frames,
                pad,
            )?;
            if first.frames >= run.frames || first.wram_prefix(0x352e)?[0x3520] != 0 {
                return Err("missing first radio token before final completion".into());
            }
            late_cancel_frame = first.frames + 10;
            capture = Some(image);
        }
        report.push(format!(
            "{} saves, '{}' {:?} -> {:?}, {line}, completed at frame {}",
            before[0x4a], PROMPTS[pair], prefix, expected.ids, run.frames
        ));
    }
    // Cancel with a real token already produced and verify that neither word
    // survives the next shift, including when the first step was successful.
    let late = |f| {
        if f == late_cancel_frame {
            B
        } else if f == late_cancel_frame + 20 {
            A
        } else {
            buttons(f, true)
        }
    };
    let late_result = emu::drive_pad(&core, &rom, None, late_cancel_frame + 14, late)?;
    let state = late_result.wram_prefix(0x352e)?;
    if state[0x3520] != 3 || state[0x352a..0x352e] != [0; 4] || state[0x4a] != 3 {
        return Err("partial Comet sign-off survived cancellation".into());
    }
    let new_shift = emu::drive_pad(&core, &rom, None, late_cancel_frame + 25, late)?;
    let state = new_shift.wram_prefix(0x352e)?;
    if state[0x3520] != 0 || state[0x40] != 1 || state[0x4c] != 2 {
        return Err("retry retained the interrupted radio shift".into());
    }
    let disrupted = |f| match f {
        246 => B,
        260 => A,
        _ => buttons(f, true),
    };
    let waiting = emu::drive_pad(&core, &rom, None, 240, disrupted)?;
    // The listening card keeps the heading and the filed result in view.
    let card = emu::crop_black(waiting.frame.as_ref().ok_or("missing Comet listening card")?);
    for (row, text) in [
        (2, "SUPER COMET DISPATCH"),
        (4, "NIGHT WATCH"),
        (9, "ALL THREE COMETS SAFE"),
        (12, "RADIO LISTENING   B CANCEL"),
        (14, "STAY ON THE LINE"),
    ] {
        crate::scene_tiles::verify_caption(&card, row, text)?;
    }
    let stopped = emu::drive_pad(&core, &rom, None, 257, disrupted)?;
    let w = stopped.wram_prefix(0x3530)?;
    if w[0x3520] != 3 || w[0x352a..0x352e] != [0; 4] || w[0x4a] != 3 {
        return Err("Comet cancel lost the score or retained old words".into());
    }
    let retry = emu::drive_pad(&core, &rom, None, 276, disrupted)?;
    let w = retry.wram_prefix(0x3530)?;
    if w[0x40] != 1 || w[0x4a] != 0 || w[0x4c] != 2 || w[0x3520] != 0 {
        return Err("Comet retry retained a sign-off or failed to start".into());
    }
    if let Some(out) = flag_path(args, "--capture") {
        crate::scene_tiles::publish_capture(&capture.ok_or("missing perfect radio frame")?, &out)?;
    }
    Ok(format!(
        "{} stock dispatch {}, {}. 180 one-frame steering edges matched with or without the model. B cancelled before and after the first word, and A retried without stale words.",
        if fixture {
            "Synthetic fixture"
        } else {
            "stories260K"
        },
        sfc::sha256_hex(&rom),
        report.join(" | ")
    ))
}
