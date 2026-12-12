//! Capture any cartridge at chosen fields during a scripted controller replay.
//!
//! `screens --core <libretro.so> --rom <file.sfc> --shots 60,240 [--press 30:a,90:start+down] [--out-dir <dir>]`
//!
//! Each press holds its buttons for six fields starting at the named field,
//! which every cartridge reads as one fresh press. Use `FIELD:BUTTONS/N` to
//! hold for N fields instead. Frames are written as `<stem>-<field>.png`.
//! This is a QA and playtest aid. It checks nothing about the picture.

use std::path::Path;

const MAX_FIELDS: u32 = 200_000;
const MAX_SHOTS: usize = 64;

fn button(name: &str) -> Result<u16, String> {
    // libretro joypad IDs, as the harness's input callback reads them.
    let id = match name {
        "b" => 0,
        "y" => 1,
        "select" => 2,
        "start" => 3,
        "up" => 4,
        "down" => 5,
        "left" => 6,
        "right" => 7,
        "a" => 8,
        "x" => 9,
        "l" => 10,
        "r" => 11,
        _ => return Err(format!("unknown button '{name}'")),
    };
    Ok(1 << id)
}

/// A held mask over the fields `[start, start + hold)`.
#[derive(Debug, PartialEq)]
struct Press {
    start: u32,
    hold: u32,
    mask: u16,
}

fn parse_presses(text: &str) -> Result<Vec<Press>, String> {
    let mut presses = Vec::new();
    for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (field, rest) = item.split_once(':').ok_or_else(|| format!("press '{item}' needs FIELD:BUTTONS"))?;
        let (names, hold) = match rest.split_once('/') {
            Some((n, h)) => (n, h.parse::<u32>().map_err(|_| format!("bad hold in '{item}'"))?),
            None => (rest, 6),
        };
        let start = field.parse::<u32>().map_err(|_| format!("bad field in '{item}'"))?;
        if hold == 0 || hold > MAX_FIELDS || start.checked_add(hold).is_none_or(|end| end > MAX_FIELDS) {
            return Err(format!("press '{item}' is outside {MAX_FIELDS} fields"));
        }
        let mut mask = 0;
        for name in names.split('+') {
            mask |= button(&name.trim().to_ascii_lowercase())?;
        }
        presses.push(Press { start, hold, mask });
    }
    Ok(presses)
}

fn parse_shots(text: &str) -> Result<Vec<u32>, String> {
    let mut shots = text
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.parse::<u32>().map_err(|_| format!("bad shot field '{s}'")))
        .collect::<Result<Vec<_>, _>>()?;
    shots.sort_unstable();
    shots.dedup();
    if shots.is_empty() || shots.len() > MAX_SHOTS || shots[0] == 0 || shots[shots.len() - 1] > MAX_FIELDS {
        return Err(format!("--shots needs 1 to {MAX_SHOTS} positive fields up to {MAX_FIELDS}"));
    }
    Ok(shots)
}

fn mask_at(presses: &[Press], field: u32) -> u16 {
    presses
        .iter()
        .filter(|p| field >= p.start && field < p.start + p.hold)
        .fold(0, |m, p| m | p.mask)
}

pub(crate) fn run(_repo: &Path, args: &[String]) -> Result<String, String> {
    let core = crate::flag_path(args, "--core").ok_or("screens needs --core <libretro.so>")?;
    let rom_path = crate::flag_path(args, "--rom").ok_or("screens needs --rom <file.sfc>")?;
    let shots = parse_shots(&crate::flag_value(args, "--shots").ok_or("screens needs --shots")?)?;
    let presses = parse_presses(&crate::flag_value(args, "--press").unwrap_or_default())?;
    let dir = crate::flag_path(args, "--out-dir").unwrap_or_else(|| Path::new("build/screens").to_path_buf());
    let rom = crate::read_capped(&rom_path, crate::sfc::MAX_ROM)?;
    crate::sfc::inspect(&rom)?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let stem = rom_path.file_stem().and_then(|s| s.to_str()).unwrap_or("rom").to_owned();
    let mut written = Vec::new();
    crate::emu::drive_pad_checkpoints(&core, &rom, |f| mask_at(&presses, f), &shots, 0, |run| {
        let frame = run.frame.as_ref().ok_or_else(|| format!("no frame at field {}", run.frames))?;
        let path = dir.join(format!("{stem}-{:05}.png", run.frames));
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        crate::scene_tiles::publish_capture(&crate::emu::crop_black(frame), &path)?;
        written.push(path.display().to_string());
        Ok(())
    })?;
    Ok(format!("screens: {} frames\n{}", written.len(), written.join("\n")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presses_hold_for_six_fields_and_combine() {
        let p = parse_presses("30:a, 32:start+down/2").unwrap();
        assert_eq!(p[0], Press { start: 30, hold: 6, mask: 1 << 8 });
        assert_eq!(mask_at(&p, 29), 0);
        assert_eq!(mask_at(&p, 32), (1 << 8) | (1 << 3) | (1 << 5));
        assert_eq!(mask_at(&p, 34), 1 << 8);
        assert_eq!(mask_at(&p, 36), 0);
    }

    #[test]
    fn bad_scripts_and_shots_are_rejected() {
        for bad in ["a", "10:q", "x:a", "10:a/0", "4294967295:a"] {
            assert!(parse_presses(bad).is_err(), "{bad}");
        }
        for bad in ["", "0", "1,x", "300000"] {
            assert!(parse_shots(bad).is_err(), "{bad}");
        }
        assert_eq!(parse_shots("90, 30,90").unwrap(), vec![30, 90]);
    }
}
