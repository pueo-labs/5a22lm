//! Guard the stock game stack from cold boot through real receiver routes.
use super::{NIGHT_PROMPT, NIGHT_TOKENS, night_image, verify_layer_trace, verify_sequence};
use crate::{convert, emu, flag_path, midnight, ref_model, scratch::Scratch, sfc};
use std::path::Path;

fn deepest(a: &[u8], b: &[u8]) -> Result<usize, String> {
    if a.len() != 256 || b.len() != 256 {
        return Err("missing stack page".into());
    }
    let first = a
        .iter()
        .zip(b)
        .position(|(&x, &y)| x != 0xa5 || y != 0x5a)
        .ok_or("no stack writes in either replay")?;
    if first == 0 || a[first..] != b[first..] {
        return Err("stack crossed its guard or the two replays wrote different bytes".into());
    }
    Ok(256 - first)
}

pub(crate) fn radio_stack(repo: &Path, args: &[String], core: &Path) -> Result<String, String> {
    let stock = night_image(repo, args)?;
    let board = if sfc::inspect(&stock)?.fastrom {
        sfc::MidnightBoard::FastLive
    } else {
        sfc::MidnightBoard::Live
    };
    let language = midnight::Language::parse(args)?;
    let tables = Scratch::new("radio-stack")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let tokenizer =
        flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &tokenizer, tables.path(), false, false)?;
    let tok = ref_model::Tokenizer::load(&tables.path().join("tokenizer.bin"))?;
    let prompt = tok.encode(NIGHT_PROMPT, true, false);
    let mut reference = ref_model::IntTransformer::load(tables.path())?;
    let mut ids = Vec::new();
    let mut residuals = Vec::new();
    let mut logits = Vec::new();
    let mut next = 1;
    for pos in 0..prompt.len() + NIGHT_TOKENS - 1 {
        logits = reference.forward_layers(
            prompt.get(pos).copied().unwrap_or(next),
            pos,
            &mut residuals,
        );
        next = reference.sample_next(&logits, 1, 16, 0, &[], false).0;
        ids.push(next);
    }
    let cache = reference.pack_prefix_kv(ids.len())?;
    let restored = prompt.len() - 1;
    if crate::flag_value(args, "--suite").as_deref() == Some("radio-prefix") {
        let cold = super::night_image_with_prefix(repo, args, true)?;
        if cold[14 * 32768..] != stock[14 * 32768..] {
            return Err("cold and DMA receivers require identical prefix and game banks".into());
        }
        let mut receipts = Vec::new();
        for (label, rom, start) in [("cold", &cold, 0), ("DMA", &stock, restored)] {
            let mut request = None;
            let mut piece = None;
            let mut word = None;
            let run =
                emu::drive_observed(core, rom, midnight::listen_buttons, &mut |frame, ram| {
                    if ram.get(0x3304) == Some(&1) {
                        request.get_or_insert(frame);
                    }
                    if request.is_some() {
                        let len = *ram.get(0x33c4).ok_or("missing receiver caption length")?;
                        if len >= 2 {
                            piece.get_or_insert(frame);
                        }
                        if len >= 6 {
                            word.get_or_insert(frame);
                        }
                    }
                    Ok(())
                })?;
            verify_sequence(&run.wram, &ids, &cache, &logits, restored, start)?;
            let crc = verify_layer_trace(&run.wram, &residuals, &ids, prompt.len(), start)?;
            let request = request.ok_or("missing tuning request")?;
            let mut visible = Vec::new();
            for (observed, caption) in [(piece, "LIVE  L"), (word, "LIVE  LOUD N")] {
                let field = observed.ok_or("missing partial receiver line")? + 2;
                let shown = emu::drive_pad(core, rom, None, field, midnight::listen_buttons)?;
                language.check(
                    &emu::crop_black(shown.frame.as_ref().ok_or("missing receiver frame")?),
                    19,
                    caption,
                )?;
                visible.push(
                    field
                        .checked_sub(request)
                        .ok_or("caption preceded request")?,
                );
            }
            receipts.push(format!("{label} T1/T2 CRC {crc:04X}, {} complete KV bytes, request field {request}, verified visible piece/word {}/{} fields after request, final field {}, ROM {}", cache.len(), visible[0],visible[1], run.frames, sfc::sha256_hex(rom)));
        }
        return Ok(receipts.join("\n"));
    }
    if crate::flag_value(args, "--suite").as_deref() == Some("radio-phases") {
        let (run, receipt) = phases::capture(core, &stock, restored, language)?;
        verify_sequence(&run.wram, &ids, &cache, &logits, restored, restored)?;
        let crc = verify_layer_trace(&run.wram, &residuals, &ids, prompt.len(), restored)?;
        return Ok(format!(
            "Stock ROM {}, T1/T2 CRC {crc:04X}, IDs {:?}. {receipt}",
            sfc::sha256_hex(&stock),
            &ids[restored..]
        ));
    }
    let bank15 = 15 * 32768;
    if stock.get(bank15..) != Some(&midnight::scene_bank(repo, Some(&tok), language)?[..]) {
        return Err("stock bank 15 differs from the linked live game".into());
    }

    let mut completed = Vec::new();
    let mut filed = Vec::new();
    let mut images = Vec::new();
    for fill in ["STACK_FILL=42405", "STACK_FILL=23130"] {
        let mut rom = stock.clone();
        let game = midnight::scene_image(repo, Some(&tok), language, &[fill])?;
        rom[bank15..].copy_from_slice(&game);
        sfc::fix_lorom_checksum(&mut rom)?;
        sfc::preflight(&rom)?;
        sfc::midnight_board(&rom, board)?;
        images.push(sfc::sha256_hex(&rom));

        let probe = emu::drive_pad(core, &rom, None, 125, midnight::listen_buttons)?;
        let tick = u32::from(*probe.wram.get(0x3310).ok_or("missing live beam phase")?);
        if tick >= 128 {
            return Err("live beam phase exceeds its 128-frame cycle".into());
        }
        let miss = 125 + (160 - tick) % 128;
        let flashes = [miss, miss + 32, miss + 96, miss + 160, miss + 224];
        let run = emu::drive_pad(core, &rom, Some((0x10, 1)), 12000, |f| {
            midnight::listen_buttons(f)
                | (u16::from(flashes.iter().any(|&t| (t..t + 8).contains(&f))) << 1)
        })?;
        verify_sequence(&run.wram, &ids, &cache, &logits, restored, restored)?;
        let crc = verify_layer_trace(&run.wram, &residuals, &ids, prompt.len(), restored)?;
        if run.wram[0x33c6] != 8 || run.wram[0x300] != 4 || run.wram[0x31a] != NIGHT_TOKENS as u8 {
            return Err(
                "radio stack route did not complete the flash challenge and eight-token job".into(),
            );
        }
        completed.push((run.frames, crc, run.wram[0x100..0x200].to_vec()));

        let mut save = vec![0xff; 32768];
        let early = emu::drive_battery(
            core,
            &rom,
            125,
            midnight::filing_buttons::<false, true, false>,
            &mut save,
        )?;
        let picture = emu::crop_black(early.frame.as_ref().ok_or("missing filing frame")?);
        language.check(&picture, 17, "RAW ENTRY KEPT")?;
        let filing_wram = early.wram_prefix(0x1546)?;
        if filing_wram[0x300] != 5
            || filing_wram[0x1540..0x1546] != [4, 0, 0, 0, 0, 0]
            || save[..8] != [0x4e, 0x4c, 1, 0, 1, 0, 2, 0]
            || save[32..].iter().any(|&b| b != 0xff)
        {
            return Err("radio stack route did not cancel and file the raw entry".into());
        }
        filed.push(filing_wram[0x100..0x200].to_vec());
    }
    let [(frame, crc, a), (other_frame, other_crc, b)] = completed.as_slice() else {
        return Err("missing stack replay".into());
    };
    if (frame, crc) != (other_frame, other_crc) {
        return Err("stack fills changed the live job".into());
    }
    let relay = deepest(a, b)?;
    let filing = deepest(&filed[0], &filed[1])?;
    Ok(format!(
        "Stock ROM {}; A5/5A guard ROMs {} / {}; T1/T2 CRC {crc:04X}, IDs {:?}, completed the eight-token flash route at frame {frame}; stack {relay} bytes down to ${:04X}. Cancel and raw filing at frame 125 used {filing} bytes down to ${:04X}.",
        sfc::sha256_hex(&stock),
        images[0],
        images[1],
        &ids[restored..],
        0x200 - relay,
        0x200 - filing
    ))
}

#[cfg(test)]
mod tests {
    use super::deepest;
    #[test]
    fn complementary_fills_expose_a_matching_pushed_byte_and_guard_overflow() {
        let mut a = [0xa5; 256];
        let mut b = [0x5a; 256];
        assert!(deepest(&a, &b).is_err());
        a[222..].fill(0xa5);
        b[222..].fill(0xa5);
        assert_eq!(deepest(&a, &b).unwrap(), 34);
        b[250] ^= 1;
        assert!(deepest(&a, &b).is_err());
        a.fill(0);
        b.fill(0);
        assert!(deepest(&a, &b).is_err());
    }
}

#[path = "radio_phases.rs"]
mod phases;
