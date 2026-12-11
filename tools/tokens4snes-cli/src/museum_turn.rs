use super::{
    A, B, CUTS, LEFT, NAMES, Path, RIGHT, STAMP, X, art, emu, flag_path, image, replay,
    scene_tiles, verify,
};
const COEFFICIENTS: [(i32, i32); 5] = [(272, 272), (355, 147), (384, 0), (355, -147), (272, -272)];

fn view(run: &emu::EmuRun, id: usize, angle: usize) -> Result<emu::RgbImage, String> {
    if run.wram.get(0x46) != Some(&6) || run.wram.get(0x60..0x64) != Some(&[1, 0, angle as u8, 0]) {
        return Err(format!("missing museum turntable angle {angle}"));
    }
    let frame = emu::crop_black(run.frame.as_ref().ok_or("missing Mode 7 view")?);
    if (frame.width, frame.height) != (256, 224) {
        return Err("wrong turntable dimensions".into());
    }
    for (row, text) in [
        (16, NAMES[id]),
        (18, "INSPECTION TURNTABLE"),
        (20, STAMP[id]),
        (22, CUTS[id]),
        (24, "LEFT RIGHT TURN    A CENTER"),
        (26, "X AUTHORED NOTE    B BACK"),
    ] {
        scene_tiles::verify_caption(&frame, row, text)?;
    }
    // Sample safely inside the transformed tile, avoiding the PPU's
    // fractional-edge truncation. Include the specimen, not only its rim.
    let plate = art::turn_plate(id);
    let (a, b) = COEFFICIENTS[angle];
    let mut specimen = 0;
    let mut samples = 0;
    for y in 4..122i32 {
        for x in 16..240i32 {
            let tx = (a * (x - 128) + b * (y - 64)) / 256 + 128;
            let ty = (-b * (x - 128) + a * (y - 64)) / 256 + 64;
            if !(0..256).contains(&tx)
                || !(0..192).contains(&ty)
                || !(2..=5).contains(&(tx % 8))
                || !(2..=5).contains(&(ty % 8))
            {
                continue;
            }
            let ink = usize::from(plate[(ty / 8 * 32 + tx / 8) as usize]);
            let actual = frame.rgb[(y * 256 + x) as usize];
            for (&got, level) in actual.iter().zip(art::COLORS[ink]) {
                if got.abs_diff((level * 255 / 31) as u8) > 8 {
                    return Err(format!(
                        "turntable {id} angle {angle}, sample {x},{y} expected {ink} got {actual:?} at plane {tx},{ty}"
                    ));
                }
            }
            if (10..22).contains(&(tx / 8)) && (3..15).contains(&(ty / 8)) && ink >= 6 {
                specimen += 1;
            }
            samples += 1;
        }
    }
    if specimen < 30 || samples < 500 {
        return Err("insufficient distinct turntable pixels sampled".into());
    }
    Ok(frame)
}

pub(super) fn check(repo: &Path, core: &Path, rom: &[u8], args: &[String]) -> Result<(), String> {
    for id in 0..3 {
        let mut base = match id {
            0 => vec![],
            1 => vec![RIGHT],
            _ => vec![LEFT],
        };
        base.push(A);
        for (movement, angle) in [
            (vec![LEFT, LEFT, LEFT], 0),
            (vec![LEFT], 1),
            (vec![RIGHT, A], 2),
            (vec![RIGHT], 3),
            (vec![RIGHT, RIGHT, RIGHT], 4),
        ] {
            let mut keys = base.clone();
            keys.extend(movement);
            let run = replay(core, rom, &keys)?;
            let frame = view(&run, id, angle)?;
            if id == 2
                && angle == 3
                && let Some(path) = flag_path(args, "--turn-capture")
            {
                scene_tiles::publish_capture(&frame, &path)?;
            }
        }
        base.extend([RIGHT, B]);
        verify(&replay(core, rom, &base)?, id, 1 << id, 1, 0)?;
    }
    let keys = [A, B, LEFT, A, RIGHT, X];
    verify(&replay(core, rom, &keys)?, 2, 5, 1, 2)?;
    for (plant, expected) in [(false, [0, 0, 193, 255, 1, 0]), (true, [1, 0, 0, 0, 0, 0])] {
        let defines = if plant {
            &["TURN_PROBE=1", "BAD_TURN=1"][..]
        } else {
            &["TURN_PROBE=1"][..]
        };
        let candidate = image(repo, defines)?;
        let run = replay(core, &candidate, &keys)?;
        if run.wram.get(0x68..0x6e) != Some(&expected) {
            return Err(format!(
                "wrong turntable/multiply handoff: {:?}",
                run.wram.get(0x68..0x6e)
            ));
        }
        verify(&run, 2, 5, 1, if plant { 0 } else { 2 })?;
    }
    Ok(())
}
