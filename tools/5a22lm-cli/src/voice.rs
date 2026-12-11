//! Measure filter-zero native BRR units before choosing a speech inventory.
use crate::{emu, flag_path, flag_value, rombuild, sfc, sound};
use std::path::Path;

fn level(nibble: i32, shift: u8) -> i32 {
    ((nibble << shift) >> 1) * 2
}

pub(crate) fn block(samples: &[i16]) -> ([u8; 9], u64) {
    let mut best = ([0; 9], u64::MAX);
    for shift in 0..=12 {
        let mut bytes = [0; 9];
        bytes[0] = shift << 4;
        let mut error = 0;
        for (i, &sample) in samples.iter().enumerate() {
            let input = i32::from(sample);
            // The sixteen legal filter-zero levels increase monotonically.
            let step = 1 << shift;
            let lower = input.div_euclid(step).clamp(-8, 7);
            let upper = (lower + 1).min(7);
            let nibble =
                if (level(upper, shift) - input).abs() < (level(lower, shift) - input).abs() {
                    upper
                } else {
                    lower
                };
            let delta = i64::from(level(nibble, shift) - input);
            error += (delta * delta) as u64;
            bytes[1 + i / 2] |= (nibble as u8 & 15) << (4 * (1 - i % 2));
        }
        if error < best.1 {
            best = (bytes, error);
        }
    }
    best
}

pub(crate) fn study(repo: &Path, args: &[String]) -> Result<String, String> {
    let path = flag_path(args, "--pcm")
        .ok_or("voice-study needs --pcm (mono signed 16-bit little-endian)")?;
    let rate: u32 = flag_value(args, "--rate")
        .and_then(|s| s.parse().ok())
        .ok_or("voice-study needs --rate")?;
    if !matches!(rate, 8000 | 12000 | 16000) {
        return Err("choose 8000, 12000 or 16000 Hz".into());
    }
    let pcm = sfc::read_capped(&path, 1024 * 1024)?;
    if pcm.is_empty() || pcm.len() % 2 != 0 {
        return Err("expected complete nonempty mono s16le samples".into());
    }
    analyze(repo, args, rate, &pcm, false)
}

fn analyze(
    repo: &Path,
    args: &[String],
    rate: u32,
    pcm: &[u8],
    require_contour: bool,
) -> Result<String, String> {
    let mut encoded = Vec::new();
    let mut squared_error = 0u64;
    let mut signal = 0u64;
    for chunk in pcm.chunks(32) {
        let mut samples = [0; 16];
        for (slot, &pair) in samples.iter_mut().zip(chunk.as_chunks::<2>().0) {
            *slot = i16::from_le_bytes(pair);
            signal += i64::from(*slot).pow(2) as u64;
        }
        let (bytes, e) = block(&samples[..chunk.len() / 2]);
        encoded.extend(bytes);
        squared_error += e;
    }
    // Extra silent END block avoids truncating the final data block at key-off.
    encoded.extend([1, 0, 0, 0, 0, 0, 0, 0, 0]);
    let quality = if signal == 0 {
        "silent".into()
    } else if squared_error == 0 {
        "exact".into()
    } else {
        format!(
            "{:.2} dB",
            10.0 * (signal as f64 / squared_error as f64).log10()
        )
    };
    let mut result = format!(
        "{rate} Hz, {} samples, {} BRR bytes including END, pitch ${:04X}, same-rate pre-interpolation SNR {quality}, PCM {}, BRR {}",
        pcm.len() / 2,
        encoded.len(),
        rate * 4096 / 32000,
        sfc::sha256_hex(pcm),
        sfc::sha256_hex(&encoded)
    );
    let capture = flag_path(args, "--capture");
    if let Some(core) = flag_path(args, "--core") {
        if rate != 8000 || pcm.len() > 80000 {
            return Err("native control takes up to five seconds of 8 kHz PCM".into());
        }
        result.push_str(&playback(
            repo,
            &core,
            &encoded,
            pcm,
            capture.as_deref(),
            require_contour,
        )?);
    } else if capture.is_some() {
        return Err("--capture requires --core".into());
    }
    Ok(result)
}

// The regular station driver plays sample zero at one quarter of 32 kHz
// on an A edge. Change only the size and contents of its local BRR slot.
fn playback(
    repo: &Path,
    core: &Path,
    encoded: &[u8],
    pcm: &[u8],
    capture: Option<&Path>,
    require_contour: bool,
) -> Result<String, String> {
    const MARKER: &[u8] = b"TOKENS4SNES-AUDIO\0";
    let size = (272 + encoded.len()).next_multiple_of(16);
    let define = format!("APU_IMAGE_BYTES={size}");
    let mut rom = rombuild::diagnostic(repo, "bench_sound.s", &[&define], MARKER)?;
    sound::install(repo, &mut rom)?;
    let start = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing native audio slot")?
        + MARKER.len()
        + 272;
    rom[start..start + encoded.len()].copy_from_slice(encoded);
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    const PLAY: usize = 180;
    let count = pcm.len() / 2;
    let end = PLAY + (count * 61).div_ceil(8000) + 12;
    let (run, audio) = emu::drive_audio(core, &rom, (end + 12) as u32, |f| {
        if (PLAY as u32..PLAY as u32 + 4).contains(&f) {
            1 << 8
        } else {
            0
        }
    })?;
    if run.wram.get(0x14) != Some(&0xa5) || run.wram[0x17] != 1 || run.wram[0x15] != run.wram[0x16]
    {
        return Err("speech sample start was not acknowledged".into());
    }
    sound::verify_windows(&audio, &[(PLAY - 18, PLAY - 3, 0), (end, end + 8, 0)])?;
    let active = &audio.samples[audio.ends[PLAY - 1]..audio.ends[end - 1]];
    let mut peaks = [0u16; 2];
    for pair in active {
        for ch in 0..2 {
            peaks[ch] = peaks[ch].max(pair[ch].unsigned_abs());
        }
    }
    let envelope = envelope_match(pcm, &audio, PLAY);
    if require_contour && envelope.is_none_or(|r| r < 0.90) {
        return Err("synthetic voice control lost its four-part volume contour".into());
    }
    let envelope_text = envelope
        .map(|r| format!("{r:.3}"))
        .unwrap_or_else(|| "undefined for this clip".into());
    if let Some(path) = capture {
        sound::publish_wav(&audio, path)?;
    }
    Ok(format!(
        "\nNative one-shot: {size} uploaded ARAM bytes, stereo peaks {}/{}, silent before and after, 50 ms envelope correlation {envelope_text}, ROM {}",
        peaks[0],
        peaks[1],
        sfc::sha256_hex(&rom)
    ))
}

// Align RMS envelopes near the recorded controller edge. Compare energy
// variation independently of the gain applied by each emulator mixer.
fn envelope_match(pcm: &[u8], audio: &emu::AudioTrace, play: usize) -> Option<f64> {
    let mut reference: Vec<f64> = pcm
        .as_chunks::<800>()
        .0
        .iter()
        .map(|window| {
            let energy: f64 = window
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&v| f64::from(i16::from_le_bytes(v)).powi(2))
                .sum();
            (energy / 400.0).sqrt()
        })
        .collect();
    if reference.len() < 3 {
        return None;
    }
    let mean = reference.iter().sum::<f64>() / reference.len() as f64;
    for rms in &mut reference {
        *rms -= mean;
    }
    let ref_power = reference.iter().map(|v| v * v).sum::<f64>();
    let mut prefix = Vec::with_capacity(audio.samples.len() + 1);
    prefix.push(0u64);
    let mut energy = 0;
    for pair in &audio.samples {
        energy += i64::from(pair[0]).pow(2) as u64;
        prefix.push(energy);
    }
    let width = (audio.sample_rate * 0.05).round() as usize;
    let mut best: Option<f64> = None;
    for start in (audio.ends[play - 4]..audio.ends[play + 4])
        .step_by((audio.sample_rate / 1000.0).round() as usize)
    {
        if start + reference.len() * width >= prefix.len() {
            break;
        }
        let mut cross = 0.0;
        let mut sum = 0.0;
        let mut squares = 0.0;
        for (i, target) in reference.iter().enumerate() {
            let at = start + i * width;
            let rms = ((prefix[at + width] - prefix[at]) as f64 / width as f64).sqrt();
            cross += target * rms;
            sum += rms;
            squares += rms * rms;
        }
        let scale = (ref_power * (squares - sum * sum / reference.len() as f64)).sqrt();
        if scale > 0.0 {
            best = Some(best.map_or(cross / scale, |prior| prior.max(cross / scale)));
        }
    }
    best
}

pub(crate) fn native_control(repo: &Path, args: &[String]) -> Result<String, String> {
    // A synthetic four-part volume contour needs no external recording in CI.
    let mut pcm = Vec::new();
    for i in 0..8000 {
        let amp: i16 = [1600, 6200, 3200, 9000][i / 2000];
        let value = if i % 40 < 20 { amp } else { -amp };
        pcm.extend(value.to_le_bytes());
    }
    analyze(repo, args, 8000, &pcm, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packed_nibbles_decode_to_the_measured_error() {
        let samples = [-32768, 32767, -9, 0, 35, 222, -3023, 16488, -1];
        let (bytes, error) = block(&samples);
        let mut measured = 0;
        for (i, sample) in samples.into_iter().enumerate() {
            let byte = bytes[1 + i / 2];
            let signed = (if i % 2 == 0 { byte } else { byte << 4 }) as i8 >> 4;
            let recovered = ((i32::from(signed) * (1 << (bytes[0] >> 4))) & !1) as i16;
            measured += (i64::from(recovered) - i64::from(sample)).pow(2) as u64;
        }
        assert_eq!(error, measured);
        assert_eq!(block(&[0; 16]), ([0; 9], 0));
    }
}

#[path = "voice_units.rs"]
mod units;
pub(crate) use units::text::{build_text, pronounce};
pub(crate) use units::timing;
pub(crate) use units::{build, compose};
