//! Native closed classifier against the dense oracle on identical desk prefixes.
use super::*;
use std::fmt::Write;

const MARK: &[u8] = b"STATION-HEAD-IDS\0";

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("station-head-check needs --core")?;
    let scratch = Scratch::new("station-head")?;
    convert::convert_stock(
        &repo.join("models/stories260K.bin"),
        &repo.join("models/tok512.bin"),
        scratch.path(),
        false,
        false,
    )?;
    let pack = layout::from_tables(scratch.path())?;
    let tok = crate::ref_model::Tokenizer::load(&scratch.path().join("tokenizer.bin"))?;
    let dispatch = crate::tools::dispatch_rows(&tok)?;
    let mut model = IntTransformer::load(scratch.path())?;
    let mut report = String::new();
    // Exclude the best current action from the second fixture and check that
    // the challenger wins. An empty inventory leaves only the EOS abstention.
    for (draft, mask) in [("AS", 31usize), ("AQ", 29), ("AS", 0)] {
        let prompt = tok.encode(draft, true, false);
        model.reset_cache();
        let mut activations = Vec::new();
        let mut logits = Vec::new();
        for (pos, &id) in prompt.iter().enumerate() {
            logits = model.forward_layers(id, pos, &mut activations);
        }
        let activation_bytes: Vec<_> = activations.iter().flat_map(|v| v.to_le_bytes()).collect();
        let cache = model.pack_prefix_kv(prompt.len())?;
        let ids: Vec<_> = std::iter::once(2)
            .chain(
                dispatch
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| mask & (1 << i) != 0)
                    .map(|(_, id)| *id),
            )
            .collect();
        let expected: Vec<_> = ids.iter().map(|&id| logits[id]).collect();
        let winner = ids[expected
            .iter()
            .enumerate()
            .max_by_key(|(i, v)| (**v, std::cmp::Reverse(*i)))
            .ok_or("empty closed choices")?
            .0];
        for indexed in [false, true] {
            let rom = image(
                repo,
                scratch.path(),
                &pack,
                &prompt,
                &dispatch,
                &ids,
                indexed,
            )?;
            let mut first = None;
            let run = emu::drive_observed(&core, &rom, |_| 0, &mut |frame, ram| {
                if ram.get(0x1c10..0x1c12) == Some(&[0x43, 0x48]) {
                    first.get_or_insert(frame);
                }
                Ok(())
            })?;
            if run.wram.get(0x10) != Some(&1) {
                return Err("station head timed out".into());
            }
            if run.wram.get(0xc800..0xc800 + activation_bytes.len()) != Some(&activation_bytes) {
                return Err(format!("station {draft} layer residuals differ"));
            }
            let read = |off| u16::from_le_bytes([run.wram[off], run.wram[off + 1]]);
            verify_cached_positions(&run.wram, &cache, prompt.len())?;
            if !indexed
                && logits
                    .iter()
                    .enumerate()
                    .any(|(i, &v)| read(0x1800 + 2 * i) as i16 != v)
            {
                return Err(format!("station {draft} dense classifier differs"));
            }
            for (i, (&id, &value)) in ids.iter().zip(&expected).enumerate() {
                if read(0x3700 + 2 * i) as usize != id || read(0x3720 + 2 * i) as i16 != value {
                    return Err(format!(
                        "station {draft} row {id} differs from {value}: {}",
                        read(0x3720 + 2 * i) as i16
                    ));
                }
            }
            if read(0x1c14) as usize != winner {
                return Err("station winner differs".into());
            }
            let method = if indexed { "indexed" } else { "full" };
            let entered = first.ok_or("missing classifier marker")?;
            writeln!(
                report,
                "{draft} mask {mask:02x} {method}, IDs {ids:?}, Q9 {expected:?}, winner {winner}, {} layer words and {} KV bytes, head at {entered}, done {}, elapsed {} emulator frames; ROM {}",
                activations.len(), cache.len(), run.frames, run.frames-entered, sfc::sha256_hex(&rom)
            ).unwrap();
        }
    }
    Ok(report)
}

fn image(
    repo: &Path,
    tables: &Path,
    pack: &layout::Packed,
    prompt: &[usize],
    dispatch: &[usize; 5],
    ids: &[usize],
    indexed: bool,
) -> Result<Vec<u8>, String> {
    if ids.first() != Some(&2) || ids.iter().any(|&id| id >= 512) {
        return Err("station rows must start with abstention and fit the vocabulary".into());
    }
    let flags: &'static [&'static str] = match (ids.len(), indexed) {
        (6, false) => &["STATION_ROWS=6", "SKIP_PROMPT_LOGITS"],
        (6, true) => &["STATION_ROWS=6", "SKIP_PROMPT_LOGITS", "STATION_INDEXED"],
        (5, false) => &["STATION_ROWS=5", "SKIP_PROMPT_LOGITS"],
        (5, true) => &["STATION_ROWS=5", "SKIP_PROMPT_LOGITS", "STATION_INDEXED"],
        (1, false) => &["STATION_ROWS=1", "SKIP_PROMPT_LOGITS"],
        (1, true) => &["STATION_ROWS=1", "SKIP_PROMPT_LOGITS", "STATION_INDEXED"],
        _ => return Err("unexpected fixture inventory".into()),
    };
    let mut rom = forward_image(
        repo,
        tables,
        pack,
        true,
        dispatch,
        ForwardMode::CacheReplay {
            positions: prompt.len() as u16,
            prompt,
            flags,
        },
    )?;
    let start = rom
        .windows(MARK.len())
        .position(|b| b == MARK)
        .ok_or("missing station ID table")?
        + MARK.len();
    for (entry, &id) in rom[start..start + 2 * ids.len()]
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(ids)
    {
        *entry = (id as u16).to_le_bytes();
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    pack.verify_cartridge(&rom, true)?;
    Ok(rom)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_fixture_reads_the_original_nonadjacent_rows() {
        let repo = crate::rombuild::repo_root_from_manifest();
        let scratch = Scratch::new("station-head-test").unwrap();
        let pack = synthetic_pack(scratch.path()).unwrap();
        let dispatch = [511, 0, 7, 200, 4];
        let ids = [2, 511, 0, 7, 200, 4];
        let prompt = [1, 7];
        let mut model = IntTransformer::load(scratch.path()).unwrap();
        let (logits, _) = crate::tools::prefill(&mut model, &prompt).unwrap();
        let rom = image(&repo, scratch.path(), &pack, &prompt, &dispatch, &ids, true).unwrap();
        let state = Cpu::sequence(
            &rom,
            &RunOptions {
                fast: false,
                nmi_at: None,
                bad_nmi: false,
            },
            2,
        )
        .unwrap();
        for (slot, &id) in ids.iter().enumerate() {
            assert_eq!(
                &state.wram[0x3720 + 2 * slot..0x3722 + 2 * slot],
                &logits[id].to_le_bytes()
            );
        }
    }
}
