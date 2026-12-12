//! Ordered data reads in the stock packed KV allocations. Other WRAM users
//! occupy the gaps between these regions and have separate replay contracts.
use sha2::{Digest, Sha256};
use std::fmt::Write;

pub(super) const BASES: [usize; 5] = [0x4000, 0x8400, 0x10000, 0x14400, 0x18800];

#[derive(Default)]
pub(crate) struct CacheTraffic {
    pub(crate) reads: [u32; 2],
    digest: Sha256,
    pub(crate) entry_clocks: u64,
    pub(crate) stage_ends: Vec<u64>,
}

impl CacheTraffic {
    pub(crate) fn record(&mut self, bank: u8, addr: u16, value: u8) {
        let [lo, hi] = addr.to_le_bytes();
        self.reads[usize::from(bank - 0x7e)] += 1;
        self.digest.update([bank, lo, hi, value]);
    }

    pub(crate) fn finish(self) -> ([u32; 2], String) {
        let mut hex = String::with_capacity(64);
        for byte in self.digest.finalize() {
            write!(hex, "{byte:02x}").unwrap();
        }
        (self.reads, hex)
    }
}

pub(crate) struct CacheReplay<'a> {
    pub position: u16,
    pub token: u16,
    pub crc: u16,
    pub prior: &'a [u8],
}

impl CacheReplay<'_> {
    pub(super) fn restore(&self, wram: &mut [u8]) -> Result<(), String> {
        if self.position > 255
            || self.token >= 512
            || self.prior.len() != usize::from(self.position) * 340
        {
            return Err("invalid packed attention replay prefix".into());
        }
        if self.position == 0 {
            if wram[0x1f46..0x1f4a] != [0, 0, 1, 0] || wram[0x1f4c..0x1f4e] != [0xff, 0xff] {
                return Err("unexpected cold sequence cursor, BOS or token CRC".into());
            }
            return Ok(());
        }
        for (pos, record) in self.prior.as_chunks::<340>().0.iter().enumerate() {
            for (&base, layer) in BASES.iter().zip(record.as_chunks::<68>().0) {
                let at = base + pos * 68;
                wram[at..at + 68].copy_from_slice(layer);
            }
        }
        wram[0x1f46..0x1f48].copy_from_slice(&self.position.to_le_bytes());
        wram[0x1f48..0x1f4a].copy_from_slice(&self.token.to_le_bytes());
        wram[0x1f4c..0x1f4e].copy_from_slice(&self.crc.to_le_bytes());
        Ok(())
    }
}
