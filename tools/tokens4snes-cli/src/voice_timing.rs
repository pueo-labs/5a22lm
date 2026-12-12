//! Reuse the workshop's original nasal, vowel and frication samples.
//! The SPC700 selects duration and advances phones without a video-frame gap.
use super::{
    DIRECTORY, MARKER, Path, START, emu, fill_slot, flag_path, portrait, rombuild, sfc, sound,
};
use crate::scene_tiles;

const PHONES: [&[u8]; 3] = [&[1, 2, 3], &[2, 1, 0, 3], &[0, 1, 0, 3]];
const READINGS: [&str; 3] = ["あさ", "さま", "まま"];
const SRC: [u8; 4] = [0, 1, 4, 1];
const NAMES: [&str; 3] = ["ASA   MORNING", "SAMA  HONORIFIC", "MAMA  AS IS"];

fn bank(table: &[u8; 8]) -> Result<Vec<u8>, String> {
    let shared = super::text::bank()?;
    let mut data = sound::assemble(concat!(
        include_str!("../../../src/audio/voice_init.spcasm"),
        include_str!("../../../src/audio/voice_timing.spcasm")
    ))?;
    if data.len() > DIRECTORY || table.contains(&0) {
        return Err("invalid Japanese sound bank".into());
    }
    data.resize(0x314 - START, 0);
    data.extend(SRC);
    data.extend(table);
    data.extend([0, 0, 4, 9, 0, 4, 9]);
    data.resize(0x330 - START, 0);
    for word in PHONES {
        data.extend(word);
        data.push(255);
    }
    for (id, size) in [(0, 36), (1, 36), (4, 144)] {
        let entry = DIRECTORY + 4 * id;
        let addr = ((START + data.len()) as u16).to_le_bytes();
        data[entry..entry + 4].copy_from_slice(&[addr[0], addr[1], addr[0], addr[1]]);
        let src = usize::from(u16::from_le_bytes([shared[entry], shared[entry + 1]])) - START;
        data.extend_from_slice(&shared[src..src + size]);
    }
    data.resize(data.len().next_multiple_of(16), 0);
    Ok(data)
}

fn image(repo: &Path, data: &[u8]) -> Result<Vec<u8>, String> {
    let (art, n) = portrait::listening_art();
    if n > 16384 {
        return Err("Japanese font overlaps BG tilemap".into());
    }
    let mut rom = rombuild::diagnostic(
        repo,
        "bench_voice_listen.s",
        &[
            &format!("APU_IMAGE_BYTES={}", data.len()),
            &format!("PORTRAIT_BYTES={n}"),
        ],
        MARKER,
    )?;
    fill_slot(&mut rom, portrait::MARKER, &art)?;
    fill_slot(&mut rom, MARKER, data)?;
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}

const A: u16 = 1 << 8;
const X: u16 = 1 << 9;
const B: u16 = 1;
const RIGHT: u16 = 1 << 7;
const LEFT: u16 = 1 << 6;
fn choose(frame: u32, word: usize) -> u16 {
    if (30..33).contains(&frame) {
        match word {
            1 => RIGHT,
            2 => LEFT,
            _ => 0,
        }
    } else {
        0
    }
}

// Row 24 holds two kana in columns 2 and 3, then the caption from column 5.
// Compare the kana pixels exactly, then the rest of the row as a caption.
fn verify_reading(frame: &emu::RgbImage, word: usize, glyphs: &[usize]) -> Result<(), String> {
    for (column, &id) in glyphs.iter().enumerate() {
        for (y, bits) in portrait::KANA[id].iter().enumerate() {
            for x in 0..8 {
                let pixel = frame.rgb[(24 * 8 + y) * 256 + 16 + 8 * column + x];
                if (pixel[0] > 160) != (bits & (0x80 >> x) != 0) {
                    return Err(format!(
                        "Japanese reading {} differs on screen",
                        READINGS[word]
                    ));
                }
            }
        }
    }
    let mut rest = emu::RgbImage {
        width: frame.width,
        height: frame.height,
        rgb: frame.rgb.clone(),
    };
    for y in 0..8 {
        for x in 16..32 {
            rest.rgb[(24 * 8 + y) * 256 + x] = [0, 0, 0];
        }
    }
    scene_tiles::verify_caption(&rest, 24, &format!("   {}", NAMES[word]))
}

fn verify(
    core: &Path,
    rom: &[u8],
    word: usize,
    edge: bool,
    table: &[u8; 8],
) -> Result<f64, String> {
    let start = 60usize;
    // Decode the displayed morae independently of the SPC's packed lists.
    let mut segments = Vec::new();
    let mut glyphs = Vec::new();
    for c in READINGS[word].chars() {
        match c {
            'あ' => glyphs.push(0),
            'さ' => {
                glyphs.push(1);
                segments.push(2);
            }
            'ま' => {
                glyphs.push(2);
                segments.push(0);
            }
            _ => return Err("unmapped kana in timing replay".into()),
        }
        segments.push(1u8);
    }
    *segments.last_mut().ok_or("empty reading")? = 3;
    let expected: Vec<_> = segments
        .iter()
        .map(|&id| table[usize::from(id) + 4 * usize::from(edge)])
        .collect();
    let sum: u32 = expected.iter().map(|&n| u32::from(n)).sum();
    // Reject input claiming durations that cannot be covered by this short
    // listening replay; native timing still allows the full 1..255 range.
    let end = start as u32 + sum + 32;
    // One view while the first phones sound and one after the reading ends.
    let sounding = start as u32 + 6;
    let (run, audio) = emu::drive_audio_views(
        core,
        rom,
        end,
        |f| {
            if (60..63).contains(&f) {
                if edge { X } else { A }
            } else {
                choose(f, word)
            }
        },
        &[sounding, end - 3],
    )?;
    let ram = run.wram_prefix(0x348)?;
    let n = expected.len();
    let ids: Vec<_> = segments.iter().map(|&id| SRC[usize::from(id)]).collect();
    if ram[0x300] != word as u8
        || ram[0x302] != 1 + u8::from(edge)
        || ram[0x304] as usize != n
        || ram[0x320..0x320 + n] != ids
        || ram[0x330..0x330 + n] != expected
    {
        return Err(format!(
            "Japanese selection {word}/{edge} differs: controls {:?} samples {:?} ticks {:?}, expected {ids:?}/{expected:?}",
            &ram[0x300..0x308],
            &ram[0x320..0x324],
            &ram[0x330..0x334]
        ));
    }
    let playing = emu::crop_black(&audio.views[0].1);
    verify_reading(&playing, word, &glyphs)?;
    scene_tiles::verify_caption(
        &playing,
        26,
        if edge {
            "PLAYING PHRASE EDGE"
        } else {
            "PLAYING PHONE ONLY"
        },
    )?;
    let still = portrait::verify(&audio.views[1].1, 3)?;
    verify_reading(&still, word, &glyphs)?;
    scene_tiles::verify_caption(&still, 26, "READY")?;
    let rate = audio.sample_rate;
    let base = audio.ends[start - 1];
    let mut elapsed = 0u32;
    for (i, (&ticks, &id)) in expected.iter().zip(&ids).enumerate() {
        let from = (base as f64 + rate * (f64::from(elapsed) + f64::from(ticks) * 0.30) / 64.)
            .round() as usize;
        let to = (base as f64 + rate * (f64::from(elapsed) + f64::from(ticks) * 0.80) / 64.).round()
            as usize;
        let pcm = audio
            .samples
            .get(from..to)
            .filter(|a| !a.is_empty())
            .ok_or("missing Japanese PCM window")?;
        for ch in 0..2 {
            let crossings = pcm
                .windows(2)
                .filter(|p| p[0][ch] <= 0 && p[1][ch] > 0)
                .count();
            let hz = crossings as f64 * rate / pcm.len() as f64;
            if id == 4 {
                if hz < 1500. {
                    return Err(format!(
                        "Japanese hiss absent at {word}/{edge}/{i} {hz:.0} Hz"
                    ));
                }
            } else {
                let band = |freq: f64| {
                    let mut v = (0., 0.);
                    for (k, p) in pcm.iter().enumerate() {
                        let (s, c) = (std::f64::consts::TAU * freq * k as f64 / rate).sin_cos();
                        v.0 += f64::from(p[ch]) * s;
                        v.1 += f64::from(p[ch]) * c;
                    }
                    v.0.hypot(v.1) / pcm.len() as f64
                };
                let (want, other) = if id == 0 { (125., 750.) } else { (750., 125.) };
                if band(want) < 100. || band(want) < 1.5 * band(other) {
                    return Err(format!("Japanese voiced unit differs at {word}/{edge}/{i}"));
                }
            }
        }
        elapsed += u32::from(ticks);
    }
    let mut last_ms = 0.;
    for ch in 0..2 {
        let section = &audio.samples[base..];
        let first = section
            .iter()
            .position(|p| p[ch].unsigned_abs() > 32)
            .ok_or("Japanese onset missing")?;
        let last = section
            .iter()
            .rposition(|p| p[ch].unsigned_abs() > 32)
            .ok_or("Japanese ending missing")?;
        last_ms = (last - first) as f64 * 1000. / rate;
        if (last_ms - f64::from(sum) * 1000. / 64.).abs() > 9. {
            return Err(format!(
                "Japanese mixed duration {last_ms:.1} vs {sum} ticks, {word}/{edge}"
            ));
        }
    }
    Ok(last_ms)
}

pub(crate) fn listen(repo: &Path, args: &[String], table: &[u8; 8]) -> Result<String, String> {
    let data = bank(table)?;
    let rom = image(repo, &data)?;
    let core = flag_path(args, "--core");
    let wav = flag_path(args, "--capture");
    let png = flag_path(args, "--screenshot");
    if core.is_none() && (wav.is_some() || png.is_some()) {
        return Err("audio/video captures require --core".into());
    }
    if let Some(path) = flag_path(args, "--out") {
        if path.extension().and_then(|e| e.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        rombuild::publish_file(&path, &rom, args.iter().any(|s| s == "--force"))?;
    }
    let mut report = format!(
        "Japanese timing LoROM {}, {} bytes uploaded",
        sfc::sha256_hex(&rom),
        data.len()
    );
    if let Some(core) = core {
        let mut spans = Vec::new();
        for word in 0..3 {
            for edge in [false, true] {
                spans.push(verify(&core, &rom, word, edge, table)?);
            }
        }
        let (_, cancel) = emu::drive_audio_views(
            &core,
            &rom,
            110,
            |f| match f {
                60..=62 => X,
                64..=66 => B,
                _ => 0,
            },
            &[72],
        )?;
        portrait::verify(&cancel.views[0].1, 3)?;
        sound::verify_windows(&cancel, &[(71, 106, 0)])?;
        if png.is_some() || wav.is_some() {
            let (_, comparison) = emu::drive_audio_views(
                &core,
                &rom,
                200,
                |f| match f {
                    30..=32 => RIGHT,
                    60..=62 => A,
                    130..=132 => X,
                    _ => 0,
                },
                &[182],
            )?;
            if let Some(path) = png {
                let frame = portrait::verify(&comparison.views[0].1, 3)?;
                verify_reading(&frame, 1, &[1, 2])?;
                scene_tiles::verify_caption(&frame, 26, "READY")?;
                scene_tiles::publish_capture(&frame, &path)?;
            }
            if let Some(path) = wav {
                sound::publish_wav(&comparison, &path)?;
            }
        }
        report.push_str(&format!(". Six selected readings/policies matched native IDs and durations, stereo sound windows, printed selections and stop. Mixed active spans ms {spans:.1?}"));
    }
    Ok(report)
}
