//! Stock orbital chart and its three-wave controller replay.
use crate::{emu, flag_path, rombuild, scene_tiles, sfc};
use std::path::Path;

const MARKER: &[u8] = b"TOKENS4SNES-DISPATCH\0";
const COLORS: [u16; 16] = [
    0x1442, 0x2083, 0x2d05, 0x3926, 0x4168, 0x4deb, 0x5a91, 0x6337, 0x737c, 0x152b, 0x1df2, 0x2aba,
    0x3f3e, 0x2593, 0x2948, 0x1084,
];
const A: u16 = 1 << 8;
const DOWN: u16 = 1 << 5;
const UP: u16 = 1 << 4;
const Y: u16 = 1 << 1;

fn label(chart: &mut [u8], row: usize, col: usize, text: &str) {
    for (x, ch) in text.bytes().enumerate() {
        chart[row * 32 + col + x] = if ch.is_ascii_uppercase() {
            ch - b'A' + 1
        } else {
            0
        };
    }
}

fn atlas() -> Result<(Vec<u8>, Vec<u8>), String> {
    let mut tiles = vec![[0u8; 64]; 44];
    for (id, glyph) in scene_tiles::lettering().iter().enumerate() {
        for y in 0..8 {
            for x in 0..8 {
                if glyph[2 * y] & (128 >> x) != 0 {
                    tiles[id][y * 8 + x] = 8;
                }
            }
        }
    }
    // Gate brackets, four-pixel hot nucleus, tapered dust tail, station lamps.
    let symbols: &[(usize, [&str; 8])] = &[
        (
            28,
            [
                "........", "........", "........", "........", "..3...3.", "........", "........",
                "........",
            ],
        ),
        (
            29,
            [
                ".66666..", ".6......", ".6......", ".6......", ".6666666", ".6......", ".6......",
                ".66666..",
            ],
        ),
        (
            30,
            [
                "........", "........", "........", "........", "..A...A.", "........", "........",
                "........",
            ],
        ),
        (
            31,
            [
                "........", ".2......", ".22.....", ".222....", ".2222...", ".222....", ".22.....",
                ".2......",
            ],
        ),
        (
            32,
            [
                "........", ".B......", ".CB.....", ".CCB....", ".CCCB...", ".CCB....", ".CB.....",
                ".B......",
            ],
        ),
        (
            33,
            [
                "........", "........", "....445.", ".2456885", "..356885", "....455.", "........",
                "........",
            ],
        ),
        (
            34,
            [
                "........", "......B.", "....ACCB", ".9ABCCCB", "..AABCCB", ".....BB.", "........",
                "........",
            ],
        ),
        (
            36,
            [
                "........", "..444...", ".4...4..", ".4...4..", ".4...4..", "..444...", "........",
                "........",
            ],
        ),
        (
            37,
            [
                "........", "..CCC...", ".CBABC..", ".CBBBC..", ".CABAC..", "..CCC...", "........",
                "........",
            ],
        ),
    ];
    for (id, rows) in symbols {
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                tiles[*id][y * 8 + x] = ch.to_digit(16).unwrap_or(0) as u8;
            }
        }
    }
    for y in 0..8 {
        for x in 0..8 {
            tiles[35][y * 8 + x] = tiles[29][y * 8 + 7 - x];
        }
    }
    // Four sparse star tiles keep moving traffic legible.
    for (index, x, y) in [(38, 3, 2), (39, 6, 5), (40, 1, 4), (41, 5, 1)] {
        tiles[index][8 * y + x] = if index == 38 { 5 } else { 3 };
        if index == 38 {
            tiles[index][8 * y + x - 1] = 2;
            tiles[index][8 * y + x + 1] = 2;
        }
    }
    let mut chart = vec![0u8; 32 * 28];
    for row in 6..22 {
        for col in 0..32 {
            let h = (row * 83 + col * 31 + row * col * 3) % 47;
            if h < 4 {
                chart[row * 32 + col] = 38 + h as u8;
            }
        }
    }
    // A rust-and-gold banded moon behind the flight paths, with an inclined
    // ring. Draw its far half first and its near half across the lower limb.
    for ty in 6..13i32 {
        for tx in 17..30i32 {
            let mut tile = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    let dx = tx * 8 + x - 187;
                    let dy = ty * 8 + y - 73;
                    let r = dx * dx + dy * dy;
                    let ring_y = dy * 4 + dx;
                    let ring = dx * dx * 16 + ring_y * ring_y * 4;
                    let in_ring = (12500..=21000).contains(&ring);
                    let mut color = 0;
                    if r <= 22 * 22 {
                        let band = (dy + dx / 7 + dx * dx / 180 + 32).rem_euclid(13);
                        let base = if dx + dy / 2 > 9 { 9 } else { 10 };
                        color = if band < 3 { base + 1 } else { base };
                        if dx > 16 {
                            color = 13;
                        }
                    }
                    if in_ring && (r > 22 * 22 || ring_y > 0) {
                        color = if ring < 15500 { 5 } else { 7 };
                    }
                    tile[(y * 8 + x) as usize] = color;
                }
            }
            if tile.iter().all(|&p| p == 0) {
                continue;
            }
            let id = tiles.iter().position(|t| t == &tile).unwrap_or_else(|| {
                tiles.push(tile);
                tiles.len() - 1
            });
            chart[(ty * 32 + tx) as usize] = id as u8;
        }
    }
    // Twin peaks and the roofs of the listening post along the southern limb.
    // The distant range repeats every four cells to leave room in the atlas.
    for tx in 0..32 {
        let mut tile = [0u8; 64];
        for y in 0..8 {
            for x in 0..8 {
                let px: usize = tx * 8 + x;
                let ridge = 3 + (px % 32).abs_diff(16) / 4;
                let near = 5 + (px % 16).abs_diff(8) / 4;
                if y >= ridge {
                    tile[y * 8 + x] = 4;
                }
                if y >= near {
                    tile[y * 8 + x] = 2;
                }
                if (18..33).contains(&px) && y >= 3 {
                    tile[y * 8 + x] = 3;
                }
                if (19..32).contains(&px) && y == 2 {
                    tile[y * 8 + x] = 6;
                }
                if (20..31).contains(&px) && y == 4 && px.is_multiple_of(3) {
                    tile[y * 8 + x] = 11;
                }
                if px == 26 && y < 3 {
                    tile[y * 8 + x] = 7;
                }
                if px == 226 && y > 0 {
                    tile[y * 8 + x] = 5;
                }
                if px == 226 && y == 0 {
                    tile[y * 8 + x] = 12;
                }
            }
        }
        let id = tiles.iter().position(|t| t == &tile).unwrap_or_else(|| {
            tiles.push(tile);
            tiles.len() - 1
        });
        chart[21 * 32 + tx] = id as u8;
    }
    if tiles.len() > 128 {
        return Err(format!("comet atlas uses {} tiles", tiles.len()));
    }
    label(&mut chart, 2, 2, "SUPER COMET DISPATCH");
    label(&mut chart, 4, 2, "NIGHT WATCH");
    label(&mut chart, 4, 17, "SAVES");
    label(&mut chart, 9, 3, "NORTH");
    label(&mut chart, 13, 3, "MIDWAY");
    label(&mut chart, 17, 3, "SOUTH");
    label(&mut chart, 25, 2, "UP DOWN STEER   A REDIRECT");
    Ok((chart, tiles.into_iter().flatten().collect()))
}

pub(crate) fn image(repo: &Path, defines: &[&str]) -> Result<Vec<u8>, String> {
    let mut rom =
        rombuild::diagnostic(repo, "examples/comet_dispatch/dispatch.s", defines, MARKER)?;
    let at = rom
        .windows(MARKER.len())
        .position(|w| w == MARKER)
        .ok_or("missing dispatch atlas")?
        + MARKER.len();
    for (i, c) in COLORS.iter().enumerate() {
        rom[at + i * 2..at + i * 2 + 2].copy_from_slice(&c.to_le_bytes());
    }
    let (chart, tiles) = atlas()?;
    rom[at + 32..at + 928].copy_from_slice(&chart);
    rom[at + 928..at + 928 + tiles.len()].copy_from_slice(&tiles);
    crate::sound::install(repo, &mut rom)?;
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}

pub(crate) fn busy(f: u32) -> u16 {
    match f {
        20 => A,
        21..=200 if f.is_multiple_of(2) => DOWN,
        21..=200 => UP,
        _ => 0,
    }
}

pub(crate) fn perfect(f: u32) -> u16 {
    match f {
        20 | 66 | 112 | 158 => A,
        72 | 118 => DOWN,
        _ => 0,
    }
}

pub(crate) fn run(repo: &Path, args: &[String], bench: bool) -> Result<String, String> {
    let model_on = args.iter().any(|s| s == "--model-on");
    let fixture = args.iter().any(|s| s == "--fixture-model");
    if fixture && (!bench || model_on) {
        return Err("use --fixture-model only in an independent Comet bench run".into());
    }
    if bench && (model_on || fixture) {
        return crate::projection::comet_live::check(repo, args, fixture);
    }
    let rom = if model_on {
        crate::projection::comet_live::build(repo, args)?
    } else {
        image(repo, &[])?
    };
    let hash = sfc::sha256_hex(&rom);
    if !bench {
        let out = flag_path(args, "--out").unwrap_or_else(|| {
            repo.join(if model_on {
                "build/comet-dispatch-live.sfc"
            } else {
                "build/comet-dispatch.sfc"
            })
        });
        if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        if !args.iter().any(|s| s == "--dry-run") {
            rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
        }
        return Ok(format!(
            "{}: three-wave stock orbital dispatch {hash}",
            out.display()
        ));
    }
    let core = flag_path(args, "--core").ok_or("comet requires --core")?;
    let mut report = String::new();
    let mut first_scan = 0;
    let mut approach_frame = None;
    for (name, frames, buttons, expect) in [
        (
            "survey",
            16,
            (|f| if f >= 12 { Y } else { 0 }) as fn(u32) -> u16,
            [0, 0, 0, 0, 0],
        ),
        ("approach", 64, perfect, [1, 0, 0, 0, 0]),
        (
            "early",
            36,
            (|f| if f == 20 || f == 30 { A } else { 0 }),
            [1, 0, 0, 0, 0],
        ),
        (
            "wrong",
            67,
            (|f| match f {
                20 | 64 => A,
                26 => DOWN,
                _ => 0,
            }),
            [1, 0, 1, 0, 0],
        ),
        ("busy", 201, busy, [1, 2, 1, 0, 0]),
        ("perfect", 168, perfect, [2, 3, 2, 3, 7]),
        (
            "misses",
            231,
            (|f| if f == 20 { A } else { 0 }),
            [2, 3, 0, 0, 0],
        ),
        (
            "retry",
            235,
            (|f| if f == 20 || f == 230 { A } else { 0 }),
            [1, 0, 0, 0, 0],
        ),
        (
            "recovery",
            214,
            (|f| match f {
                20 | 66 | 190 => A,
                80 | 150 => DOWN,
                82 => UP,
                85 => DOWN,
                _ => 0,
            }),
            [2, 3, 2, 2, 5],
        ),
    ] {
        let run = emu::drive_pad(&core, &rom, None, frames, buttons)?;
        let w = run.wram_prefix(0x62)?;
        let state = [w[0x40], w[0x42], w[0x44], w[0x4a], w[0x58]];
        if state != expect {
            return Err(format!(
                "{name} frame {frames}: state {state:?}, expected {expect:?}, trace {:02x?}",
                &w[0x40..0x62]
            ));
        }
        let word = |i: usize| u16::from_le_bytes([w[i], w[i + 1]]);
        if name == "survey" {
            first_scan = word(0x5a);
            if word(0x5c) != 0x4000 {
                return Err("survey magnifier failed to engage".into());
            }
        } else if word(0x5a).checked_sub(first_scan).map(u32::from) != Some(frames - 16) {
            return Err(format!("{name} missed a pad scan at {}", word(0x5a)));
        }
        if name == "busy" && (word(0x50) != 180 || word(0x4e) != 180) {
            return Err(format!(
                "busy: {} edges on {} flight frames",
                word(0x50),
                word(0x4e)
            ));
        }
        if name == "perfect" && (word(0x4e) != 138 || word(0x50) != 5) {
            return Err(format!("perfect input: {},{}", word(0x4e), word(0x50)));
        }
        if name == "retry" && word(0x4c) != 2 {
            return Err("new shift count differs".into());
        }
        let screen = emu::crop_black(run.frame.as_ref().ok_or("missing dispatch frame")?);
        // The survey magnifier leaves the heading, status and legend rows at
        // full size, so the title reads the same with Y held.
        scene_tiles::verify_caption(&screen, 2, "SUPER COMET DISPATCH")?;
        let legend = match name {
            "survey" => "UP DOWN STEER   A REDIRECT",
            "perfect" | "misses" | "recovery" => "A RETRY   HOLD Y TO SURVEY",
            _ => "UP DOWN STEER   A REDIRECT",
        };
        scene_tiles::verify_caption(&screen, 25, legend)?;
        let status = match name {
            "early" => "TOO SOON   WAIT FOR AMBER",
            "wrong" => "WRONG LANE   FOLLOW THE TAIL",
            "perfect" => "ALL SAFE   A TO FLY AGAIN",
            "misses" => "NONE SAVED   A TO RETRY",
            "retry" | "approach" => "ARM THE LIT LANE AT THE GATE",
            "recovery" => "TWO SAVED   A TO RETRY",
            "survey" => "A LAUNCH   HOLD Y TO SURVEY",
            _ => "",
        };
        if !status.is_empty() {
            scene_tiles::verify_caption(&screen, 23, status)?;
        }
        if name == "approach" || name == "survey" {
            let native: Vec<_> = screen.rgb.iter().flatten().map(|c| c >> 3).collect();
            let digest = sfc::sha256_hex(&native);
            let expected = if name == "approach" {
                "772b363f877e736713598183d7d52af7b775ee2ef5bcddadb4e18c852012f6e8"
            } else {
                "e224e9394f9a7054f098618656cfaded32c390400ee59b9f0648652e9ffa2c44"
            };
            if expected != digest {
                return Err(format!(
                    "{name} frame {frames}: native RGB5 image {digest}, expected {expected}"
                ));
            }
            if name == "approach" {
                approach_frame = Some(screen);
            }
        }
        report.push_str(&format!(" {name}@{frames}={state:?};"));
    }
    let (_, audio) = emu::drive_audio(&core, &rom, 174, perfect)?;
    let sound = crate::sound::verify_windows(
        &audio,
        &[
            (40, 50, 0),
            (68, 71, 750),
            (78, 83, 0),
            (114, 117, 750),
            (160, 163, 750),
            (168, 173, 0),
        ],
    )?;
    if let Some(out) = flag_path(args, "--capture") {
        scene_tiles::publish_capture(&approach_frame.ok_or("missing approach capture")?, &out)?;
    }
    Ok(format!(
        "Stock authored dispatch {hash}.{report} Stereo checks {sound}"
    ))
}
