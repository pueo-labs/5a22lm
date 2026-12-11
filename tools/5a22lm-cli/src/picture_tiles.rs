//! Fit a small vocabulary in the format the PPU can display without unpacking.
use crate::{flag_path, rombuild, sfc};
use std::{collections::BTreeMap, fmt::Write, path::Path};

type Tile = [u8; 32];

fn flip(tile: &Tile, bits: u16) -> Tile {
    std::array::from_fn(|i| {
        let off = if bits & 0x8000 != 0 {
            (i & 17) | (14 - (i & 14))
        } else {
            i
        };
        if bits & 0x4000 != 0 {
            tile[off].reverse_bits()
        } else {
            tile[off]
        }
    })
}

fn variants(tile: &Tile) -> [Tile; 4] {
    std::array::from_fn(|i| flip(tile, (i as u16) << 14))
}

fn errors(a: &Tile, b: &Tile) -> u8 {
    (0..8)
        .map(|y| {
            let i = 2 * y;
            ((a[i] ^ b[i])
                | (a[i + 1] ^ b[i + 1])
                | (a[i + 16] ^ b[i + 16])
                | (a[i + 17] ^ b[i + 17]))
                .count_ones() as u8
        })
        .sum()
}

fn asset_start(rom: &[u8], marker: &[u8]) -> Result<usize, String> {
    Ok(rom
        .windows(marker.len())
        .position(|x| x == marker)
        .ok_or("missing scene assets")?
        + marker.len())
}

fn scene(rom: &[u8], map: usize, count: usize, atlas: usize) -> Result<Vec<Tile>, String> {
    let mut pixels = Vec::with_capacity(count);
    for word in rom
        .get(map..map + count * 2)
        .ok_or("truncated map")?
        .as_chunks::<2>()
        .0
    {
        let word = u16::from_le_bytes(*word);
        let address = atlas + 32 * usize::from(word & 1023);
        let tile = rom
            .get(address..address + 32)
            .ok_or("tile outside atlas")?
            .try_into()
            .unwrap();
        pixels.push(flip(tile, word));
    }
    Ok(pixels)
}

fn nearest(tile: &Tile, book: &[[Tile; 4]]) -> (u8, u16) {
    book.iter()
        .enumerate()
        .flat_map(|(id, variants)| {
            variants
                .iter()
                .enumerate()
                .map(move |(pose, t)| (errors(tile, t), id as u16 | ((pose as u16) << 14)))
        })
        .min()
        .unwrap()
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let stage = crate::stage::image(repo)?;
    let map = asset_start(&stage, b"TOKENS4SNES-STAGE\0")? + 64;
    let training = scene(&stage, map, 4096, map + 8192)?;
    let mut counts = BTreeMap::new();
    for tile in training {
        *counts
            .entry(variants(&tile).into_iter().min().unwrap())
            .or_insert(0usize) += 1;
    }
    let mut notice = crate::notice::image(repo, false)?;
    let map = asset_start(&notice, b"TOKENS4SNES-NOTICES\0")? + 32;
    let atlas = map + 1024;
    let held = scene(&notice, map, 512, atlas)?;
    let mut book = Vec::new();
    for color in 0..16 {
        let solid = std::array::from_fn(|i| {
            if (color >> (2 * (i / 16) + (i % 2))) & 1 != 0 {
                255
            } else {
                0
            }
        });
        book.push(variants(&solid));
    }
    let mut report = format!(
        "Stock 4bpp reconstruction study, 4096 stage map cells, {} distinct training patches after flips, 512 held-out notice room cells.\n",
        counts.len()
    );
    let samples: Vec<_> = counts.into_iter().collect();
    let mut residuals: Vec<_> = samples
        .iter()
        .map(|(tile, _)| nearest(tile, &book).0)
        .collect();
    loop {
        if matches!(book.len(), 16 | 32 | 64) {
            let mut wrong = 0usize;
            let mut exact = 0;
            for (i, tile) in held.iter().enumerate() {
                let (error, code) = nearest(tile, &book);
                wrong += usize::from(error);
                exact += usize::from(error == 0);
                if book.len() == 64 {
                    let entry = (code & 0xc000) | ((code & 1023) + 28);
                    notice[map + 2 * i..map + 2 * i + 2].copy_from_slice(&entry.to_le_bytes());
                }
            }
            writeln!(report,"{} patterns, {} atlas bytes: {}/32768 palette indices correct; {exact}/512 exact tiles.",book.len(),book.len()*32,32768-wrong).unwrap();
        }
        if book.len() == 64 {
            break;
        }
        // Add the training patch responsible for the largest weighted
        // residual. Recompute each training distance against only that patch.
        let choice = samples
            .iter()
            .zip(&residuals)
            .enumerate()
            .max_by_key(|(i, ((_, freq), error))| {
                (freq * usize::from(**error), std::cmp::Reverse(*i))
            })
            .unwrap()
            .0;
        let next = variants(&samples[choice].0);
        for ((tile, _), distance) in samples.iter().zip(&mut residuals) {
            *distance = (*distance).min(next.iter().map(|v| errors(tile, v)).min().unwrap());
        }
        book.push(next);
    }
    let dest = &mut notice[atlas + 28 * 32..atlas + 8192];
    dest.fill(0);
    for (slot, tile) in dest.as_chunks_mut::<32>().0.iter_mut().zip(&book) {
        *slot = tile[0];
    }
    sfc::fix_lorom_checksum(&mut notice)?;
    sfc::preflight(&notice)?;
    if let Some(core) = flag_path(args, "--core") {
        let run = crate::emu::drive(&core, &notice, None, 32, false, None)?;
        let frame = crate::emu::crop_black(run.frame.as_ref().ok_or("missing tile preview")?);
        if (frame.width, frame.height) != (256, 224) {
            return Err("unexpected tile preview size".into());
        }
        for (i, target) in held.iter().enumerate() {
            let (_, code) = nearest(target, &book);
            let tile = &book[usize::from(code & 1023)][usize::from(code >> 14)];
            for y in 0..8 {
                for x in 0..8 {
                    let index = (0..4)
                        .map(|p| {
                            usize::from((tile[16 * (p / 2) + 2 * y + p % 2] >> (7 - x)) & 1) << p
                        })
                        .sum::<usize>();
                    let c = map - 32 + 2 * index;
                    let rgb = u16::from_le_bytes([notice[c], notice[c + 1]]);
                    let px = frame.rgb[(i / 32 * 8 + y) * 256 + i % 32 * 8 + x];
                    if px
                        .into_iter()
                        .enumerate()
                        .any(|(p, v)| v.abs_diff((((rgb >> (p * 5)) & 31) * 255 / 31) as u8) > 8)
                    {
                        return Err(format!(
                            "tile preview colors differ at cell {i}, pixel {x},{y}"
                        ));
                    }
                }
            }
        }
        writeln!(
            report,
            "{} matched all 32768 reconstructed scene pixels.",
            core.display()
        )
        .unwrap();
        if let Some(path) = flag_path(args, "--capture") {
            crate::scene_tiles::publish_capture(&frame, &path)?;
        }
    } else if flag_path(args, "--capture").is_some() {
        return Err("--capture needs --core".into());
    }
    if let Some(out) = flag_path(args, "--out") {
        if out.extension().and_then(|s| s.to_str()) != Some("sfc") {
            return Err("expected .sfc output".into());
        }
        rombuild::publish_file(&out, &notice, args.iter().any(|s| s == "--force"))?;
        writeln!(
            report,
            "Held-out preview {}: {}",
            out.display(),
            sfc::sha256_hex(&notice)
        )
        .unwrap();
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn distance_counts_different_pixels_once_across_four_planes() {
        let tile = [0; 32];
        let mut a = tile;
        for i in [0, 1, 16, 17] {
            a[i] = 128;
        }
        assert_eq!(errors(&tile, &a), 1);
        let poses = variants(&a);
        for (i, pose) in poses.iter().enumerate() {
            assert_eq!(nearest(pose, &[poses]), (0, (i as u16) << 14));
        }
    }
}
