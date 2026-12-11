//! Three 8 kHz voiced units share a 125 Hz source period. The SPC700 keys
//! the same BRR directory entries in either order from its own timer.
use super::{Path, block, emu, flag_path, rombuild, sfc, sound};

const START: usize = 0x0200;
const DIRECTORY: usize = 0x0300 - START;
const LISTS: usize = DIRECTORY + 3 * 4;
const ORDERS: [u8; 10] = [0, 1, 0, 2, 0xff, 0, 2, 0, 1, 0xff];
const MARKER: &[u8] = b"TOKENS4SNES-AUDIO\0";

// One quadrant of a sine at 64 phases, scaled to 256. Integer synthesis
// gives every host the same waveforms and bank checksum.
const QUARTER: [i32; 17] = [
    0, 25, 50, 74, 98, 121, 142, 162, 181, 198, 213, 226, 237, 245, 251, 255, 256,
];

fn sine(phase: usize) -> i32 {
    let i = phase % 16;
    match (phase / 16) % 4 {
        0 => QUARTER[i],
        1 => QUARTER[16 - i],
        2 => -QUARTER[i],
        _ => -QUARTER[16 - i],
    }
}

fn bank() -> Result<Vec<u8>, String> {
    let mut data = sound::assemble(include_str!("../../../src/audio/voice_units.spcasm"))?;
    data.resize(LISTS, 0);
    data.extend(ORDERS);

    // Harmonic number and amplitude. M has a strong fundamental, AH a
    // strong sixth harmonic, and OO a strong third harmonic.
    let units: [&[(usize, i32)]; 3] = [
        &[(1, 35), (2, 12), (3, 2)],
        &[(1, 8), (5, 7), (6, 38), (9, 18), (10, 6)],
        &[(1, 12), (2, 8), (3, 38), (7, 16), (8, 6)],
    ];
    for (id, harmonics) in units.into_iter().enumerate() {
        let address = ((START + data.len()) as u16).to_le_bytes();
        let entry = DIRECTORY + id * 4;
        data[entry..entry + 4].copy_from_slice(&[address[0], address[1], address[0], address[1]]);
        for offset in (0..64).step_by(16) {
            let pcm: [i16; 16] = std::array::from_fn(|i| {
                harmonics
                    .iter()
                    .map(|(h, amp)| sine((offset + i) * h) * amp)
                    .sum::<i32>() as i16
            });
            let (mut bytes, _) = block(&pcm);
            if offset == 48 {
                bytes[0] |= 3; // END and LOOP back to the same full period.
            }
            data.extend(bytes);
        }
    }
    data.resize(data.len().next_multiple_of(16), 0);
    Ok(data)
}

fn buttons(frame: u32) -> u16 {
    match frame {
        60..=63 | 220..=223 => 1 << 8,
        140..=143 => 1 << 9,
        237..=240 => 1,
        _ => 0,
    }
}

// Check the dominant band of each unit in each channel. Absolute mixer
// gain varies between cores, so compare against the other two units' bands.
fn unit(audio: &emu::AudioTrace, from: usize, to: usize, expected: usize) -> Result<(), String> {
    let pcm = &audio.samples[audio.ends[from - 1]..audio.ends[to - 1]];
    for ch in 0..2 {
        let mut peaks = [0.0; 3];
        for (peak, hz) in peaks.iter_mut().zip([125., 750., 375.]) {
            let step = std::f64::consts::TAU * hz / audio.sample_rate;
            let (mut x, mut y) = (0., 0.);
            for (i, pair) in pcm.iter().enumerate() {
                let (sin, cos) = (i as f64 * step).sin_cos();
                x += f64::from(pair[ch]) * cos;
                y += f64::from(pair[ch]) * sin;
            }
            *peak = x.hypot(y) / pcm.len() as f64;
        }
        let best_other = peaks
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != expected)
            .map(|(_, &p)| p)
            .fold(0.0, f64::max);
        if !peaks[expected].is_finite()
            || peaks[expected] < 100.
            || peaks[expected] < 2. * best_other
        {
            return Err(format!(
                "voice frames {from}..{to} channel {ch}: expected unit {expected}, band amplitudes {peaks:?}"
            ));
        }
    }
    Ok(())
}

pub(crate) fn compose(repo: &Path, args: &[String]) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("voice-compose needs --core")?;
    let data = bank()?;
    let define = format!("APU_IMAGE_BYTES={}", data.len());
    let mut rom = rombuild::diagnostic(repo, "bench_sound.s", &[&define], MARKER)?;
    let start = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing voice upload slot")?
        + MARKER.len();
    rom[start..start + data.len()].copy_from_slice(&data);
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    let (run, audio) = emu::drive_audio(&core, &rom, 300, buttons)?;
    let epoch = (data.len() as u8).wrapping_add(1).wrapping_add(4);
    if run.wram.get(0x14..0x18) != Some(&[0xa5, epoch, epoch, 0]) {
        return Err("voice driver did not acknowledge both orders, replay and mute".into());
    }
    for (start, first, second) in [(60, 1, 2), (140, 2, 1)] {
        unit(&audio, start + 4, start + 8, 0)?;
        unit(&audio, start + 14, start + 23, first)?;
        unit(&audio, start + 31, start + 35, 0)?;
        unit(&audio, start + 40, start + 49, second)?;
    }
    unit(&audio, 233, 237, 1)?;
    sound::verify_windows(
        &audio,
        &[(40, 56, 0), (119, 135, 0), (199, 215, 0), (242, 295, 0)],
    )?;
    if let Some(path) = flag_path(args, "--capture") {
        sound::publish_wav(&audio, &path)?;
    }
    if let Some(path) = flag_path(args, "--out") {
        rombuild::publish_file(&path, &rom, false)?;
    }
    Ok(format!(
        "Three shared BRR units (108 bytes), {} bytes uploaded. Both stereo orders M-AH M-OO and M-OO M-AH, automatic key-off and interrupted replay passed. ROM {}",
        data.len(),
        sfc::sha256_hex(&rom)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_check_rejects_the_wrong_vowel_and_a_muted_channel() {
        let mut audio = emu::AudioTrace {
            sample_rate: 8000.,
            samples: (0..640).map(|i| [((sine(i * 6) * 30) as i16); 2]).collect(),
            ends: vec![0, 640],
        };
        assert!(unit(&audio, 1, 2, 1).is_ok());
        assert!(unit(&audio, 1, 2, 2).is_err());
        for frame in &mut audio.samples {
            frame[1] = 0;
        }
        assert!(unit(&audio, 1, 2, 1).is_err());
    }
}
