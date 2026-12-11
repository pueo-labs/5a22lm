//! Offline Notice Board starter. All inputs are named explicitly.
use crate::{flag_path, notice, rombuild, sfc};
use std::{fs, path::Path};

const FILES: &[(&str, &[u8])] = &[
    (
        "cfg/lorom32.cfg",
        include_bytes!("../../../cfg/lorom32.cfg"),
    ),
    ("src/hw.inc", include_bytes!("../../../src/hw.inc")),
    (
        "src/story_runtime.inc",
        include_bytes!("../../../src/story_runtime.inc"),
    ),
    (
        "examples/notice_board/notice.s",
        include_bytes!("../../../examples/notice_board/notice.s"),
    ),
    (
        "test/notice/captions.txt",
        include_bytes!("../../../test/notice/captions.txt"),
    ),
];

fn new_directory(path: &Path) -> Result<(), String> {
    fs::create_dir(path).map_err(|e| format!("create fresh directory {}: {e}", path.display()))
}

fn scaffold(project: &Path) -> Result<String, String> {
    new_directory(project)?;
    for (relative, contents) in FILES {
        let file = project.join(relative);
        fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
        rombuild::publish_file(&file, contents, false)?;
    }
    Ok(format!("Created Notice Board in {}", project.display()))
}

// The trace records actual map updates and kernel use by VBlank interval.
// Keep this fixture independent of the starter so older scaffolds can run it.
fn verify_mode7_schedule(project: &Path, scratch: &Path, core: &Path) -> Result<String, String> {
    let source = scratch.join("mode7.s");
    fs::write(&source, include_bytes!("../../../test/notice/mode7.s")).map_err(|e| e.to_string())?;
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    let rom = rombuild::diagnostic(
        project,
        source.to_str().ok_or("source encoding")?,
        &[],
        b"TOKENS4SNES-M7-SCHEDULE",
    )?;
    let replay = |held_b: bool| -> Result<([u8; 2], i16), String> {
        let run = crate::emu::drive_pad(core, &rom, None, 8, |_| u16::from(held_b))?;
        let wram = run.wram_prefix(0x1405)?;
        if wram[0x1404] != 0x5a {
            return Err("Mode 7 schedule fixture did not finish".into());
        }
        let frames = [wram[0x1400], wram[0x1401]];
        let product = i16::from_le_bytes([wram[0x1402], wram[0x1403]]);
        Ok((frames, product))
    };
    let verify_owners = |frames: &[u8]| match frames.iter().position(|owners| owners & 3 == 3) {
        Some(index) => Err(index + 1),
        None => Ok(()),
    };
    let (clean, product) = replay(false)?;
    if verify_owners(&clean).is_err() || clean != [1, 2] || product != -63 {
        return Err(format!("Mode 7 schedule: expected separate map and kernel intervals and -63, observed {clean:?} and {product}"));
    }
    let (overlap, spoiled) = replay(true)?;
    if verify_owners(&overlap) != Err(2) || overlap != [1, 3] || spoiled != 0 {
        return Err(format!("Mode 7 overlap plant: expected conflict in interval 2 and zero, observed {overlap:?} and {spoiled}"));
    }
    Ok(format!("Mode 7 schedule fixture {}: map then kernel in separate intervals produced {product}; B planted a map update in kernel interval 2 and changed its product to {spoiled}.", sfc::sha256_hex(&rom)))
}

pub(crate) fn run(args: &[String]) -> Result<String, String> {
    if args.get(1).is_some_and(|s| s == "lineage") {
        let source =
            flag_path(args, "--source").ok_or("expected --source <sibling game directory>")?;
        let out = flag_path(args, "--out").ok_or("expected --out <new plan file>")?;
        return crate::lineage::write(&source, &out);
    }
    let project = flag_path(args, "--project").ok_or("expected --project <directory>")?;
    match args.get(1).map(String::as_str) {
        Some("scaffold") => scaffold(&project),
        Some("verify") => {
            let out = flag_path(args, "--out").ok_or("expected --out <new receipt directory>")?;
            let core = flag_path(args, "--core").ok_or("expected --core <libretro library>")?;
            let rom = notice::image(&project, false)?;
            let scratch = crate::scratch::Scratch::new("maker-frame")?;
            let scenes = [
                (7, "arrival.png"),
                (48, "notice.ppm"),
                (80, "returned.png"),
                (100, "folded.png"),
            ];
            let paths = scenes.map(|(frame, name)| (frame, scratch.path().join(name)));
            let captures = paths.each_ref().map(|(frame, path)| (*frame, path.as_path()));
            let result = notice::verify_image(&project, &core, &captures, &rom)?;
            let schedule = verify_mode7_schedule(&project, scratch.path(), &core)?;
            let core_hash = sfc::sha256_hex(&sfc::read_capped(&core, 128 * 1024 * 1024)?);
            let mut receipt = format!(
                "{result}\n{schedule}\nCore SHA256 {core_hash}\nPad A 10-14, Right 25-29, A 40-44, Right 55-59, A 70-74, B 85-89. All other frames released.\nAuthoritative clue bits 0,1,3. Ending filed at frame 80. Folded at frame 100. Foreign posting denied.\n",
            );
            let mut images = Vec::new();
            for ((frame, name), (_, path)) in scenes.iter().zip(&paths) {
                let bytes = sfc::read_capped(path, 1024 * 1024)?;
                receipt.push_str(&format!("Frame {frame} {name} SHA256 {}\n", sfc::sha256_hex(&bytes)));
                images.push((name, bytes));
            }
            new_directory(&out)?;
            rombuild::publish_file(&out.join("notice.sfc"), &rom, false)?;
            for (name, bytes) in images {
                rombuild::publish_file(&out.join(name), &bytes, false)?;
            }
            rombuild::publish_file(&out.join("receipt.txt"), receipt.as_bytes(), false)?;
            Ok(receipt)
        }
        _ => Err("expected game-maker scaffold, verify or lineage".into()),
    }
}

pub(crate) fn check(repo: &Path, core: &Path) -> Result<String, String> {
    let temp = crate::scratch::Scratch::new("maker-replay")?;
    let project = temp.path().join("fresh village");
    scaffold(&project)?;
    if scaffold(&project).is_ok() || notice::image(&project, false)? != notice::image(repo, false)?
    {
        return Err("starter ownership or reproducibility mismatch".into());
    }
    let source = project.join("examples/notice_board/notice.s");
    let expected = project.join("test/notice/captions.txt");
    let change_fact = |p: &Path| -> Result<(), String> {
        let source = fs::read_to_string(p).map_err(|e| e.to_string())?;
        let changed = source.replace(
            "A COPPER HANDLE BY THE LAMP",
            "KETTLE FOUND BY THE WINDOW.",
        );
        if changed == source {
            return Err("starter lost the expected authored fact".into());
        }
        rombuild::publish_file(p, changed.as_bytes(), true)
    };
    change_fact(&source)?;
    match notice::verify(&project, core, None) {
        Err(e) if e.contains("caption") && e.contains("differs") => (),
        _ => return Err("stale caption was not detected on screen".into()),
    }
    change_fact(&expected)?;
    let mut receipts = Vec::new();
    for name in ["first receipt", "second receipt"] {
        let out = project.join(name);
        let args = [
            "game-maker",
            "verify",
            "--project",
            project.to_str().ok_or("project encoding")?,
            "--core",
            core.to_str().ok_or("core encoding")?,
            "--out",
            out.to_str().ok_or("output encoding")?,
        ]
        .map(str::to_owned);
        receipts.push(run(&args)?);
        let published = fs::read(out.join("receipt.txt")).map_err(|e| e.to_string())?;
        if Some(published.as_slice()) != receipts.last().map(|s| s.as_bytes()) {
            return Err("published receipt differs from replay".into());
        }
    }
    if receipts[0] != receipts[1] {
        return Err("edited replay was not reproducible".into());
    }
    // A single-button walkthrough still passes if A takes precedence over B.
    // Plant that regression in this disposable scaffold and require the mixed route to catch it.
    let original = fs::read_to_string(&source).map_err(|e| e.to_string())?;
    let changed = original.replace("    bit #$8000\n    bne @back", "    bit #$0080\n    bne @read\n    bit #$8000\n    bne @back");
    if original == changed {
        return Err("could not plant the notice pad priority regression".into());
    }
    rombuild::publish_file(&source, changed.as_bytes(), true)?;
    let planted = notice::image(&project, false)?;
    match notice::verify_image(&project, core, &[], &planted) {
        Err(e) if e.contains("mask 101") && e.contains("differs") => (),
        other => return Err(format!("mixed pad replay missed the A+B priority plant: {other:?}")),
    }
    let changed = original.replace("lda z:SEEN\n    cmp #3\n    bne @paint", "lda z:SEEN\n    and #2\n    beq @paint");
    if original == changed {
        return Err("could not plant the one-clue return regression".into());
    }
    rombuild::publish_file(&source, changed.as_bytes(), true)?;
    let planted = notice::image(&project, false)?;
    match notice::verify_image(&project, core, &[], &planted) {
        Err(e) if e.contains("notice graph: evidence 2, posting 2") && e.contains("wrong clue bits or ending") => (),
        other => return Err(format!("notice graph missed the one-clue return: {other:?}")),
    }
    Ok(format!(
        "Fresh scaffold, stale caption, pad priority and one-clue return rejection, and two edited replays passed. {}",
        receipts[0]
    ))
}
