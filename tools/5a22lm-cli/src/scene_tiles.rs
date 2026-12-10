//! Shared SNES tile packing and original five-by-seven capitals.
use std::collections::BTreeMap;

pub(crate) fn tile_id(
    ids: &mut BTreeMap<[u8; 32], u16>,
    bytes: &mut Vec<u8>,
    pixel: impl Fn(usize, usize) -> u8,
    tx: usize,
    ty: usize,
) -> u16 {
    let mut tile = [0u8; 32];
    for y in 0..8 {
        for x in 0..8 {
            let color = pixel(tx * 8 + x, ty * 8 + y);
            for plane in 0..4 {
                tile[(plane / 2) * 16 + y * 2 + plane % 2] |= ((color >> plane) & 1) << (7 - x);
            }
        }
    }
    *ids.entry(tile).or_insert_with(|| {
        let id = (bytes.len() / 32) as u16;
        bytes.extend_from_slice(&tile);
        id
    })
}

// Five-by-seven capitals leave a full pixel between strokes at native size.
pub(crate) fn lettering() -> [[u8; 16]; 27] {
    let strokes = [
        [14, 17, 17, 31, 17, 17, 17],
        [30, 17, 17, 30, 17, 17, 30],
        [14, 17, 16, 16, 16, 17, 14],
        [28, 18, 17, 17, 17, 18, 28],
        [31, 16, 16, 30, 16, 16, 31],
        [31, 16, 16, 30, 16, 16, 16],
        [14, 17, 16, 23, 17, 17, 15],
        [17, 17, 17, 31, 17, 17, 17],
        [14, 4, 4, 4, 4, 4, 14],
        [7, 2, 2, 2, 2, 18, 12],
        [17, 18, 20, 24, 20, 18, 17],
        [16, 16, 16, 16, 16, 16, 31],
        [17, 27, 21, 21, 17, 17, 17],
        [17, 25, 25, 21, 19, 19, 17],
        [14, 17, 17, 17, 17, 17, 14],
        [30, 17, 17, 30, 16, 16, 16],
        [14, 17, 17, 17, 21, 18, 13],
        [30, 17, 17, 30, 20, 18, 17],
        [15, 16, 16, 14, 1, 1, 30],
        [31, 4, 4, 4, 4, 4, 4],
        [17, 17, 17, 17, 17, 17, 14],
        [17, 17, 17, 17, 17, 10, 4],
        [17, 17, 17, 21, 21, 21, 10],
        [17, 17, 10, 4, 10, 17, 17],
        [17, 17, 10, 4, 4, 4, 4],
        [31, 1, 2, 4, 8, 16, 31],
    ];
    let mut font = [[0; 16]; 27];
    for (id, rows) in strokes.iter().enumerate() {
        for (y, &bits) in rows.iter().enumerate() {
            font[id + 1][y * 2] = bits << 3;
        }
    }
    font
}
