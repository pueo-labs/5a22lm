//! Gallery and inspection plates. Each object uses the same original
//! silhouette on its shelf and at three times that scale on its own plate.
use crate::scene_tiles;
use std::collections::BTreeMap;

pub(super) const COLORS: [[u16; 3]; 16] = [
    [4, 5, 7],
    [30, 28, 22],
    [7, 9, 10],
    [9, 13, 13],
    [13, 18, 16],
    [13, 8, 6],
    [19, 12, 7],
    [23, 17, 10],
    [29, 23, 14],
    [31, 27, 17],
    [11, 15, 18],
    [17, 21, 20],
    [24, 27, 24],
    [18, 11, 9],
    [14, 16, 12],
    [27, 18, 9],
];
const OBJECTS: [[&str; 16]; 3] = [
    [
        "      8888      ",
        "     86  68     ",
        "     86  68     ",
        "     866668     ",
        "    66888866    ",
        "   6688888866   ",
        "    6caaaaa6    ",
        "    6caaaca6    ",
        "    6caa9ca6    ",
        "    6ca99ca6    ",
        "    6ca99ca6    ",
        "    6caffca6    ",
        "    66888866    ",
        "   6668888666   ",
        "   6888888886   ",
        "    66666666    ",
    ],
    [
        "       88       ",
        "      8668      ",
        "      8668      ",
        "     688886     ",
        "    68888886    ",
        "    68888776    ",
        "    68777776    ",
        "    68777776    ",
        "   6887777776   ",
        "   6877777776   ",
        "  688777777776  ",
        " 68888777777776 ",
        " 69988888888886 ",
        " 66666666666666 ",
        "       86       ",
        "       66       ",
    ],
    [
        "                ",
        "   8888  8888   ",
        "  886688886688  ",
        "  86  6886  68  ",
        "  886688886688  ",
        "   8888ff8888   ",
        "       86       ",
        "       86       ",
        "       86       ",
        "       86       ",
        "       888886   ",
        "       866886   ",
        "       86  66   ",
        "       888886   ",
        "       666666   ",
        "                ",
    ],
];
const GULL: [&str; 5] = [
    "xx       xx",
    " xxx   xxx ",
    "   xx xx   ",
    "    xxx    ",
    "     x     ",
];
const WAVE: [&str; 5] = [
    "           ",
    "   xx    xx",
    "  x  x  x  ",
    "xx    xx   ",
    "           ",
];

pub(super) struct Plate(pub Vec<u8>);
impl Plate {
    fn rect(&mut self, x: usize, y: usize, w: usize, h: usize, c: u8) {
        for yy in y..y + h {
            self.0[yy * 256 + x..yy * 256 + x + w].fill(c);
        }
    }
    fn object(&mut self, index: usize, x: usize, y: usize, s: usize) {
        for (ry, row) in OBJECTS[index].iter().enumerate() {
            for (rx, c) in row.bytes().enumerate() {
                if c != b' ' {
                    let color = match c {
                        b'a' => 10,
                        b'c' => 12,
                        b'f' => 15,
                        _ => c - b'0',
                    };
                    self.rect(x + rx * s, y + ry * s, s, s, color);
                }
            }
        }
    }
    pub(super) fn make(view: usize) -> Self {
        let mut p = Self(vec![3; 256 * 128]);
        // Plaster, brass dado rail, chair rail and parquet floor.
        for x in (0..256).step_by(8) {
            p.rect(x, 8, 1, 87, 4);
        }
        p.rect(0, 0, 256, 4, 5);
        p.rect(0, 4, 256, 2, 8);
        p.rect(0, 6, 256, 2, 6);
        p.rect(0, 95, 256, 3, 6);
        p.rect(0, 98, 256, 1, 8);
        p.rect(0, 99, 256, 29, 5);
        for y in [104, 115, 126] {
            p.rect(0, y, 256, 1, 6);
        }
        for x in (8..250).step_by(48) {
            p.rect(x, 105, 1, 10, 6);
            p.rect(x + 6, 116, 1, 10, 6);
        }
        if view < 3 {
            for (id, x) in [12, 92, 172].into_iter().enumerate() {
                // Three vitrines with brass edges, glass reflection and walnut feet.
                p.rect(x, 21, 72, 79, 2);
                p.rect(x + 2, 23, 68, 73, 7);
                p.rect(x + 4, 25, 64, 69, 10);
                p.rect(x + 6, 27, 60, 64, 3);
                p.rect(x + 8, 28, 1, 58, 11);
                p.rect(x + 12, 31, 1, 11, 4);
                p.rect(x + 13, 30, 8, 1, 4);
                if id == view {
                    // Engraved brass corners and a lit lip mark the selected vitrine.
                    p.rect(x, 19, 72, 2, 9);
                    for side in [x, x + 70] {
                        p.rect(side, 21, 2, 13, 9);
                    }
                    p.rect(x + 22, 100, 28, 4, 9);
                }
                p.object(id, x + 20, 46, 2);
                p.rect(x + 9, 80, 54, 3, 8);
                p.rect(x + 10, 83, 52, 7, 6);
                p.rect(x, 92, 72, 5, 8);
                p.rect(x + 2, 97, 68, 12, 6);
                p.rect(x + 20, 100, 32, 5, 7);
                p.rect(x + 29, 101, 14, 2, 8);
                p.rect(x + 4, 109, 5, 4, 5);
                p.rect(x + 63, 109, 5, 4, 5);
            }
        } else {
            let id = view - 3;
            p.rect(8, 15, 140, 100, 5);
            p.rect(10, 17, 136, 96, 7);
            p.rect(13, 20, 130, 90, 2);
            p.rect(15, 22, 126, 86, 3);
            p.object(id, 39, 23, 5);
            p.rect(161, 24, 80, 81, 5);
            p.rect(163, 26, 76, 77, 8);
            p.rect(166, 29, 70, 71, 7);
            p.rect(170, 34, 3, 3, 5);
            p.rect(229, 34, 3, 3, 5);
            p.rect(170, 92, 3, 3, 5);
            p.rect(229, 92, 3, 3, 5);
            let stamp = if id == 1 { &WAVE } else { &GULL };
            for (y, row) in stamp.iter().enumerate() {
                for (x, b) in row.bytes().enumerate() {
                    if b == b'x' {
                        p.rect(179 + x * 4, 46 + y * 4, 4, 4, 5);
                    }
                }
            }
            for i in 0..if id == 0 { 1 } else { 2 } {
                p.rect(188 + i * 15, 75, 4, 14, 5);
                p.rect(192 + i * 15, 76, 2, 12, 8);
            }
        }
        p
    }
}

// Brass index pins and a dark baize disc surround the object. Each
// specimen keeps its original silhouette on the low-resolution cutaway.
pub(super) fn turn_plate(id: usize) -> [u8; 32 * 24] {
    let mut plate = [2; 32 * 24];
    for y in 0..24i32 {
        for x in 0..32i32 {
            let d = (x - 16).pow(2) * 3 + (y - 8).pow(2) * 6;
            plate[(y * 32 + x) as usize] = match d {
                0..=345 => 3,
                346..=415 => 6,
                416..=465 => 8,
                _ => 2,
            };
        }
    }
    for (x, y) in [(6, 8), (26, 8), (16, 0), (16, 16)] {
        plate[y * 32 + x] = 9;
    }
    for (y, row) in OBJECTS[id].iter().enumerate() {
        for (x, c) in row.bytes().enumerate() {
            if c != b' ' {
                plate[(y + 1) * 32 + x + 8] = match c {
                    b'a' => 10,
                    b'c' => 12,
                    b'f' => 15,
                    _ => c - b'0',
                };
            }
        }
    }
    plate
}

pub(super) fn pack() -> (Vec<u8>, usize) {
    let mut ids = BTreeMap::new();
    let mut tiles = Vec::new();
    for (id, glyph) in scene_tiles::lettering().iter().enumerate() {
        let mut tile = [0; 32];
        tile[..16].copy_from_slice(glyph);
        ids.insert(tile, id as u16);
        tiles.extend(tile);
    }
    let mut pack = Vec::new();
    for [r, g, b] in COLORS {
        pack.extend((r | g << 5 | b << 10).to_le_bytes());
    }
    for view in 0..6 {
        let plate = Plate::make(view);
        for ty in 0..16 {
            for tx in 0..32 {
                let id =
                    scene_tiles::tile_id(&mut ids, &mut tiles, |x, y| plate.0[y * 256 + x], tx, ty);
                pack.extend(id.to_le_bytes());
            }
        }
    }
    let size = tiles.len();
    pack.extend(tiles);
    for id in 0..3 {
        pack.extend(turn_plate(id));
    }
    (pack, size)
}
