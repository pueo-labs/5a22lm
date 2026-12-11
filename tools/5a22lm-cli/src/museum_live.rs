//! Link the Museum in bank 15 with the same five projection banks used by
//! the stock terminal. The host supplies prompt IDs and vocabulary only.
use super::{
    ForwardMode, IntTransformer, Path, Scratch, convert, emu, flag_path, forward_image, layout, sfc,
};
use crate::ref_model::Tokenizer;
#[path = "museum_live_file.rs"]
mod file;
const PROMPTS: [&str; 2] = ["gull", "cuts"];
const WORDS: [&str; 4] = ["I", "we", "saw", "named"];
const LIVE_MARKER: &[u8] = b"MUSEUM-LIVE-PROMPTS\0";
const KERNEL_FLAGS: &[&str] = &["MUSEUM_LIVE=1", "KEYBOARD_MODEL=1"];

fn tables(repo: &Path, args: &[String]) -> Result<Scratch, String> {
    let dir = Scratch::new("museum-model")?;
    let model = flag_path(args, "--model").unwrap_or_else(|| repo.join("models/stories260K.bin"));
    let vocab = flag_path(args, "--tokenizer").unwrap_or_else(|| repo.join("models/tok512.bin"));
    convert::convert_stock(&model, &vocab, dir.path(), false, false)?;
    Ok(dir)
}

struct Words {
    prompts: [Vec<usize>; 2],
    allowed: [usize; 4],
}
impl Words {
    fn new(tok: &Tokenizer) -> Result<Self, String> {
        let prompts = PROMPTS.map(|text| tok.encode(text, true, false));
        if prompts
            .iter()
            .any(|p| p.len() > 15 || p.first() != Some(&1))
        {
            return Err("Museum prompt exceeds the short sequence budget".into());
        }
        let mut allowed = [0; 4];
        for (index, text) in WORDS.iter().enumerate() {
            let ids = tok.encode(text, false, false);
            let [id] = ids.as_slice() else {
                return Err(format!("Museum word {text:?} is not one token"));
            };
            if tok.decode(0, *id).trim() != *text {
                return Err("Museum word does not match its vocabulary piece".into());
            }
            allowed[index] = *id;
        }
        Ok(Self { prompts, allowed })
    }
    fn install(&self, game: &mut [u8]) -> Result<(), String> {
        let program = game
            .get_mut(..sfc::LOROM_HEADER)
            .ok_or("truncated Museum game")?;
        let at = program
            .windows(LIVE_MARKER.len())
            .position(|w| w == LIVE_MARKER)
            .ok_or("missing Museum prompt slot")?
            + LIVE_MARKER.len();
        let data = program
            .get_mut(at..at + 76)
            .ok_or("truncated Museum prompt slot")?;
        for (slot, ids) in data[..68]
            .as_chunks_mut::<34>()
            .0
            .iter_mut()
            .zip(&self.prompts)
        {
            for (dest, value) in slot
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .zip(std::iter::once(&ids.len()).chain(ids.iter()))
            {
                *dest = (*value as u16).to_le_bytes();
            }
        }
        for (dest, id) in data[68..]
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(self.allowed)
        {
            *dest = (id as u16).to_le_bytes();
        }
        Ok(())
    }
}

fn linked(
    repo: &Path,
    dir: &Path,
    words: &Words,
    pack: &layout::Packed,
    dispatch: &[usize; 5],
) -> Result<Vec<u8>, String> {
    linked_game(repo, dir, words, pack, dispatch, false)
}

fn linked_game(
    repo: &Path,
    dir: &Path,
    words: &Words,
    pack: &layout::Packed,
    dispatch: &[usize; 5],
    cut: bool,
) -> Result<Vec<u8>, String> {
    let mut defines = vec!["MUSEUM_GAME=1"];
    if cut {
        defines.push("LIVE_FILE_TRACE=1");
    }
    let mut game = crate::museum::image(repo, &defines)?;
    words.install(&mut game)?;
    let program = &mut game[..sfc::LOROM_HEADER];
    let at = program
        .windows(LIVE_MARKER.len())
        .position(|w| w == LIVE_MARKER)
        .ok_or("missing Museum identity slot")?
        + LIVE_MARKER.len();
    let slots = program
        .get_mut(at..at + 108)
        .ok_or("Museum identity crosses the header")?;
    // Bind the native table pack and the game's exact prompt/vocabulary mapping.
    let identity = file::identity(&pack.image, &slots[..76]);
    slots[76..].copy_from_slice(&identity);
    let mut rom = forward_image(
        repo,
        dir,
        pack,
        true,
        dispatch,
        ForwardMode::CacheReplay {
            positions: 16,
            prompt: &[1],
            flags: KERNEL_FLAGS,
        },
    )?;
    let scene = rom
        .get_mut(15 * 32768..16 * 32768)
        .ok_or("missing Museum program bank")?;
    if scene.iter().any(|&b| b != 0xff) {
        return Err("Museum overlaps a packed table".into());
    }
    scene.copy_from_slice(&game);
    // The bank-zero header owns the live board. The game assembles the
    // save descriptor from its actual battery constants in bank fifteen.
    rom[0x7f90..0x7fac].copy_from_slice(&game[0x7f90..0x7fac]);
    rom[0x7fdb] = 1;
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    sfc::BoardProfile::Museum.verify(&rom)?;
    pack.verify_cartridge(&rom, true)?;
    Ok(rom)
}

pub(crate) fn build(repo: &Path, args: &[String]) -> Result<Vec<u8>, String> {
    let dir = tables(repo, args)?;
    let tok = Tokenizer::load(&dir.path().join("tokenizer.bin"))?;
    linked(
        repo,
        dir.path(),
        &Words::new(&tok)?,
        &layout::from_tables(dir.path())?,
        &crate::tools::dispatch_rows(&tok)?,
    )
}

struct Expected {
    ids: Vec<usize>,
    scores: Vec<i16>,
    kv: Vec<u8>,
    logits: Vec<i16>,
}

fn expected(dir: &Path, prompt: &[usize], allowed: &[usize; 4]) -> Result<Expected, String> {
    let mut model = IntTransformer::load(dir)?;
    let mut logits = Vec::new();
    for (pos, &id) in prompt.iter().enumerate() {
        logits = model.forward(id, pos);
    }
    let mut ids = Vec::new();
    let mut scores = Vec::new();
    for (step, row) in allowed.as_chunks::<2>().0.iter().enumerate() {
        let values = [logits[row[0]], logits[row[1]]];
        scores.extend(values);
        let id = row[usize::from(values[1] > values[0])];
        ids.push(id);
        if step == 0 {
            logits = model.forward(id, prompt.len());
        }
    }
    Ok(Expected {
        ids,
        scores,
        kv: model.pack_prefix_kv(prompt.len() + 1)?,
        logits,
    })
}

const A: u16 = 1 << 8;
const B: u16 = 1;
const X: u16 = 1 << 9;
const Y: u16 = 1 << 1;
const LEFT: u16 = 1 << 6;
const RIGHT: u16 = 1 << 7;
fn buttons(frame: u32, keys: &[u16]) -> u16 {
    frame
        .checked_sub(16)
        .filter(|v| v % 10 < 3)
        .and_then(|v| keys.get(v as usize / 10))
        .copied()
        .unwrap_or(0)
}

pub(crate) fn check(repo: &Path, args: &[String], core: &Path) -> Result<String, String> {
    if args.iter().any(|s| s == "--turn-capture") {
        return Err("live replay captures the curator result with --capture; use the authored replay for --turn-capture".into());
    }
    let fixture = args.iter().any(|s| s == "--fixture-model");
    if fixture && args.iter().any(|s| s == "--model-on") {
        return Err("choose the pinned model or the synthetic fixture".into());
    }
    let (dir, words, pack, dispatch) = if fixture {
        let dir = Scratch::new("museum-fixture")?;
        let pack = super::synthetic_pack(dir.path())?;
        let words = Words {
            prompts: [vec![1, 31], vec![1, 400]],
            allowed: [359, 382, 394, 395],
        };
        (dir, words, pack, [0, 7, 511, 200, 4])
    } else {
        let dir = tables(repo, args)?;
        let tok = Tokenizer::load(&dir.path().join("tokenizer.bin"))?;
        let pack = layout::from_tables(dir.path())?;
        (
            dir,
            Words::new(&tok)?,
            pack,
            crate::tools::dispatch_rows(&tok)?,
        )
    };
    let rom = linked(repo, dir.path(), &words, &pack, &dispatch)?;
    let ignored = emu::drive_pad(core, &rom, None, 90, |f| buttons(f, &[A, X]))?;
    let ram = ignored.wram_prefix(0x352e)?;
    if ram[0x3526] != 4 || ram[0x3520] != 0 {
        return Err(format!(
            "uninspected-pair gate: scene {:?}, receipt {:?}",
            &ram[0x40..0x4c],
            &ram[0x3520..0x352e]
        ));
    }
    let trace_rom = linked_game(repo, dir.path(), &words, &pack, &dispatch, true)?;
    let scene = &rom[15 * 32768..];
    let at = scene
        .windows(LIVE_MARKER.len())
        .position(|w| w == LIVE_MARKER)
        .ok_or("missing linked live identity")?
        + LIVE_MARKER.len();
    let identity = file::identity(&pack.image, &scene[at..at + 76]);
    let archive = file::Replay {
        core,
        rom: &rom,
        trace_rom: &trace_rom,
        identity: &identity,
    };
    let mut battery = file::legacy();
    let mut saved = Vec::new();
    let mut receipts = Vec::new();
    for (pair, keys, seen) in [
        (0, vec![A, B, LEFT, A, RIGHT, X], 5),
        (1, vec![RIGHT, A, B, RIGHT, A, X], 6),
    ] {
        let prefix = &words.prompts[pair];
        let Expected {
            ids,
            scores,
            kv,
            logits,
        } = expected(dir.path(), prefix, &words.allowed)?;
        let run = emu::drive_pad(core, &rom, Some((0x3520, 2)), 18000, |f| buttons(f, &keys))?;
        let ram = run.wram_prefix(131072)?;
        let word = |address: usize| i16::from_le_bytes([ram[address], ram[address + 1]]);
        if ram[0x3520] != 2 || ram[0x42..0x4a] != [2, 0, seen, 0, 1, 0, 0, 0] {
            return Err(format!(
                "museum live pair {pair} incomplete at {} frames: state {:?}, layer/position {:?}/{:?}",
                run.frames,
                ram.get(0x3520..0x352e),
                ram.get(4..6),
                ram.get(0x1f46..0x1f4a)
            ));
        }
        for (i, &id) in ids.iter().enumerate() {
            if word(0x352a + 2 * i) as usize != id {
                return Err(format!("Museum model token {i} differs"));
            }
        }
        for (i, &score) in scores.iter().enumerate() {
            if word(0x3530 + 2 * i) != score {
                return Err(format!("Museum classifier score {i} differs"));
            }
        }
        for (i, &logit) in logits.iter().enumerate() {
            if word(0x1800 + 2 * i) != logit {
                return Err(format!("Museum full classifier row {i} differs"));
            }
        }
        for (pos, record) in kv.as_chunks::<340>().0.iter().enumerate() {
            for (layer, base) in [0x4000, 0x8400, 0x10000, 0x14400, 0x18800]
                .into_iter()
                .enumerate()
            {
                if ram[base + pos * 68..base + (pos + 1) * 68]
                    != record[layer * 68..(layer + 1) * 68]
                {
                    return Err(format!("Museum KV differs at position {pos} layer {layer}"));
                }
            }
        }
        let line = format!(
            "LIVE  {} {} {}",
            WORDS[usize::from(ids[0] == words.allowed[1])].to_ascii_uppercase(),
            WORDS[2 + usize::from(ids[1] == words.allowed[3])].to_ascii_uppercase(),
            if pair == 0 {
                "THE GULL"
            } else {
                "THE TWIN CUTS"
            }
        );
        // A completion mailbox can land before the next visible scanout.
        let visible = emu::drive_pad(core, &rom, None, run.frames + 3, |f| buttons(f, &keys))?;
        let frame = emu::crop_black(visible.frame.as_ref().ok_or("missing live curator frame")?);
        crate::scene_tiles::verify_caption(&frame, 22, &line)?;
        if pair == 0
            && let Some(path) = flag_path(args, "--capture")
        {
            crate::scene_tiles::publish_capture(&frame, &path)?;
        }
        let previous = saved
            .last()
            .map(|(ids, line): &([u16; 2], String)| file::Archived {
                pair: 1,
                ids: *ids,
                line,
            });
        let new = file::Archived {
            pair: (pair + 1) as u8,
            ids: [ids[0] as u16, ids[1] as u16],
            line: &line,
        };
        if pair == 1 {
            file::seed_older_slot(&mut battery);
        }
        battery = archive.check(&battery, previous, new, &keys, run.frames)?;
        saved.push((new.ids, line.clone()));
        receipts.push(format!(
            "pair {} {:?} => {ids:?}, scores {scores:?}, {line}",
            pair + 1,
            prefix
        ));
    }
    let cancelled = emu::drive_pad(core, &rom, Some((0x3520, 3)), 180, |f| {
        buttons(f, &[A, B, LEFT, A, X, 0, B])
    })?;
    let ram = cancelled.wram_prefix(0x3521)?;
    if ram[0x3520] != 3 || ram[0x44] != 5 {
        return Err("museum cancel lost evidence".into());
    }
    file::no_turn(core, &rom)?;
    Ok(format!(
        "{} FastROM {}. {}; {}. Both final 512-row classifiers and all five native KV layers matched the integer reference; cancel, missing-pair and independent solve passed. Archive cold boots matched after all 100 native store boundaries; byte corruption and CRC-valid malformed records fell back.",
        if fixture {
            "Synthetic fixture"
        } else {
            "Pinned stories260K"
        },
        sfc::sha256_hex(&rom),
        receipts[0],
        receipts[1]
    ))
}
