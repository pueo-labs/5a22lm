//! A complete sixteen-bar set. Audio timing and both return briefs run on the SPC.
use crate::{emu, flag_path, pulse, rombuild, scene_tiles, sfc, sound};
use std::path::Path;
#[path = "afterimage_art.rs"]
mod art;
const MARK: &[u8] = b"AFTERIMAGE-ART\0";

fn score(step: usize, held: bool) -> (u8, u16, u16) {
    let bar = step / 16;
    let tick = step % 16;
    let kick = match bar {
        0 => false,
        1 => tick == 12,
        6 | 7 => false,
        8 | 9 if held => false,
        15 => tick == 0,
        _ => matches!(tick, 0 | 4 | 8 | 12),
    };
    let bass = match bar {
        0 | 6 | 7 => false,
        15 => tick == 0,
        8..=13 => matches!(tick, 2 | 6 | 9 | 14),
        _ => matches!(tick, 2 | 7 | 10),
    };
    let hats = match bar {
        6 | 15 => false,
        0 | 7 | 14 => matches!(tick, 6 | 14),
        _ => matches!(tick, 2 | 6 | 10 | 14) || (bar % 4 == 3 && tick == 15),
    };
    let glass = match bar {
        15 => tick == 0,
        7 => matches!(tick, 1 | 10),
        _ => matches!(tick, 1 | 7 | 11) && bar % 4 != 3 || bar % 4 == 3 && matches!(tick, 1 | 9),
    };
    let pitches = [1024u16, 1149, 1218, 1367, 1534, 1722, 1825, 2048];
    let root = [0, 0, 2, 2, 3, 3, 2, 2, 0, 0, 2, 2, 3, 2, 0, 0][bar];
    let bass_pitch = pitches[root + usize::from(tick >= 9 && bar >= 8) * 3];
    let glass_pitch = 2 * pitches[[0, 2, 4, 3, 2, 4, 5, 2][(bar % 2) * 4 + tick / 4]];
    (
        u8::from(kick) | u8::from(bass) << 1 | u8::from(hats) << 2 | u8::from(glass) << 3,
        bass_pitch,
        glass_pitch,
    )
}
fn image(repo: &Path) -> Result<Vec<u8>, String> {
    let mut bank = pulse::bank(false)?;
    for (at, src) in [
        (
            0,
            include_str!("../../../src/audio/afterimage_clock.spcasm"),
        ),
        (
            0x200,
            include_str!("../../../src/audio/afterimage_step.spcasm"),
        ),
    ] {
        let code = sound::assemble(src)?;
        bank[at..at + 256].fill(0);
        bank[at..at + code.len()].copy_from_slice(&code);
    }
    for step in 0..256 {
        let (mask, bass, glass) = score(step, false);
        for (page, value) in [
            mask,
            score(step, true).0,
            bass as u8,
            (bass >> 8) as u8,
            glass as u8,
            (glass >> 8) as u8,
        ]
        .into_iter()
        .enumerate()
        {
            bank[0x400 + 256 * page + step] = value;
        }
    }
    let (art, n) = art::build();
    let defines = [
        format!("APU_IMAGE_BYTES={}", bank.len()),
        format!("TILE_BYTES={n}"),
    ];
    let mut rom = rombuild::diagnostic(
        repo,
        "examples/afterimage_sessions/session.s",
        &[&defines[0], &defines[1]],
        MARK,
    )?;
    pulse::put(&mut rom, b"TOKENS4SNES-AUDIO\0", &bank)?;
    pulse::put(&mut rom, MARK, &art)?;
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}
fn check_transport(core: &Path, rom: &[u8]) -> Result<(), String> {
    let buttons = |f| match f {
        65..=67 => 1 << 8,
        170..=172 => 1 << 9,
        190..=192 => 1,
        290..=292 => 1 << 3,
        _ => 0,
    };
    let mut labels = Vec::new();
    emu::drive_pad_checkpoints(core, rom, buttons, &[61, 158, 185, 279, 300], 0x40, |run| {
        let brief = run.wram[0x34];
        let step = run.wram[0x36];
        let mask = run.wram[0x38];
        let ok = match run.frames {
            61 | 185 => brief == 0 && mask == 0xfe,
            158 => brief == 1 && step >= 8 && mask < 16,
            279 => brief == 2 && step >= 8 && mask < 16,
            300 => brief == 2 && step <= 2 && mask < 16,
            _ => false,
        };
        if !ok {
            return Err(format!(
                "transport field {}: brief {brief}, step {step}, mask {mask}",
                run.frames
            ));
        }
        let view = emu::crop_black(run.frame.as_ref().ok_or("missing transport screen")?);
        if view.width != 256 || view.height < 168 {
            return Err("bad listening view dimensions".into());
        }
        let mut label = Vec::new();
        for y in 160..168 {
            label.extend_from_slice(&view.rgb[y * 256 + 64..y * 256 + 192]);
        }
        labels.push(label);
        Ok(())
    })?;
    if labels[0] != labels[2]
        || labels[0] == labels[1]
        || labels[1] != labels[3]
        || labels[3] != labels[4]
    {
        return Err("transport did not restore the visible ready and playing labels".into());
    }
    Ok(())
}

pub(crate) fn run(repo: &Path, args: &[String], check: bool) -> Result<String, String> {
    let rom = image(repo)?;
    let hash = sfc::sha256_hex(&rom);
    if !check {
        let out =
            flag_path(args, "--out").unwrap_or_else(|| repo.join("build/afterimage-sessions.sfc"));
        if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        if !args.iter().any(|a| a == "--dry-run") {
            rombuild::publish_file(&out, &rom, args.iter().any(|a| a == "--force"))?;
        }
        return Ok(format!("Afterimage Sessions, 32 KiB, {hash}"));
    }
    let core = flag_path(args, "--core").ok_or("afterimage-check needs --core")?;
    check_transport(&core, &rom)?;
    let pad = |held, f| {
        if (65..=67).contains(&f) {
            if held { 1 } else { 1 << 8 }
        } else {
            0
        }
    };
    let play =
        |held| emu::drive_audio_window(&core, &rom, 900, 600, |f| pad(held, f), &[941, 1100, 1480]);
    let (_, a) = play(false)?;
    let (_, b) = play(true)?;
    for held in [false, true] {
        let (run, end) = emu::drive_audio_window(&core, &rom, 1940, 120, |f| pad(held, f), &[])?;
        if end.samples[end.ends[100]..]
            .iter()
            .any(|p| p.iter().any(|&v| v.unsigned_abs() > 3))
        {
            return Err("completed take failed to settle".into());
        }
        if run.wram.get(0x38) != Some(&0xff) || run.wram.get(0x3c..0x3e) != Some(&[0, 1][..]) {
            return Err(format!(
                "incomplete take {held}, state {:?}, frame {:?}",
                run.wram.get(0x32..0x3e),
                run.frames
            ));
        }
        for i in 0..256 {
            if run.wram[0x1000 + 2 * i..0x1002 + 2 * i] != [i as u8, score(i, held).0] {
                return Err(format!("take {held} score mismatch at step {i}"));
            }
        }
    }
    // Audio callbacks can batch a different final sample into adjacent video fields.
    // Compare both performances on the same continuous stereo-sample axis.
    let boundary_jitter = a
        .ends
        .iter()
        .zip(&b.ends)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or_default();
    if a.samples.len().abs_diff(b.samples.len()) > 1 || boundary_jitter > 1 {
        return Err(format!(
            "take clocks disagree: {} and {} samples, maximum field discrepancy {boundary_jitter}",
            a.samples.len(),
            b.samples.len()
        ));
    }
    let changed = |lo: usize, hi: usize| {
        a.samples[a.ends[lo]..a.ends[hi]]
            .iter()
            .zip(&b.samples[a.ends[lo]..a.ends[hi]])
            .filter(|(x, y)| (0..2).any(|ch| i32::from(x[ch]).abs_diff(i32::from(y[ch])) > 2))
            .count()
    };
    let returning = changed(150, 310);
    if changed(0, 90) != 0 || returning < 500 || changed(450, 590) != 0 {
        return Err(format!(
            "brief differences outside return or missing: {} / {returning} / {}",
            changed(0, 90),
            changed(450, 590)
        ));
    }
    if let Some(path) = flag_path(args, "--capture") {
        scene_tiles::publish_capture(&emu::crop_black(&a.views[1].1), &path)?;
    }
    if let Some(path) = flag_path(args, "--wav") {
        sound::publish_wav(&a, &path)?;
    }
    Ok(format!(
        "Afterimage Sessions {hash}: two complete 256-step takes, {returning} changed stereo pairs on the return, quiet ending."
    ))
}
