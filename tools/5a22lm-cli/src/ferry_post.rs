//! Ferry Post: one filed route, one corrected destination and one receipt.
use super::*;
#[path = "ferry_art.rs"]
mod art;
#[path = "ferry_long.rs"]
mod long_route;
const MARK: &[u8] = b"FERRY-POST-ASSETS\0";

fn lettering(text: &str) -> Vec<u8> {
    text.bytes()
        .map(|ch| {
            if ch.is_ascii_alphabetic() {
                ch.to_ascii_uppercase()
            } else {
                b' '
            }
        })
        .collect()
}

fn install(
    repo: &Path,
    rom: &mut [u8],
    tok: &crate::ref_model::Tokenizer,
    long: bool,
) -> Result<(), String> {
    let (mut data, tiles) = art::build();
    data.extend(&tiles);
    let mut strings = Vec::new();
    let offsets: Vec<_> = (0..512)
        .map(|id| {
            let off = strings.len();
            if id != 1 && id != 2 {
                strings.extend(lettering(&tok.decode(0, id)));
            }
            strings.push(0);
            off
        })
        .collect();
    let pattern = format!("TILE_BYTES={}", tiles.len());
    let text = format!("PIECE_BYTES={}", strings.len());
    let mut flags = vec![pattern.as_str(), text.as_str()];
    if long {
        flags.push("FERRY_LONG");
    }
    let mut bank = crate::rombuild::diagnostic(repo, "examples/ferry_post/desk.s", &flags, MARK)?;
    let start = bank
        .windows(MARK.len())
        .position(|v| v == MARK)
        .ok_or("missing ferry artwork")?
        + MARK.len();
    let base = 0x8000 + start + data.len() + 1024;
    for off in offsets {
        data.extend(
            u16::try_from(base + off)
                .map_err(|_| "ferry word crosses bank")?
                .to_le_bytes(),
        );
    }
    data.extend(strings);
    bank.get_mut(start..start + data.len())
        .ok_or("ferry artwork crosses bank")?
        .copy_from_slice(&data);
    let dst = &mut rom[15 * 32768..16 * 32768];
    if dst.iter().any(|&b| b != 0xff) {
        return Err("ferry desk overlaps model".into());
    }
    dst.copy_from_slice(&bank);
    rom[0x7fc0..0x7fd5].copy_from_slice(b"FERRY POST           ");
    sfc::fix_lorom_checksum(rom)?;
    Ok(())
}

pub(crate) fn run(repo: &Path, args: &[String], check: bool) -> Result<String, String> {
    let scratch = Scratch::new("ferry-post")?;
    let receipt = convert::convert_stock(
        &repo.join("models/stories260K.bin"),
        &repo.join("models/tok512.bin"),
        scratch.path(),
        false,
        false,
    )?;
    let tok = crate::ref_model::Tokenizer::load(&scratch.path().join("tokenizer.bin"))?;
    let prompt = tok.encode("A", true, false);
    let long = args.iter().any(|a| a == "--long-reply");
    let mode = if long {
        super::saved_replay::Mode::FerryLong
    } else {
        super::saved_replay::Mode::Ferry
    };
    let version = if long { "4/20-choice" } else { "4/6" };
    let identity = sfc::sha256_bytes(
        format!(
            "ferry-post/1;Q9-top2-T16;west-east;A;{version};{};{}",
            receipt.model_sha256, receipt.tok_sha256
        )
        .as_bytes(),
    );
    let pack = layout::from_tables(scratch.path())?;
    let mut rom =
        super::saved_replay::image(repo, scratch.path(), &pack, &tok, &prompt, mode, &identity)?;
    install(repo, &mut rom, &tok, long)?;
    pack.verify_cartridge(&rom, true)?;
    if !check {
        let out = flag_path(args, "--out").unwrap_or_else(|| {
            repo.join(if long {
                "build/ferry-long.sfc"
            } else {
                "build/ferry-post.sfc"
            })
        });
        if out.extension().and_then(|v| v.to_str()) != Some("sfc") {
            return Err("Ferry Post needs a .sfc output".into());
        }
        crate::rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
        return Ok(format!(
            "Ferry Post, stock 512 KiB, 2 KiB SRAM, ROM {}: {}",
            sfc::sha256_hex(&rom),
            out.display()
        ));
    }
    let core = flag_path(args, "--core").ok_or("ferry-check needs --core")?;
    if long {
        return long_route::check(&core, &rom, scratch.path(), &prompt, &tok, args);
    }
    let mut model = IntTransformer::load(scratch.path())?;
    let mut ids = Vec::new();
    let mut inputs = Vec::new();
    let mut state = 0xace1;
    let mut next = 1;
    for pos in 0..6 {
        let id = prompt.get(pos).copied().unwrap_or(next);
        inputs.push(id);
        let logits = model.forward(id, pos);
        if pos + 1 >= prompt.len() {
            (next, state) = model.sample_next(&logits, 2, 16, state, &[], false);
            ids.push(next);
        }
    }
    let expected_line: String = ids
        .iter()
        .map(|&id| String::from_utf8(lettering(&tok.decode(0, id))).unwrap())
        .collect();
    let expected_line = expected_line.chars().take(28).collect::<String>();
    let cache = model.pack_prefix_kv(6)?;
    let erased = vec![0xff; 2048];
    let mut battery = erased.clone();
    let page =
        |r: &emu::EmuRun, index: u8, lines: &[(usize, &str)]| -> Result<emu::RgbImage, String> {
            if r.wram.get(0x3740) != Some(&index) {
                return Err(format!(
                    "expected ferry page {index}, got {:?} at field {}",
                    r.wram.get(0x3740),
                    r.frames
                ));
            }
            let frame = emu::crop_black(r.frame.as_ref().ok_or("missing harbor frame")?);
            for &(row, line) in lines {
                crate::scene_tiles::verify_caption(&frame, row, line)?;
            }
            Ok(frame)
        };
    let initial = emu::drive_battery(&core, &rom, 20, |_| 0, &mut battery)?;
    page(
        &initial,
        1,
        &[(14, "FERRY POST"), (16, "WEST PIER MAIL BAG")],
    )?;
    if battery != erased {
        return Err("viewing new route changed SRAM".into());
    }
    let collect = |f: u32| {
        if f < 2250 && (10..16).contains(&(f % 40)) {
            1 << 8
        } else {
            0
        }
    };
    let filed = emu::drive_battery(&core, &rom, 2250, collect, &mut battery)?;
    page(
        &filed,
        4,
        &[
            (14, "ROUTE CARD FILED"),
            (16, "CURRENT PIER   EAST"),
            (18, "SAFE TO POWER OFF"),
        ],
    )?;
    let word = |bytes: &[u8], off: usize| u16::from_le_bytes([bytes[off], bytes[off + 1]]);
    if word(&battery, 48) != 0x102
        || word(&battery, 50) != !0x102
        || word(&battery, 52) != 0
        || (0..5).any(|i| word(&battery, 34 + 2 * i) as usize != inputs[i])
        || battery[56..] != erased[56..]
    {
        return Err("filed ferry card differs".into());
    }
    let saved = battery.clone();
    let backed = emu::drive_battery(
        &core,
        &rom,
        25,
        |f| if (8..15).contains(&f) { 1 } else { 0 },
        &mut battery,
    )?;
    page(&backed, 10, &[(14, "CARD LEFT ON FILE")])?;
    if battery != saved {
        return Err("back changed the ferry filing".into());
    }
    let resume = |f: u32| if (12..18).contains(&f) { 1 << 3 } else { 0 };
    let interrupted = emu::drive_battery(
        &core,
        &rom,
        700,
        |f| {
            if (640..660).contains(&f) {
                1
            } else {
                resume(f)
            }
        },
        &mut battery,
    )?;
    page(
        &interrupted,
        5,
        &[
            (14, "FERRY POST"),
            (16, "SEALED ROUTE CARD   EAST"),
            (18, "START   RESUME MAIL RUN"),
        ],
    )?;
    if battery != saved {
        return Err("inference cancel changed the filing".into());
    }
    let check_dock = |r: &emu::EmuRun| -> Result<emu::RgbImage, String> {
        let w = r.wram_prefix(0x1d000)?;
        verify_cached_positions(w, &cache, 6)?;
        if word(w, 0x33e6) != state
            || ids
                .iter()
                .enumerate()
                .any(|(i, &id)| word(w, 0x1f54 + 2 * i) as usize != id)
        {
            return Err("ferry radio continuation differs".into());
        }
        page(
            r,
            7,
            &[
                (14, "CHOOSE YOUR PIER"),
                (16, "A   EAST      X   WEST"),
                (22, &expected_line),
            ],
        )
    };
    let dock = emu::drive_battery(&core, &rom, 3275, resume, &mut battery)?;
    let visible = check_dock(&dock)?;
    if battery != saved {
        return Err("arrival filed a delivery without confirmation".into());
    }
    let mut original = erased;
    let live = emu::drive_battery(
        &core,
        &rom,
        3575,
        |f| {
            if (2260..2268).contains(&f) {
                1 << 3
            } else {
                collect(f)
            }
        },
        &mut original,
    )?;
    if check_dock(&live)?.rgb != visible.rgb || original != saved {
        return Err("uninterrupted and restored dock differ".into());
    }
    let west = |f| {
        if (3280..3287).contains(&f) {
            1 << 9
        } else {
            resume(f)
        }
    };
    let rejected = emu::drive_battery(&core, &rom, 3300, west, &mut battery)?;
    page(
        &rejected,
        8,
        &[
            (14, "WEST PIER IS CLOSED"),
            (16, "THE MAIL BAG STAYS ABOARD"),
        ],
    )?;
    if word(&rejected.wram, 0x3742) != 1 || battery != saved {
        return Err("revoked pier changed the route".into());
    }
    let complete = emu::drive_battery(
        &core,
        &rom,
        3370,
        |f| {
            if (3310..3317).contains(&f) {
                1
            } else if (3330..3337).contains(&f) || (3350..3357).contains(&f) {
                1 << 8
            } else {
                west(f)
            }
        },
        &mut battery,
    )?;
    page(
        &complete,
        9,
        &[(14, "EAST PIER POST OFFICE"), (16, "MAIL DELIVERED")],
    )?;
    if word(&battery, 52) != 0xd17e
        || word(&battery, 54) != word(&battery, 46)
        || battery[..52] != saved[..52]
        || battery[56..] != saved[56..]
    {
        return Err("ferry delivery receipt differs".into());
    }
    let delivered = battery.clone();
    let reboot = emu::drive_battery(&core, &rom, 25, |_| 1 << 8, &mut battery)?;
    page(
        &reboot,
        9,
        &[(16, "MAIL DELIVERED"), (18, "RECEIPT ON FILE")],
    )?;
    if battery != delivered {
        return Err("receiver duplicated a delivery after reset".into());
    }
    let mut stale = delivered;
    stale[48..50].copy_from_slice(&0x0101u16.to_le_bytes());
    stale[50..52].copy_from_slice(&(!0x0101u16).to_le_bytes());
    let invalid = emu::drive_battery(&core, &rom, 25, |_| 0, &mut stale)?;
    page(&invalid, 1, &[(16, "WEST PIER MAIL BAG")])?;
    let first_dock =
        emu::drive_battery_until(&core, &rom, (0x3740, 7), 4000, resume, &mut saved.clone())?;
    let mut live_battery = vec![0xff; 2048];
    let first_live_dock = emu::drive_battery_until(
        &core,
        &rom,
        (0x3740, 7),
        4000,
        |f| {
            if (2260..2268).contains(&f) {
                1 << 3
            } else {
                collect(f)
            }
        },
        &mut live_battery,
    )?;
    if let Some(out) = flag_path(args, "--capture") {
        crate::scene_tiles::publish_capture(&visible, &out)?;
    }
    Ok(format!(
        "Ferry Post {} on {}, filed {:?}, radio {ids:?} = {expected_line:?}, 2040 KV bytes; dock ready at fields {} uninterrupted and {} on restart, dock pixels match, B cancels at sea, stale pier refused, East receipt survived reset",
        sfc::sha256_hex(&rom),
        core.display(),
        &inputs[..5],
        first_live_dock.frames,
        first_dock.frames
    ))
}
