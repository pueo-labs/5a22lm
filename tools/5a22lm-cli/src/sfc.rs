//! LoROM image header, checksum, and reset contract.
//!
//! The checksum field is the 16-bit sum of every byte in a power-of-two image.
//! Its complement is that sum XOR `$FFFF`, stored little-endian just before it.
//! The four header bytes always add to `$01FE`, so zeroing them, summing, and
//! adding `$01FE` produces the value that makes the rule hold.

use std::fmt::Write as _;

pub const LOROM_HEADER: usize = 0x7FC0;
pub const MIN_ROM: usize = 32 * 1024;
pub const MAX_ROM: usize = 8 * 1024 * 1024;

pub const EXPECTED_MODEL_SHA256: &str =
    "b0a507e7ad0f626624f17112325e66691f9076d622e1d3274d103d00299f2696";
pub const EXPECTED_TOK_SHA256: &str =
    "037cb335abb25d1fa9e8ecae30ed2a3a8ace9302862ebcdc05d51a6bbb10c312";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SfcReport {
    pub title: String,
    pub map_mode: u8,
    pub chipset: u8,
    pub rom_size_byte: u8,
    pub ram_size_byte: u8,
    pub country: u8,
    pub version: u8,
    pub checksum: u16,
    pub reset: u16,
    pub fastrom: bool,
    pub bytes: usize,
}

pub fn sha256_hex(data: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let dig = Sha256::digest(data);
    let mut out = String::with_capacity(64);
    for b in dig {
        write!(&mut out, "{b:02x}").unwrap();
    }
    out
}

pub fn fix_lorom_checksum(rom: &mut [u8]) -> Result<u16, String> {
    check_geometry(rom)?;
    let hdr = LOROM_HEADER;
    rom[hdr + 0x1C] = 0;
    rom[hdr + 0x1D] = 0;
    rom[hdr + 0x1E] = 0;
    rom[hdr + 0x1F] = 0;
    let mut sum: u32 = 0;
    for b in rom.iter() {
        sum += u32::from(*b);
    }
    let checksum = (sum + 0x1FE) as u16;
    let complement = !checksum;
    rom[hdr + 0x1C] = complement as u8;
    rom[hdr + 0x1D] = (complement >> 8) as u8;
    rom[hdr + 0x1E] = checksum as u8;
    rom[hdr + 0x1F] = (checksum >> 8) as u8;
    Ok(checksum)
}

pub fn inspect(rom: &[u8]) -> Result<SfcReport, String> {
    check_geometry(rom)?;
    let hdr = LOROM_HEADER;
    let title_bytes = &rom[hdr..hdr + 21];
    if !title_bytes.iter().all(|b| b.is_ascii()) {
        return Err("header title is not ASCII".to_string());
    }
    let title = String::from_utf8_lossy(title_bytes).trim_end().to_string();
    if title.is_empty() {
        return Err("header title is empty".to_string());
    }
    let map_mode = rom[hdr + 0x15];
    if map_mode & 0x0F != 0 {
        return Err(format!(
            "map mode ${map_mode:02X} is not LoROM; HiROM and ExHiROM are later lanes"
        ));
    }
    let rom_size_byte = rom[hdr + 0x17];
    if rom_size_byte >= 31 {
        return Err(format!(
            "ROM size byte {rom_size_byte} is not a shift count"
        ));
    }
    let declared = (1usize << rom_size_byte) * 1024;
    if declared != rom.len() {
        return Err(format!(
            "ROM size byte {rom_size_byte} declares {declared} bytes, image is {}",
            rom.len()
        ));
    }
    let complement = u16::from_le_bytes([rom[hdr + 0x1C], rom[hdr + 0x1D]]);
    let checksum = u16::from_le_bytes([rom[hdr + 0x1E], rom[hdr + 0x1F]]);
    if complement != !checksum {
        return Err(format!(
            "checksum complement ${complement:04X} is not the XOR of ${checksum:04X}"
        ));
    }
    let mut sum: u32 = 0;
    for b in rom {
        sum += u32::from(*b);
    }
    if sum as u16 != checksum {
        return Err(format!(
            "checksum ${checksum:04X} does not match the byte sum ${:04X}",
            sum as u16
        ));
    }
    let reset = u16::from_le_bytes([rom[0x7FFC], rom[0x7FFD]]);
    if !(0x8000..0xFFC0).contains(&reset) {
        return Err(format!("reset vector ${reset:04X} is outside bank 0 code"));
    }
    let off = (reset - 0x8000) as usize;
    let entry = &rom[off..off + 3];
    if entry != [0x78, 0x18, 0xFB] {
        return Err(format!(
            "reset at ${reset:04X} is {:02X} {:02X} {:02X}, expected SEI CLC XCE",
            entry[0], entry[1], entry[2]
        ));
    }
    Ok(SfcReport {
        title,
        map_mode,
        chipset: rom[hdr + 0x16],
        rom_size_byte,
        ram_size_byte: rom[hdr + 0x18],
        country: rom[hdr + 0x19],
        version: rom[hdr + 0x1B],
        checksum,
        reset,
        fastrom: map_mode & 0x10 != 0,
        bytes: rom.len(),
    })
}

fn check_geometry(rom: &[u8]) -> Result<(), String> {
    if rom.len() % 1024 == 512 {
        return Err("image has a 512-byte copier header; 5a22lm images do not".to_string());
    }
    if rom.len() < MIN_ROM || rom.len() > MAX_ROM || !rom.len().is_power_of_two() {
        return Err(format!(
            "image length {} is outside a power-of-two LoROM from 32 KiB to 8 MiB",
            rom.len()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn byte_sum(rom: &[u8]) -> u16 {
        rom.iter().fold(0u32, |acc, b| acc + u32::from(*b)) as u16
    }

    #[test]
    fn checksum_matches_its_own_byte_sum() {
        let mut state = 0x1234_5678u32;
        for n in 0..8 {
            let mut rom = vec![0u8; 32 * 1024];
            for b in &mut rom {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                *b = (state >> 16) as u8;
            }
            rom[0x100] = n;
            let stored = fix_lorom_checksum(&mut rom).unwrap();
            let complement =
                u16::from_le_bytes([rom[LOROM_HEADER + 0x1C], rom[LOROM_HEADER + 0x1D]]);
            assert_eq!(complement, !stored);
            assert_eq!(byte_sum(&rom), stored);
            rom[0x200] ^= 0x01;
            assert_ne!(byte_sum(&rom), stored);
        }
    }

    #[test]
    fn inspect_accepts_a_header_that_follows_the_reset_contract() {
        let mut rom = vec![0u8; 32 * 1024];
        rom[0] = 0x78;
        rom[1] = 0x18;
        rom[2] = 0xFB;
        rom[0x7FFC] = 0x00;
        rom[0x7FFD] = 0x80;
        let title = b"5A22LM";
        rom[LOROM_HEADER..LOROM_HEADER + title.len()].copy_from_slice(title);
        for b in &mut rom[LOROM_HEADER + title.len()..LOROM_HEADER + 21] {
            *b = b' ';
        }
        rom[LOROM_HEADER + 0x15] = 0x20;
        rom[LOROM_HEADER + 0x17] = 5;
        fix_lorom_checksum(&mut rom).unwrap();
        let report = inspect(&rom).unwrap();
        assert_eq!(report.title, "5A22LM");
        assert!(!report.fastrom);
        assert_eq!(report.reset, 0x8000);
    }

    #[test]
    fn rejects_a_copier_header_and_a_non_power_of_two() {
        assert!(inspect(&vec![0u8; 32 * 1024 + 512]).is_err());
        assert!(inspect(&vec![0u8; 40 * 1024]).is_err());
    }
}
