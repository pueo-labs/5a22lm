//! A timing comparison restricted to contexts the Japanese cartridge speaks.
use super::{Path, TICK, flag_path, median, visit};
use crate::voice::timing;
use sha2::{Digest, Sha256};

fn context(phone: &str, next: &str) -> Option<usize> {
    match (phone, next) {
        ("m", "a") => Some(0),
        ("a", "m" | "s") => Some(1),
        ("s", "a") => Some(2),
        ("a", "sil" | "pau") => Some(3),
        _ => None,
    }
}

fn fit(path: &Path) -> Result<([u8; 8], String), String> {
    let mut hist = [[0u32; 256]; 4];
    let mut train = Sha256::new();
    visit(path, true, |name, next, duration| {
        if let Some(id) = context(name, next) {
            let tick =
                ((u64::from(duration) + u64::from(TICK) / 2) / u64::from(TICK)).clamp(1, 255);
            hist[id][tick as usize] += 1;
            train.update([id as u8]);
            train.update(duration.to_le_bytes());
        }
        Ok(())
    })?;
    let ntrain = hist.map(|row| row.iter().sum::<u32>());
    let all = std::array::from_fn(|i| hist.iter().map(|r| r[i]).sum());
    let constant = median(&all).ok_or("no Japanese target phones")?;
    let a = median(&std::array::from_fn(|i| hist[1][i] + hist[3][i]))
        .ok_or("missing a training phones")?;
    let mut edge = [0; 4];
    for (dest, row) in edge.iter_mut().zip(&hist) {
        *dest = median(row).ok_or("every playable Japanese context needs training examples")?;
    }
    let phone = [edge[0], a, edge[2], a];
    let mut table = [0; 8];
    table[..4].copy_from_slice(&phone);
    table[4..].copy_from_slice(&edge);
    let mut ntest = [0u32; 4];
    let mut errors = [0u64; 4];
    let mut held = Sha256::new();
    visit(path, false, |name, next, duration| {
        if let Some(id) = context(name, next) {
            ntest[id] += 1;
            held.update([id as u8]);
            held.update(duration.to_le_bytes());
            // A fixed, unfitted 1.5x rule provides a phrase-aware baseline.
            let authored = if id == 3 {
                (u32::from(phone[id]) * 3).div_ceil(2).min(255) as u8
            } else {
                phone[id]
            };
            for (err, tick) in errors
                .iter_mut()
                .zip([constant, phone[id], authored, edge[id]])
            {
                *err += u64::from(duration.abs_diff(u32::from(tick) * TICK));
            }
        }
        Ok(())
    })?;
    if ntest.contains(&0) {
        return Err("every playable Japanese context needs held-out examples".into());
    }
    let total = ntest.iter().sum::<u32>();
    let e = errors.map(|n| n as f64 / (f64::from(total) * 10000.));
    Ok((
        table,
        format!(
            "4000 training / 1000 held-out utterances, target phone counts {ntrain:?} / {ntest:?} (m+a, internal a, s+a, final a); timing MAE ms on {total} held-out events: constant {:.3}, per-phone {:.3}, per-phone with fixed 1.5x final vowel {:.3}, fitted edge {:.3}. Event SHA256 train {} / held out {}",
            e[0],
            e[1],
            e[2],
            e[3],
            crate::sfc::format_sha256(&train.finalize().into()),
            crate::sfc::format_sha256(&held.finalize().into())
        ),
    ))
}

pub(super) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let fixture = args.iter().any(|a| a == "--fixture");
    let path = flag_path(args, "--labels");
    let (table, evidence) = match (fixture, path) {
        (true, None) => (
            [4, 5, 6, 5, 4, 3, 6, 9],
            "Synthetic durations for emulator regression".into(),
        ),
        (false, Some(p)) => fit(&p)?,
        _ => return Err("choose --labels <BASIC5000 directory> or --fixture for listening".into()),
    };
    let report = timing::listen(repo, args, &table)?;
    Ok(format!(
        "{evidence}. Native 64 Hz tick rows {table:?}. {report}"
    ))
}
