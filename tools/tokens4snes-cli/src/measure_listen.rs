//! Read the audio independently of the WRAM note log.
use super::emu;

const PITCHES: [f64; 6] = [0.0, 220.0, 261.63, 329.63, 98.0, 110.0];

fn bursts(audio: &emu::AudioTrace) -> Vec<(usize, usize)> {
    let gap = (audio.sample_rate * 0.035) as usize;
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, pair) in audio.samples.iter().enumerate() {
        if pair.iter().any(|s| s.unsigned_abs() > 110) {
            if let Some(last) = out.last_mut()
                && i - last.1 <= gap
            {
                last.1 = i;
            } else {
                out.push((i, i));
            }
        }
    }
    out
}
fn tone(pcm: &[[i16; 2]], hz: f64, rate: f64) -> f64 {
    let step = std::f64::consts::TAU * hz / rate;
    let mut re = 0.0;
    let mut im = 0.0;
    for (i, frame) in pcm.iter().enumerate() {
        let (sin, cos) = (step * i as f64).sin_cos();
        re += f64::from(frame[0]) * cos;
        im += f64::from(frame[0]) * sin;
    }
    re.hypot(im)
}
pub(super) fn verify(
    audio: &emu::AudioTrace,
    notes: &[u8],
    venues: &[bool],
) -> Result<Vec<(u16, u16)>, String> {
    verify_at(audio, notes, venues, 0.25)
}
pub(super) fn verify_at(
    audio: &emu::AudioTrace,
    notes: &[u8],
    venues: &[bool],
    step_seconds: f64,
) -> Result<Vec<(u16, u16)>, String> {
    let peaks = bursts(audio);
    let played: Vec<_> = notes.iter().enumerate().filter(|(_, n)| **n != 0).collect();
    if peaks.len() != played.len() * venues.len() {
        return Err(format!(
            "{} audible plucks for {} takes, expected {} each",
            peaks.len(),
            venues.len(),
            played.len()
        ));
    }
    let mut mixes = Vec::new();
    for (take, &yard) in venues.iter().enumerate() {
        let group = &peaks[take * played.len()..(take + 1) * played.len()];
        let mut mix = (0, 0);
        for (&(step, &id), &(on, off)) in played.iter().zip(group) {
            let dt = (on - group[0].0) as f64 / audio.sample_rate;
            if (dt - step as f64 * step_seconds).abs() > 0.012 {
                return Err(format!("audible step {step} at {dt:.4} s"));
            }
            let pcm = &audio.samples[on..=off];
            let selected = (1..PITCHES.len())
                .max_by(|&a, &b| {
                    tone(pcm, PITCHES[a], audio.sample_rate).total_cmp(&tone(
                        pcm,
                        PITCHES[b],
                        audio.sample_rate,
                    ))
                })
                .unwrap();
            if selected != usize::from(id) {
                return Err(format!(
                    "audible take {take} step {step} closest to {} Hz, expected {}",
                    PITCHES[selected], PITCHES[id as usize]
                ));
            }
            let left = pcm.iter().map(|p| p[0].unsigned_abs()).max().unwrap();
            let right = pcm.iter().map(|p| p[1].unsigned_abs()).max().unwrap();
            let ratio = f64::from(right) / f64::from(left.max(1));
            if !(512..32000).contains(&left)
                || right >= 32000
                || if yard {
                    !(1.35..1.58).contains(&ratio)
                } else {
                    !(0.98..1.02).contains(&ratio)
                }
            {
                return Err(format!(
                    "take {take} step {step}: stereo peaks {left}/{right}"
                ));
            }
            mix = (mix.0.max(left), mix.1.max(right));
        }
        mixes.push(mix);
    }
    let last = peaks.last().ok_or("empty music capture")?.1;
    if audio.samples.len() - last < (audio.sample_rate * 0.25) as usize {
        return Err("missing quiet tail".into());
    }
    Ok(mixes)
}
