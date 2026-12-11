//! Acorn Hall's miniature puppet theatre and the last station's tiled cabaret.
pub(super) const PALETTES: [[u16; 16]; 2] = [
    [
        0x1086, 0x14a7, 0x18e9, 0x214c, 0x254e, 0x3214, 0x3a75, 0x471a, 0x4bbc, 0x6b9e, 0x15ac,
        0x1e30, 0x2ad4, 0x364c, 0x2cce, 0x73df,
    ],
    [
        0x1483, 0x20e6, 0x2927, 0x3548, 0x41aa, 0x4e0d, 0x5ad1, 0x3a53, 0x4719, 0x639c, 0x1ceb,
        0x2d2e, 0x3571, 0x3542, 0x28ab, 0x73df,
    ],
];

pub(super) struct Canvas(pub Vec<u8>);
impl Canvas {
    fn put(&mut self, x: i32, y: i32, c: u8) {
        if (0..256).contains(&x) && (0..152).contains(&y) {
            self.0[(y * 256 + x) as usize] = c;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for row in y..y + h {
            for col in x..x + w {
                self.put(col, row, c);
            }
        }
    }
    fn line(&mut self, x: i32, y: i32, ex: i32, ey: i32, c: u8) {
        let n = (ex - x).abs().max((ey - y).abs()).max(1);
        for i in 0..=n {
            self.put(x + (ex - x) * i / n, y + (ey - y) * i / n, c);
        }
    }
    fn oval(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: u8) {
        for v in -ry..=ry {
            for u in -rx..=rx {
                if (u * ry).pow(2) + (v * rx).pow(2) <= (rx * ry).pow(2) {
                    self.put(x + u, y + v, c);
                }
            }
        }
    }
}
pub(super) fn scene(late: bool) -> Canvas {
    let mut a = Canvas(vec![2; 256 * 152]);
    if late {
        // Midnight arrival board, leaded station glass and the station clock.
        for y in 0..100 {
            for x in 0..256 {
                a.put(
                    x,
                    y,
                    if y % 12 == 0 || (x + (y / 12) % 2 * 16) % 32 == 0 {
                        2
                    } else {
                        3
                    },
                );
            }
        }
        for x in [38, 79, 143, 184] {
            a.rect(x, 21, 34, 61, 1);
            a.rect(x + 2, 23, 30, 55, 4);
            a.rect(x + 3, 25, 28, 50, 2);
            a.rect(x + 4, 41, 26, 33, 3);
            for k in 0..6 {
                let h = 3 + (x * 3 + k * 7) % 15;
                a.rect(x + 3 + k * 5, 72 - h, 4, h, 1);
                a.rect(x + 4 + k * 5, 71 - h, 1, 1, 8);
            }
            a.rect(x + 16, 24, 2, 51, 6);
            a.rect(x + 2, 48, 30, 2, 5);
        }
        a.rect(0, 79, 256, 5, 1);
        a.rect(0, 80, 256, 1, 6);
        a.rect(110, 22, 36, 39, 1);
        a.rect(112, 24, 32, 35, 7);
        a.oval(128, 41, 14, 15, 4);
        a.oval(128, 41, 12, 13, 9);
        for (x, y) in [(128, 30), (128, 52), (118, 41), (138, 41)] {
            a.rect(x, y, 2, 2, 2);
        }
        a.line(128, 41, 123, 35, 1);
        a.line(128, 41, 134, 38, 1);
        for x in [56, 194] {
            a.rect(x, 77, 1, 22, 7);
            a.rect(x - 8, 87, 17, 2, 7);
            a.line(x - 8, 89, x - 8, 96, 2);
            a.line(x + 8, 89, x + 8, 96, 2);
        }
    } else {
        // A painted proscenium, arched forest backdrop and a tiny letter box.
        a.rect(32, 16, 192, 87, 4);
        a.oval(128, 86, 87, 67, 6);
        a.oval(128, 86, 82, 63, 5);
        a.oval(128, 85, 79, 59, 8);
        a.oval(161, 46, 12, 12, 9);
        for (x, y, rx) in [(76, 85, 32), (108, 92, 34), (142, 85, 26), (174, 91, 38)] {
            a.oval(x, y, rx, 21, 12);
        }
        for (x, y) in [(59, 59), (72, 43), (188, 54), (198, 70)] {
            a.rect(x - 1, y, 3, 37, 4);
            a.line(x, y + 18, x - 7, y + 12, 4);
            a.oval(x, y, 7, 10, 10);
            a.oval(x - 4, y + 5, 5, 6, 11);
            a.oval(x + 2, y - 5, 4, 6, 12);
        }
        a.rect(71, 81, 2, 17, 4);
        a.rect(65, 74, 15, 9, 10);
        a.oval(72, 74, 7, 4, 11);
        a.rect(69, 76, 8, 2, 1);
        a.rect(79, 69, 2, 9, 4);
        a.rect(80, 69, 4, 3, 9);
        a.oval(173, 93, 13, 4, 4);
        a.oval(169, 90, 5, 5, 13);
        a.oval(167, 90, 2, 2, 6);
        a.line(177, 92, 181, 85, 4);
    }
    // Shared apron with a brass microphone and a footlight row.
    a.rect(0, 99, 256, 17, if late { 4 } else { 5 });
    for x in (0..256).step_by(18) {
        a.line(x - 3, 114, x + 6, 101, 3);
    }
    a.rect(0, 112, 256, 2, 8);
    a.rect(0, 114, 256, 2, 2);
    for x in (8..256).step_by(16) {
        a.rect(x, 113, 4, 2, 7);
        a.rect(x + 1, 112, 2, 1, 9);
    }
    a.rect(139, 84, 1, 19, 1);
    a.line(139, 84, 143, 81, 1);
    a.rect(141, 80, 4, 2, 9);
    a.rect(136, 102, 7, 1, 2);
    a.rect(0, 116, 256, 36, 1);
    for (x, y) in [
        (23, 134),
        (49, 126),
        (74, 139),
        (93, 123),
        (111, 137),
        (143, 129),
        (166, 138),
        (184, 121),
        (207, 135),
        (230, 124),
    ] {
        a.oval(x + 5, y + 11, 10, 6, 2);
        a.rect(x - 2, y + 8, 14, 3, 4);
        a.rect(x, y + 11, 2, 6, 2);
        a.rect(x + 8, y + 11, 2, 6, 2);
    }
    a
}
pub(super) fn curtain(x: usize, y: usize, late: bool) -> u8 {
    if y >= 113 {
        return 0;
    }
    let d = x.min(255 - x);
    let opening = if late {
        10 + ((100 - y.min(100)) / 20)
    } else {
        7 + (100 - y.min(100)).pow(2) / 210
    };
    if d < opening {
        return if d + 2 >= opening {
            7
        } else {
            [10, 11, 12, 11, 10, 10, 11, 12][d % 8]
        };
    }
    let top = if late {
        9 + ((x / 12) % 2) * 3
    } else {
        8 + (32 - (x % 64).abs_diff(32)) / 3
    };
    if y < top {
        return if y + 2 >= top {
            7
        } else {
            10 + (x / 4 + y / 3) % 3
        } as u8;
    }
    0
}
pub(super) fn sprite(frame: usize, x: usize, y: usize) -> u8 {
    // Audience members turn their hat, lift both elbows, or fold into their seat.
    let x = x as i32;
    let y = y as i32;
    if frame >= 4 {
        let hand = if frame == 5 { 3 } else { 8 };
        return if (3..=11).contains(&x) && y == 0 || (4..=10).contains(&x) && y <= 2 {
            1
        } else if (4..=10).contains(&x) && (3..=6).contains(&y) {
            if x == 9 && y == 4 { 1 } else { 9 }
        } else if (3..=9).contains(&x) && (7..=12).contains(&y) {
            if x == 7 && y < 10 { 15 } else { 14 }
        } else if (9..=14).contains(&x) && y == hand + (14 - x) / 3 {
            9
        } else if (x == 4 || x == 9) && y >= 12 {
            1
        } else {
            0
        };
    }
    let dy = if frame == 3 { 4 } else { 0 };
    if (4..=11).contains(&x) && y == 3 + dy
        || (5..=10).contains(&x) && (1 + dy..=3 + dy).contains(&y)
    {
        return if frame == 1 { 7 } else { 4 };
    }
    if (5..=10).contains(&x) && (4 + dy..=7 + dy).contains(&y) {
        return if x == 9 && y == 5 + dy { 1 } else { 8 };
    }
    if (3..=12).contains(&x) && (8 + dy..=14).contains(&y) {
        return if x < 6 {
            6
        } else {
            if frame == 3 { 3 } else { 13 }
        };
    }
    if frame == 2 && (x < 5 && y == 5 + x || x > 10 && y == 19 - x) {
        return 9;
    }
    if (x == 4 || x == 10) && y == 15 {
        return 2;
    }
    0
}

const SEATS: [(usize, usize); 10] = [
    (20, 131),
    (46, 123),
    (71, 136),
    (90, 120),
    (108, 134),
    (140, 126),
    (163, 135),
    (181, 118),
    (204, 132),
    (227, 121),
];
pub(super) fn check_stage(
    view: &crate::emu::RgbImage,
    late: bool,
    pose: usize,
) -> Result<(), String> {
    let canvas = scene(late);
    let pal = &PALETTES[usize::from(late)];
    let mut expected = vec![0u16; 256 * 152];
    for y in 0..152 {
        for x in 0..256 {
            let fabric = curtain(x, y, late);
            let ink = if fabric == 0 {
                canvas.0[y * 256 + x]
            } else {
                fabric
            };
            expected[y * 256 + x] = pal[usize::from(ink)];
        }
    }
    let mut draw = |left: usize, top: usize, frame: usize, alternate: bool| {
        for dy in 0..16 {
            for dx in 0..16 {
                let index = sprite(frame, if alternate { 15 - dx } else { dx }, dy);
                let ink = if alternate {
                    match index {
                        4 => 10,
                        6 => 11,
                        13 => 7,
                        other => other,
                    }
                } else {
                    index
                };
                if ink != 0 && top + dy < 152 {
                    expected[(top + dy) * 256 + left + dx] = pal[usize::from(ink)];
                }
            }
        }
    };
    // Raster zero and the PPU's first OBJ line coincide after overscan crop.
    draw(121, 82, 4 + (pose & 1), false);
    for (i, &(x, y)) in SEATS.iter().enumerate() {
        draw(x, y - if pose == 2 { 2 } else { 0 }, pose, i % 2 == 1);
    }
    for (i, &color) in expected.iter().enumerate() {
        let actual = view.rgb[i];
        if actual
            .into_iter()
            .enumerate()
            .any(|(p, n)| u16::from(n >> 3) != ((color >> (5 * p)) & 31))
        {
            return Err(format!(
                "room {late} pose {pose} at {},{} expected {color:04x}, got {actual:?}",
                i % 256,
                i / 256
            ));
        }
    }
    Ok(())
}
