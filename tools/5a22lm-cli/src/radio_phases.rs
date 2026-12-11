//! Observe the unmodified stock receiver once per emulated video field.
use crate::{emu, midnight};
use std::{fmt::Write, path::Path};

#[derive(Default)]
struct Phases {
    request: Option<u32>,
    restored: Option<u32>,
    ends: Vec<u32>,
}

impl Phases {
    fn observe(&mut self, frame: u32, ram: &[u8], restored_pos: usize) -> Result<(), String> {
        let word = |at| {
            ram.get(at..at + 2)
                .and_then(|bytes| <[u8; 2]>::try_from(bytes).ok())
                .map(u16::from_le_bytes)
                .ok_or("missing live receiver WRAM")
        };
        if self.request.is_none() && word(0x3304)? == 1 {
            self.request = Some(frame);
        }
        if self.request.is_none() {
            return Ok(());
        }
        if self.restored.is_none() {
            if word(0x300)? != 2 || usize::from(word(0x1f46)?) != restored_pos {
                return Ok(());
            }
            self.restored = Some(frame);
        }
        let completed = usize::from(word(4)?);
        if completed == self.ends.len() + 1 {
            self.ends.push(frame);
        } else if completed != self.ends.len() {
            return Err(format!(
                "lost a receiver stage at field {frame}, counter {completed}"
            ));
        }
        Ok(())
    }
}

pub(super) fn capture(
    core: &Path,
    rom: &[u8],
    restored_pos: usize,
    language: midnight::Language,
) -> Result<(emu::EmuRun, String), String> {
    let (listening, pcm) = emu::drive_audio(core, rom, 240, midnight::listen_buttons)?;
    let cue = crate::sound::verify_windows(&pcm, &[(30, 45, 0), (95, 125, 500), (210, 240, 0)])?;
    if listening.wram.get(0x3304) != Some(&1) {
        return Err("receiver left the waiting screen during the audio probe".into());
    }
    let early = emu::drive_pad(core, rom, None, 125, midnight::listen_buttons)?;
    let early_ram = early.wram_prefix(0x3311)?;
    let frame = emu::crop_black(early.frame.as_ref().ok_or("missing live UI")?);
    let tick = early_ram[0x3310];
    if tick >= 128 {
        return Err("invalid 128-field lighthouse phase".into());
    }
    language.check(&frame, 19, "RECEIVING  B SKIP")?;
    midnight::verify_beam(&frame, tick)?;
    let miss = 125 + (160 - u32::from(tick)) % 128;
    let flashes = [miss, miss + 32, miss + 96, miss + 160, miss + 224];
    let mut phases = Phases::default();
    let run = emu::drive_observed(
        core,
        rom,
        |f| {
            midnight::listen_buttons(f)
                | (u16::from(flashes.iter().any(|&t| (t..t + 8).contains(&f))) << 1)
        },
        &mut |frame, ram| phases.observe(frame, ram, restored_pos),
    )?;
    if phases.ends.len() != 48 || run.wram.get(0x33c6) != Some(&8) {
        return Err("incomplete eight-token layer or flash trace".into());
    }
    let request = phases.request.ok_or("missing receiver request")?;
    let mut previous = phases.restored.ok_or("missing restored prefix")?;
    let mut receipt = format!(
        "request field {request}, restored-prefix field {previous}, done field {}; stereo cue {cue}.",
        run.frames
    );
    for (position, stages) in phases.ends.as_chunks::<6>().0.iter().enumerate() {
        let durations: Vec<_> = stages
            .iter()
            .map(|&end| {
                let elapsed = end - previous;
                previous = end;
                elapsed
            })
            .collect();
        writeln!(receipt).unwrap();
        write!(
            receipt,
            "Position {}: {durations:?} fields (five layers, classifier).",
            restored_pos + position
        )
        .unwrap();
    }
    Ok((run, receipt))
}

#[cfg(test)]
mod tests {
    use super::Phases;

    #[test]
    fn ignore_cold_memory_and_reject_skipped_or_regressing_stages() {
        let mut phases = Phases::default();
        assert!(phases.observe(1, &[], 5).is_err());
        let mut ram = vec![0x55; 128 * 1024];
        phases.observe(1, &ram, 5).unwrap();
        assert!(phases.request.is_none());
        ram[0x3304..0x3306].copy_from_slice(&1u16.to_le_bytes());
        phases.observe(56, &ram, 5).unwrap();
        assert_eq!(phases.request, Some(56));
        assert!(phases.restored.is_none());
        ram[0x300..0x302].copy_from_slice(&2u16.to_le_bytes());
        ram[0x1f46..0x1f48].copy_from_slice(&5u16.to_le_bytes());
        ram[4..6].fill(0);
        phases.observe(57, &ram, 5).unwrap();
        assert_eq!(phases.restored, Some(57));
        ram[4] = 2;
        assert!(phases.observe(60, &ram, 5).is_err());
        ram[4] = 1;
        phases.observe(61, &ram, 5).unwrap();
        phases.observe(62, &ram, 5).unwrap();
        assert_eq!(phases.ends, [61]);
        ram[4] = 0;
        assert!(phases.observe(63, &ram, 5).is_err());
    }
}
