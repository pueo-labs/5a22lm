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

fn ink(tile: &Tile, x: usize, y: usize) -> u8 {
    (0..4)
        .map(|p| ((tile[16 * (p / 2) + 2 * y + p % 2] >> (7 - x)) & 1) << p)
        .sum()
}

fn two_inks(tile: &Tile) -> [u8; 2] {
    let mut counts = [0u8; 16];
    for y in 0..8 {
        for x in 0..8 {
            counts[ink(tile, x, y) as usize] += 1;
        }
    }
    let mut order = std::array::from_fn::<_, 16, _>(|i| i as u8);
    order.sort_by_key(|&i| (std::cmp::Reverse(counts[i as usize]), i));
    [order[0], order[1]]
}

// Fix the mask vocabulary on stage only. The encoder may spend seven
// additional palette banks on the target picture's own most frequent pairs.
fn shape_book(
    train: &[(Tile, usize)],
    held: &[Tile],
    solids: &[[Tile; 4]],
) -> (Vec<[Tile; 4]>, Vec<[u8; 2]>) {
    let mut masks = BTreeMap::new();
    for (tile, count) in train {
        let primary = two_inks(tile)[0];
        let mut mask = [0u8; 32];
        for y in 0..8 {
            for x in 0..8 {
                let plane = usize::from(ink(tile, x, y) != primary);
                mask[2 * y + plane] |= 128 >> x;
            }
        }
        if mask.iter().skip(1).step_by(2).all(|&b| b == 0) {
            continue;
        }
        let canonical = variants(&mask).into_iter().min().unwrap();
        *masks.entry(canonical).or_insert(0usize) += count;
    }
    let mut ranked: Vec<_> = masks.into_iter().collect();
    ranked.sort_by_key(|&(tile, n)| (std::cmp::Reverse(n), tile));
    let mut book = solids.to_vec();
    for (mask, _) in ranked.into_iter().take(48) {
        book.push(variants(&mask));
    }
    let mut pairs = BTreeMap::new();
    for tile in held {
        let pair = two_inks(tile);
        // A solid tile already has an exact encoding in bank zero.
        if (0..8).any(|y| (0..8).any(|x| ink(tile, x, y) == pair[1])) {
            *pairs.entry(pair).or_insert(0usize) += 1;
        }
    }
    let mut pairs: Vec<_> = pairs.into_iter().collect();
    pairs.sort_by_key(|&(pair, n)| (std::cmp::Reverse(n), pair));
    (
        book,
        pairs.into_iter().take(7).map(|(pair, _)| pair).collect(),
    )
}

// Candidate patterns in original ink space keep the framebuffer oracle
// independent of the palette RAM layout and tilemap words written to the ROM.
fn recolor(mask: &Tile, pair: [u8; 2]) -> Tile {
    let mut out = [0u8; 32];
    for y in 0..8 {
        for p in 0..4 {
            for side in 0..2 {
                if pair[side] & (1 << p) != 0 {
                    out[16 * (p / 2) + 2 * y + p % 2] |= mask[2 * y + side];
                }
            }
        }
    }
    out
}

pub(crate) fn run(repo: &Path, args: &[String]) -> Result<String, String> {
    let stage = crate::stage::image(repo, crate::stage::Volunteer::Learned)?;
    let map = asset_start(&stage, b"TOKENS4SNES-STAGE\0")? + 64;
    let training = scene(&stage, map, 4096, map + 8192)?;
    let mut counts = BTreeMap::new();
    for tile in training {
        *counts
            .entry(variants(&tile).into_iter().min().unwrap())
            .or_insert(0usize) += 1;
    }
    let shapes = args.iter().any(|s| s == "--shape-palettes");
    let mut notice =
        crate::notice::board_image(repo, if shapes { &["PICTURE_BANKS"] } else { &[] })?;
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
    let mut reference = Vec::with_capacity(held.len());
    if shapes {
        let (fitted, pairs) = shape_book(&samples, &held, &book[..16]);
        book = fitted;
        let mut choices: Vec<(u16, Tile)> = book[..16]
            .iter()
            .enumerate()
            .map(|(i, v)| (i as u16, v[0]))
            .collect();
        for (bank, &pair) in pairs.iter().enumerate() {
            for (slot, &color) in pair.iter().enumerate() {
                let src = map - 32 + 2 * usize::from(color);
                let dst = atlas + 8192 + 32 * bank + 2 * (slot + 1);
                notice.copy_within(src..src + 2, dst);
            }
            for (id, poses) in book.iter().enumerate().skip(16) {
                for (pose, tile) in poses.iter().enumerate() {
                    let entry = id as u16 | (((bank + 1) as u16) << 10) | ((pose as u16) << 14);
                    choices.push((entry, recolor(tile, pair)));
                }
            }
        }
        let mut wrong = 0usize;
        let mut exact = 0;
        for (i, target) in held.iter().enumerate() {
            let (entry, tile) = choices
                .iter()
                .min_by_key(|(word, tile)| (errors(target, tile), *word))
                .unwrap();
            let e = errors(target, tile);
            wrong += usize::from(e);
            exact += usize::from(e == 0);
            let word = (*entry & !1023) | ((*entry & 1023) + 28);
            notice[map + 2 * i..map + 2 * i + 2].copy_from_slice(&word.to_le_bytes());
            reference.push(*tile);
        }
        writeln!(report,"Separate shapes and {} target palette pairs, {} atlas bytes: {}/32768 palette indices correct; {exact}/512 exact tiles.",pairs.len(),book.len()*32,32768-wrong).unwrap();
    } else {
        for target in &held {
            let (_, code) = nearest(target, &book);
            reference.push(book[usize::from(code & 1023)][usize::from(code >> 14)]);
        }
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
        for (i, tile) in reference.iter().enumerate() {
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
