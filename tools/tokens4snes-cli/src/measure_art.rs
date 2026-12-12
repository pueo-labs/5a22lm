//! A Good Measure artwork, drawn at native size: the lamp-lit studio, the
//! string-lit backyard stage, the family crowd as sprites, and the lettering.
//! Every pixel here is original and produced by this code.
pub(super) const WIDTH: usize = 256;
pub(super) const HEIGHT: usize = 152;
pub(super) const STUDIO_RGB: [[u16; 3]; 16] = [
    [5, 3, 9],
    [7, 6, 10],
    [9, 9, 14],
    [11, 13, 17],
    [14, 17, 21],
    [17, 21, 23],
    [8, 5, 5],
    [12, 7, 6],
    [17, 10, 7],
    [21, 14, 9],
    [24, 18, 12],
    [28, 22, 15],
    [30, 26, 19],
    [16, 7, 6],
    [21, 10, 6],
    [10, 13, 11],
];
/// The yard keeps the guitarist's indices (denim 2 and 3, browns 6 to 11,
/// flannel 13) and adds a night sky, teal shade, bulb glow and lawn green.
pub(super) const YARD_RGB: [[u16; 3]; 16] = [
    [4, 4, 11],
    [5, 6, 13],
    [8, 9, 17],
    [11, 13, 20],
    [17, 20, 24],
    [5, 11, 11],
    [8, 5, 6],
    [13, 8, 6],
    [18, 11, 7],
    [22, 15, 9],
    [26, 19, 12],
    [29, 24, 15],
    [31, 29, 21],
    [17, 7, 7],
    [25, 13, 6],
    [8, 15, 9],
];
pub(super) struct Canvas(pub Vec<u8>);
impl Canvas {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u8) {
        for row in y.max(0)..(y + h).min(HEIGHT as i32) {
            let left = x.clamp(0, WIDTH as i32) as usize;
            let right = (x + w).clamp(0, WIDTH as i32) as usize;
            self.0[row as usize * WIDTH + left..row as usize * WIDTH + right].fill(c);
        }
    }
    fn line(&mut self, x: i32, y: i32, end_x: i32, end_y: i32, c: u8) {
        let dx = end_x - x;
        let dy = end_y - y;
        let steps = dx.abs().max(dy.abs());
        for i in 0..=steps {
            self.rect(
                x + dx * i / steps.max(1),
                y + dy * i / steps.max(1),
                1,
                1,
                c,
            );
        }
    }
    fn oval(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u8) {
        for y in -ry..=ry {
            for x in -rx..=rx {
                if x * x * ry * ry + y * y * rx * rx <= rx * rx * ry * ry {
                    self.rect(cx + x, cy + y, 1, 1, c);
                }
            }
        }
    }
    fn dot(&mut self, x: i32, y: i32, c: u8) {
        self.rect(x, y, 1, 1, c);
    }
    fn get(&self, x: i32, y: i32) -> u8 {
        if (0..WIDTH as i32).contains(&x) && (0..HEIGHT as i32).contains(&y) {
            self.0[y as usize * WIDTH + x as usize]
        } else {
            0
        }
    }
    fn yard(&mut self) {
        // Night sky: deep blue overhead, lighter toward the horizon, ordered dither.
        for y in 0..72 {
            for x in 0..256 {
                let c = if y < 22 {
                    1
                } else if y < 40 {
                    if (x + y) % 2 == 0 && y > 30 {
                        2
                    } else if y > 30 {
                        1
                    } else if (x * 3 + y) % 5 == 0 {
                        2
                    } else {
                        1
                    }
                } else if y < 56 {
                    if (x + y) % 2 == 0 || y > 48 { 2 } else { 1 }
                } else if (x + y) % 2 == 0 && y < 62 {
                    3
                } else if y < 62 {
                    2
                } else {
                    3
                };
                self.dot(x, y, c);
            }
        }
        for (x, y) in [
            (18, 6),
            (47, 15),
            (71, 4),
            (96, 12),
            (139, 3),
            (162, 14),
            (183, 7),
            (231, 30),
            (12, 33),
            (58, 38),
            (246, 9),
            (120, 24),
        ] {
            self.dot(x, y, 4);
        }
        for (x, y) in [(84, 28), (151, 30), (205, 41)] {
            self.dot(x, y, 12);
        }
        // A crescent moon.
        self.oval(214, 16, 7, 7, 11);
        self.oval(211, 14, 6, 6, 12);
        self.oval(218, 13, 6, 6, 1);
        // The house beyond the yard, its kitchen and porch windows lit.
        for row in 0..14 {
            self.rect(
                26 - row,
                40 + row,
                58 + row * 2,
                1,
                if row == 0 { 7 } else { 6 },
            );
        }
        self.rect(18, 46, 60, 1, 7);
        self.rect(14, 54, 68, 26, 2);
        for y in (56..80).step_by(3) {
            self.rect(14, y, 68, 1, 1);
        }
        for (x, w) in [(20, 12), (40, 12), (62, 12)] {
            self.rect(x, 58, w, 10, 7);
            self.rect(x + 1, 59, w - 2, 8, 11);
            self.rect(x + 1, 59, w - 2, 2, 12);
            self.rect(x + w / 2, 59, 1, 8, 9);
            self.rect(x + 1, 63, w - 2, 1, 9);
        }
        self.rect(60, 30, 6, 12, 6);
        // Tree masses on both sides: teal shade, warm leaves near the bulbs.
        for (cx, cy, rx, ry) in [
            (212, 52, 30, 26),
            (246, 40, 22, 34),
            (186, 62, 16, 14),
            (4, 50, 14, 30),
            (100, 60, 12, 10),
        ] {
            self.oval(cx, cy, rx, ry, 5);
        }
        for (cx, cy, r) in [
            (198, 40, 7),
            (224, 34, 8),
            (240, 22, 6),
            (186, 54, 5),
            (6, 34, 5),
            (204, 60, 6),
            (250, 56, 6),
        ] {
            for y in -r..=r {
                for x in -r..=r {
                    if x * x + y * y <= r * r
                        && (x + y + cx) % 2 == 0
                        && self.get(cx + x, cy + y) == 5
                    {
                        self.dot(cx + x, cy + y, 15);
                    }
                }
            }
        }
        for (x, y) in [
            (196, 36),
            (222, 30),
            (229, 38),
            (190, 52),
            (238, 20),
            (209, 58),
        ] {
            self.dot(x, y, 10);
            self.dot(x + 1, y + 1, 9);
        }
        self.rect(214, 70, 5, 14, 6);
        self.rect(244, 70, 4, 14, 6);
        // A board fence, lit warm along its tops.
        self.rect(0, 74, 256, 22, 7);
        for x in (0..256).step_by(8) {
            self.rect(x, 74, 1, 22, 6);
            self.rect(x + 1, 72, 6, 2, 8);
            self.rect(x + 2, 71, 4, 1, 9);
        }
        self.rect(0, 80, 256, 2, 8);
        self.rect(0, 90, 256, 2, 8);
        for x in (3..256).step_by(8) {
            if (x / 8) % 3 != 1 {
                self.rect(x, 76, 2, 3, 8);
            }
        }
        // The lawn, cooler at the edges and warmer in the stage light.
        for y in 96..152 {
            for x in 0..256 {
                let dx = (x - 132) as f64 / 120.0;
                let dy = (y - 120) as f64 / 40.0;
                let lit = dx * dx + dy * dy;
                let c = if y < 99 {
                    5
                } else if lit < 0.45 {
                    if (x + y) % 4 == 0 { 9 } else { 15 }
                } else if lit < 1.1 {
                    15
                } else if (x + y) % 2 == 0 {
                    5
                } else {
                    15
                };
                self.dot(x, y, c);
            }
        }
        for (x, y) in [
            (14, 128),
            (40, 140),
            (70, 104),
            (196, 138),
            (232, 122),
            (176, 146),
            (24, 108),
            (242, 146),
        ] {
            self.line(x, y, x - 2, y - 3, 5);
            self.line(x, y, x + 2, y - 3, 9);
        }
        // Stage: a low wooden deck with plank seams and a lit edge.
        self.rect(86, 118, 92, 8, 8);
        for x in (86..178).step_by(11) {
            self.rect(x, 118, 1, 8, 7);
        }
        self.rect(86, 118, 92, 1, 10);
        self.rect(86, 126, 92, 6, 7);
        self.rect(86, 126, 92, 1, 9);
        for x in [90, 130, 172] {
            self.rect(x, 127, 2, 5, 6);
        }
        self.rect(86, 132, 92, 1, 6);
        // A little practice amp with a lit knob row, and a floor lamp.
        self.rect(160, 98, 16, 20, 6);
        self.rect(162, 102, 12, 14, 2);
        for y in (103..116).step_by(2) {
            self.rect(162, y, 12, 1, 1);
        }
        self.rect(160, 98, 16, 2, 9);
        for x in [163, 167, 171] {
            self.dot(x, 100, 12);
        }
        self.rect(96, 72, 2, 46, 6);
        self.rect(97, 72, 1, 46, 8);
        for row in 0..7 {
            self.rect(
                93 - row / 2,
                66 + row,
                9 + row,
                1,
                if row > 4 { 12 } else { 14 },
            );
        }
        self.rect(93, 116, 9, 2, 6);
        // String lights: three catenaries from poles to the trees.
        self.rect(2, 24, 2, 50, 6);
        self.rect(252, 18, 2, 56, 6);
        for (x0, y0, x1, y1, sag) in [
            (3, 24, 128, 14, 12),
            (128, 14, 253, 18, 12),
            (3, 40, 253, 36, 22),
        ] {
            let mut bulb = 0;
            for x in x0..=x1 {
                let t = (x - x0) as f64 / (x1 - x0) as f64;
                let y = y0 as f64 + (y1 - y0) as f64 * t + sag as f64 * 4.0 * t * (1.0 - t);
                let y = y.round() as i32;
                self.dot(x, y, 6);
                if (x - x0) % 12 == 6 {
                    let c = [12, 14, 11][bulb % 3];
                    bulb += 1;
                    for (gx, gy) in [(-2, 2), (2, 2), (0, 5), (-1, 1), (1, 4)] {
                        let p = self.get(x + gx, y + gy);
                        if [1, 2, 3, 5].contains(&p) {
                            self.dot(x + gx, y + gy, if p == 5 { 15 } else { 3 });
                        }
                    }
                    self.rect(x, y + 1, 1, 1, 6);
                    self.rect(x - 1, y + 2, 3, 2, c);
                    self.dot(x, y + 2, 12);
                }
            }
        }
        // A plaid blanket at the front for the kids.
        for y in 134..150 {
            for x in 88..170 {
                let lx = x - 88;
                let ly = y - 134;
                let c = if lx % 10 < 2 || ly % 8 < 2 { 11 } else { 13 };
                if (ly + lx / 3) >= 0 {
                    self.dot(x, y, c);
                }
            }
        }
        self.rect(88, 149, 82, 1, 7);
    }
    fn studio(&mut self) {
        self.rect(0, 0, 256, 116, 8);
        for x in (0..256).step_by(16) {
            self.rect(x, 0, 1, 115, 7);
        }
        // Recessed sash, four panes, wet diagonal reflections.
        self.rect(12, 12, 69, 65, 6);
        self.rect(15, 15, 63, 59, 3);
        for x in [19, 28, 43, 54, 67] {
            self.line(x, 20, x - 3, 27, 4);
            self.line(x + 4, 44, x, 53, 5);
        }
        for (x, h) in [(17, 9), (25, 15), (32, 11), (40, 16), (54, 12), (68, 19)] {
            self.rect(x, 67 - h, 8, h, 2);
        }
        self.rect(44, 15, 3, 58, 7);
        self.rect(15, 42, 63, 3, 7);
        self.rect(9, 74, 75, 4, 9);
        self.rect(0, 116, 256, 36, 7);
        for y in [123, 137, 150] {
            self.rect(0, y, 256, 1, 8);
        }
        // A framed show print, a shelf of records and a paint-worn foot rail.
        self.rect(91, 21, 19, 29, 6);
        self.rect(93, 23, 15, 24, 10);
        self.rect(95, 25, 11, 12, 3);
        self.oval(101, 30, 3, 3, 11);
        self.line(95, 35, 105, 29, 5);
        self.rect(95, 40, 11, 1, 7);
        self.rect(95, 43, 6, 1, 7);
        self.rect(152, 46, 30, 3, 6);
        for (x, h, c) in [(155, 15, 13), (159, 12, 9), (164, 18, 3), (169, 14, 7)] {
            self.rect(x, 46 - h, 3, h, c);
            self.rect(x, 44 - h, 2, 1, 11);
        }
        self.rect(0, 113, 256, 3, 6);
        self.rect(0, 112, 256, 1, 9);
        // Work desk, open notebook and broad lamp shade.
        self.rect(13, 99, 78, 5, 6);
        self.rect(18, 104, 4, 30, 8);
        self.rect(82, 104, 4, 30, 8);
        self.rect(44, 95, 22, 3, 11);
        self.rect(55, 95, 1, 3, 6);
        self.line(58, 94, 66, 92, 6);
        self.rect(23, 96, 13, 2, 7);
        self.line(29, 95, 30, 79, 11);
        self.line(30, 79, 37, 72, 10);
        for row in 0..7 {
            self.rect(
                31 - row,
                70 + row,
                10 + row * 2,
                1,
                if row == 6 { 12 } else { 10 },
            );
        }
        // Two instrument silhouettes hang above a low grille amp.
        self.rect(190, 25, 52, 3, 6);
        for (x, y, body) in [(204, 62, 9), (226, 67, 13)] {
            self.line(x, y, x + 4, 28, 6);
            self.line(x + 1, y, x + 5, 28, 11);
            self.rect(x + 3, 24, 4, 9, 9);
            self.oval(x, y + 8, 7, 10, 6);
            self.oval(x + 1, y + 8, 5, 8, body);
            self.oval(x + 1, y + 9, 2, 2, 6);
        }
        self.rect(193, 92, 46, 34, 6);
        self.rect(196, 96, 40, 25, 3);
        for yy in (98..121).step_by(3) {
            self.rect(198, yy, 36, 1, 2);
        }
        for x in [201, 207, 213] {
            self.rect(x, 94, 2, 1, 11);
        }
        self.rect(193, 92, 46, 2, 9);
        self.rect(196, 123, 4, 2, 8);
        self.rect(233, 123, 4, 2, 8);
        self.rect(15, 106, 22, 11, 7);
        self.rect(18, 108, 15, 1, 8);
        self.rect(25, 110, 3, 1, 11);
        self.oval(207, 60, 3, 3, 9);
        self.oval(222, 66, 3, 5, 13);
        self.rect(202, 24, 2, 2, 11);
        self.rect(230, 30, 2, 2, 11);
        self.oval(185, 130, 11, 3, 1);
        self.oval(185, 129, 9, 2, 7);
        self.line(175, 130, 158, 119, 1);
        self.rect(90, 119, 81, 15, 13);
        for x in (92..168).step_by(6) {
            self.rect(x, 120, 1, 12, 8);
        }
    }
    fn guitarist(&mut self, pluck: bool) {
        // Bent denim legs, chair, rolled flannel sleeves, dark glasses and beard.
        self.rect(118, 110, 4, 19, 6);
        self.rect(144, 110, 4, 19, 6);
        self.rect(114, 107, 36, 4, 9);
        self.oval(129, 104, 14, 6, 2);
        self.rect(118, 106, 7, 17, 3);
        self.rect(137, 106, 7, 16, 3);
        self.rect(115, 122, 11, 4, 6);
        self.rect(138, 120, 12, 4, 6);
        self.oval(131, 85, 15, 18, 13);
        for y in [75, 82, 89, 96] {
            self.rect(120, y, 22, 2, 8);
        }
        for x in [125, 136] {
            self.rect(x, 73, 2, 23, 7);
        }
        self.rect(127, 68, 7, 6, 9);
        self.oval(129, 61, 9, 11, 10);
        self.oval(127, 57, 6, 6, 11);
        self.rect(120, 60, 17, 3, 1);
        self.rect(122, 61, 3, 1, 4);
        self.rect(130, 61, 3, 1, 4);
        self.oval(131, 66, 6, 5, 13);
        self.rect(130, 64, 7, 2, 9);
        self.oval(123, 96, 11, 8, 6);
        self.oval(124, 95, 10, 7, 10);
        self.oval(131, 91, 6, 6, 10);
        self.line(128, 94, 154, 78, 6);
        self.line(128, 95, 155, 78, 11);
        self.rect(152, 76, 6, 4, 9);
        self.rect(123, 94, 4, 2, 6);
        self.rect(141, 81, 5, 4, 10);
        self.line(117, 83, 122, 89, 10);
        let hand_y = if pluck { 94 } else { 90 };
        self.line(122, 89, 126, hand_y, 11);
        self.rect(125, hand_y, 3, 2, 11);
    }
}

pub(super) fn studio(pluck: bool) -> Canvas {
    let mut canvas = Canvas(vec![0; WIDTH * HEIGHT]);
    canvas.studio();
    canvas.guitarist(pluck);
    canvas
}
pub(super) fn yard(pluck: bool) -> Canvas {
    let mut canvas = Canvas(vec![0; WIDTH * HEIGHT]);
    canvas.yard();
    canvas.guitarist(pluck);
    canvas
}

/// One 8x8 1bpp glyph, row y in byte y, leftmost pixel in bit 7.
pub(super) fn glyph(c: u8) -> Option<[u8; 8]> {
    let rows: [u8; 7] = match c {
        b'A'..=b'Z' => {
            let font = crate::scene_tiles::lettering();
            let mut out = [0; 8];
            for (y, row) in out.iter_mut().enumerate().take(7) {
                *row = font[(c - b'A' + 1) as usize][y * 2];
            }
            return Some(out);
        }
        b' ' => return Some([0; 8]),
        b'0' => [14, 17, 19, 21, 25, 17, 14],
        b'1' => [4, 12, 4, 4, 4, 4, 14],
        b'2' => [14, 17, 1, 2, 4, 8, 31],
        b'3' => [31, 2, 4, 2, 1, 17, 14],
        b'4' => [2, 6, 10, 18, 31, 2, 2],
        b'5' => [31, 16, 30, 1, 1, 17, 14],
        b'6' => [6, 8, 16, 30, 17, 17, 14],
        b'7' => [31, 1, 2, 4, 8, 8, 8],
        b'8' => [14, 17, 17, 14, 17, 17, 14],
        b'9' => [14, 17, 17, 15, 1, 2, 12],
        b'#' => [10, 10, 31, 10, 31, 10, 10],
        b'm' => [0, 0, 26, 21, 21, 21, 21],
        b'.' => [0, 0, 0, 0, 0, 12, 12],
        b',' => [0, 0, 0, 0, 12, 4, 8],
        b'\'' => [4, 4, 8, 0, 0, 0, 0],
        b'-' => [0, 0, 0, 31, 0, 0, 0],
        b'?' => [14, 17, 1, 2, 4, 0, 4],
        b'!' => [4, 4, 4, 4, 4, 0, 4],
        b':' => [0, 12, 12, 0, 12, 12, 0],
        b'/' => [1, 1, 2, 4, 8, 16, 16],
        b'[' => [14, 8, 8, 8, 8, 8, 14],
        b']' => [14, 2, 2, 2, 2, 2, 14],
        b'*' => [0, 4, 21, 14, 21, 4, 0],
        _ => return None,
    };
    let mut out = [0; 8];
    for (y, bits) in rows.iter().enumerate() {
        out[y] = bits << 3;
    }
    Some(out)
}

/// One listener. `x` and `y` are the top left of the 16x32 figure; `flip`
/// mirrors it so the right group faces the stage; poses are idle, bob, clap
/// and cheer, each a top and bottom 16x16 OBJ name. OAM order is list order,
/// so the front row comes first and covers the back row.
#[derive(Clone, Copy, Debug)]
pub(super) struct Person {
    pub x: i32,
    pub y: i32,
    pub palette: u8,
    pub flip: bool,
    pub kid: bool,
    pub poses: [[u16; 2]; 4],
}
/// OBJ tiles in VRAM order, 16 tiles per row; 16x16 OBJ n uses n, n+1, n+16, n+17.
pub(super) struct Crowd {
    pub tiles: Vec<[u8; 32]>,
    pub palettes: [[[u16; 3]; 16]; 8],
    pub people: Vec<Person>,
}

// OBJ color roles, shared by every palette.
const OUTLINE: u8 = 1;
const SKIN_DARK: u8 = 2;
const SKIN: u8 = 3;
const SKIN_LIT: u8 = 4;
const HAIR: u8 = 5;
const HAIR_LIT: u8 = 6;
const CLOTH_DARK: u8 = 7;
const CLOTH: u8 = 8;
const CLOTH_LIT: u8 = 9;
const RIM: u8 = 14;

const ADULT: [&str; 32] = [
    "................",
    "................",
    "......oooo......",
    ".....ohhhhoo....",
    "....ohhhhhhHo...",
    "....ohhhhhhhHo..",
    "....ohhhsSSSHo..",
    "....ohhsSeSSeLo.",
    "....ohhsSSSSSLo.",
    ".....ohsSSSSLo..",
    ".....oosSSmmo...",
    "......ooSSSo....",
    ".......osSLo....",
    ".....oocCCRoo...",
    "....ocCCCCCCRo..",
    "....ocCCCCCCRo..",
    "....ocCCCCCCRo..",
    "....ocCCCCCCRo..",
    "....ocCCCCCCRo..",
    "....ocCCCCCCRo..",
    "....occCCCCCRo..",
    "....oppPPPPPPo..",
    "....opPPPPPPwo..",
    "....opPPPoPPwo..",
    "....opPPo.oPwo..",
    "....opPPo.oPwo..",
    "....opPPo.oPwo..",
    "....opPPo.oPwo..",
    "....opPPo.oPwo..",
    "...obbbbo.obbbo.",
    "...obbbbo.obbbbo",
    "...ooooo..ooooo.",
];
const KID: [&str; 32] = [
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "......oooo......",
    ".....ohhhhoo....",
    "....ohhhhhhHo...",
    "....ohhsSSSHo...",
    "....ohsSeSSeLo..",
    "....ohsSSSSSLo..",
    ".....osSSSmLo...",
    "......ooSSSo....",
    "......ocCCRo....",
    ".....ocCCCCRo...",
    ".....ocCCCCRo...",
    ".....ocCCCCRo...",
    ".....occCCCRo...",
    "....oppPPPPPPo..",
    "...opPPPPPPPPwo.",
    "...obbPPPPPPbbo.",
    "....oooooooooo..",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
    "................",
];

type Figure = [[u8; 16]; 32];

fn parse(rows: &[&str; 32]) -> Figure {
    let mut out = [[0; 16]; 32];
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.bytes().enumerate() {
            out[y][x] = match ch {
                b'o' => OUTLINE,
                b's' => SKIN_DARK,
                b'S' => SKIN,
                b'L' => SKIN_LIT,
                b'h' => HAIR,
                b'H' => HAIR_LIT,
                b'c' => CLOTH_DARK,
                b'C' => CLOTH,
                b'R' => CLOTH_LIT,
                b'p' => 10,
                b'P' => 11,
                b'e' => 12,
                b'm' => 13,
                b'w' => RIM,
                b'b' => 15,
                _ => 0,
            };
        }
    }
    out
}

fn put(f: &mut Figure, x: i32, y: i32, c: u8) {
    if (0..16).contains(&x) && (0..32).contains(&y) {
        f[y as usize][x as usize] = c;
    }
}

/// Hairstyles: 0 short, 1 long, 2 curly top, 3 cap.
fn hair(f: &mut Figure, style: u8, top: i32) {
    match style {
        1 => {
            for y in top + 3..top + 11 {
                put(f, 3, y, OUTLINE);
                put(f, 4, y, HAIR);
                put(f, 5, y, if y % 3 == 0 { HAIR_LIT } else { HAIR });
            }
            put(f, 4, top + 11, OUTLINE);
            put(f, 5, top + 11, OUTLINE);
        }
        2 => {
            for (x, y) in [(5, 0), (6, -1), (7, -1), (8, -1), (9, -1), (10, 0), (11, 1)] {
                put(f, x, top + y, OUTLINE);
            }
            for (x, y) in [(6, 0), (7, 0), (9, 0), (5, 1), (11, 2)] {
                put(f, x, top + y, HAIR);
            }
            for (x, y) in [(8, 0), (10, 1)] {
                put(f, x, top + y, HAIR_LIT);
            }
        }
        3 => {
            for x in 5..12 {
                put(f, x, top + 1, CLOTH_DARK);
                put(f, x, top + 2, CLOTH);
            }
            for x in 9..15 {
                put(f, x, top + 3, CLOTH_DARK);
            }
            put(f, 15, top + 3, OUTLINE);
            put(f, 12, top + 2, CLOTH_LIT);
            put(f, 12, top + 1, OUTLINE);
        }
        _ => {}
    }
}

/// Pose 0 idle, 1 bob, 2 clap, 3 cheer.
fn figure(kid: bool, style: u8, pose: usize) -> Figure {
    let mut f = parse(if kid { &KID } else { &ADULT });
    let top = if kid { 6 } else { 2 };
    hair(&mut f, style, top);
    // Shoulder row, back arm column, front arm column, arm length.
    let (sh, back, front, len) = if kid { (15, 4, 12, 4) } else { (14, 3, 13, 7) };
    match pose {
        2 => {
            // Hands meet in front of the chest toward the stage.
            for y in sh..sh + 3 {
                put(&mut f, front, y, CLOTH);
                put(&mut f, front + 1, y, OUTLINE);
            }
            for (x, y, c) in [
                (front - 1, sh + 3, SKIN),
                (front, sh + 3, SKIN_LIT),
                (front + 1, sh + 3, SKIN_LIT),
                (front - 1, sh + 2, SKIN_DARK),
                (front + 2, sh + 3, OUTLINE),
                (front + 1, sh + 2, SKIN),
                (front + 2, sh + 2, OUTLINE),
                (front - 1, sh + 4, OUTLINE),
                (front, sh + 4, OUTLINE),
                (front + 1, sh + 4, OUTLINE),
            ] {
                put(&mut f, x, y, c);
            }
        }
        3 => {
            // Both arms raised beside the head, mouth wide.
            let reach = if kid { 6 } else { 9 };
            for i in 0..reach {
                let y = sh - i;
                let bx = back - i / 4;
                let fx = front + i / 4;
                put(&mut f, bx - 1, y, OUTLINE);
                put(&mut f, bx, y, CLOTH_DARK);
                put(&mut f, bx + 1, y, OUTLINE);
                put(&mut f, fx - 1, y, OUTLINE);
                put(&mut f, fx, y, CLOTH_LIT);
                put(&mut f, fx + 1, y, OUTLINE);
            }
            let bx = back - (reach - 1) / 4;
            let fx = front + (reach - 1) / 4;
            for (x, c) in [(bx, SKIN_DARK), (fx, SKIN_LIT)] {
                put(&mut f, x, sh - reach, c);
                put(&mut f, x, sh - reach - 1, c);
                put(&mut f, x - 1, sh - reach - 1, OUTLINE);
                put(&mut f, x + 1, sh - reach - 1, OUTLINE);
                put(&mut f, x, sh - reach - 2, OUTLINE);
            }
            let mouth = if kid { 12 } else { 10 };
            put(&mut f, 10, top + mouth - 2, 13);
            put(&mut f, 11, top + mouth - 2, 13);
            put(&mut f, 10, top + mouth - 1, 13);
        }
        _ => {
            // Arms at the sides.
            for y in sh..sh + len {
                put(&mut f, back - 1, y, OUTLINE);
                put(&mut f, back, y, CLOTH_DARK);
                put(&mut f, front, y, CLOTH_LIT);
                put(&mut f, front + 1, y, RIM);
                put(&mut f, front + 2, y, OUTLINE);
            }
            put(&mut f, back, sh + len, SKIN_DARK);
            put(&mut f, front, sh + len, SKIN);
            put(&mut f, front + 1, sh + len, SKIN_LIT);
            put(&mut f, back, sh + len + 1, OUTLINE);
            put(&mut f, front, sh + len + 1, OUTLINE);
            put(&mut f, front + 1, sh + len + 1, OUTLINE);
            put(&mut f, front + 2, sh + len, OUTLINE);
            put(&mut f, back - 1, sh + len, OUTLINE);
        }
    }
    if pose == 1 {
        // A small knee dip: everything above the knees drops one pixel.
        let knee = if kid { 20 } else { 24 };
        for y in (1..=knee).rev() {
            f[y] = f[y - 1];
        }
        f[0] = [0; 16];
    }
    f
}

fn tile4(f: &Figure, ox: usize, oy: usize) -> [u8; 32] {
    let mut tile = [0u8; 32];
    for y in 0..8 {
        for x in 0..8 {
            let color = f[oy + y][ox + x];
            for plane in 0..4 {
                tile[(plane / 2) * 16 + y * 2 + plane % 2] |= ((color >> plane) & 1) << (7 - x);
            }
        }
    }
    tile
}

/// Skin, hair and cloth ramps per palette; the outline is a dark plum.
type Look = ([u16; 3], [u16; 3], [u16; 3], [u16; 3]);
const LOOKS: [Look; 8] = [
    ([28, 21, 16], [9, 6, 4], [24, 8, 7], [7, 9, 16]),
    ([22, 14, 9], [4, 3, 4], [8, 16, 20], [12, 10, 8]),
    ([16, 10, 6], [4, 3, 4], [26, 20, 6], [6, 8, 14]),
    ([27, 19, 14], [22, 12, 5], [9, 18, 10], [14, 12, 10]),
    ([12, 7, 5], [3, 3, 4], [22, 11, 20], [8, 8, 12]),
    ([25, 17, 12], [14, 9, 5], [28, 14, 8], [6, 10, 10]),
    ([19, 12, 8], [6, 4, 4], [14, 12, 24], [16, 12, 8]),
    ([29, 23, 18], [26, 22, 12], [22, 22, 20], [9, 7, 12]),
];

fn shade(c: [u16; 3], num: u16, den: u16) -> [u16; 3] {
    c.map(|v| (v * num / den).clamp(3, 31))
}

fn palettes() -> [[[u16; 3]; 16]; 8] {
    LOOKS.map(|(skin, hair, cloth, pants)| {
        let warm = |c: [u16; 3]| [(c[0] + 4).min(31), (c[1] + 3).min(31), (c[2] + 1).min(31)];
        let hair_lit = [
            (hair[0] + 6).min(31),
            (hair[1] + 4).min(31),
            (hair[2] + 2).min(31),
        ];
        [
            [5, 3, 8],
            [5, 3, 8],
            shade(skin, 3, 4),
            skin,
            warm(skin),
            hair.map(|v| v.max(3)),
            hair_lit,
            shade(cloth, 2, 3),
            cloth,
            warm(cloth),
            shade(pants, 2, 3),
            pants,
            [4, 3, 6],
            [20, 7, 8],
            [30, 25, 15],
            [11, 7, 7],
        ]
    })
}

pub(super) fn crowd() -> Crowd {
    let mut tiles = vec![[0u8; 32]; 256];
    let mut used =
        std::collections::BTreeMap::<([u8; 32], [u8; 32], [u8; 32], [u8; 32]), u16>::new();
    let mut next = 0u16;
    let mut obj = |f: &Figure, oy: usize, tiles: &mut Vec<[u8; 32]>| -> u16 {
        let quad = (
            tile4(f, 0, oy),
            tile4(f, 8, oy),
            tile4(f, 0, oy + 8),
            tile4(f, 8, oy + 8),
        );
        if let Some(&n) = used.get(&quad) {
            return n;
        }
        let n = (next / 8) * 32 + (next % 8) * 2;
        next += 1;
        tiles[n as usize] = quad.0;
        tiles[n as usize + 1] = quad.1;
        tiles[n as usize + 16] = quad.2;
        tiles[n as usize + 17] = quad.3;
        used.insert(quad, n);
        n
    };
    let mut kinds = std::collections::BTreeMap::new();
    // (x, y, palette, flip, kid, hairstyle), front row first.
    let cast: [(i32, i32, u8, bool, bool, u8); 12] = [
        (98, 114, 3, false, true, 2),
        (150, 114, 7, true, true, 1),
        (24, 104, 0, false, false, 1),
        (50, 106, 4, false, false, 2),
        (196, 106, 5, true, false, 3),
        (222, 104, 2, true, false, 0),
        (6, 86, 1, false, false, 0),
        (32, 84, 6, false, false, 3),
        (58, 88, 2, false, false, 1),
        (184, 88, 7, true, false, 2),
        (210, 84, 3, true, false, 1),
        (236, 86, 6, true, false, 0),
    ];
    let mut people = Vec::new();
    for (x, y, palette, flip, kid, style) in cast {
        let poses = *kinds.entry((kid, style)).or_insert_with(|| {
            let mut poses = [[0u16; 2]; 4];
            for (pose, slot) in poses.iter_mut().enumerate() {
                let f = figure(kid, style, pose);
                *slot = [obj(&f, 0, &mut tiles), obj(&f, 16, &mut tiles)];
            }
            poses
        });
        people.push(Person {
            x,
            y,
            palette,
            flip,
            kid,
            poses,
        });
    }
    let last = tiles
        .iter()
        .rposition(|t| *t != [0; 32])
        .map_or(0, |i| i + 1);
    tiles.truncate(last.div_ceil(16) * 16);
    Crowd {
        tiles,
        palettes: palettes(),
        people,
    }
}

#[cfg(test)]
fn obj_pixel(tiles: &[[u8; 32]], name: u16, x: usize, y: usize) -> u8 {
    let n = name as usize + (y / 8) * 16 + x / 8;
    let Some(tile) = tiles.get(n) else { return 0 };
    let (tx, ty) = (x % 8, y % 8);
    (0..4).fold(0, |c, plane| {
        c | (((tile[(plane / 2) * 16 + ty * 2 + plane % 2] >> (7 - tx)) & 1) << plane)
    })
}

#[cfg(test)]
fn rgb(c: [u16; 3]) -> [u8; 3] {
    c.map(|v| ((v << 3) | (v >> 2)) as u8)
}

/// Composite the yard and the crowd, with `pose(person)` choosing each pose.
#[cfg(test)]
pub(super) fn preview(yard: &Canvas, crowd: &Crowd, pose: impl Fn(usize) -> usize) -> Vec<[u8; 3]> {
    let mut out: Vec<[u8; 3]> = yard.0.iter().map(|&i| rgb(YARD_RGB[i as usize])).collect();
    for (index, person) in crowd.people.iter().enumerate().rev() {
        let names = person.poses[pose(index) % 4];
        for (half, name) in names.iter().enumerate() {
            for y in 0..16 {
                for x in 0..16 {
                    let sx = if person.flip { 15 - x } else { x };
                    let c = obj_pixel(&crowd.tiles, *name, sx, y);
                    let px = person.x + x as i32;
                    let py = person.y + half as i32 * 16 + y as i32;
                    if c != 0 && (0..WIDTH as i32).contains(&px) && (0..HEIGHT as i32).contains(&py)
                    {
                        out[py as usize * WIDTH + px as usize] =
                            rgb(crowd.palettes[person.palette as usize][c as usize]);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn tiles_of(
        canvas: &Canvas,
        ids: &mut BTreeMap<[u8; 32], u16>,
        bytes: &mut Vec<u8>,
    ) -> Vec<u16> {
        let mut map = Vec::new();
        for ty in 0..HEIGHT / 8 {
            for tx in 0..WIDTH / 8 {
                map.push(crate::scene_tiles::tile_id(
                    ids,
                    bytes,
                    |x, y| canvas.0[y * WIDTH + x],
                    tx,
                    ty,
                ));
            }
        }
        map
    }

    #[test]
    fn hand_patches_stay_small() {
        for room in [studio, yard] {
            let mut ids = BTreeMap::new();
            let mut bytes = Vec::new();
            let rest = tiles_of(&room(false), &mut ids, &mut bytes);
            let pluck = tiles_of(&room(true), &mut ids, &mut bytes);
            let dirty = rest.iter().zip(&pluck).filter(|(a, b)| a != b).count();
            assert!((1..=16).contains(&dirty), "dirty tiles {dirty}");
        }
    }

    pub(super) fn bg_tile_count() -> usize {
        let mut ids = BTreeMap::new();
        let mut bytes = Vec::new();
        crate::scene_tiles::tile_id(&mut ids, &mut bytes, |_, _| 0, 0, 0);
        for pluck in [false, true] {
            tiles_of(&studio(pluck), &mut ids, &mut bytes);
            tiles_of(&yard(pluck), &mut ids, &mut bytes);
        }
        let mut count = ids.len();
        for c in 0..=255u8 {
            if let Some(rows) = glyph(c) {
                let mut tile = [0u8; 32];
                for (y, bits) in rows.iter().enumerate() {
                    tile[y * 2] = *bits;
                }
                if ids.insert(tile, 0).is_none() {
                    count += 1;
                }
            }
        }
        count
    }

    #[test]
    fn bg_tiles_fit_the_budget() {
        let count = bg_tile_count();
        assert!(count < 900, "bg tiles {count}");
    }

    #[test]
    fn crowd_fits_obj_budgets() {
        let crowd = crowd();
        assert!(crowd.tiles.len() <= 256 && crowd.tiles.len().is_multiple_of(16));
        assert!((10..=12).contains(&crowd.people.len()));
        assert!(crowd.people.len() * 2 <= 24);
        assert!(crowd.people.iter().filter(|p| p.kid).count() >= 1);
        assert!(crowd.people.iter().any(|p| p.flip) && crowd.people.iter().any(|p| !p.flip));
        for p in &crowd.people {
            for names in p.poses {
                for name in names {
                    assert!(
                        name as usize + 17 < crowd.tiles.len()
                            && name % 2 == 0
                            && (name / 16) % 2 == 0
                    );
                }
            }
        }
        let mut max = 0;
        for line in 0..224 {
            let slivers: usize = crowd
                .people
                .iter()
                .map(|p| {
                    if (p.y..p.y + 32).contains(&line) {
                        2
                    } else {
                        0
                    }
                })
                .sum();
            max = max.max(slivers);
        }
        assert!(max <= 28, "slivers {max}");
    }

    #[test]
    fn every_person_shows_a_face() {
        let crowd = crowd();
        for (i, p) in crowd.people.iter().enumerate() {
            let mut skin = 0;
            let mut eyes = 0;
            for name in p.poses[0] {
                for y in 0..16 {
                    for x in 0..16 {
                        match obj_pixel(&crowd.tiles, name, x, y) {
                            2..=4 => skin += 1,
                            12 => eyes += 1,
                            _ => {}
                        }
                    }
                }
            }
            assert!(skin >= 8 && eyes >= 1, "person {i} skin {skin} eyes {eyes}");
            for pose in 1..4 {
                assert_ne!(p.poses[pose], p.poses[0], "person {i} pose {pose}");
            }
        }
    }

    #[test]
    fn palettes_are_lit_not_black() {
        for room in [STUDIO_RGB, YARD_RGB] {
            let panel = room[0];
            assert!(panel[2] >= panel[0] + 2 && panel[2] >= 6, "panel {panel:?}");
        }
        let crowd = crowd();
        for table in std::iter::once(&STUDIO_RGB)
            .chain(std::iter::once(&YARD_RGB))
            .chain(crowd.palettes.iter())
        {
            for c in table {
                assert!(
                    c[0] >= 2 && c[1] >= 2 && c[2] >= 3 && c.iter().all(|&v| v <= 31),
                    "{c:?}"
                );
            }
        }
        let skins: std::collections::BTreeSet<_> = crowd.palettes.iter().map(|p| p[3]).collect();
        assert!(skins.len() >= 6);
    }

    #[test]
    fn glyphs_cover_the_text() {
        for c in b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789#m.,'-?!:/[]*".iter() {
            let rows = glyph(*c).unwrap_or_else(|| panic!("glyph {}", *c as char));
            assert!(rows.iter().any(|&r| r != 0), "blank {}", *c as char);
            assert!(rows.iter().all(|&r| r & 0x07 == 0));
        }
        assert_eq!(glyph(b' '), Some([0; 8]));
        assert_eq!(glyph(b'~'), None);
    }

    #[test]
    #[ignore]
    fn write_previews() {
        let Ok(dir) = std::env::var("MEASURE_ART_PREVIEW") else {
            return;
        };
        let save = |name: &str, rgb: Vec<[u8; 3]>| {
            let image = crate::emu::RgbImage {
                width: WIDTH as u32,
                height: HEIGHT as u32,
                rgb,
            };
            std::fs::write(
                format!("{dir}/{name}.png"),
                crate::emu::encode_png(&image).unwrap(),
            )
            .unwrap();
        };
        let paint = |canvas: &Canvas, table: &[[u16; 3]; 16]| {
            canvas.0.iter().map(|&i| rgb(table[i as usize])).collect()
        };
        save("studio", paint(&studio(false), &STUDIO_RGB));
        save("studio_pluck", paint(&studio(true), &STUDIO_RGB));
        save("yard_empty", paint(&yard(false), &YARD_RGB));
        let crowd = crowd();
        for (pose, name) in ["idle", "bob", "clap", "cheer"].iter().enumerate() {
            save(
                &format!("yard_{name}"),
                preview(&yard(pose % 2 == 1), &crowd, |_| pose),
            );
        }
        save("yard_mixed", preview(&yard(true), &crowd, |i| i % 4));
        eprintln!("bg tiles {}", bg_tile_count());
        eprintln!("obj tiles {}", crowd.tiles.len());
    }
}
