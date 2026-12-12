//! Scene Composer kits, ported from the project's own scene painters.
//!
//! Each port keeps the authored coordinates and shapes of its source
//! (midnight.rs Cape Orion, ferry_art.rs east harbor, turtle_art.rs pond,
//! notice.rs room and museum_art.rs gallery), but paints into kit colour
//! roles and separates far scenery (BG2), near ground (BG1) and subjects
//! (OBJ or BG1 props) so the cartridge can recombine them. Every surface
//! pixel also carries a material, which is what the cartridge composer reads.

pub(crate) const E: u8 = 0;
pub(crate) const FAR: u8 = 1;
pub(crate) const WATER: u8 = 2;
pub(crate) const LAND: u8 = 3;
pub(crate) const WALL: u8 = 4;
pub(crate) const FLOOR: u8 = 5;

pub(crate) type Pal = [[u8; 3]; 16];
pub(crate) const DAY: usize = 0;
pub(crate) const DUSK: usize = 1;
pub(crate) const NIGHT: usize = 2;

/// Ground codes shared with the cartridge.
pub(crate) const G_LAND: u8 = 0;
pub(crate) const G_WATER: u8 = 1;
pub(crate) const G_FLOOR: u8 = 2;
pub(crate) const G_SKY: u8 = 3;
pub(crate) const G_WALL: u8 = 4;

#[derive(Clone)]
pub(crate) struct Canvas {
    pub w: usize,
    pub h: usize,
    pub idx: Vec<u8>,
    pub mat: Vec<u8>,
    pub m: u8,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, idx: vec![0; w * h], mat: vec![E; w * h], m: E }
    }
    pub fn p(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            let i = y as usize * self.w + x as usize;
            self.idx[i] = c;
            self.mat[i] = if c == 0 { E } else { self.m };
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.p(xx, yy, c);
            }
        }
    }
    pub fn span(&mut self, l: i32, r: i32, y: i32, c: u8) {
        for x in l..=r {
            self.p(x, y, c);
        }
    }
    pub fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for dy in -h..=h {
            for dx in -w..=w {
                if dx * dx * h * h + dy * dy * w * w <= w * w * h * h {
                    self.p(x + dx, y + dy, c);
                }
            }
        }
    }
    pub fn line(&mut self, x: i32, y: i32, xx: i32, yy: i32, c: u8) {
        let d = (xx - x).abs().max((yy - y).abs()).max(1);
        for i in 0..=d {
            self.p(x + (xx - x) * i / d, y + (yy - y) * i / d, c);
        }
    }
    pub fn get(&self, x: usize, y: usize) -> u8 {
        self.idx[y * self.w + x]
    }
    pub fn trim(&self) -> Bitmap {
        let (mut x0, mut y0, mut x1, mut y1) = (self.w, self.h, 0, 0);
        for y in 0..self.h {
            for x in 0..self.w {
                if self.get(x, y) != 0 {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        assert!(x0 <= x1, "empty subject");
        let mut b = Bitmap::new(x1 - x0 + 1, y1 - y0 + 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                b.px[(y - y0) * b.w + x - x0] = self.get(x, y);
            }
        }
        b
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Bitmap {
    pub w: usize,
    pub h: usize,
    pub px: Vec<u8>,
}

impl Bitmap {
    pub fn new(w: usize, h: usize) -> Self {
        Self { w, h, px: vec![0; w * h] }
    }
    pub fn at(&self, x: usize, y: usize) -> u8 {
        self.px[y * self.w + x]
    }
    pub fn rows(rows: &[&str]) -> Self {
        let w = rows[0].len();
        let mut b = Self::new(w, rows.len());
        for (y, r) in rows.iter().enumerate() {
            assert_eq!(r.len(), w, "ragged sprite row {y}");
            for (x, c) in r.bytes().enumerate() {
                b.px[y * w + x] = match c {
                    b'0'..=b'9' => c - b'0',
                    b'a'..=b'f' => c - b'a' + 10,
                    _ => 0,
                };
            }
        }
        b
    }
    pub fn scale(&self, s: usize) -> Self {
        let mut b = Self::new(self.w * s, self.h * s);
        for y in 0..b.h {
            for x in 0..b.w {
                b.px[y * b.w + x] = self.at(x / s, y / s);
            }
        }
        b
    }
    /// First opaque row of each column, 0 for an empty column.
    pub fn tops(&self) -> Vec<u8> {
        (0..self.w).map(|x| (0..self.h).find(|&y| self.at(x, y) != 0).unwrap_or(0) as u8).collect()
    }
    pub fn opaque(&self) -> usize {
        self.px.iter().filter(|&&c| c != 0).count()
    }
}

/// One kit subject: concept key, ground, embed depth and drawn variants.
#[derive(Clone)]
pub(crate) struct Subject {
    pub key: u8,
    pub variants: Vec<Bitmap>,
    pub pal: u8,
    pub alt_pal: Option<u8>,
    pub ground: u8,
    /// Logical background prop (the prototype stamps these into BG1).
    pub bg: bool,
    /// Drawn into the BG1 tilemap on the cartridge (interior furniture).
    pub bg_tiles: bool,
    pub embed: u8,
    pub depth: u8,
}

#[derive(Clone)]
pub(crate) struct Detail {
    pub bmp: Bitmap,
    pub pal: u8,
    pub need: u8,
    pub count: u8,
    pub ymin: u8,
    pub ymax: u8,
    pub times: [bool; 3],
}

pub(crate) struct Source {
    pub bg2: Canvas,
    pub bg1: Canvas,
    pub pal: u8,
}

pub(crate) struct Kit {
    pub sources: Vec<Source>,
    pub bg: [Vec<Pal>; 3],
    pub obj: [Vec<Pal>; 3],
    pub sky: [Vec<(u8, [u8; 3])>; 3],
    pub subjects: Vec<Subject>,
    pub details: Vec<Detail>,
    pub night_only: Option<u8>,
    pub flips: bool,
}

// Concept keys shared by the planner lexicon, the subject tables and the
// on-screen names. Their order is the cartridge's name table order.
pub(crate) const K_LIGHTHOUSE: u8 = 0;
pub(crate) const K_FERRY: u8 = 1;
pub(crate) const K_PIER: u8 = 2;
pub(crate) const K_BOAT: u8 = 3;
pub(crate) const K_SAILBOAT: u8 = 4;
pub(crate) const K_PINE: u8 = 5;
pub(crate) const K_MOON: u8 = 6;
pub(crate) const K_SUN: u8 = 7;
pub(crate) const K_TURTLE: u8 = 8;
pub(crate) const K_LOG: u8 = 9;
pub(crate) const K_BIRD: u8 = 10;
pub(crate) const K_WILLOW: u8 = 11;
pub(crate) const K_KETTLE: u8 = 12;
pub(crate) const K_LAMP: u8 = 13;
pub(crate) const K_TABLE: u8 = 14;
pub(crate) const K_BELL: u8 = 15;
pub(crate) const K_LANTERN: u8 = 16;
pub(crate) const K_KEY: u8 = 17;
pub(crate) const K_CASE: u8 = 18;
pub(crate) const K_WINDOW: u8 = 19;
pub(crate) const K_DOOR: u8 = 20;
pub(crate) const K_FOX: u8 = 21;
pub(crate) const K_BOARD: u8 = 22;
pub(crate) const NAMES: [&str; 23] = [
    "LIGHTHOUSE", "FERRY", "PIER", "BOAT", "SAILBOAT", "PINE", "MOON", "SUN", "TURTLE", "LOG", "BIRD",
    "WILLOW", "KETTLE", "LAMP", "TABLE", "BELL", "LANTERN", "KEY", "CASE", "WINDOW", "DOOR", "FOX", "BOARD",
];

fn subj(key: u8, variants: Vec<Bitmap>, pal: u8, ground: u8) -> Subject {
    Subject { key, variants, pal, alt_pal: None, ground, bg: false, bg_tiles: false, embed: 1, depth: 10 }
}

// ---------------------------------------------------------------- coast kit

// BG roles: 1 star, 2 far hill, 3 far rim, 4 horizon glow, 5..7 water deep..light,
// 8 glint, 9..11 land dark..rim, 12 rock, 13 land accent, 14 warm, 15 foam.
const COAST_BG: [Pal; 3] = [
    [[0, 0, 0], [26, 28, 30], [10, 15, 13], [14, 19, 15], [26, 28, 28], [6, 11, 19], [9, 15, 22], [14, 20, 25],
     [28, 30, 31], [10, 12, 8], [15, 17, 10], [21, 22, 13], [9, 9, 8], [18, 21, 10], [30, 26, 16], [30, 31, 31]],
    [[0, 0, 0], [26, 22, 22], [8, 6, 12], [12, 9, 14], [30, 24, 15], [5, 6, 12], [9, 9, 16], [16, 13, 18],
     [30, 22, 13], [4, 3, 7], [9, 6, 10], [16, 10, 11], [6, 4, 8], [13, 9, 10], [29, 21, 12], [27, 24, 24]],
    [[0, 0, 0], [20, 18, 20], [3, 6, 10], [6, 9, 14], [15, 15, 19], [3, 6, 10], [5, 10, 13], [8, 14, 16],
     [20, 18, 20], [2, 4, 6], [8, 8, 11], [13, 12, 13], [5, 5, 8], [10, 11, 12], [25, 20, 13], [24, 24, 26]],
];
// OBJ roles: 1 outline, 2..4 stone, 5 lamp, 6 lamp hot, 7 timber dark, 8 timber,
// 9 hull, 10 hull dark, 11 sail, 12 pine dark, 13 pine, 14 moon or sun, 15 glass.
const COAST_OBJ: [Pal; 3] = [
    [[0, 0, 0], [5, 5, 7], [14, 14, 16], [22, 22, 22], [29, 29, 27], [28, 18, 8], [31, 27, 14], [10, 7, 6],
     [21, 15, 10], [25, 8, 7], [16, 5, 5], [30, 29, 25], [5, 11, 8], [9, 17, 11], [31, 30, 24], [12, 17, 24]],
    [[0, 0, 0], [4, 2, 6], [12, 8, 12], [19, 13, 15], [27, 20, 19], [30, 22, 12], [31, 28, 18], [8, 5, 8],
     [17, 11, 11], [24, 9, 8], [14, 5, 6], [28, 23, 20], [4, 7, 8], [8, 12, 10], [31, 27, 18], [10, 9, 16]],
    [[0, 0, 0], [2, 4, 6], [8, 8, 11], [13, 12, 13], [18, 16, 16], [25, 20, 13], [30, 26, 17], [5, 4, 6],
     [11, 9, 9], [16, 7, 7], [9, 4, 5], [20, 19, 19], [2, 6, 6], [4, 9, 8], [24, 22, 18], [7, 9, 14]],
];
// Palette swap for a second hull: only roles 9 and 10 change.
const COAST_HULL_ALT: [[[u8; 3]; 2]; 3] = [[[8, 12, 22], [4, 7, 14]], [[10, 9, 18], [6, 5, 11]], [[6, 8, 14], [3, 4, 9]]];
const COAST_SKY: [&[(u8, [u8; 3])]; 3] = [
    &[(0, [12, 19, 28]), (24, [15, 22, 29]), (44, [19, 25, 30]), (60, [23, 27, 30]), (72, [26, 29, 30])],
    &[(0, [7, 6, 14]), (20, [12, 8, 15]), (36, [19, 11, 14]), (50, [26, 15, 12]), (62, [29, 21, 13]), (70, [30, 25, 16])],
    &[(0, [3, 5, 10]), (20, [4, 7, 13]), (43, [6, 9, 15]), (60, [9, 12, 17])],
];

/// Cape Orion (midnight.rs), shore only.
fn cape_orion() -> Source {
    let (mut far, mut near) = (Canvas::new(256, 128), Canvas::new(256, 128));
    far.m = FAR;
    far.span(0, 255, 72, 4);
    for y in 73..76 {
        far.span(0, 255, y, 4);
    }
    far.m = WATER;
    for y in 76..128 {
        far.span(0, 255, y, match y { 76..=85 => 7, 86..=102 => 6, _ => 5 });
    }
    far.m = E;
    for (x, y) in [(9, 17), (26, 37), (41, 10), (55, 24), (84, 32), (103, 8), (117, 46), (132, 18), (148, 9),
                   (164, 39), (190, 12), (208, 30), (232, 6), (245, 40)] {
        far.p(x, y, 1);
    }
    far.m = FAR;
    for x in 102_i32..256 {
        let ridge = 75 - (12 - (x - 160).abs() / 3).max(0) - (7 - (x - 231).abs() / 4).max(0);
        for y in ridge..76 {
            far.p(x, y, if y == ridge { 3 } else { 2 });
        }
    }
    far.m = WATER;
    let mut state = 19_u32;
    for y in 79..126 {
        for _ in 0..4 {
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let x = (state >> 24) as i32;
            far.span(x, x + 1 + (y - 76) / 9, y, if y < 99 { 7 } else { 6 });
        }
        if y % 3 == 0 {
            let x = 179 + (state % 11) as i32;
            far.span(x, x + 1 + (y - 76) / 8, y, if y < 93 { 8 } else { 7 });
        }
    }
    near.m = LAND;
    for x in 0..147 {
        let rim = if x < 42 { 84 - x / 9 } else if x < 82 { 79 + (x - 42) / 12 } else { 82 + (x - 82) / 2 };
        for y in rim..128 {
            near.p(x, y, if y == rim { 11 } else if y < rim + 3 { 10 } else { 9 });
        }
    }
    for x in 84..111 {
        near.p(x, 84 + (x - 84) / 4, 11);
    }
    Source { bg2: far, bg1: near, pal: 0 }
}

/// East harbor (ferry_art.rs), dropped 13 lines so its waterline meets
/// Cape Orion's at scanline 76 inside a metatile.
fn east_harbor() -> Source {
    let mut far = Canvas::new(256, 128);
    for y2 in 0..128_i32 {
        let y = y2 - 13;
        for x in 0..256_i32 {
            if y < 19 {
                continue;
            }
            let hills = 44 + (x.abs_diff(64).min(45) / 3) as i32 + ((x + 3) / 13) % 3;
            if y < hills {
                continue;
            } else if y < 63 {
                far.m = FAR;
                far.p(x, y2, if y == hills { 3 } else { 2 });
            } else {
                far.m = WATER;
                let wave = y >= 65 && (x + (y / 4) * 13) % 39 < 9 && y % 5 == 1;
                far.p(x, y2, if wave { 7 } else { 6 });
            }
        }
    }
    Source { bg2: far, bg1: Canvas::new(256, 128), pal: 0 }
}

fn cape_lighthouse(house: bool) -> Bitmap {
    let mut s = Canvas::new(256, 128);
    s.m = LAND;
    let m = |c: u8| c - 9;
    for y in 36..82 {
        let half = 4 + (y - 36) / 10;
        s.span(52 - half, 52 + half, y, m(11));
        s.span(53 - half, 53, y, m(if (52..60).contains(&y) { 11 } else { 13 }));
        s.span(54, 51 + half, y, m(if (52..60).contains(&y) { 10 } else { 12 }));
    }
    for y in 29..35 {
        s.span(47, 57, y, m(10));
        if (30..34).contains(&y) {
            s.span(48, 51, y, m(15));
            s.span(53, 56, y, m(14));
        }
    }
    for y in 25..29 {
        s.span(52 - (y - 25) * 2, 52 + (y - 25) * 2, y, m(11));
    }
    s.p(52, 23, m(14));
    s.span(45, 59, 35, m(10));
    s.span(45, 59, 36, m(12));
    for y in [44, 65, 76] {
        s.span(51, 52, y, m(10));
        s.span(51, 52, y + 1, m(10));
    }
    if house {
        for y in 68..82 {
            s.span(60, 79, y, m(11));
        }
        for y in 63..69 {
            s.span(59 + (68 - y), 81 - (68 - y), y, m(10));
        }
        s.span(68, 70, 72, m(14));
        s.span(68, 70, 73, m(14));
    }
    s.trim()
}

fn cape_moon() -> Bitmap {
    let mut s = Canvas::new(32, 32);
    s.m = LAND;
    for y in -7_i32..=7 {
        for x in -7_i32..=7 {
            if x * x + y * y <= 49 && (x - 3) * (x - 3) + (y + 2) * (y + 2) > 43 {
                s.p(16 + x, 16 + y, 14);
            }
        }
    }
    s.trim()
}

fn harbor_sun() -> Bitmap {
    let mut s = Canvas::new(32, 32);
    s.m = LAND;
    for y in 0..32_i32 {
        for x in 0..32_i32 {
            if (x - 16).pow(2) + (y - 16).pow(2) < 46 {
                s.p(x, y, 14);
            }
        }
    }
    s.trim()
}

fn harbor_ferry() -> Bitmap {
    let mut s = Canvas::new(256, 128);
    s.m = LAND;
    for y in 70..=81_i32 {
        for x in (47 + (y - 70))..=(147 - (y - 70)) {
            s.p(x, y, 7);
        }
    }
    s.rect(49, 70, 97, 3, 9);
    s.rect(65, 58, 58, 12, 4);
    for x in 70..=116 {
        if (x - 70) % 10 < 6 {
            s.rect(x, 60, 1, 6, 15);
        }
    }
    s.rect(62, 55, 64, 3, 7);
    s.rect(85, 47, 7, 8, 9);
    s.trim()
}

fn harbor_pier() -> Bitmap {
    let mut s = Canvas::new(256, 128);
    s.m = LAND;
    s.rect(198, 58, 28, 4, 7);
    s.rect(198, 58, 28, 1, 8);
    for x in [200, 218] {
        s.rect(x, 62, 3, 13, 7);
    }
    s.trim()
}

fn harbor_lighthouse() -> Bitmap {
    let mut s = Canvas::new(256, 128);
    s.m = LAND;
    s.rect(208, 36, 8, 22, 4);
    s.rect(208, 42, 8, 4, 9);
    for y in 32..=36 {
        for x in 0..256_i32 {
            if x.abs_diff(212) as i32 <= y - 31 {
                s.p(x, y, 7);
            }
        }
    }
    s.trim()
}

fn boat(cabin: bool) -> Bitmap {
    let mut s = Canvas::new(40, 24);
    s.m = LAND;
    let w = 26;
    for r in 0..6_i32 {
        let (l, rr) = (4 + r, 4 + w - 1 - r);
        s.span(l, rr, 12 + r, if r == 0 { 8 } else if r < 4 { 9 } else { 10 });
        s.p(l, 12 + r, 1);
        s.p(rr, 12 + r, 1);
    }
    s.span(10, 4 + w - 7, 18, 1);
    s.span(4, 4 + w - 1, 11, 1);
    if cabin {
        s.rect(15, 4, 9, 7, 3);
        s.rect(15, 4, 9, 1, 1);
        s.rect(15, 4, 1, 7, 4);
        s.rect(17, 6, 5, 2, 15);
    } else {
        s.line(9, 10, 22, 6, 7);
    }
    s.trim()
}

fn sailboat() -> Bitmap {
    let mut s = Canvas::new(40, 48);
    s.m = LAND;
    for y in 4..25_i32 {
        let reach = (y - 4) * 10 / 20;
        s.span(14, 14 + reach, y, 11);
        s.p(14 + reach, y, 4);
    }
    for y in 9..25_i32 {
        let reach = (y - 9) * 7 / 16;
        s.span(12 - reach, 12, y, 11);
        s.p(12 - reach, y, 3);
    }
    s.rect(13, 1, 1, 26, 7);
    s.rect(14, 1, 3, 2, 9);
    s.span(13, 24, 25, 7);
    for r in 0..5_i32 {
        let (l, rr) = (2 + r, 25 - r);
        s.span(l, rr, 27 + r, if r == 0 { 8 } else if r < 3 { 9 } else { 10 });
        s.p(l, 27 + r, 1);
        s.p(rr, 27 + r, 1);
    }
    s.span(1, 26, 26, 1);
    s.trim()
}

fn pine() -> Bitmap {
    let mut s = Canvas::new(32, 48);
    s.m = LAND;
    s.rect(14, 33, 3, 8, 7);
    s.rect(14, 33, 1, 8, 8);
    for (top, th, hw) in [(0_i32, 13_i32, 5_i32), (8, 14, 8), (17, 17, 11)] {
        for i in 0..th {
            let w = hw * (i + 1) / th;
            s.span(15 - w, 15, top + i, if i == th - 1 { 12 } else { 13 });
            s.span(16, 15 + w, top + i, 12);
            s.p(15 - w, top + i, 1);
            s.p(15 + w, top + i, 1);
        }
    }
    s.trim()
}

fn gull() -> Bitmap {
    Bitmap::rows(&["9.....9", ".9...9.", "..999.."])
}

pub(crate) fn coast() -> Kit {
    let bg = [DAY, DUSK, NIGHT].map(|t| vec![COAST_BG[t]]);
    let obj = [DAY, DUSK, NIGHT].map(|t| {
        let mut alt = COAST_OBJ[t];
        alt[9] = COAST_HULL_ALT[t][0];
        alt[10] = COAST_HULL_ALT[t][1];
        vec![COAST_OBJ[t], alt]
    });
    let sky = [DAY, DUSK, NIGHT].map(|t| COAST_SKY[t].to_vec());
    let mut boats = subj(K_BOAT, vec![boat(false), boat(true)], 0, G_WATER);
    boats.alt_pal = Some(1);
    boats.embed = 3;
    let mut ferry = subj(K_FERRY, vec![harbor_ferry()], 0, G_WATER);
    ferry.embed = 3;
    let mut sail = subj(K_SAILBOAT, vec![sailboat()], 0, G_WATER);
    sail.embed = 3;
    sail.alt_pal = Some(1);
    let mut pier = subj(K_PIER, vec![harbor_pier()], 0, G_WATER);
    pier.embed = 6;
    let mut lh = subj(K_LIGHTHOUSE, vec![cape_lighthouse(true), cape_lighthouse(false), harbor_lighthouse()], 0, G_LAND);
    lh.embed = 3;
    Kit {
        sources: vec![cape_orion(), east_harbor()],
        bg,
        obj,
        sky,
        subjects: vec![
            lh,
            ferry,
            pier,
            boats,
            sail,
            subj(K_PINE, vec![pine()], 0, G_LAND),
            subj(K_MOON, vec![cape_moon()], 0, G_SKY),
            subj(K_SUN, vec![harbor_sun()], 0, G_SKY),
        ],
        details: vec![Detail { bmp: gull(), pal: 0, need: E, count: 2, ymin: 16, ymax: 64, times: [true, true, false] }],
        night_only: Some(1),
        flips: true,
    }
}

// ----------------------------------------------------------------- pond kit

// Roles follow turtle_art.rs PALETTES, except water moves from 0 to 10 so
// colour 0 can stay transparent over the HDMA sky.
const POND_BG: [Pal; 3] = [
    [[0, 0, 0], [8, 11, 10], [10, 14, 12], [12, 17, 14], [15, 20, 15], [19, 23, 17], [24, 25, 18], [28, 26, 20],
     [8, 15, 16], [10, 19, 19], [10, 19, 19], [18, 23, 21], [20, 15, 10], [15, 11, 8], [27, 20, 13], [29, 28, 22]],
    [[0, 0, 0], [6, 5, 8], [10, 8, 11], [13, 10, 12], [17, 12, 13], [21, 14, 13], [26, 18, 13], [29, 22, 15],
     [10, 10, 16], [14, 12, 17], [7, 7, 13], [26, 17, 14], [19, 11, 8], [12, 8, 9], [28, 15, 9], [31, 26, 17]],
    [[0, 0, 0], [2, 3, 5], [3, 5, 7], [4, 7, 8], [6, 9, 10], [8, 11, 11], [10, 12, 12], [13, 14, 15],
     [5, 8, 12], [7, 10, 14], [2, 4, 8], [16, 17, 20], [8, 7, 7], [5, 5, 6], [14, 10, 8], [26, 25, 22]],
];
// OBJ: turtle.rs SHELL_PALETTE roles 1..7, then log 8 and 9, sun 10.
const POND_OBJ: [Pal; 3] = [
    [[0, 0, 0], [2, 3, 3], [6, 8, 6], [10, 12, 8], [18, 18, 9], [27, 24, 12], [7, 13, 17], [21, 15, 9],
     [15, 11, 8], [20, 15, 10], [29, 28, 22], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
    [[0, 0, 0], [3, 2, 4], [7, 6, 7], [11, 9, 8], [19, 14, 9], [28, 20, 11], [8, 10, 17], [22, 13, 8],
     [13, 8, 7], [19, 12, 8], [31, 25, 15], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
    [[0, 0, 0], [1, 2, 3], [3, 5, 5], [6, 8, 7], [11, 12, 9], [17, 16, 11], [5, 8, 12], [12, 9, 8],
     [7, 6, 6], [10, 8, 7], [26, 25, 22], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]],
];
// The fox's drawn ramps: red 2..4, cream 5..7, brown 1, 14 and 15.
const FOX_PAL: [Pal; 3] = [
    [[0, 0, 0], [5, 4, 6], [17, 6, 4], [26, 11, 5], [31, 19, 9], [21, 18, 13], [27, 25, 19], [31, 30, 25],
     [9, 11, 14], [15, 18, 21], [23, 26, 28], [6, 12, 7], [10, 18, 9], [17, 24, 12], [13, 8, 5], [20, 14, 8]],
    [[0, 0, 0], [4, 2, 6], [15, 5, 6], [23, 9, 7], [30, 16, 10], [19, 14, 13], [26, 20, 17], [31, 26, 20],
     [8, 8, 13], [13, 13, 18], [21, 20, 23], [5, 9, 8], [9, 13, 10], [15, 18, 12], [11, 6, 6], [18, 11, 8]],
    [[0, 0, 0], [2, 2, 4], [10, 4, 5], [15, 6, 7], [21, 10, 9], [12, 11, 12], [17, 16, 16], [23, 22, 20],
     [5, 6, 9], [9, 10, 14], [14, 16, 20], [3, 6, 6], [6, 9, 8], [10, 13, 10], [7, 5, 5], [12, 9, 8]],
];
const POND_SKY: [&[(u8, [u8; 3])]; 3] = [
    &[(0, [28, 26, 20]), (13, [24, 25, 18]), (27, [19, 23, 17])],
    &[(0, [10, 8, 16]), (16, [17, 11, 16]), (28, [24, 14, 14]), (38, [29, 19, 13]), (46, [31, 24, 15])],
    &[(0, [2, 3, 8]), (20, [3, 5, 10]), (36, [5, 7, 12])],
];

/// turtle_art::shore with the authored bank depths and hollows.
fn shore(x: usize, route: usize) -> usize {
    let (bank0, bank1, hollow0, hollow1) = (34, 25, 126_i32, 152_i32);
    let distance = x.saturating_sub(30).min(226usize.saturating_sub(x));
    let reach = distance.min(65);
    let shape = reach * (130 - reach);
    let bank = if route == 0 { bank0 } else { bank1 };
    let hollow = (x as i32 - if route == 0 { hollow0 } else { hollow1 }).unsigned_abs() as usize;
    let bend = 7usize.saturating_sub(hollow / 4);
    if route == 0 { 102 + bend - shape * bank / 4225 } else { 102 + shape * bank / 4225 + bend }
}

/// turtle_art::pond without its willows, reeds, pads, log and sun, which
/// become props, details and subjects.
fn pond_layers() -> (Canvas, Canvas) {
    let (mut a, mut b) = (Canvas::new(256, 160), Canvas::new(256, 160));
    a.m = E;
    for (x, y, w) in [(12, 8, 24), (23, 10, 20), (99, 17, 14), (105, 16, 16), (193, 31, 17)] {
        a.rect(x, y, w, 1, 7);
    }
    a.m = FAR;
    for x in 0..256 {
        let hill = 28 + ((x / 4 + 9) % 31 - 15i32).abs() / 3 + ((x + 11) % 47 - 23).abs() / 5;
        a.rect(x, hill, 1, 54 - hill, 4);
    }
    for n in 0..31 {
        let x = (n * 47 + 11) % 268 - 6;
        let y = 37 + (n * 17) % 12;
        let h = 7 + (n * 19) % 14;
        for k in 0..h {
            let w = k / 3;
            a.rect(x - w, y - h + k, 2 * w + 1, 1, 3);
        }
    }
    a.rect(0, 49, 256, 8, 8);
    for x in 0..256 {
        let upper = shore(x, 0) as i32;
        let lower = shore(x, 1) as i32;
        a.m = LAND;
        a.rect(x as i32, 55, 1, upper - 55, 4);
        a.rect(x as i32, upper - 3, 1, 4, 6);
        a.rect(x as i32, upper + 1, 1, 2, 3);
        a.m = WATER;
        a.rect(x as i32, upper + 3, 1, 160 - upper - 3, 10);
        b.m = LAND;
        b.rect(x as i32, lower - 1, 1, 4, 5);
        b.rect(x as i32, lower + 3, 1, 160 - lower, 3);
    }
    a.m = WATER;
    for x in 34..222 {
        let y = shore(x, 0) as i32 + 3;
        if y + 3 < shore(x, 1) as i32 {
            a.rect(x as i32, y, 1, 1 + (x % 23 < 7) as i32, 8);
        }
    }
    for (x, y, w) in [(174, 82, 13), (169, 85, 20), (180, 88, 8), (163, 91, 12), (176, 95, 15), (171, 100, 7)] {
        a.rect(x, y, w, 1, 11);
    }
    b.m = LAND;
    for n in 0..158_i32 {
        let x = (n * 67 + n * n * 3 + 9) % 256;
        let y = shore(x as usize, 1) as i32 + 6 + ((n * 31 + n * n / 5) % 19);
        b.line(x, y, x - 2, y - 3, 2);
        b.line(x, y, x + 2, y - 2, 4);
    }
    (a, b)
}

fn willow() -> Bitmap {
    let mut a = Canvas::new(64, 64);
    a.m = LAND;
    let (x, y, r) = (30, 60, 19);
    a.line(x, y, x - 2, y - 30, 13);
    a.line(x + 1, y, x - 1, y - 31, 12);
    for (dx, dy, w, h) in [(-8, -29, 10, 6), (1, -35, 12, 7), (10, -29, 11, 6)] {
        a.oval(x + dx, y + dy, w.min(r), h, 2);
        a.oval(x + dx - 1, y + dy - 2, w - 2, h - 2, 4);
    }
    for n in 0..17 {
        let dx = (n * 11) % 34 - 16;
        let len = (n * 7) % 15;
        a.line(x + dx, y - 28, x + dx - 2, y - 20 + len, if n % 3 == 0 { 5 } else { 3 });
    }
    a.trim()
}

fn lily() -> Bitmap {
    let mut a = Canvas::new(16, 8);
    a.m = LAND;
    a.oval(7, 4, 6, 2, 3);
    a.rect(4, 3, 6, 1, 5);
    a.rect(9, 4, 3, 1, 9);
    a.trim()
}

fn reeds() -> Bitmap {
    let mut a = Canvas::new(16, 20);
    a.m = LAND;
    for n in 0..5 {
        let x = 2 + n * 3;
        let y = 18;
        a.line(x, y, x + 1, y - 7 - (n % 4), 2);
        a.rect(x, y - 11 - (n % 4), 2, 4, 12);
    }
    a.trim()
}

fn grass_tuft() -> Bitmap {
    let mut a = Canvas::new(32, 32);
    a.m = LAND;
    for (dx, h) in [(1, 19), (4, 13), (8, 24), (12, 10), (15, 15)] {
        let x = 4 + dx;
        let y = 30 + (dx % 5) / 2;
        a.line(x, y, x - 3, y - h, 1);
        a.line(x, y - 1, x + 4, y - 7, 2);
        if h > 17 {
            a.rect(x - 4, y - h - 3, 2, 5, 12);
        }
    }
    a.trim()
}

fn turtle_shell() -> Bitmap {
    Bitmap::rows(&[
        ".....22222......", "...22455422.....", "..2455544542....", "..24522544522...",
        ".224452255442.22", ".254445545422445", "2242224442224452", ".23322222223322.",
        "..33333333332...", "...22...22......", "..22.....22.....",
    ])
}

fn kingfisher() -> Bitmap {
    Bitmap::rows(&[
        ".......666......", "......66666.....", "......67722.....", "......6777222...",
        ".....66777......", "....666774......", "...6666744......", "..66666744......",
        ".66666744.......", "....67744.......", ".....744........", ".....2.2........",
        "....22.22.......",
    ])
}

fn pond_log() -> Bitmap {
    let mut a = Canvas::new(64, 24);
    a.m = LAND;
    a.line(4, 16, 45, 7, 8);
    a.line(5, 17, 46, 8, 9);
    a.line(5, 18, 46, 9, 8);
    a.line(16, 13, 13, 7, 8);
    a.line(13, 7, 7, 5, 9);
    a.trim()
}

fn pond_sun() -> Bitmap {
    let mut a = Canvas::new(32, 32);
    a.m = LAND;
    a.oval(16, 16, 10, 10, 10);
    a.trim()
}

/// The prototype's drawn fox, rasterized once from its shape program and
/// kept here as a fixed sprite so the cartridge needs no rasterizer.
fn fox() -> Bitmap {
    let mut c = Canvas::new(40, 32);
    c.m = LAND;
    let b = Bitmap::rows(&[
        ".......2...2........................",
        "......232.241.......................",
        ".....24432242.......................",
        ".....242224221......................",
        "....2222222221......................",
        "....2422444221......................",
        "....2244143332222222222.............",
        "...2242443332244444443322222222.....",
        "..244223333222444444433322444435555.",
        ".22222223222252444444333322444277761",
        "116777722225565244443333222443277761",
        ".11155512557765244333322222333276651",
        ".....11.57776652333332ee222332255551",
        "........56666552333322ee22222221111.",
        ".........5655512222222ee1111111.....",
        "..........1111e1111211ee1...........",
        ".........1ee1ee1...1e1eee1..........",
        ".........1ee1ee1....1e1ee1..........",
        ".........1ee1ee1....1e1ee1..........",
        ".........1ee1ee1....1e1ee1..........",
        ".........1ee1ee1....1e1ee1..........",
        "..........11.11......1111...........",
    ]);
    for y in 0..b.h {
        for x in 0..b.w {
            c.p(x as i32, y as i32, b.at(x, y));
        }
    }
    c.trim()
}

pub(crate) fn pond() -> Kit {
    let (a, b) = pond_layers();
    let bg = [DAY, DUSK, NIGHT].map(|t| vec![POND_BG[t]]);
    let obj = [DAY, DUSK, NIGHT].map(|t| vec![POND_OBJ[t], FOX_PAL[t]]);
    let sky = [DAY, DUSK, NIGHT].map(|t| POND_SKY[t].to_vec());
    let mut log = subj(K_LOG, vec![pond_log()], 0, G_WATER);
    log.embed = 4;
    let mut wil = subj(K_WILLOW, vec![willow()], 0, G_LAND);
    wil.bg = true;
    let mut fx = subj(K_FOX, vec![fox()], 1, G_LAND);
    fx.depth = 12;
    Kit {
        sources: vec![Source { bg2: a, bg1: b, pal: 0 }],
        bg,
        obj,
        sky,
        subjects: vec![
            subj(K_TURTLE, vec![turtle_shell(), turtle_shell().scale(2)], 0, G_LAND),
            log,
            subj(K_BIRD, vec![kingfisher()], 0, G_LAND),
            subj(K_SUN, vec![pond_sun()], 0, G_SKY),
            wil,
            fx,
        ],
        details: vec![
            Detail { bmp: lily(), pal: 0, need: WATER, count: 4, ymin: 80, ymax: 130, times: [true; 3] },
            Detail { bmp: reeds(), pal: 0, need: LAND, count: 3, ymin: 60, ymax: 110, times: [true; 3] },
            Detail { bmp: grass_tuft(), pal: 0, need: LAND, count: 2, ymin: 120, ymax: 160, times: [true; 3] },
        ],
        night_only: None,
        flips: true,
    }
}

// ------------------------------------------------------------- interior kit

// Palette A keeps notice.rs roles (dusk is the authored room). Palette B keeps
// museum_art.rs roles (day is the authored gallery).
const ROOM: [Pal; 3] = [
    [[0, 0, 0], [31, 30, 24], [8, 7, 7], [13, 10, 9], [18, 13, 10], [22, 16, 11], [26, 20, 13], [30, 25, 17],
     [16, 22, 27], [10, 15, 18], [24, 24, 21], [14, 16, 14], [28, 17, 9], [27, 23, 14], [16, 11, 15], [23, 16, 18]],
    [[0, 0, 0], [31, 28, 21], [7, 6, 7], [11, 8, 8], [15, 10, 9], [19, 13, 10], [24, 17, 11], [28, 22, 14],
     [12, 17, 20], [7, 11, 15], [19, 19, 17], [11, 13, 12], [26, 16, 9], [30, 24, 12], [15, 10, 14], [21, 14, 16]],
    [[0, 0, 0], [26, 22, 16], [3, 3, 5], [7, 5, 6], [10, 7, 7], [13, 9, 8], [18, 13, 9], [24, 19, 12],
     [5, 7, 12], [3, 5, 9], [14, 13, 12], [7, 8, 9], [24, 14, 7], [31, 27, 14], [10, 7, 10], [15, 10, 12]],
];
const GALLERY: [Pal; 3] = [
    [[0, 0, 0], [30, 28, 22], [7, 9, 10], [9, 13, 13], [13, 18, 16], [13, 8, 6], [19, 12, 7], [23, 17, 10],
     [29, 23, 14], [31, 27, 17], [11, 15, 18], [17, 21, 20], [24, 27, 24], [18, 11, 9], [14, 16, 12], [27, 18, 9]],
    [[0, 0, 0], [31, 27, 20], [7, 7, 9], [9, 11, 12], [13, 15, 14], [13, 7, 5], [20, 11, 6], [24, 16, 9],
     [30, 22, 12], [31, 27, 16], [10, 12, 16], [16, 17, 18], [24, 23, 21], [18, 10, 8], [13, 13, 11], [29, 18, 8]],
    [[0, 0, 0], [26, 23, 17], [3, 4, 6], [5, 7, 9], [8, 10, 11], [8, 5, 5], [12, 8, 6], [16, 11, 8],
     [22, 17, 10], [27, 22, 13], [6, 8, 12], [10, 12, 14], [16, 18, 18], [11, 7, 7], [9, 9, 9], [22, 14, 7]],
];
const WINDOW_SKY: [&[(u8, [u8; 3])]; 3] = [
    &[(0, [14, 20, 28]), (30, [18, 24, 30]), (50, [23, 27, 30])],
    &[(0, [10, 10, 17]), (24, [18, 14, 17]), (40, [26, 18, 13])],
    &[(0, [2, 3, 8]), (30, [4, 6, 12])],
];

fn notice_wall() -> Canvas {
    let mut r = Canvas::new(256, 128);
    r.m = WALL;
    r.rect(0, 0, 256, 94, 4);
    for y in (0..96).step_by(12) {
        r.rect(0, y, 256, 2, 3);
        r.rect(0, y + 2, 256, 1, 5);
        for x in (y % 24..252).step_by(48) {
            r.rect(x, y + 5, 2, 1, 3);
        }
    }
    r.rect(0, 94, 256, 4, 2);
    r.m = FLOOR;
    r.rect(0, 98, 256, 30, 3);
    for y in [100, 110, 123] {
        r.rect(0, y, 256, 1, 5);
    }
    r
}

fn museum_wall() -> Canvas {
    let mut p = Canvas::new(256, 128);
    p.m = WALL;
    p.rect(0, 0, 256, 95, 3);
    for x in (0..256).step_by(8) {
        p.rect(x, 8, 1, 87, 4);
    }
    p.rect(0, 0, 256, 4, 5);
    p.rect(0, 4, 256, 2, 8);
    p.rect(0, 6, 256, 2, 6);
    p.rect(0, 95, 256, 3, 6);
    p.rect(0, 98, 256, 1, 8);
    p.m = FLOOR;
    p.rect(0, 99, 256, 29, 5);
    for y in [104, 115, 126] {
        p.rect(0, y, 256, 1, 6);
    }
    for x in (8..250).step_by(48) {
        p.rect(x, 105, 1, 10, 6);
        p.rect(x + 6, 116, 1, 10, 6);
    }
    p
}

fn room_window() -> Bitmap {
    let mut r = Canvas::new(256, 128);
    r.m = WALL;
    r.rect(9, 13, 51, 65, 2);
    r.rect(12, 16, 45, 58, 6);
    r.rect(15, 19, 39, 52, 0);
    r.rect(15, 41, 39, 20, 10);
    for x in 15usize..54 {
        let ridge = 51 + x.abs_diff(32) / 3;
        r.rect(x as i32, ridge as i32, 1, 71 - ridge as i32, 9);
    }
    r.rect(33, 18, 3, 54, 3);
    r.rect(14, 44, 41, 3, 3);
    r.rect(6, 75, 57, 4, 6);
    let mut b = Bitmap::new(57, 66);
    for y in 0..66 {
        for x in 0..57 {
            b.px[y * 57 + x] = r.get(6 + x, 13 + y);
        }
    }
    b
}

fn room_board() -> Bitmap {
    let mut r = Canvas::new(256, 128);
    r.m = WALL;
    r.rect(70, 16, 119, 63, 2);
    r.rect(68, 13, 119, 63, 6);
    r.rect(71, 16, 113, 57, 3);
    r.rect(73, 18, 109, 53, 5);
    for (x, y, w, h, c) in [(78, 26, 29, 37, 7), (114, 22, 25, 39, 10), (146, 29, 29, 37, 7)] {
        r.rect(x + 2, y + 2, w, h, 4);
        r.rect(x, y, w, h, c);
        r.rect(x + w / 2, y + 1, 2, 3, 3);
        r.rect(x + 4, y + 9, w - 8, 2, 4);
        for (row, less) in [(15, 9), (19, 13), (25, 11)] {
            r.rect(x + 4, y + row, w - less, 1, 5);
        }
    }
    r.trim()
}

fn table(width: i32) -> Bitmap {
    let mut r = Canvas::new(256, 40);
    r.m = FLOOR;
    r.rect(1, 4, width - 1, 6, 2);
    r.rect(0, 0, width, 4, 6);
    r.rect(8, 10, 7, 19, 4);
    r.rect(width - 14, 10, 7, 19, 4);
    r.trim()
}

fn kettle() -> Bitmap {
    let mut r = Canvas::new(256, 128);
    r.m = FLOOR;
    r.rect(55, 84, 25, 11, 2);
    r.rect(58, 81, 18, 15, 12);
    r.rect(54, 87, 25, 7, 12);
    r.rect(60, 83, 4, 8, 7);
    r.rect(59, 76, 2, 7, 3);
    r.rect(61, 74, 12, 2, 3);
    r.rect(73, 76, 2, 6, 3);
    r.rect(77, 85, 7, 3, 12);
    r.rect(82, 82, 4, 4, 6);
    r.rect(56, 95, 22, 2, 2);
    r.trim()
}

fn lamp() -> Bitmap {
    let mut r = Canvas::new(256, 128);
    r.m = FLOOR;
    r.rect(120, 82, 3, 15, 3);
    r.rect(114, 95, 15, 3, 3);
    r.rect(109, 81, 25, 2, 2);
    for j in 0..11 {
        r.rect(114 - j / 2, 70 + j, 15 + j, 1, if j < 8 { 7 } else { 13 });
    }
    r.trim()
}

fn door() -> Bitmap {
    let mut r = Canvas::new(256, 128);
    r.m = WALL;
    r.rect(198, 12, 49, 88, 2);
    r.rect(201, 15, 43, 81, 9);
    r.rect(235, 17, 6, 80, 4);
    r.trim()
}

const MUSEUM_OBJECTS: [[&str; 16]; 3] = [
    ["      8888      ", "     86  68     ", "     86  68     ", "     866668     ", "    66888866    ",
     "   6688888866   ", "    6caaaaa6    ", "    6caaaca6    ", "    6caa9ca6    ", "    6ca99ca6    ",
     "    6ca99ca6    ", "    6caffca6    ", "    66888866    ", "   6668888666   ", "   6888888886   ",
     "    66666666    "],
    ["       88       ", "      8668      ", "      8668      ", "     688886     ", "    68888886    ",
     "    68888776    ", "    68777776    ", "    68777776    ", "   6887777776   ", "   6877777776   ",
     "  688777777776  ", " 68888777777776 ", " 69988888888886 ", " 66666666666666 ", "       86       ",
     "       66       "],
    ["                ", "   8888  8888   ", "  886688886688  ", "  86  6886  68  ", "  886688886688  ",
     "   8888ff8888   ", "       86       ", "       86       ", "       86       ", "       86       ",
     "       888886   ", "       866886   ", "       86  66   ", "       888886   ", "       666666   ",
     "                "],
];

fn museum_object(id: usize) -> Bitmap {
    let rows: Vec<String> = MUSEUM_OBJECTS[id].iter().map(|r| r.replace(' ', ".")).collect();
    let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let mut c = Canvas::new(16, 16);
    c.m = FLOOR;
    let b = Bitmap::rows(&refs);
    for y in 0..16 {
        for x in 0..16 {
            c.p(x as i32, y as i32, b.at(x, y));
        }
    }
    c.trim()
}

fn vitrine() -> Bitmap {
    let mut p = Canvas::new(256, 128);
    p.m = FLOOR;
    let x = 12;
    p.rect(x, 21, 72, 79, 2);
    p.rect(x + 2, 23, 68, 73, 7);
    p.rect(x + 4, 25, 64, 69, 10);
    p.rect(x + 6, 27, 60, 64, 3);
    p.rect(x + 8, 28, 1, 58, 11);
    p.rect(x + 12, 31, 1, 11, 4);
    p.rect(x + 13, 30, 8, 1, 4);
    p.rect(x + 9, 80, 54, 3, 8);
    p.rect(x + 10, 83, 52, 7, 6);
    p.rect(x, 92, 72, 5, 8);
    p.rect(x + 2, 97, 68, 12, 6);
    p.rect(x + 20, 100, 32, 5, 7);
    p.rect(x + 29, 101, 14, 2, 8);
    p.rect(x + 4, 109, 5, 4, 5);
    p.rect(x + 63, 109, 5, 4, 5);
    p.trim()
}

pub(crate) fn interior() -> Kit {
    let bg = [DAY, DUSK, NIGHT].map(|t| vec![ROOM[t], GALLERY[t]]);
    let obj = [DAY, DUSK, NIGHT].map(|t| vec![ROOM[t], GALLERY[t]]);
    let sky = [DAY, DUSK, NIGHT].map(|t| WINDOW_SKY[t].to_vec());
    let mut subjects = Vec::new();
    for (key, bmp, pal, g) in [(K_WINDOW, room_window(), 0u8, G_WALL), (K_BOARD, room_board(), 0, G_WALL),
                               (K_DOOR, door(), 0, G_FLOOR), (K_CASE, vitrine(), 1, G_FLOOR)] {
        let mut s = subj(key, vec![bmp], pal, g);
        s.bg = true;
        s.bg_tiles = true;
        s.embed = if g == G_FLOOR { 10 } else { 0 };
        subjects.push(s);
    }
    let mut t = subj(K_TABLE, vec![table(126), table(96), table(64)], 0, G_FLOOR);
    t.bg = true;
    t.bg_tiles = true;
    t.embed = 12;
    t.depth = 12;
    subjects.push(t);
    subjects.push(subj(K_KETTLE, vec![kettle()], 0, G_FLOOR));
    subjects.push(subj(K_LAMP, vec![lamp()], 0, G_FLOOR));
    for (i, k) in [K_LANTERN, K_BELL, K_KEY].into_iter().enumerate() {
        let b = museum_object(i);
        subjects.push(subj(k, vec![b.scale(2), b.clone(), b.scale(3)], 1, G_FLOOR));
    }
    Kit {
        sources: vec![
            Source { bg2: notice_wall(), bg1: Canvas::new(256, 128), pal: 0 },
            Source { bg2: museum_wall(), bg1: Canvas::new(256, 128), pal: 1 },
        ],
        bg,
        obj,
        sky,
        subjects,
        details: vec![],
        night_only: None,
        flips: true,
    }
}

/// Blockout target materials for one layer (256 by 160).
pub(crate) fn coast_targets(h: i32, land: bool) -> (Vec<u8>, Vec<u8>) {
    let (sw, sh) = (256usize, 160usize);
    let mut a = vec![E; sw * sh];
    let mut b = vec![E; sw * sh];
    let c: i32 = if land { 190 } else { 160 };
    for x in 0..256i32 {
        let ridge = h - 1 - (12 - (x - c).abs() / 3).max(0) - (7 - (x - c - 50).abs() / 4).max(0);
        for y in ridge.min(h - 4).max(0)..h {
            a[y as usize * sw + x as usize] = FAR;
        }
        for y in h..sh as i32 {
            a[y as usize * sw + x as usize] = WATER;
        }
    }
    if land {
        let width = 110;
        for y in 0..sh as i32 {
            for x in 0..256i32 {
                let rim = h + 3 + x * 10 / width;
                let edge = width + (y - h) * 3 / 4;
                if y >= rim && x <= edge {
                    b[y as usize * sw + x as usize] = LAND;
                }
            }
        }
    }
    (a, b)
}

pub(crate) fn pond_targets() -> (Vec<u8>, Vec<u8>) {
    let (a, b) = pond_layers();
    (a.mat, b.mat)
}

pub(crate) fn interior_targets(gallery: bool) -> (Vec<u8>, Vec<u8>) {
    let c = if gallery { museum_wall() } else { notice_wall() };
    let mut a = vec![FLOOR; 256 * 160];
    a[..256 * 128].copy_from_slice(&c.mat);
    (a, vec![E; 256 * 160])
}

/// A small painter at an easel, two brush strokes apart. OBJ palette 7.
pub(crate) const PAINTER: [[&str; 16]; 2] = [
    ["................", "....444.........", "...44444........", "....2222........", "....2122....6666",
     "....2222....6776", ".....22.....6776", "...333333...6776", "..33333332..6666", "..3.3333.2.5..5.",
     "....3333..5...5.", "....3..3..5...5.", "....3..3.5.....5", "...11..11.......", "................",
     "................"],
    ["................", "....444.........", "...44444........", "....2222........", "....2122....6666",
     "....2222....6786", ".....22.....6776", "...333333..26776", "..33333332..6666", "..3.3333...5..5.",
     "....3333..5...5.", "....3..3..5...5.", "....3..3.5.....5", "...11..11.......", "................",
     "................"],
];
pub(crate) const PAINTER_PAL: Pal = [
    [0, 0, 0], [6, 5, 5], [27, 20, 15], [8, 10, 18], [22, 7, 6], [13, 9, 6], [29, 27, 22], [10, 16, 25],
    [28, 22, 8], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0],
];
