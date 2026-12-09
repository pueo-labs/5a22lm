//! Signed int8 dot product on the PPU multiplier's write-twice latch.
//!
//! The latch rule is the one in docs/65816-optimization.md section 2: a write
//! of `new` to `$211B` sets `M7A = new * 256 + old` and then `old = new`, and
//! a write to `$211C` sets `M7B` and also `old`. The product is `M7A * M7B`
//! and is readable immediately. These three forms are the textbook split, the
//! zero-latch word form, and the latch-chain byte form. None of them is the
//! baseline kernel until the layout decision says so.

/// 24-bit signed sum kept the way the kernel keeps it: 16 bits in A, and a
/// high byte adjusted only when that 16-bit add overflows.
///
/// `value = high * 65536 + sext(low)`. A negative low half is itself negative,
/// so the high byte stays 0 until the sum leaves the signed 16-bit range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Acc24 {
    pub low: i16,
    pub high: i8,
    pub fixups: u32,
}

impl Acc24 {
    pub fn new() -> Self {
        Self {
            low: 0,
            high: 0,
            fixups: 0,
        }
    }

    pub fn add(&mut self, partial: i16) {
        let (sum, overflow) = self.low.overflowing_add(partial);
        self.low = sum;
        if overflow {
            if sum < 0 {
                self.high = self.high.wrapping_add(1);
            } else {
                self.high = self.high.wrapping_sub(1);
            }
            self.fixups += 1;
        }
    }

    pub fn value(self) -> i32 {
        i32::from(self.high) * 65536 + i32::from(self.low)
    }
}

pub fn decode_acc(low: u16, high: u8) -> i32 {
    Acc24 {
        low: low as i16,
        high: high as i8,
        fixups: 0,
    }
    .value()
}

/// PPU multiply latch. `product` is the signed 24-bit result in an `i32`.
#[derive(Clone, Debug)]
pub struct Latch {
    pub old: u8,
    m7a: i16,
    m7b: i8,
    product: i32,
}

impl Latch {
    pub fn new() -> Self {
        Self {
            old: 0,
            m7a: 0,
            m7b: 0,
            product: 0,
        }
    }

    pub fn write(&mut self, addr: u16, value: u8) {
        match addr {
            0x211B => self.write_211b(value),
            0x211C => self.write_211c(value),
            // Shared `old` latch, no multiply register of their own.
            0x210D | 0x210E | 0x211D | 0x211E | 0x211F | 0x2120 => self.old = value,
            _ => {}
        }
    }

    pub fn read_product_byte(&self, addr: u16) -> Option<u8> {
        let bits = self.product as u32;
        match addr {
            0x2134 => Some(bits as u8),
            0x2135 => Some((bits >> 8) as u8),
            0x2136 => Some((bits >> 16) as u8),
            _ => None,
        }
    }

    fn write_211b(&mut self, new: u8) {
        let bits = (u16::from(new) << 8) | u16::from(self.old);
        self.m7a = bits as i16;
        self.old = new;
        self.recompute();
    }

    fn write_211c(&mut self, new: u8) {
        self.m7b = new as i8;
        self.old = new;
        self.recompute();
    }

    fn recompute(&mut self) {
        self.product = i32::from(self.m7a) * i32::from(self.m7b);
    }

    /// Bits 8..23 of the product, which is `floor(product / 256)` for a
    /// negative product as well.
    pub fn mid_hi(&self) -> i16 {
        (self.product >> 8) as i16
    }

    pub fn low16(&self) -> i16 {
        self.product as i16
    }
}

pub fn dot(w: &[i8], x: &[i8]) -> i32 {
    w.iter()
        .zip(x.iter())
        .map(|(a, b)| i32::from(*a) * i32::from(*b))
        .sum()
}

fn acc_of(partials: impl IntoIterator<Item = i16>) -> Acc24 {
    let mut acc = Acc24::new();
    for p in partials {
        acc.add(p);
    }
    acc
}

/// Activation on `$211B` (sign-extended), weight on `$211C`, full product
/// from `$2134`.
pub fn textbook(w: &[i8], x: &[i8]) -> Acc24 {
    let mut latch = Latch::new();
    let mut partials = Vec::with_capacity(w.len());
    for (&wv, &xv) in w.iter().zip(x.iter()) {
        latch.write(0x211B, xv as u8);
        let high = if xv < 0 { 0xFF } else { 0x00 };
        latch.write(0x211B, high);
        latch.write(0x211C, wv as u8);
        partials.push(latch.low16());
    }
    acc_of(partials)
}

/// 16-bit stores: `(junk, W)` through `$211A`, `(x, 0)` through `$211C`.
pub fn zero_latch(w: &[i8], x: &[i8]) -> Acc24 {
    let mut latch = Latch::new();
    let mut partials = Vec::with_capacity(w.len());
    for (&wv, &xv) in w.iter().zip(x.iter()) {
        latch.write(0x211B, wv as u8);
        latch.write(0x211C, xv as u8);
        let partial = latch.mid_hi();
        latch.write(0x211D, 0);
        partials.push(partial);
    }
    acc_of(partials)
}

/// One `$211B` write per MAC. `old` carries the previous activation.
/// The returned sum still includes `E`. [`latch_chain_e`] is that error.
pub fn latch_chain_raw(w: &[i8], x: &[i8]) -> Acc24 {
    let mut latch = Latch::new();
    let n = w.len();
    if n == 0 {
        return Acc24::new();
    }
    latch.write(0x211C, x[n - 1] as u8);
    let mut partials = Vec::with_capacity(n);
    for (&wv, &xv) in w.iter().zip(x.iter()) {
        latch.write(0x211B, wv as u8);
        latch.write(0x211C, xv as u8);
        partials.push(latch.mid_hi());
    }
    acc_of(partials)
}

pub fn latch_chain_e(x: &[i8]) -> Acc24 {
    latch_chain_raw(&vec![0i8; x.len()], x)
}

/// How many times `Acc24` takes the signed-overflow fix-up on the true
/// products `w[j] * x[j]`, in that order. Each product fits in `i16`.
pub fn true_product_fixups(w: &[i8], x: &[i8]) -> u32 {
    let mut acc = Acc24::new();
    for (&wv, &xv) in w.iter().zip(x.iter()) {
        acc.add(i16::from(wv) * i16::from(xv));
    }
    acc.fixups
}

/// Fix-ups on the partial Design B actually adds: `mid_hi` after one `$211B`
/// write of `w` and one `$211C` write of `x`, primed with `x[n-1]`.
pub fn latch_chain_fixups(w: &[i8], x: &[i8]) -> u32 {
    if w.is_empty() {
        return 0;
    }
    let mut latch = Latch::new();
    latch.write(0x211C, x[w.len() - 1] as u8);
    let mut acc = Acc24::new();
    for (&wv, &xv) in w.iter().zip(x.iter()) {
        latch.write(0x211B, wv as u8);
        latch.write(0x211C, xv as u8);
        acc.add(latch.mid_hi());
    }
    acc.fixups
}

#[cfg(test)]
pub fn latch_chain(w: &[i8], x: &[i8]) -> i32 {
    latch_chain_raw(w, x).value() - latch_chain_e(x).value()
}

/// Pattern ids stored in the bench ROM directory.
pub fn row_pattern(pattern: u8, n: usize) -> Result<(Vec<i8>, Vec<i8>), String> {
    let mut w = vec![0i8; n];
    let mut x = vec![0i8; n];
    match pattern {
        0 => {
            for i in 0..n {
                w[i] = ((i as i32) * 17 + 3) as u8 as i8;
                x[i] = ((i as i32) * 29 - 11) as u8 as i8;
            }
        }
        1 => {
            w.fill(127);
            x.fill(127);
        }
        2 => {
            w.fill(-127);
            x.fill(127);
        }
        3 => {
            for (i, cell) in x.iter_mut().enumerate() {
                *cell = ((i as i32) * 29 - 11) as u8 as i8;
            }
        }
        4 => {
            if n <= 100 {
                return Err(format!(
                    "spike pattern needs more than 100 columns, got {n}"
                ));
            }
            w[100] = 1;
            x[100] = -5;
        }
        other => return Err(format!("unknown bench pattern {other}")),
    }
    Ok((w, x))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lcg(state: &mut u32) -> i8 {
        *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        (*state >> 24) as i8
    }

    fn assert_row(w: &[i8], x: &[i8]) {
        let expect = dot(w, x);
        assert_eq!(textbook(w, x).value(), expect, "textbook");
        assert_eq!(zero_latch(w, x).value(), expect, "zero-latch");
        assert_eq!(latch_chain(w, x), expect, "latch-chain");
    }

    #[test]
    fn edge_rows_match_the_integer_dot_product() {
        for n in [1usize, 2, 8, 64, 172] {
            assert_row(&vec![0; n], &vec![0; n]);
            assert_row(&vec![0; n], &vec![127; n]);
            assert_row(&vec![127; n], &vec![127; n]);
            assert_row(&vec![-127; n], &vec![127; n]);
            assert_row(&vec![-127; n], &vec![-127; n]);
            let mut one_w = vec![0i8; n];
            let mut one_x = vec![0i8; n];
            one_w[n / 2] = 1;
            one_x[n / 2] = -5;
            assert_row(&one_w, &one_x);
            let (w, x) = row_pattern(0, n).unwrap();
            assert_row(&w, &x);
        }
    }

    #[test]
    fn random_rows_match_and_a_mid_row_latch_write_does_not() {
        let mut state = 0x5A22_u32;
        let mut rows = 0usize;
        for n in [64usize, 172] {
            for _ in 0..(4800 / 2) {
                let w: Vec<i8> = (0..n).map(|_| lcg(&mut state)).collect();
                let x: Vec<i8> = (0..n).map(|_| lcg(&mut state)).collect();
                assert_row(&w, &x);
                rows += 1;
            }
        }
        assert_eq!(rows, 4800);

        let (w, x) = row_pattern(0, 64).unwrap();
        let clean = latch_chain(&w, &x);
        let mut latch = Latch::new();
        let n = w.len();
        latch.write(0x211C, x[n - 1] as u8);
        let mut acc = Acc24::new();
        for (j, (&wv, &xv)) in w.iter().zip(x.iter()).enumerate() {
            if j == 7 {
                latch.write(0x211B, 0x7F);
            }
            latch.write(0x211B, wv as u8);
            latch.write(0x211C, xv as u8);
            acc.add(latch.mid_hi());
        }
        let dirty = acc.value() - latch_chain_e(&x).value();
        assert_ne!(dirty, clean);
    }

    #[test]
    fn all_127_fixups_fire_and_the_sum_stays_exact() {
        let w = vec![127i8; 64];
        let x = vec![127i8; 64];
        let acc = textbook(&w, &x);
        assert_eq!(acc.value(), 64 * 127 * 127);
        assert_eq!(acc.fixups, 16);
        assert_eq!(true_product_fixups(&w, &x), 16);
        assert_eq!(latch_chain_fixups(&w, &x), latch_chain_raw(&w, &x).fixups);
    }
}
