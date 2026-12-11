//! Three authored turns against the existing lineage four-sink, 64-recent mask.
use super::*;
use crate::ref_model::AttentionWindow;

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let core = flag_path(args, "--core").ok_or("context-ring-check needs --core")?;
    let scratch = Scratch::new("context-ring")?;
    convert::convert_stock(
        &repo.join("models/stories260K.bin"),
        &repo.join("models/tok512.bin"),
        scratch.path(),
        false,
        false,
    )?;
    let tok = crate::ref_model::Tokenizer::load(&scratch.path().join("tokenizer.bin"))?;
    let turns = [
        "Ferry Post. Take the mail bag to the west pier.",
        "\nA correction. The west pier is closed. Bring the mail bag to the east pier.",
        "\nThe ferry is at the dock. Which pier takes the bag?",
    ];
    let mut script = Vec::new();
    let mut ends = Vec::new();
    for (i, turn) in turns.iter().enumerate() {
        script.extend(
            tok.encode(turn, i == 0, false)
                .into_iter()
                .map(|v| v as u16),
        );
        ends.push(script.len() - 1);
        if i != 2 {
            script.push(0xffff);
        }
    }
    if !(70..=256).contains(&script.len()) {
        return Err(format!(
            "three-turn script length {} does not overflow the stock 4+64 window",
            script.len()
        ));
    }
    let pack = layout::from_tables(scratch.path())?;
    let mut rom = forward_image(
        repo,
        scratch.path(),
        &pack,
        true,
        &crate::tools::dispatch_rows(&tok)?,
        ForwardMode::CacheReplay {
            positions: script.len() as u16,
            prompt: &[1],
            flags: &["SINK_RING64"],
        },
    )?;
    let data = &mut rom[14 * 32768..15 * 32768];
    if data.iter().any(|&v| v != 0xff) {
        return Err("window script overlaps payload".into());
    }
    for (dst, id) in data
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(std::iter::once(script.len() as u16).chain(script.iter().copied()))
    {
        dst.copy_from_slice(&id.to_le_bytes());
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    pack.verify_cartridge(&rom, true)?;
    let mut window = IntTransformer::for_validation(
        scratch.path(),
        AttentionWindow {
            recent: 64,
            sinks: 4,
        },
    )?;
    let mut full = IntTransformer::load(scratch.path())?;
    let mut outputs = Vec::new();
    let mut logits = Vec::new();
    let mut full_logits = Vec::new();
    let mut next = 1;
    for (pos, &id) in script.iter().enumerate() {
        let input = if id == 0xffff { next } else { usize::from(id) };
        logits = window.forward(input, pos);
        full_logits = full.forward(input, pos);
        next = window.sample_next(&logits, 1, 16, 0, &[], false).0;
        outputs.push(next);
    }
    let changed = full_logits
        .iter()
        .zip(&logits)
        .filter(|(a, b)| a != b)
        .count();
    if changed == 0 {
        return Err("window/full logits did not diverge after eviction".into());
    }
    let cache = window.pack_prefix_kv(script.len())?;
    let run = emu::drive_sequence(&core, &rom, script.len() as u16, false, None)?;
    let w = run.wram_prefix(0x1ec00)?;
    let word = |i| u16::from_le_bytes([w[i], w[i + 1]]);
    for (pos, id) in outputs.iter().enumerate() {
        if usize::from(word(0x3000 + 2 * pos)) != *id {
            return Err(format!("window output differs at original position {pos}"));
        }
    }
    if logits
        .iter()
        .enumerate()
        .any(|(i, &v)| word(0x1800 + 2 * i) as i16 != v)
    {
        return Err("final ring logits differ".into());
    }
    let kept = crate::context::keep_indexes(script.len(), 4, 64);
    for pos in kept {
        let physical = if pos < 4 { pos } else { 4 + (pos - 4) % 64 };
        for (layer, base) in [0x4000, 0x8400, 0x10000, 0x14400, 0x18800]
            .into_iter()
            .enumerate()
        {
            let src = 340 * pos + 68 * layer;
            if w[base + 68 * physical..base + 68 * (physical + 1)] != cache[src..src + 68] {
                return Err(format!(
                    "ring slot {physical} differs at position {pos} layer {layer}"
                ));
            }
        }
    }
    let replies: Vec<_> = ends.iter().map(|&pos| outputs[pos]).collect();
    Ok(format!(
        "stock W64+4, turn-ending positions {ends:?}, replies {replies:?}; {} native decisions, {} overwritten slots, 23120 live KV bytes and 512 logits match, {changed} final Q9 logits differ from full attention on identical inputs; {} fields, ROM {}",
        script.len(),
        script.len() - 68,
        run.frames,
        sfc::sha256_hex(&rom)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_overflow_replaces_slot_four_and_preserves_the_sinks() {
        let repo = crate::rombuild::repo_root_from_manifest();
        let scratch = Scratch::new("ring-edge").unwrap();
        let pack = synthetic_pack(scratch.path()).unwrap();
        let mut model = IntTransformer::for_validation(
            scratch.path(),
            AttentionWindow {
                recent: 64,
                sinks: 4,
            },
        )
        .unwrap();
        for pos in 0..68 {
            model.forward((pos * 17 + 1) % 512, pos);
        }
        let prior = model.pack_prefix_kv(68).unwrap();
        let logits = model.forward(79, 68);
        let after = model.pack_prefix_kv(69).unwrap();
        let mut rom = forward_image(
            &repo,
            scratch.path(),
            &pack,
            true,
            &[0, 7, 511, 200, 4],
            ForwardMode::CacheReplay {
                positions: 69,
                prompt: &[1],
                flags: &["SINK_RING64"],
            },
        )
        .unwrap();
        // The restored cursor supplies input 79. Only this final position runs.
        rom[14 * 32768..14 * 32768 + 2].fill(0);
        sfc::fix_lorom_checksum(&mut rom).unwrap();
        let run = crate::cpu::Cpu::cache_replay(
            &rom,
            &crate::cpu::CacheReplay {
                position: 68,
                token: 79,
                crc: 0xffff,
                prior: &prior,
            },
        )
        .unwrap();
        for (layer, base) in [0x4000, 0x8400, 0x10000, 0x14400, 0x18800]
            .into_iter()
            .enumerate()
        {
            for original in (0..4).chain(5..69) {
                let slot = if original == 68 { 4 } else { original };
                let off = 340 * original + 68 * layer;
                assert_eq!(
                    run.wram[base + 68 * slot..base + 68 * (slot + 1)],
                    after[off..off + 68]
                );
            }
        }
        for (i, value) in logits.iter().enumerate() {
            assert_eq!(
                i16::from_le_bytes([run.wram[0x1800 + 2 * i], run.wram[0x1801 + 2 * i]]),
                *value
            );
        }
    }
}
