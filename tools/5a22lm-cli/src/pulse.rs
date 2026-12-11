//! Eight-bar stock groovebox. The SPC700 clocks the entire arrangement.
use crate::{emu, flag_path, rombuild, scene_tiles, sfc, sound, voice};
use std::{fmt::Write, path::Path};
#[path = "pulse_art.rs"]
mod art;
const AUDIO: &[u8] = b"TOKENS4SNES-AUDIO\0";
const ART: &[u8] = b"PULSE-DECK-ART\0";
const ROOTS: [usize; 8] = [0, 0, 3, 5, 0, 7, 5, 3];
const STEPS: [u16; 13] = [
    1024, 1085, 1149, 1218, 1290, 1367, 1448, 1534, 1625, 1722, 1825, 1933, 2048,
];

fn keys(i: usize, answer: bool, breaks: bool) -> u8 {
    let (bar, s) = (i / 16, i % 16);
    let kick = matches!(s, 0 | 8) || (s == 10 && bar % 2 == 1) || (s == 14 && bar == 7);
    let bass = matches!(s, 0 | 3 | 6 | 10 | 14) || (s == 13 && bar == 3);
    let hat = matches!(s, 2 | 6 | 10 | 14) || (s == 15 && bar % 2 == 1);
    let glass = if answer {
        matches!(s, 3 | 7 | 11 | 14) || (s == 15 && bar % 2 == 1)
    } else {
        matches!(s, 4 | 12) || (s == 15 && bar == 7)
    };
    let kick = if breaks {
        matches!(s, 0 | 7 | 10) || (bar % 2 == 1 && s == 13)
    } else {
        kick
    };
    let hat = if breaks {
        matches!(s, 2 | 4 | 6 | 11 | 14) || (bar % 2 == 1 && s == 15)
    } else {
        hat
    };
    let glass = if breaks && !answer {
        matches!(s, 4 | 12) || (s == 9 && bar % 2 == 0)
    } else {
        glass
    };
    u8::from(kick) | u8::from(bass) << 1 | u8::from(hat) << 2 | u8::from(glass) << 3
}
fn pitch(i: usize, answer: bool) -> u16 {
    let (bar, s) = (i / 16, i % 16);
    let degree = if answer && matches!(s, 10 | 14) {
        7
    } else if s == 6 {
        5
    } else {
        0
    };
    let n = ROOTS[bar] + degree;
    STEPS[n % 12] << (n / 12)
}
fn triangle(t: usize, period: usize) -> i32 {
    let x = (t % period) * 1024 / period;
    if x < 256 {
        x as i32
    } else if x < 768 {
        512 - x as i32
    } else {
        x as i32 - 1024
    }
}
fn sample(id: usize) -> Vec<u8> {
    let n = [768, 1408, 448, 1152][id];
    let mut noise = 0xace1u16;
    let mut last = 0;
    let mut phase = 0;
    let mut pcm = vec![0i16; n];
    for (i, out) in pcm.iter_mut().enumerate() {
        let tail = (n - i) as i32;
        noise = (noise >> 1) ^ (0xb400 & 0u16.wrapping_sub(noise & 1));
        let grain = i32::from(noise as i16) / 4;
        let high = grain - last;
        last = grain;
        phase += if i < 128 { 15 - i / 12 } else { 4 };
        let wave = match id {
            0 => triangle(phase, 512) * 80,
            1 => triangle(i, 96) * 49 + triangle(i * 2, 96) * 11,
            2 => high,
            _ => triangle(i, 36) * 32 + triangle(i, 15) * 17 + triangle(i, 11) * 8,
        };
        let v = wave * tail / n as i32 * tail / n as i32;
        *out = (v * i.min(8) as i32 / 8) as i16;
    }
    let mut b: Vec<u8> = pcm.chunks(16).flat_map(|row| voice::block(row).0).collect();
    b.extend([1, 0, 0, 0, 0, 0, 0, 0, 0]);
    b
}
fn bank() -> Result<Vec<u8>, String> {
    let mut setup = String::from("clrp\n");
    let mut dsp =
        |reg: u8, value: u8| writeln!(setup, "mov $f2,#${reg:02x}\nmov $f3,#${value:02x}").unwrap();
    for (reg, val) in [
        (0x6c, 0x20),
        (0x0c, 104),
        (0x1c, 104),
        (0x5d, 5),
        (0x2d, 0),
        (0x3d, 0),
        (0x4d, 0),
        (0x5c, 0),
    ] {
        dsp(reg, val);
    }
    for (id, (l, r)) in [(84, 84), (86, 54), (42, 53), (0, 83)]
        .into_iter()
        .enumerate()
    {
        for (reg, v) in [
            (0, l),
            (1, r),
            (2, 0),
            (3, 4),
            (4, id as u8),
            (5, 0),
            (7, 102),
        ] {
            dsp(id as u8 * 16 + reg, v);
        }
    }
    setup.push_str("ret\n");
    let mut b = vec![0u8; 0x0f00];
    for (at, src) in [
        (0, include_str!("../../../src/audio/pulse_clock.spcasm")),
        (0x100, &setup),
        (0x200, include_str!("../../../src/audio/pulse_step.spcasm")),
    ] {
        let p = sound::assemble(src)?;
        b[at..at + p.len()].copy_from_slice(&p);
    }
    // Pitch tables share identical values across all voicings. Only the
    // final four-voice trigger mask needs the eight choices per score step.
    for group in 0..4 {
        let page = 0x0d00 + group * 256;
        let select = format!("mov a,${page:04x}+x\nmov $f2,#$4c\nmov $f3,a\nret\n");
        let code = sound::assemble(&select)?;
        let at = 0x600 + group * 64; // ARAM $0800..$08ff
        b[at..at + code.len()].copy_from_slice(&code);
    }
    for i in 0..128 {
        b[0x400 + i] = u8::from(i % 16 == 0);
        b[0x480 + i] = ((i % 32) * 8 + 7) as u8;
        b[0x780 + i] = (i * 2 + 1) as u8;
        let glass = 2 * STEPS[[0, 3, 7, 10][(i / 4 + i / 16) % 4]];
        b[0x800 + i] = glass as u8;
        b[0x880 + i] = (glass >> 8) as u8;
        for v in 0..2 {
            let bass = pitch(i, v == 1);
            b[0x900 + i * 2 + v] = bass as u8;
            b[0xa00 + i * 2 + v] = (bass >> 8) as u8;
        }
        for mode in 0..8 {
            b[0xb00 + i * 8 + mode] = keys(i, mode & 1 != 0, mode & 4 != 0);
        }
    }
    for mode in 0..8 {
        b[0x500 + mode] = (7 - mode) as u8;
        b[0x508 + mode] = u8::from(mode & 2 == 0);
    }
    for id in 0..4 {
        let where_ = (b.len() + 0x200) as u16;
        let d = 0x300 + id * 4;
        b[d..d + 2].copy_from_slice(&where_.to_le_bytes());
        b[d + 2..d + 4].copy_from_slice(&where_.to_le_bytes());
        b.extend(sample(id));
    }
    b.resize(b.len().next_multiple_of(16), 0);
    Ok(b)
}
fn put(rom: &mut [u8], marker: &[u8], payload: &[u8]) -> Result<(), String> {
    let at = rom
        .windows(marker.len())
        .position(|w| w == marker)
        .ok_or("missing Pulse Deck slot")?
        + marker.len();
    rom.get_mut(at..at + payload.len())
        .ok_or("Pulse Deck payload exceeds ROM")?
        .copy_from_slice(payload);
    Ok(())
}
fn image(repo: &Path) -> Result<(Vec<u8>, usize), String> {
    let apu = bank()?;
    let (mut gfx, map, tiles) = art::build();
    let size = format!("APU_IMAGE_BYTES={}", apu.len());
    let count = format!("TILE_BYTES={}", tiles.len());
    let mut rom = rombuild::diagnostic(repo, "examples/pulse_deck/deck.s", &[&size, &count], ART)?;
    gfx.extend(map);
    for mode in 0..8 {
        for bar in 0..8 {
            for part in 0..4 {
                for s in 0..16 {
                    let i = bar * 16 + s;
                    let hit = keys(i, mode & 1 != 0, mode & 4 != 0) & (1 << part) != 0;
                    gfx.push(if hit {
                        if part == 1 && mode & 2 != 0 && matches!(s, 10 | 14) {
                            3
                        } else {
                            2
                        }
                    } else if s % 4 == 0 {
                        4
                    } else {
                        1
                    });
                }
            }
        }
    }
    gfx.extend(tiles);
    put(&mut rom, ART, &gfx)?;
    put(&mut rom, AUDIO, &apu)?;
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok((rom, apu.len()))
}
pub(crate) fn run(repo: &Path, args: &[String], check: bool) -> Result<String, String> {
    let (rom, aram) = image(repo)?;
    let digest = sfc::sha256_hex(&rom);
    if !check {
        let file = flag_path(args, "--out").unwrap_or_else(|| repo.join("build/pulse-deck.sfc"));
        if file.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        if !args.iter().any(|a| a == "--dry-run") {
            rombuild::publish_file(&file, &rom, args.iter().any(|a| a == "--force"))?;
        }
        return Ok(format!(
            "Super Pulse Deck, 32 KiB LoROM, {aram} uploaded ARAM bytes, SHA256 {digest}"
        ));
    }
    check_game(args, &rom, aram, &digest)
}
type Step = (usize, u8, u8);
fn events(run: &emu::EmuRun) -> Result<(Vec<Step>, usize), String> {
    let w = run.wram_prefix(0x1240)?;
    let n = usize::from(u16::from_le_bytes([w[0x40], w[0x41]]));
    if !(2..=144).contains(&n) {
        return Err(format!("invalid sequencer event count {n}"));
    }
    let steps = w[0x1000..0x1000 + 4 * n]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|r| (usize::from(u16::from_le_bytes([r[0], r[1]])), r[2], r[3]))
        .collect();
    Ok((steps, usize::from(u16::from_le_bytes([w[0x3e], w[0x3f]]))))
}

fn differences(
    a: &emu::AudioTrace,
    b: &emu::AudioTrace,
    lo: usize,
    hi: usize,
    tolerance: u32,
) -> Result<[usize; 2], String> {
    if hi <= lo
        || hi >= a.ends.len()
        || a.sample_rate != b.sample_rate
        || a.samples.len() != b.samples.len()
    {
        return Err("unmatched audio windows".into());
    }
    let range = a.ends[lo]..a.ends[hi];
    let mut changed = [0; 2];
    for (x, y) in a.samples[range.clone()].iter().zip(&b.samples[range]) {
        for ch in 0..2 {
            changed[ch] += usize::from(i32::from(x[ch]).abs_diff(i32::from(y[ch])) > tolerance);
        }
    }
    Ok(changed)
}

// Each chart keys kick and bass on the downbeat, with the same attack even
// when the next bar is restarted or its genre changes. Look at the first
// five video fields after the step report; both stereo channels must speak.
fn downbeat_pcm(audio: &emu::AudioTrace, events: &[Step], boot: usize) -> Result<usize, String> {
    let mut beats = 0;
    for &(f, s, _) in events {
        if s % 16 != 0 {
            continue;
        }
        let frame = f + boot;
        let Some(&last) = audio.ends.get(frame + 4) else {
            continue;
        };
        let Some(&first) = audio.ends.get(frame) else {
            return Err("missing downbeat field".into());
        };
        let pcm = audio
            .samples
            .get(first..last)
            .ok_or("missing downbeat PCM")?;
        if !audible_downbeat(pcm) {
            return Err(format!(
                "silent or truncated downbeat at score step {s}, frame {frame}"
            ));
        }
        beats += 1;
    }
    if beats < 4 {
        return Err("too few audible bar boundaries".into());
    }
    Ok(beats)
}
fn audible_downbeat(pcm: &[[i16; 2]]) -> bool {
    // Accumulated energy rejects a single spike and a missing channel.
    if pcm.is_empty() {
        return false;
    }
    (0..2).all(|ch| {
        let power = pcm
            .iter()
            .map(|p| i64::from(p[ch]).pow(2) as u64)
            .sum::<u64>();
        power > pcm.len() as u64 * 100 * 100
    })
}

fn verify_hud(view: &emu::RgbImage, mode: u8, pending: bool, pin: bool) -> Result<(), String> {
    if (view.width, view.height) != (256, 224) {
        return Err("Pulse Deck needs a 256 by 224 native view".into());
    }
    let close = |col: usize, row: usize, id: usize| {
        let pixel = view.rgb[(8 * row + 4) * 256 + 8 * col + 4];
        pixel
            .iter()
            .zip(art::RGB[id])
            .all(|(&v, c)| v.abs_diff((c * 255 / 31) as u8) <= 6)
    };
    if !close(2, 20, if mode & 1 != 0 { 12 } else { 2 })
        || !close(12, 20, if pending { 12 } else { 2 })
        || !close(23, 20, if pin { 12 } else { 2 })
        || !close(23, 6, if mode & 4 == 0 { 14 } else { 2 })
        || !close(27, 6, if mode & 4 != 0 { 14 } else { 2 })
    {
        return Err(format!(
            "incorrect visible lamps for voicing {mode}, queued={pending}, pin={pin}"
        ));
    }
    // The bar rail and all 64 step cells must describe the same score row.
    let bars: Vec<usize> = (0..8).filter(|&bar| close(12 + bar, 9, 14)).collect();
    let [bar] = bars.as_slice() else {
        return Err("expected one visible score bar".into());
    };
    for focus in 0..16 {
        let valid = (0..4).all(|part| {
            (0..16).all(|s| {
                let hit = keys(bar * 16 + s, mode & 1 != 0, mode & 4 != 0) & (1 << part) != 0;
                let color = if hit && part == 1 && mode & 2 != 0 && matches!(s, 10 | 14) {
                    if s == focus {
                        15
                    } else {
                        14
                    }
                } else if hit {
                    if s == focus {
                        11
                    } else {
                        12
                    }
                } else if s % 4 == 0 {
                    if s == focus {
                        12
                    } else {
                        10
                    }
                } else if s == focus {
                    4
                } else {
                    2
                };
                close(10 + s, 13 + part, color)
            })
        });
        if valid {
            return Ok(());
        }
    }
    Err("step grid disagrees with the active score and playhead".into())
}
fn check_game(args: &[String], rom: &[u8], aram: usize, digest: &str) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("pulse-check needs --core")?;
    let route = |f| match f {
        62..=64 => 1 << 9,
        75..=77 => 1 << 8,
        170..=172 => 1,
        275..=277 => 1 << 9,
        285..=287 => 1 << 8,
        405..=407 => 1,
        460..=462 => 1 << 3,
        _ => 0,
    };
    let (run, edited) = emu::drive_audio_views(&core, rom, 590, route, &[90, 148, 325])?;
    if edited.views.len() != 3 {
        return Err("missing performance screen checkpoint".into());
    }
    let (steps, sampled) = events(&run)?;
    let (_, baseline) = emu::drive_audio(&core, rom, 590, |_| 0)?;
    let commits: Vec<_> = steps
        .windows(2)
        .filter(|p| p[0].2 != p[1].2)
        .map(|p| p[1])
        .collect();
    if commits.iter().map(|e| e.2).collect::<Vec<_>>() != [1, 0, 3, 0]
        || commits.iter().any(|e| e.1 % 16 != 0)
    {
        return Err(format!("unexpected bar commits {commits:?}, {steps:?}"));
    }
    let mut rewind = 0;
    for pair in steps.windows(2) {
        let (f, step, _) = pair[1];
        let (prev, p, _) = pair[0];
        if !(6..=9).contains(&f.saturating_sub(prev)) {
            return Err(format!("step at {f} follows {prev}"));
        }
        if step != (p + 1) % 128 {
            if step != 0 || p % 16 != 15 || f < 460 {
                return Err(format!("step skipped at {f}: {p} to {step}"));
            }
            rewind += 1;
        }
    }
    if rewind != 1 {
        return Err(format!("expected one boundary restart, got {rewind}"));
    }
    let compare = |lo, hi| differences(&edited, &baseline, lo, hi, 0);
    let boot = 590usize
        .checked_sub(sampled)
        .ok_or("game clock leads the emulator")?;
    let first = commits[0].0 + boot;
    let second = commits[1].0 + boot;
    let third = commits[2].0 + boot;
    let fourth = commits[3].0 + boot;
    let pristine = compare(45, 57)?;
    // Servicing a queued epoch can shift the mixer output by one or two
    // least-significant PCM counts. No audible note may change early.
    let staged = differences(&edited, &baseline, 58, first - 5, 2)?;
    let locked = compare(first + 10, second - 5)?;
    let undo = compare(second + 16, third - 5)?;
    let unlocked = compare(third + 10, fourth - 5)?;
    if pristine != [0, 0]
        || staged != [0, 0]
        || locked[0] != 0
        || locked[1] < 100
        || undo != [0, 0]
        || unlocked.iter().any(|&n| n < 100)
    {
        return Err(format!("stereo edit differences: pristine {pristine:?}, staged {staged:?}, pinned {locked:?}, restored {undo:?}, open {unlocked:?}"));
    }
    for ((_, frame), (mode, pending, pin)) in
        edited
            .views
            .iter()
            .zip([(0, true, true), (1, false, true), (0, true, false)])
    {
        verify_hud(&emu::crop_black(frame), mode, pending, pin)?;
    }
    let genres = |frame| match frame {
        65..=68 => 1 << 7,   // Right: breakbeat
        200..=203 => 1 << 6, // Left: house
        309..=312 => 1 << 8,
        329..=332 => 1, // cancel a queued answer before the next bar
        _ => 0,
    };
    let (genres_run, genre_audio) =
        emu::drive_audio_views(&core, rom, 590, genres, &[155, 319, 345])?;
    if genre_audio.views.len() != 3 {
        return Err("missing genre screen checkpoint".into());
    }
    let (genre_steps, _) = events(&genres_run)?;
    let boundaries: Vec<_> = genre_steps
        .windows(2)
        .filter(|p| p[0].2 != p[1].2)
        .map(|p| p[1])
        .collect();
    if boundaries
        .iter()
        .map(|&(_, s, m)| (s, m))
        .collect::<Vec<_>>()
        != [(16, 4), (32, 0)]
        || genre_steps.windows(2).any(|p| {
            p[1].1 != p[0].1.wrapping_add(1) || !(6..=9).contains(&p[1].0.saturating_sub(p[0].0))
        })
    {
        return Err(format!(
            "genre transport or cancellation changed: {boundaries:?}"
        ));
    }
    for ((_, frame), (mode, pending)) in
        genre_audio
            .views
            .iter()
            .zip([(4, false), (0, true), (0, false)])
    {
        verify_hud(&emu::crop_black(frame), mode, pending, false)?;
    }
    let beats =
        downbeat_pcm(&edited, &steps, boot)? + downbeat_pcm(&genre_audio, &genre_steps, boot)?;
    let genre_diff = differences(&genre_audio, &baseline, 150, 230, 0)?;
    if genre_diff.iter().any(|&n| n < 100)
        || differences(&genre_audio, &baseline, 275, 560, 2)? != [0, 0]
    {
        return Err(format!(
            "genre change or cancelled edit altered the wrong window: {genre_diff:?}"
        ));
    }
    // The long native run verifies the complete authored phrase and natural
    // wrap without relying on a multi-second audio capture or CPU wall clock.
    let full = emu::drive_pad(&core, rom, None, 1150, |_| 0)?;
    let (sequence, _) = events(&full)?;
    if sequence.len() != 144
        || sequence[0].1 != 0
        || sequence
            .iter()
            .enumerate()
            .any(|(i, &(_, s, m))| usize::from(s) != i % 128 || m != 0)
        || sequence
            .windows(2)
            .any(|p| !(6..=9).contains(&p[1].0.saturating_sub(p[0].0)))
    {
        return Err("eight-bar sequencer lost a step at natural wrap".into());
    }
    if let Some(path) = flag_path(args, "--capture") {
        scene_tiles::publish_capture(&emu::crop_black(&edited.views[1].1), &path)?;
    }
    if let Some(path) = flag_path(args, "--wav") {
        sound::publish_wav(&edited, &path)?;
    }
    Ok(format!("Super Pulse Deck {digest}, {aram} ARAM bytes, {} successive SPC steps, commits {commits:?}, pinned/undone/open stereo differences {locked:?}/{undo:?}/{unlocked:?}, one bar-boundary restart, breakbeat differences {genre_diff:?}, {beats} audible downbeats spanning edits, cancelled edit, six native HUDs and all 128 steps through natural wrap.",steps.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oversized_sample_bank_cannot_overlap_the_stock_header() {
        let repo = rombuild::repo_root_from_manifest();
        let (_, _, tiles) = art::build();
        let count = format!("TILE_BYTES={}", tiles.len());
        let error = rombuild::diagnostic(
            &repo,
            "examples/pulse_deck/deck.s",
            &["APU_IMAGE_BYTES=24576", &count],
            ART,
        )
        .expect_err("oversized audio upload must not link");
        assert!(
            error.contains("pulse assets cross header") || error.contains("overflows memory area"),
            "{error}"
        );
    }
    #[test]
    fn beat_check_rejects_silence_a_single_impulse_and_muted_output() {
        assert!(!audible_downbeat(&[[0, 0]; 2000]));
        let mut impulse = vec![[0, 0]; 2000];
        impulse[0] = [2000, 2000];
        assert!(!audible_downbeat(&impulse));
        assert!(!audible_downbeat(&[[2000, 0]; 2000]));
        assert!(audible_downbeat(&[[2000, -2000]; 2000]));
    }
}
