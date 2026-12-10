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
            let capture = scratch.path().join("notice.ppm");
            let result = notice::verify_image(&project, &core, Some(&capture), &rom)?;
            let frame = sfc::read_capped(&capture, 1024 * 1024)?;
            let core_hash = sfc::sha256_hex(&sfc::read_capped(&core, 128 * 1024 * 1024)?);
            let receipt = format!(
                "{result}\nCore SHA256 {core_hash}\nCapture at frame 48 SHA256 {}\nPad A 10-14, Right 25-29, A 40-44, Right 55-59, A 70-74, B 85-89. All other frames released.\nAuthoritative clue bits 0,1,3. Ending filed at frame 80. Folded at frame 100. Foreign posting denied.\n",
                sfc::sha256_hex(&frame)
            );
            new_directory(&out)?;
            rombuild::publish_file(&out.join("notice.sfc"), &rom, false)?;
            rombuild::publish_file(&out.join("notice.ppm"), &frame, false)?;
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
    match notice::verify_image(&project, core, None, &planted) {
        Err(e) if e.contains("mask 101") && e.contains("differs") => (),
        other => return Err(format!("mixed pad replay missed the A+B priority plant: {other:?}")),
    }
    Ok(format!(
        "Fresh scaffold, stale caption and pad priority rejection, and two edited replays passed. {}",
        receipts[0]
    ))
}
