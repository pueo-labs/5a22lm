//! Original SPC700 source and BRR packer. The assembler accepts just the
//! documented native forms used by the audio driver, with no imported code.
use std::{collections::BTreeMap, path::Path};
fn byte(s: &str) -> Result<u8, String> {
    s.strip_prefix('$')
        .and_then(|h| u8::from_str_radix(h, 16).ok())
        .ok_or_else(|| format!("expected a hexadecimal byte: {s}"))
}

pub(crate) fn assemble(text: &str) -> Result<Vec<u8>, String> {
    let mut code = Vec::new();
    let mut labels = BTreeMap::new();
    let mut branches = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.split(';').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(label) = line.strip_suffix(':') {
            if label.is_empty()
                || !label.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
                || labels.insert(label, code.len()).is_some()
            {
                return Err(format!(
                    "invalid or repeated SPC label on line {}",
                    index + 1
                ));
            }
            continue;
        }
        let (op, operands) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let operands = operands.trim();
        match (op, operands.split_once(',')) {
            ("ret", None) if operands.is_empty() => code.push(0x6f),
            ("call", None) => {
                let address = operands
                    .strip_prefix('$')
                    .filter(|s| s.len() == 4)
                    .and_then(|s| u16::from_str_radix(s, 16).ok())
                    .ok_or("invalid SPC CALL address")?;
                code.push(0x3f);
                code.extend(address.to_le_bytes());
            }
            ("clrp", None) if operands.is_empty() => code.push(0x20),
            ("setc", None) if operands.is_empty() => code.push(0x80),
            ("sbc", Some(("a", dp))) => code.extend([0xa4, byte(dp)?]),
            ("inc", None) => code.extend([0xab, byte(operands)?]),
            ("mov", Some(("x", dp))) => code.extend([0xf8, byte(dp)?]),
            ("mov", Some(("a", indexed))) if indexed.ends_with("+x") => {
                let address = indexed
                    .strip_suffix("+x")
                    .and_then(|s| s.strip_prefix('$'))
                    .and_then(|s| u16::from_str_radix(s, 16).ok())
                    .ok_or_else(|| format!("invalid SPC indexed address: {indexed}"))?;
                code.push(0xf5);
                code.extend(address.to_le_bytes());
            }
            ("mov", Some(("a", dp))) => code.extend([0xe4, byte(dp)?]),
            ("mov", Some((dp, "a"))) => code.extend([0xc4, byte(dp)?]),
            ("mov", Some((dp, imm))) if imm.starts_with('#') => {
                code.extend([0x8f, byte(&imm[1..])?, byte(dp)?])
            }
            ("cmp", Some(("a", imm))) if imm.starts_with('#') => {
                code.extend([0x68, byte(&imm[1..])?])
            }
            ("cmp", Some(("a", dp))) => code.extend([0x64, byte(dp)?]),
            ("beq" | "bcc" | "bra", None) => {
                code.push(match op {
                    "beq" => 0xf0,
                    "bcc" => 0x90,
                    _ => 0x2f,
                });
                branches.push((code.len(), operands));
                code.push(0);
            }
            _ => {
                return Err(format!(
                    "unsupported SPC instruction on line {}: {line}",
                    index + 1
                ));
            }
        }
        if code.len() > 256 {
            return Err("station driver overlaps the sample directory at $0300".into());
        }
    }
    if code.is_empty() {
        return Err("empty SPC program".into());
    }
    for (place, target) in branches {
        let destination = *labels
            .get(target)
            .ok_or_else(|| format!("undefined SPC label {target}"))?;
        code[place] = i8::try_from(destination as i32 - place as i32 - 1)
            .map_err(|_| format!("SPC branch to {target} exceeds signed byte"))?
            as u8;
    }
    Ok(code)
}

const MARKER: &[u8] = b"TOKENS4SNES-AUDIO\0";
pub(crate) fn install(repo: &Path, rom: &mut [u8]) -> Result<(), String> {
    let raw = crate::sfc::read_capped(&repo.join("src/audio/station.spcasm"), 16384)?;
    let driver = assemble(std::str::from_utf8(&raw).map_err(|e| e.to_string())?)?;
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing sound image")?
        + MARKER.len();
    let apu = rom.get_mut(at..at + 281).ok_or("truncated sound image")?;
    apu[..driver.len()].copy_from_slice(&driver);
    apu[256..260].copy_from_slice(&[0x10, 0x03, 0x10, 0x03]);
    // Sixteen signed four-bit amplitudes, one original looping waveform.
    apu[272..281].copy_from_slice(&[0xb3, 0x03, 0x56, 0x76, 0x53, 0x0d, 0xba, 0x9a, 0xbd]);
    Ok(())
}

pub(crate) fn image(repo: &Path) -> Result<Vec<u8>, String> {
    let mut rom = crate::rombuild::diagnostic(repo, "bench_sound.s", &[], MARKER)?;
    install(repo, &mut rom)?;
    crate::sfc::fix_lorom_checksum(&mut rom)?;
    crate::sfc::preflight(&rom)?;
    Ok(rom)
}

fn cue_buttons(frame: u32) -> u16 {
    match frame {
        30..=34 => 1 << 8,
        80..=84 => 1 << 9,
        130..=134 => 1,
        _ => 0,
    }
}
pub(crate) fn check(repo: &Path, core: &Path) -> Result<String, String> {
    check_capture(repo, core, None)
}

pub(crate) fn check_capture(
    repo: &Path,
    core: &Path,
    capture: Option<&Path>,
) -> Result<String, String> {
    let rom = image(repo)?;
    let (run, audio) = crate::emu::drive_audio(core, &rom, 180, cue_buttons)?;
    if run.wram.get(0x14..0x18) != Some(&[0xa5, 29, 29, 0]) {
        return Err(format!(
            "audio boot/event acknowledgement differs: {:?}",
            run.wram.get(0x14..0x18)
        ));
    }
    let stats = verify_windows(
        &audio,
        &[(10, 25, 0), (45, 75, 500), (95, 125, 750), (150, 175, 0)],
    )?;
    if let Some(path) = capture {
        publish_wav(&audio, path)?;
    }
    Ok(format!(
        "Station cue {}: 281 ARAM bytes, three acknowledged pad events, stereo peak/positive crossings by frame interval: {}",
        crate::sfc::sha256_hex(&rom),
        stats
    ))
}

pub(crate) fn publish_wav(audio: &crate::emu::AudioTrace, path: &Path) -> Result<(), String> {
    if path.extension().and_then(|s| s.to_str()) != Some("wav") {
        return Err("sound capture requires a .wav destination".into());
    }
    let data_len = u32::try_from(audio.samples.len() * 4).map_err(|_| "PCM exceeds WAV size")?;
    let rate = audio.sample_rate.round() as u32;
    let mut wav = Vec::with_capacity(44 + data_len as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data_len).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 4).to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data_len.to_le_bytes());
    for pair in &audio.samples {
        for sample in pair {
            wav.extend(sample.to_le_bytes());
        }
    }
    crate::rombuild::publish_file(path, &wav, false)
}

pub(crate) fn verify_windows(
    audio: &crate::emu::AudioTrace,
    windows: &[(usize, usize, i32)],
) -> Result<String, String> {
    let mut stats = Vec::new();
    for (from, to, frequency) in windows.iter().copied() {
        let pcm = audio
            .samples
            .get(audio.ends[from - 1]..audio.ends[to - 1])
            .filter(|s| !s.is_empty())
            .ok_or("missing emulator PCM")?;
        let mut channel_stats = Vec::new();
        for channel in 0..2 {
            let peak = pcm.iter().map(|p| p[channel].unsigned_abs()).max().unwrap();
            let crosses = pcm
                .windows(2)
                .filter(|p| p[0][channel] <= 0 && p[1][channel] > 0)
                .count();
            let hz = crosses as f64 * audio.sample_rate / pcm.len() as f64;
            if (frequency == 0 && peak > 32)
                || (frequency > 0 && (peak < 512 || (hz - f64::from(frequency)).abs() > 30.0))
            {
                return Err(format!(
                    "frames {from}..{to} channel {channel}: peak {peak}, crossings {crosses}, about {hz:.1} Hz, expected {frequency}"
                ));
            }
            channel_stats.push(format!("{peak}/{crosses}"));
        }
        stats.push(format!("{from}..{to} {}", channel_stats.join(",")));
    }
    Ok(stats.join(" / "))
}

pub(crate) fn build(repo: &Path, args: &[String]) -> Result<String, String> {
    let out =
        crate::flag_path(args, "--out").unwrap_or_else(|| repo.join("build/station-sound.sfc"));
    if out.extension().and_then(|ext| ext.to_str()) != Some("sfc") {
        return Err("expected .sfc output".into());
    }
    let rom = image(repo)?;
    if !args.iter().any(|s| s == "--dry-run") {
        crate::rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
    }
    Ok(format!(
        "{}: station sound {}",
        out.display(),
        crate::sfc::sha256_hex(&rom)
    ))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_branches_and_immediate_byte_order() {
        assert_eq!(
            assemble("again:\nmov $f2,#$5d\nbra again").unwrap(),
            [0x8f, 0x5d, 0xf2, 0x2f, 0xfb]
        );
        for src in [
            "bra missing",
            ".incbin \"driver.bin\"",
            "lda #$00",
            "mov $f3,#$100",
            "foo:\nfoo:\nclrp",
        ] {
            assert!(assemble(src).is_err());
        }
    }
}
