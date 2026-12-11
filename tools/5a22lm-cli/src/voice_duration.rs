//! Fit the duration of a Japanese phone in ticks of the native 64 Hz timer.
use crate::{emu, flag_path, rombuild, sfc};
use std::{collections::BTreeMap, path::Path};

const TICK: u32 = 156250; // HTK timestamps use 100 ns units.
const MARKER: &[u8] = b"TOKENS4SNES-DURATION\0";
type Counts = [u32; 256];

fn median(hist: &Counts) -> Option<u8> {
    let total: u32 = hist.iter().sum();
    let mut seen = 0;
    hist.iter()
        .position(|n| {
            seen += n;
            seen > total.saturating_sub(1) / 2
        })
        .map(|i| i as u8)
}

#[path = "voice_listen.rs"]
mod listen;

fn visit(
    dir: &Path,
    train: bool,
    mut phone: impl FnMut(&str, &str, u32) -> Result<(), String>,
) -> Result<(), String> {
    for id in 1..=5000 {
        if train == (id % 5 == 0) {
            continue;
        }
        let path = dir.join(format!("BASIC5000_{id:04}.lab"));
        let bytes = sfc::read_capped(&path, 65536)?;
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut prev_end = 0;
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let time = |s: Option<&str>| {
                s.and_then(|v| v.parse::<u32>().ok())
                    .ok_or("invalid HTK time")
            };
            let start = time(fields.next())?;
            let end = time(fields.next())?;
            if start < prev_end || end <= start {
                return Err(format!("invalid timing in {}", path.display()));
            }
            prev_end = end;
            let context = fields
                .next()
                .and_then(|s| s.split('/').next())
                .ok_or("missing HTS context")?;
            let (name, following) = context
                .split_once('-')
                .and_then(|(_, s)| s.split_once('+'))
                .ok_or("missing phone")?;
            let next = following.split_once('=').ok_or("missing right phone")?.0;
            if name.len() > 12 || name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphabetic())
            {
                return Err("invalid phone symbol".into());
            }
            if !matches!(name, "sil" | "pau") {
                phone(name, next, end - start)?;
            }
        }
    }
    Ok(())
}

pub(crate) fn study(repo: &Path, args: &[String]) -> Result<String, String> {
    if args.iter().any(|s| s == "--listen") {
        return listen::run(repo, args);
    }
    let dir = flag_path(args, "--labels")
        .ok_or("voice-duration needs --labels <JSUT BASIC5000 lab directory>")?;
    let mut all = [0; 256];
    let mut classes: BTreeMap<String, [Counts; 2]> = BTreeMap::new();
    visit(&dir, true, |name, next, duration| {
        let end = matches!(next, "sil" | "pau");
        let ticks =
            ((u64::from(duration) + u64::from(TICK) / 2) / u64::from(TICK)).clamp(1, 255) as usize;
        all[ticks] += 1;
        classes.entry(name.into()).or_insert([[0; 256]; 2])[usize::from(end)][ticks] += 1;
        if classes.len() >= 64 {
            return Err("duration model exceeds 63 named phones".into());
        }
        Ok(())
    })?;
    let fallback = median(&all).ok_or("empty training set")?;
    let mut rows = [fallback; 128]; // Entry zero in both columns is the unknown phone.
    let mut ids = BTreeMap::new();
    let mut phone_only = [fallback; 64];
    for (i, (name, counts)) in classes.iter().enumerate() {
        let id = i + 1;
        ids.insert(name.as_str(), id);
        let combined = std::array::from_fn(|v| counts[0][v] + counts[1][v]);
        phone_only[id] = median(&combined).unwrap_or(fallback);
        for end in 0..2 {
            rows[id * 2 + end] = median(&counts[end]).unwrap_or(phone_only[id]);
        }
    }
    let mut errors = [0u64; 3];
    let mut n = 0u32;
    let mut unknown = 0u32;
    let mut probe = Vec::new();
    visit(&dir, false, |name, next, duration| {
        let end = matches!(next, "sil" | "pau");
        let id = ids.get(name).copied().unwrap_or(0);
        unknown += u32::from(id == 0);
        let key = 2 * id + usize::from(end);
        if probe.len() < 256 {
            probe.push(key as u8);
        }
        for (error, ticks) in errors.iter_mut().zip([fallback, phone_only[id], rows[key]]) {
            *error += u64::from(duration.abs_diff(u32::from(ticks) * TICK));
        }
        n += 1;
        Ok(())
    })?;
    if n == 0 {
        return Err("empty held-out set".into());
    }
    let mae = errors.map(|e| e as f64 / (n as f64 * 10000.0));
    let mut report = format!(
        "4000 train / 1000 held-out utterances, {} training phones, {n} held-out phones, {unknown} unknown, {} named classes. Mean absolute error in ms: constant {:.3}, phone {:.3}, phone and phrase edge {:.3}. 128 duration bytes SHA256 {}",
        all.iter().sum::<u32>(),
        classes.len(),
        mae[0],
        mae[1],
        mae[2],
        sfc::sha256_hex(&rows)
    );
    if let Some(core) = flag_path(args, "--core") {
        if probe.len() != 256 {
            return Err("native duration probe needs 256 held-out events".into());
        }
        let mut rom = rombuild::diagnostic(repo, "bench_voice_ticks.s", &[], MARKER)?;
        let pos = rom
            .windows(MARKER.len())
            .position(|w| w == MARKER)
            .ok_or("missing duration slot")?
            + MARKER.len();
        rom[pos..pos + 128].copy_from_slice(&rows);
        rom[pos + 128..pos + 384].copy_from_slice(&probe);
        sfc::fix_lorom_checksum(&mut rom)?;
        sfc::preflight(&rom)?;
        let run = emu::drive(&core, &rom, Some((0x10, 1)), 30, false, None)?;
        let expected: Vec<_> = probe.iter().map(|&key| rows[usize::from(key)]).collect();
        if run.wram.get(0x400..0x500) != Some(expected.as_slice()) {
            return Err("native duration sequence differs".into());
        }
        report.push_str(&format!(
            ". 256 native durations matched, ROM {}",
            sfc::sha256_hex(&rom)
        ));
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn duration_median_uses_the_lower_tie_and_empty_backoff() {
        let mut counts = [0; 256];
        assert_eq!(median(&counts), None);
        counts[1] = 1;
        counts[255] = 1;
        assert_eq!(median(&counts), Some(1));
        counts[255] += 1;
        assert_eq!(median(&counts), Some(255));
    }
}
