//! Fixed-point experiment for the five legal tool phrases.
use crate::{
    flag_path,
    ref_model::{IntTransformer, Tokenizer},
    tools,
};
use std::path::Path;

const FLOOR: i32 = -14147; // round(512 * ln(1e-12))
const LIMIT: i32 = -16384;

// One log-add correction entry covers eight Q9 difference units.
pub(crate) fn table() -> Vec<i16> {
    (0..=444)
        .map(|i| (512.0 * (-f64::from(i) / 64.0).exp().ln_1p()).round() as i16)
        .collect()
}

pub(crate) fn score(logits: &[i16], id: usize, lut: &[i16]) -> i32 {
    let max = i32::from(*logits.iter().max().unwrap());
    let selected = i32::from(logits[id]) - max;
    let mut row = [0i16; 512];
    for (d, &l) in row.iter_mut().zip(logits) {
        *d = (i32::from(l) - max).max(LIMIT) as i16;
    }
    let mut n = row.len();
    while n > 1 {
        for i in 0..n / 2 {
            let (a, b) = (row[i * 2], row[i * 2 + 1]);
            let index = (usize::from(a.abs_diff(b)) + 4) / 8;
            row[i] = a.max(b) + lut.get(index).copied().unwrap_or(0);
        }
        n /= 2;
    }
    (selected - i32::from(row[0])).max(FLOOR)
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let vocab = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    let tmp = crate::scratch::Scratch::new("phrase-study")?;
    crate::convert::convert_stock(&model, &vocab, tmp.path(), false, false)?;
    let tok = Tokenizer::load(&vocab)?;
    let mut model = IntTransformer::load(tmp.path())?;
    let phrases = tools::phrase_ids(&tok);
    let lut = table();
    let core = flag_path(args, "--core");
    let bench = core
        .as_ref()
        .map(|_| crate::rombuild::diagnostic(repo, "bench_phrase.s", &[], MARKER))
        .transpose()?;
    let mut agree = 0;
    let mut tokens = 0;
    let mut max_error = 0.0_f64;
    for index in 0..tools::POINT_COUNT {
        let prompt = tok.encode(&tools::scripted_prefix(index)?, true, false);
        let (base, pos) = tools::prefill(&mut model, &prompt)?;
        let snapshot = model.snapshot_kv();
        let mut exact = Vec::new();
        let mut fixed = Vec::new();
        for ids in &phrases {
            model.restore_kv(&snapshot)?;
            let mut logits = base.clone();
            let mut sum = 0.0;
            let mut fixed_sum = 0;
            for (i, &id) in ids.iter().enumerate() {
                if index == 0
                    && fixed.is_empty()
                    && i < 2
                    && let (Some(bench), Some(core)) = (&bench, core.as_deref())
                {
                    prove(bench, Some(core), &logits, id, &lut)?;
                }
                let true_score = tools::token_logp(&logits, id)?;
                let approx = score(&logits, id, &lut);
                max_error = max_error.max((true_score - f64::from(approx) / 512.0).abs());
                sum += true_score;
                fixed_sum += approx;
                tokens += 1;
                if i + 1 < ids.len() {
                    logits = model.forward(id, pos + i);
                }
            }
            exact.push(sum / ids.len() as f64);
            fixed.push(f64::from(fixed_sum) / ids.len() as f64);
        }
        agree += usize::from(tools::best_index(&exact)? == tools::best_index(&fixed)?);
    }
    Ok(format!(
        "Stock host phrase winners {agree}/{}, {tokens} scored tokens, maximum absolute token log-likelihood error {max_error:.6} nats, {} LUT bytes.",
        tools::POINT_COUNT,
        lut.len() * 2
    ))
}

const MARKER: &[u8] = b"TOKENS4SNES-PHRASE\0";

fn prove(
    base: &[u8],
    core: Option<&Path>,
    logits: &[i16],
    id: usize,
    lut: &[i16],
) -> Result<(), String> {
    let mut rom = base.to_vec();
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing phrase data")?
        + MARKER.len();
    rom[at..at + 2].copy_from_slice(&((id * 2) as u16).to_le_bytes());
    let mut data = rom[at + 2..at + 2 + 1024 + 890]
        .as_chunks_mut::<2>()
        .0
        .iter_mut();
    for &v in logits.iter().chain(lut) {
        data.next()
            .ok_or("oversize phrase fixture")?
            .copy_from_slice(&v.to_le_bytes());
    }
    crate::sfc::fix_lorom_checksum(&mut rom)?;
    crate::sfc::preflight(&rom)?;
    let wram = match core {
        Some(c) => crate::emu::drive(c, &rom, Some((0x10, 1)), 20, false, None)?.wram,
        None => {
            crate::cpu::Cpu::run(
                &rom,
                &crate::cpu::RunOptions {
                    fast: false,
                    nmi_at: None,
                    bad_nmi: false,
                },
            )?
            .wram
        }
    };
    let got = i16::from_le_bytes([wram[0x400], wram[0x401]]);
    let expected = score(logits, id, lut);
    if i32::from(got) != expected || wram[0x10] != 1 {
        return Err(format!(
            "phrase token {id} produced {got}, expected {expected}"
        ));
    }
    if !wram[0x1800..0x1c00]
        .as_chunks::<2>()
        .0
        .iter()
        .zip(logits)
        .all(|(b, v)| *b == v.to_le_bytes())
    {
        return Err("phrase scorer changed input logits".into());
    }
    Ok(())
}

pub(crate) fn check(repo: &Path, core: Option<&Path>) -> Result<String, String> {
    let rom = crate::rombuild::diagnostic(repo, "bench_phrase.s", &[], MARKER)?;
    let lut = table();
    let mut row = [i16::MIN; 512];
    prove(&rom, core, &row, 511, &lut)?;
    row[511] = i16::MAX;
    prove(&rom, core, &row, 0, &lut)?;
    prove(&rom, core, &row, 511, &lut)?;
    for (i, v) in row.iter_mut().enumerate() {
        *v = ((i * 9749 + 737) % 16384) as i16 - 8192;
    }
    prove(&rom, core, &row, 257, &lut)?;
    Ok("Four 512-logit native phrase scores matched the integer tree and preserved every classifier logit.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uniform_extreme_and_single_dominant_scores() {
        let lut = table();
        assert!(lut.windows(2).all(|v| v[0] >= v[1]));
        assert_eq!(*lut.last().unwrap(), 0);
        for v in [i16::MIN, 0, i16::MAX] {
            let mut scores = [v; 512];
            assert_eq!(score(&scores, 511, &lut), -9 * 355);
            scores[511] = i16::MAX;
            scores[0] = i16::MIN;
            assert_eq!(score(&scores, 0, &lut), FLOOR);
            if v == i16::MIN {
                assert_eq!(score(&scores, 511, &lut), 0);
            }
        }
    }
}
