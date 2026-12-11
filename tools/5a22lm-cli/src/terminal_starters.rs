//! The three-letter seeds travel through the existing editable draft and BPE.
use super::KeyboardReplay;
use crate::emu;
use std::path::Path;

fn route<const SHOULDER: u16>(frame: u32) -> u16 {
    match frame {
        12..=21 => SHOULDER,
        32..=39 => 1 << 1, // Y copies the highlighted seed.
        65..=71 => 1 << 3,
        _ => 0,
    }
}

pub(super) const ROUTES: [KeyboardReplay; 3] = [
    ("FOG", route::<0>, 65),
    ("OWL", route::<{ 1 << 11 }>, 65),
    ("KEY", route::<{ 1 << 10 }>, 65),
];

fn browse(frame: u32) -> u16 {
    match frame {
        12..=20 | 44..=52 | 76..=84 => 1 << 1,
        28..=37 | 60..=69 | 92..=100 => 1 << 11,
        108..=116 => 1 << 10,
        124..=130 => 1,
        140..=147 => 1 << 8,
        _ => 0,
    }
}

pub(super) fn preview(core: &Path, rom: &[u8], capture: bool) -> Result<(), String> {
    for (frame, card, draft) in [
        (10, "FOG", ""),
        (24, "FOG", "FOG"),
        (40, "OWL", "FOG"),
        (56, "OWL", "OWL"),
        (88, "KEY", "KEY"),
        (104, "FOG", "KEY"),
        (120, "KEY", "KEY"),
        (151, "KEY", "KEQ"),
    ] {
        let run = emu::drive_pad(core, rom, None, frame, browse)?;
        let picture = run.frame.as_ref().ok_or("missing starter preview")?;
        emu::terminal_text_row(picture, 3, draft)?;
        emu::terminal_text_row(picture, 13, &format!("STARTER   {card}"))?;
        emu::terminal_text_row(picture, 15, "L R BROWSE   Y USE")?;
        if capture
            && frame == 40
            && core.file_name() == Some(std::ffi::OsStr::new("mesen-s_libretro.so"))
            && let Some(dir) = std::env::var_os("A22LM_SHOT_DIR")
        {
            let hash = crate::sfc::sha256_hex(rom);
            let path = Path::new(&dir).join(format!("terminal-starters-{}.png", &hash[..12]));
            crate::scene_tiles::publish_capture(&emu::crop_black(picture), &path)?;
        }
    }
    Ok(())
}

pub(super) fn check_desk(core: &Path, desk: &[u8]) -> Result<(), String> {
    // The same Y and shoulder inputs on the separate Action Desk editor
    // leave its composer empty until the ordinary keyboard A edge.
    let run = emu::drive_pad(core, desk, None, 88, browse)?;
    let frame = run.frame.as_ref().ok_or("missing Action Desk editor")?;
    for row in [3, 13, 15] {
        emu::terminal_text_row(frame, row, "")?;
    }
    Ok(())
}
