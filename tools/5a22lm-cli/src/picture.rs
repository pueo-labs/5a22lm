//! Learn both SNES palette-index bits of each postcard cell from text features.
use crate::{emu, flag_path, flag_value, rombuild, scene_tiles, sfc};
use std::path::Path;

const PRINTS: &str = include_str!("../../../test/painter/prints.txt");
const MARKER: &[u8] = b"TOKENS4SNES-PICTURE\0";
const CELLS: usize = 16 * 12;

fn features(prompt: &str) -> Vec<usize> {
    let mut previous = 0u8;
    let mut ids = vec![0]; // Intercept.
    for byte in prompt.bytes().map(|b| b.to_ascii_lowercase()) {
        ids.push(usize::from((previous.wrapping_mul(3) ^ byte) & 63));
        previous = byte;
    }
    ids
}

fn score(row: &[i8], input: &[usize]) -> i16 {
    input.iter().map(|&i| i16::from(row[i])).sum()
}

fn fit() -> Result<Vec<i8>, String> {
    let mut samples = Vec::new();
    for print in PRINTS.trim().split("\n\n") {
        let (captions, raster) = print.split_once('\n').ok_or("missing raster")?;
        if raster.lines().count() != 12 || raster.lines().any(|line| line.len() != 16) {
            return Err("expected a 16 by 12 original print".into());
        }
        let cells = raster
            .lines()
            .flat_map(str::bytes)
            .map(|b| {
                b".o+#"
                    .iter()
                    .position(|&c| c == b)
                    .ok_or("unknown palette ink")
            })
            .collect::<Result<Vec<_>, _>>()?;
        for prompt in captions.split('|') {
            samples.push((features(prompt), cells.clone()));
        }
    }
    let mut weights = vec![0i8; CELLS * 2 * 64];
    for _ in 0..16 {
        let mut misses = 0;
        for (input, cells) in &samples {
            for (index, row) in weights.as_chunks_mut::<64>().0.iter_mut().enumerate() {
                let bit = (cells[index / 2] >> (index % 2)) & 1;
                if usize::from(score(row, input) >= 0) != bit {
                    let delta = if bit == 1 { 1 } else { -1 };
                    for &id in input {
                        row[id] = row[id].saturating_add(delta);
                    }
                    misses += 1;
                }
            }
        }
        if misses == 0 {
            break;
        }
    }
    Ok(weights)
}

fn decode(weights: &[i8], prompt: &str) -> Vec<u8> {
    let input = features(prompt);
    weights
        .as_chunks::<128>()
        .0
        .iter()
        .map(|row| {
            u8::from(score(&row[..64], &input) >= 0)
                | (u8::from(score(&row[64..], &input) >= 0) << 1)
        })
        .collect()
}

fn image(repo: &Path, prompt: &str, weights: &[i8]) -> Result<Vec<u8>, String> {
    if prompt.trim().is_empty() || prompt.len() > 64 || prompt.contains('\0') {
        return Err("picture needs a nonempty prompt up to 64 UTF-8 bytes".into());
    }
    let mut rows: Vec<[i8; 64]> = Vec::new();
    let mut slots = Vec::new();
    for row in weights.as_chunks::<64>().0 {
        let index = match rows.iter().position(|existing| existing == row) {
            Some(i) => i,
            None => {
                rows.push(*row);
                rows.len() - 1
            }
        };
        slots
            .push(u8::try_from(index).map_err(|_| "picture exceeds 256 distinct classifier rows")?);
    }
    let size = format!("PICTURE_ROWS = {}\n", rows.len());
    let mut rom = rombuild::diagnostic_with_include(
        repo,
        "bench_picture.s",
        &[],
        MARKER,
        Some(("picture_size.inc", &size)),
    )?;
    let at = rom
        .windows(MARKER.len())
        .position(|s| s == MARKER)
        .ok_or("missing picture slot")?
        + MARKER.len();
    let slot = &mut rom[at..at + 65];
    slot.fill(0);
    slot[..prompt.len()].copy_from_slice(prompt.as_bytes());
    rom[at + 65..at + 65 + slots.len()].copy_from_slice(&slots);
    for (to, &from) in rom[at + 65 + slots.len()..]
        .iter_mut()
        .zip(rows.iter().flatten())
    {
        *to = (i16::from(from) + 128) as u8;
    }
    sfc::fix_lorom_checksum(&mut rom)?;
    sfc::preflight(&rom)?;
    Ok(rom)
}

pub(crate) fn run(repo: &Path, args: &[String], bench: bool) -> Result<String, String> {
    let prompt = flag_value(args, "--prompt").unwrap_or_else(|| "a little sailboat".into());
    let weights = fit()?;
    let rom = image(repo, &prompt, &weights)?;
    if !bench {
        let out = flag_path(args, "--out").unwrap_or_else(|| repo.join("build/picture.sfc"));
        if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        if !args.iter().any(|s| s == "--dry-run") {
            rombuild::publish_file(&out, &rom, args.iter().any(|s| s == "--force"))?;
        }
        return Ok(format!(
            "{} picture ROM {}",
            out.display(),
            sfc::sha256_hex(&rom)
        ));
    }
    let core = flag_path(args, "--core").ok_or("picture suite requires --core")?;
    let result = emu::drive(&core, &rom, None, 90, false, None)?;
    let cells = decode(&weights, &prompt);
    if result.wram.get(0x10) != Some(&1) || result.wram.get(0x500..0x500 + CELLS) != Some(&cells) {
        return Err("native picture cells differ from integer model".into());
    }
    let frame = emu::crop_black(result.frame.as_ref().ok_or("missing picture frame")?);
    if (frame.width, frame.height) != (256, 224) {
        return Err(format!(
            "unexpected picture size {} by {}",
            frame.width, frame.height
        ));
    }
    // Independent of the core's RGB expansion: each SNES palette index must
    // select one flat ink everywhere, and different indices must stay distinct.
    let mut inks = [None; 4];
    for y in 0..224 {
        for x in 0..256 {
            let ink = if (16..208).contains(&y) {
                cells[(y - 16) / 16 * 16 + x / 16]
            } else {
                0
            };
            let color = frame.rgb[y * 256 + x];
            if inks[ink as usize].is_some_and(|c| c != color)
                || inks
                    .iter()
                    .enumerate()
                    .any(|(i, c)| i != ink as usize && *c == Some(color))
            {
                return Err(format!("picture pixel mismatch at {x},{y}"));
            }
            inks[ink as usize] = Some(color);
        }
    }
    if let Some(path) = flag_path(args, "--capture") {
        scene_tiles::publish_capture(&frame, &path)?;
    }
    Ok(format!(
        "{}: {:?}, 192 predicted cells and all 57344 displayed pixels matched; ROM {}; cell SHA-256 {}",
        core.display(),
        prompt,
        sfc::sha256_hex(&rom),
        sfc::sha256_hex(&cells)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fits_original_prints_and_uses_prompt_content() {
        let weights = fit().unwrap();
        let mut correct = 0;
        let mut total = 0;
        for print in PRINTS.trim().split("\n\n") {
            let (captions, image) = print.split_once('\n').unwrap();
            let target: Vec<_> = image
                .lines()
                .flat_map(str::bytes)
                .map(|b| b".o+#".iter().position(|&p| p == b).unwrap() as u8)
                .collect();
            for prompt in captions.split('|') {
                correct += decode(&weights, prompt)
                    .iter()
                    .zip(&target)
                    .filter(|(a, b)| a == b)
                    .count();
                total += CELLS;
            }
        }
        assert!(correct * 100 >= total * 98, "{correct}/{total}");
        assert_eq!(
            decode(&weights, "A PINE TREE"),
            decode(&weights, "a pine tree")
        );
        assert_ne!(
            decode(&weights, "a pine tree"),
            decode(&weights, "a whale at sea")
        );
    }
}
