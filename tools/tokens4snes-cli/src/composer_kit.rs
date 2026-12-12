//! Metatile extraction and the ROM tables the cartridge composer reads.
//!
//! Every 16 by 16 cell of each kit source becomes a metatile with four
//! 8 by 8 tiles, a material mask, sixteen 4 by 4 material samples, four
//! edge sockets and the neighbours it had in the authored scene. The
//! cartridge and the Rust reference both read the packed bytes built here,
//! so a table bug shows up as a parity failure instead of a silent drift.
use super::art::{self, Bitmap, Canvas, Kit, E};
use std::collections::{BTreeMap, HashMap};

pub(crate) const META_BYTES: usize = 32;
pub(crate) const BLOCK_LAYER: usize = 1600;
pub(crate) const BLOCK_BYTES: usize = 2 * BLOCK_LAYER;
pub(crate) const PAL_TIME: usize = 192;
/// First BG tile after the blank tile and twenty blockout tiles.
const FIRST_KIT_TILE: usize = 21;
pub(crate) const PAINTER_BLOCK: usize = 126;
pub(crate) const PANEL: [u8; 3] = [2, 3, 6];
pub(crate) const BLOCKOUT_COLORS: [[u8; 3]; 6] = [[0, 0, 0], [12, 12, 17], [7, 11, 19], [13, 15, 9], [16, 12, 10], [10, 8, 9]];

pub(crate) const COAST: usize = 0;
pub(crate) const POND: usize = 1;
pub(crate) const INTERIOR: usize = 2;
pub(crate) const KIT_NAMES: [&str; 3] = ["COAST", "POND", "ROOM"];
/// Coast blockouts: horizon row index times two plus land.
pub(crate) const HORIZONS: [i32; 3] = [76, 108, 60];

pub(crate) struct Meta {
    pub px: [u8; 256],
    pub mat: [u8; 256],
    pub pal: u8,
    pub weight: u32,
}

pub(crate) struct Layer {
    pub metas: Vec<Meta>,
    pub adj_h: Vec<Vec<u16>>,
    pub adj_v: Vec<Vec<u16>>,
}

/// Majority material of each 4 by 4 block, ties to the lowest material.
pub(crate) fn samples(mat: &dyn Fn(usize, usize) -> u8) -> [u8; 16] {
    let mut s = [0u8; 16];
    for (i, out) in s.iter_mut().enumerate() {
        let (bx, by) = (i % 4 * 4, i / 4 * 4);
        let mut n = [0u8; 8];
        for y in 0..4 {
            for x in 0..4 {
                n[usize::from(mat(bx + x, by + y))] += 1;
            }
        }
        let mut best = 0;
        for m in 1..8 {
            if n[m] > n[best] {
                best = m;
            }
        }
        *out = best as u8;
    }
    s
}

fn extract(kit: &Kit, near: bool) -> Layer {
    let mut ids: HashMap<Vec<u8>, u16> = HashMap::new();
    let mut metas: Vec<Meta> = Vec::new();
    let mut adj_h: Vec<Vec<u16>> = Vec::new();
    let mut adj_v: Vec<Vec<u16>> = Vec::new();
    let mut add = |px: [u8; 256], mat: [u8; 256], pal: u8, metas: &mut Vec<Meta>| -> u16 {
        let mut key = px.to_vec();
        key.extend_from_slice(&mat);
        key.push(pal);
        let id = *ids.entry(key).or_insert_with(|| {
            metas.push(Meta { px, mat, pal, weight: 0 });
            (metas.len() - 1) as u16
        });
        metas[usize::from(id)].weight += 1;
        id
    };
    add([0; 256], [E; 256], 0, &mut metas);
    for src in &kit.sources {
        let c: &Canvas = if near { &src.bg1 } else { &src.bg2 };
        for flip in [false, true] {
            if flip && !kit.flips {
                continue;
            }
            let rows = c.h / 16;
            let mut grid = vec![0u16; rows * 16];
            for cy in 0..rows {
                for cx in 0..16 {
                    let (mut px, mut mat) = ([0u8; 256], [E; 256]);
                    for y in 0..16 {
                        for x in 0..16 {
                            let sx = if flip { 255 - (cx * 16 + x) } else { cx * 16 + x };
                            let i = (cy * 16 + y) * c.w + sx;
                            px[y * 16 + x] = c.idx[i];
                            mat[y * 16 + x] = c.mat[i];
                        }
                    }
                    grid[cy * 16 + cx] = add(px, mat, src.pal, &mut metas);
                }
            }
            adj_h.resize(metas.len(), Vec::new());
            adj_v.resize(metas.len(), Vec::new());
            for cy in 0..rows {
                for cx in 0..16 {
                    let a = grid[cy * 16 + cx];
                    if cx + 1 < 16 {
                        let b = grid[cy * 16 + cx + 1];
                        if !adj_h[usize::from(a)].contains(&b) {
                            adj_h[usize::from(a)].push(b);
                        }
                    }
                    if cy + 1 < rows {
                        let b = grid[(cy + 1) * 16 + cx];
                        if !adj_v[usize::from(a)].contains(&b) {
                            adj_v[usize::from(a)].push(b);
                        }
                    }
                }
            }
        }
    }
    adj_h.resize(metas.len(), Vec::new());
    adj_v.resize(metas.len(), Vec::new());
    for l in adj_h.iter_mut().chain(adj_v.iter_mut()) {
        l.sort_unstable();
    }
    Layer { metas, adj_h, adj_v }
}

fn mask(mat: &[u8; 256]) -> u8 {
    mat.iter().fold(0u8, |m, &c| m | (1 << c))
}

/// Edge sockets: the materials at four samples along each edge.
fn edges(mat: &[u8; 256]) -> [[u8; 4]; 4] {
    const SAMPLES: [usize; 4] = [1, 5, 10, 14];
    let mut s = [[0; 4]; 4];
    for (i, &k) in SAMPLES.iter().enumerate() {
        s[0][i] = mat[k];
        s[1][i] = mat[k * 16 + 15];
        s[2][i] = mat[15 * 16 + k];
        s[3][i] = mat[k * 16];
    }
    s
}

/// Pack an 8 by 8 4bpp tile from a pixel function.
pub(crate) fn tile4(pixel: impl Fn(usize, usize) -> u8) -> [u8; 32] {
    let mut tile = [0u8; 32];
    for y in 0..8 {
        for x in 0..8 {
            let color = pixel(x, y);
            for plane in 0..4 {
                tile[(plane / 2) * 16 + y * 2 + plane % 2] |= ((color >> plane) & 1) << (7 - x);
            }
        }
    }
    tile
}

/// A deduplicated 4bpp tile bank that also matches flipped copies.
pub(crate) struct TileBank {
    pub tiles: Vec<[u8; 32]>,
    ids: BTreeMap<[u8; 64], u16>,
}

impl TileBank {
    fn new() -> Self {
        Self { tiles: Vec::new(), ids: BTreeMap::new() }
    }
    /// Returns a tilemap word without the palette bits.
    fn add(&mut self, px: &[u8; 64]) -> u16 {
        for (flags, h, v) in [(0u16, false, false), (0x4000, true, false), (0x8000, false, true), (0xc000, true, true)] {
            let mut f = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    f[y * 8 + x] = px[(if v { 7 - y } else { y }) * 8 + if h { 7 - x } else { x }];
                }
            }
            if let Some(&id) = self.ids.get(&f) {
                return id | flags;
            }
        }
        let id = self.tiles.len() as u16;
        self.tiles.push(tile4(|x, y| px[y * 8 + x]));
        self.ids.insert(*px, id);
        id
    }
}

/// All bytes for one kit. Offsets inside SUBJ are byte offsets.
pub(crate) struct CartKit {
    pub meta: [Vec<u8>; 2],
    pub buck: [Vec<u8>; 2],
    pub bids: [Vec<u8>; 2],
    pub adj: [Vec<u8>; 2],
    pub block: Vec<u8>,
    pub subj: Vec<u8>,
    pub pal: Vec<u8>,
    pub bgchr: Vec<u8>,
    pub objchr: Vec<u8>,
    pub n_meta: [u16; 2],
    pub n_block: usize,
}

fn color(c: [u8; 3]) -> [u8; 2] {
    (u16::from(c[0]) | u16::from(c[1]) << 5 | u16::from(c[2]) << 10).to_le_bytes()
}

fn put16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_le_bytes());
}

fn targets(kind: usize, b: usize) -> (Vec<u8>, Vec<u8>) {
    match kind {
        COAST => art::coast_targets(HORIZONS[b / 2], b % 2 == 1),
        POND => art::pond_targets(),
        _ => art::interior_targets(b == 1),
    }
}

pub(crate) fn blockout_count(kind: usize) -> usize {
    match kind {
        COAST => 6,
        POND => 1,
        _ => 2,
    }
}

/// Blockout display: a darker top and left edge marks each 16 pixel cell.
fn blockout_tiles(bank: &mut TileBank) {
    for m in 1..6u8 {
        for q in 0..4 {
            let mut px = [0u8; 64];
            for y in 0..8 {
                for x in 0..8 {
                    let edge = (q & 1 == 0 && x == 0) || (q < 2 && y == 0);
                    px[y * 8 + x] = if edge { 5 + m } else { m };
                }
            }
            let id = bank.tiles.len() as u16;
            bank.tiles.push(tile4(|x, y| px[y * 8 + x]));
            let _ = id;
        }
    }
}

pub(crate) fn build(kind: usize) -> Result<CartKit, String> {
    let kit = match kind {
        COAST => art::coast(),
        POND => art::pond(),
        _ => art::interior(),
    };
    let layers = [extract(&kit, false), extract(&kit, true)];
    let mut bank = TileBank::new();
    bank.tiles.push([0; 32]);
    bank.ids.insert([0; 64], 0);
    blockout_tiles(&mut bank);
    assert_eq!(bank.tiles.len(), FIRST_KIT_TILE);
    let mut out = CartKit {
        meta: [Vec::new(), Vec::new()],
        buck: [Vec::new(), Vec::new()],
        bids: [Vec::new(), Vec::new()],
        adj: [Vec::new(), Vec::new()],
        block: Vec::new(),
        subj: Vec::new(),
        pal: Vec::new(),
        bgchr: Vec::new(),
        objchr: Vec::new(),
        n_meta: [0; 2],
        n_block: blockout_count(kind),
    };
    for (l, layer) in layers.iter().enumerate() {
        let mut socks: HashMap<[u8; 4], u8> = HashMap::new();
        let mut adj = Vec::new();
        let mut by_mask: BTreeMap<u8, Vec<u16>> = BTreeMap::new();
        for (id, m) in layer.metas.iter().enumerate() {
            let mut rec = Vec::with_capacity(META_BYTES);
            for q in 0..4 {
                let mut px = [0u8; 64];
                for y in 0..8 {
                    for x in 0..8 {
                        px[y * 8 + x] = m.px[(q / 2 * 8 + y) * 16 + q % 2 * 8 + x];
                    }
                }
                let word = bank.add(&px);
                let word = if word & 0x3ff == 0 { 0 } else { word | (2 + u16::from(m.pal)) << 10 };
                put16(&mut rec, word);
            }
            for e in edges(&m.mat) {
                let n = socks.len();
                let id = *socks.entry(e).or_insert(n as u8);
                if socks.len() > 255 {
                    return Err("socket dictionary exceeds 255 entries".into());
                }
                rec.push(id);
            }
            rec.push(mask(&m.mat));
            let uniform = m.px.iter().all(|&c| c == m.px[0]);
            let night = kit.night_only.is_some_and(|n| m.px.contains(&n));
            rec.push(u8::from(uniform) | u8::from(night) << 1 | (m.pal & 1) << 2);
            let wb = (2 * (31 - m.weight.max(1).leading_zeros())).min(12) as u8;
            rec.push(wb);
            rec.push(0);
            let s = samples(&|x, y| m.mat[y * 16 + x]);
            for k in 0..8 {
                rec.push(s[2 * k] | s[2 * k + 1] << 4);
            }
            let east = adj.len() as u16;
            for &b in &layer.adj_h[id] {
                put16(&mut adj, b);
            }
            let south = adj.len() as u16;
            for &b in &layer.adj_v[id] {
                put16(&mut adj, b);
            }
            put16(&mut rec, east);
            put16(&mut rec, south);
            rec.push(layer.adj_h[id].len() as u8);
            rec.push(layer.adj_v[id].len() as u8);
            rec.extend([0, 0]);
            assert_eq!(rec.len(), META_BYTES);
            out.meta[l].extend(rec);
            by_mask.entry(mask(&m.mat)).or_default().push(id as u16);
        }
        out.n_meta[l] = layer.metas.len() as u16;
        out.adj[l] = adj;
        out.buck[l].push(by_mask.len() as u8);
        out.buck[l].push(0);
        let mut start = 0u16;
        for (m, ids) in &by_mask {
            out.buck[l].push(*m);
            out.buck[l].push(0);
            put16(&mut out.buck[l], start);
            put16(&mut out.buck[l], ids.len() as u16);
            for &i in ids {
                put16(&mut out.bids[l], i);
            }
            start += ids.len() as u16;
        }
    }
    // Blockout targets: material mask, sixteen packed samples and the
    // first cell with an identical target, so a domain is built once.
    for b in 0..out.n_block {
        let (t2, t1) = targets(kind, b);
        for t in [&t2, &t1] {
            let mut masks = vec![0u8; 160];
            let mut samp = vec![[0u8; 8]; 160];
            for c in 0..160 {
                let (cx, cy) = (c % 16 * 16, c / 16 * 16);
                let at = |x: usize, y: usize| t[(cy + y) * 256 + cx + x];
                let mut mm = 0u8;
                for y in 0..16 {
                    for x in 0..16 {
                        mm |= 1 << at(x, y);
                    }
                }
                masks[c] = mm;
                let s = samples(&at);
                for k in 0..8 {
                    samp[c][k] = s[2 * k] | s[2 * k + 1] << 4;
                }
            }
            let mut class = vec![0u8; 160];
            for c in 0..160 {
                class[c] = (0..=c).find(|&d| masks[d] == masks[c] && samp[d] == samp[c]).unwrap() as u8;
            }
            out.block.extend(&masks);
            for s in &samp {
                out.block.extend(s);
            }
            out.block.extend(&class);
        }
    }
    assert_eq!(out.block.len(), out.n_block * BLOCK_BYTES);
    // Subjects and details. OBJ art is cut into 16 by 16 blocks; BG props
    // become BG1 tilemap entries that share the kit tile bank.
    let mut blocks: Vec<[u8; 256]> = Vec::new();
    let mut block_ids: HashMap<[u8; 256], u16> = HashMap::new();
    let mut obj_parts = |b: &Bitmap| -> Result<Vec<(u8, u8, u16)>, String> {
        let mut parts = Vec::new();
        for cy in 0..b.h.div_ceil(16) {
            for cx in 0..b.w.div_ceil(16) {
                let mut px = [0u8; 256];
                for y in 0..16 {
                    for x in 0..16 {
                        let (sx, sy) = (cx * 16 + x, cy * 16 + y);
                        if sx < b.w && sy < b.h {
                            px[y * 16 + x] = b.at(sx, sy);
                        }
                    }
                }
                if px.iter().all(|&c| c == 0) {
                    continue;
                }
                let n = blocks.len() as u16;
                let id = *block_ids.entry(px).or_insert(n);
                if id == n {
                    blocks.push(px);
                }
                if blocks.len() > PAINTER_BLOCK {
                    return Err("kit sprites exceed 126 OBJ blocks".into());
                }
                let tile = (id % 8) * 2 + (id / 8) * 32;
                parts.push(((cx * 16) as u8, (cy * 16) as u8, tile));
            }
        }
        Ok(parts)
    };
    let mut subj = vec![kit.subjects.len() as u8, kit.details.len() as u8];
    let table_at = subj.len();
    subj.resize(table_at + 2 * (kit.subjects.len() + kit.details.len()), 0);
    let mut variant = |subj: &mut Vec<u8>, b: &Bitmap, bg: Option<u8>, bank: &mut TileBank| -> Result<u16, String> {
        if b.w > 255 || b.h > 255 {
            return Err("subject larger than 255 pixels".into());
        }
        let parts: Vec<(u8, u8, u16)> = match bg {
            None => obj_parts(b)?,
            Some(pal) => {
                let mut v = Vec::new();
                for ty in 0..b.h.div_ceil(8) {
                    for tx in 0..b.w.div_ceil(8) {
                        let mut px = [0u8; 64];
                        for y in 0..8 {
                            for x in 0..8 {
                                let (sx, sy) = (tx * 8 + x, ty * 8 + y);
                                if sx < b.w && sy < b.h {
                                    px[y * 8 + x] = b.at(sx, sy);
                                }
                            }
                        }
                        if px.iter().all(|&c| c == 0) {
                            continue;
                        }
                        let word = bank.add(&px) | (2 + u16::from(pal)) << 10;
                        v.push((tx as u8, ty as u8, word));
                    }
                }
                v
            }
        };
        let at = subj.len() as u16;
        subj.push(b.w as u8);
        subj.push(b.h as u8);
        // Quarter-pixel weight keeps sixteen sprites' sum inside a word.
        let weight = b.opaque() / 4;
        if weight >= 4096 {
            return Err("subject weight exceeds the balance budget".into());
        }
        put16(subj, weight as u16);
        subj.push(parts.len() as u8);
        subj.push(0);
        let top_at = subj.len();
        put16(subj, 0);
        for (dx, dy, w) in &parts {
            subj.push(*dx);
            subj.push(*dy);
            put16(subj, *w);
        }
        let tops = subj.len() as u16;
        subj[top_at..top_at + 2].copy_from_slice(&tops.to_le_bytes());
        subj.extend(b.tops());
        Ok(at)
    };
    for (i, s) in kit.subjects.iter().enumerate() {
        let at = subj.len() as u16;
        subj[table_at + 2 * i..table_at + 2 * i + 2].copy_from_slice(&at.to_le_bytes());
        let tablecase = matches!(s.key, art::K_TABLE | art::K_CASE);
        subj.extend([
            s.key,
            s.ground,
            s.embed,
            s.depth,
            u8::from(s.bg) | u8::from(s.bg_tiles) << 1 | u8::from(s.alt_pal.is_some()) << 2 | u8::from(tablecase) << 3,
            s.pal,
            s.alt_pal.unwrap_or(s.pal),
            s.variants.len() as u8,
        ]);
        let vt = subj.len();
        subj.resize(vt + 2 * s.variants.len(), 0);
        for (k, b) in s.variants.iter().enumerate() {
            let off = variant(&mut subj, b, s.bg_tiles.then_some(s.pal), &mut bank)?;
            subj[vt + 2 * k..vt + 2 * k + 2].copy_from_slice(&off.to_le_bytes());
        }
    }
    for (i, d) in kit.details.iter().enumerate() {
        let at = subj.len() as u16;
        let slot = table_at + 2 * (kit.subjects.len() + i);
        subj[slot..slot + 2].copy_from_slice(&at.to_le_bytes());
        let times = d.times.iter().enumerate().fold(0u8, |m, (t, &on)| m | (u8::from(on) << t));
        subj.extend([d.need, d.count, d.ymin, d.ymax, times, d.pal]);
        let vt = subj.len();
        subj.extend([0, 0]);
        let off = variant(&mut subj, &d.bmp, None, &mut bank)?;
        subj[vt..vt + 2].copy_from_slice(&off.to_le_bytes());
    }
    out.subj = subj;
    // OBJ sheet: 512 tiles, blocks 126 and 127 hold the painter.
    let mut sheet = vec![[0u8; 32]; 512];
    let mut all = blocks.clone();
    all.resize(PAINTER_BLOCK, [0; 256]);
    for frame in art::PAINTER {
        let b = Bitmap::rows(&frame);
        let mut px = [0u8; 256];
        px.copy_from_slice(&b.px);
        all.push(px);
    }
    for (id, px) in all.iter().enumerate() {
        for q in 0..4 {
            let t = (id % 8) * 2 + (id / 8) * 32 + (q % 2) + (q / 2) * 16;
            sheet[t] = tile4(|x, y| px[(q / 2 * 8 + y) * 16 + q % 2 * 8 + x]);
        }
    }
    out.objchr = sheet.concat();
    if bank.tiles.len() > 1024 {
        return Err(format!("{} kit needs {} BG tiles, more than 1024", KIT_NAMES[kind], bank.tiles.len()));
    }
    out.bgchr = bank.tiles.concat();
    // Palettes and the HDMA sky for each time of day.
    for t in 0..3 {
        let mut p = Vec::with_capacity(PAL_TIME);
        for k in 0..2 {
            let pal = kit.bg[t].get(k).unwrap_or(&kit.bg[t][0]);
            for c in pal {
                p.extend(color(*c));
            }
        }
        for k in 0..2 {
            let pal = kit.obj[t].get(k).unwrap_or(&kit.obj[t][0]);
            for c in pal {
                p.extend(color(*c));
            }
        }
        let mut stops = kit.sky[t].clone();
        stops.push((160, PANEL));
        for (i, &(y, c)) in stops.iter().enumerate() {
            let next = stops.get(i + 1).map_or(224, |s| s.0 as usize);
            let mut left = next - y as usize;
            while left > 0 {
                let n = left.min(127);
                p.push(n as u8);
                p.extend([0, 0]);
                p.extend(color(c));
                left -= n;
            }
        }
        p.push(0);
        if p.len() > PAL_TIME {
            return Err("sky table exceeds its slot".into());
        }
        p.resize(PAL_TIME, 0);
        out.pal.extend(p);
    }
    Ok(out)
}

/// Read helpers shared by the reference and the tests.
impl CartKit {
    pub fn meta(&self, l: usize, id: u16) -> &[u8] {
        let at = usize::from(id) * META_BYTES;
        &self.meta[l][at..at + META_BYTES]
    }
    pub fn word(&self, l: usize, id: u16, q: usize) -> u16 {
        let m = self.meta(l, id);
        u16::from_le_bytes([m[2 * q], m[2 * q + 1]])
    }
    pub fn sock(&self, l: usize, id: u16, d: usize) -> u8 {
        self.meta(l, id)[8 + d]
    }
    pub fn flags(&self, l: usize, id: u16) -> u8 {
        self.meta(l, id)[13]
    }
    pub fn wb(&self, l: usize, id: u16) -> u8 {
        self.meta(l, id)[14]
    }
    pub fn packed(&self, l: usize, id: u16) -> [u8; 8] {
        self.meta(l, id)[16..24].try_into().unwrap()
    }
    pub fn sample(&self, l: usize, id: u16, s: usize) -> u8 {
        (self.meta(l, id)[16 + s / 2] >> (4 * (s % 2))) & 15
    }
    pub fn adj(&self, l: usize, id: u16, south: bool) -> Vec<u16> {
        let m = self.meta(l, id);
        let off = usize::from(u16::from_le_bytes(if south { [m[26], m[27]] } else { [m[24], m[25]] }));
        let n = usize::from(if south { m[29] } else { m[28] });
        (0..n).map(|k| u16::from_le_bytes([self.adj[l][off + 2 * k], self.adj[l][off + 2 * k + 1]])).collect()
    }
    /// Buckets: (mask, start, count) in ascending mask order.
    pub fn buckets(&self, l: usize) -> Vec<(u8, u16, u16)> {
        let b = &self.buck[l];
        (0..usize::from(b[0]))
            .map(|k| {
                let r = &b[2 + 6 * k..8 + 6 * k];
                (r[0], u16::from_le_bytes([r[2], r[3]]), u16::from_le_bytes([r[4], r[5]]))
            })
            .collect()
    }
    pub fn bid(&self, l: usize, k: u16) -> u16 {
        let at = 2 * usize::from(k);
        u16::from_le_bytes([self.bids[l][at], self.bids[l][at + 1]])
    }
    pub fn target_mask(&self, b: usize, l: usize, c: usize) -> u8 {
        self.block[b * BLOCK_BYTES + l * BLOCK_LAYER + c]
    }
    pub fn target_packed(&self, b: usize, l: usize, c: usize) -> [u8; 8] {
        let at = b * BLOCK_BYTES + l * BLOCK_LAYER + 160 + 8 * c;
        self.block[at..at + 8].try_into().unwrap()
    }
    pub fn target_class(&self, b: usize, l: usize, c: usize) -> usize {
        usize::from(self.block[b * BLOCK_BYTES + l * BLOCK_LAYER + 1440 + c])
    }
    pub fn u16_at(&self, off: usize) -> u16 {
        u16::from_le_bytes([self.subj[off], self.subj[off + 1]])
    }
    pub fn n_subjects(&self) -> usize {
        usize::from(self.subj[0])
    }
    pub fn n_details(&self) -> usize {
        usize::from(self.subj[1])
    }
    pub fn subject_off(&self, i: usize) -> usize {
        usize::from(self.u16_at(2 + 2 * i))
    }
    pub fn detail_off(&self, i: usize) -> usize {
        usize::from(self.u16_at(2 + 2 * (self.n_subjects() + i)))
    }
}

/// Material names for tests and reports.
#[cfg(test)]
pub(crate) const MATERIALS: [u8; 6] = [E, art::FAR, art::WATER, art::LAND, art::WALL, art::FLOOR];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kits_fit_their_tile_banks_and_sockets() {
        for kind in [COAST, POND, INTERIOR] {
            let k = build(kind).unwrap();
            assert!(k.bgchr.len() <= 32 * 1024);
            assert_eq!(k.objchr.len(), 16 * 1024);
            assert!(k.meta[0].len() <= 32 * 1024 && k.block.len() <= 32 * 1024 && k.subj.len() <= 32 * 1024);
            assert_eq!(k.word(0, 0, 0), 0, "metatile 0 is empty");
            assert_eq!(k.flags(0, 0) & 1, 1);
            let total: u16 = k.buckets(0).iter().map(|b| b.2).sum();
            assert_eq!(total, k.n_meta[0]);
            assert!(MATERIALS.contains(&k.sample(0, 1, 0)));
        }
    }
}
