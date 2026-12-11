//! Dynamic gate for repository-built first-position cartridges only.
use crate::{cpu::Cpu, sfc};

pub(super) fn verify(cpu: &Cpu, fast: bool) -> Result<String, String> {
    let mut banks = [0u32; 9];
    for read in &cpu.rom_reads {
        let bank = read.bank & 0x7f;
        if !(1..=9).contains(&bank) {
            continue;
        }
        if read.memsel != fast || (read.op_bank >= 0x80) != fast || (read.bank >= 0x80) != fast {
            return Err(format!(
                "packed read at ${:02X}:{:04X} from opcode ${:02X} at ${:02X}:{:04X} with MEMSEL={}",
                read.bank,
                read.addr,
                read.op,
                read.op_bank,
                read.op_addr,
                u8::from(read.memsel)
            ));
        }
        banks[usize::from(bank - 1)] += 1;
    }
    if banks.contains(&0) {
        return Err(format!("packed bus replay omitted a data bank: {banks:?}"));
    }
    Ok(format!(
        "{} packed-data byte reads with issuing instructions in the selected mirror, banks 01..09: {banks:?}",
        banks.iter().sum::<u32>()
    ))
}

/// Change the first packed DBR load in layer zero to the matching slow mirror.
/// Both addresses contain the same weight. The classifier must still agree.
pub(super) fn low_data_twin(rom: &[u8]) -> Result<Vec<u8>, String> {
    let at = rom
        .get(..0x7fc0)
        .ok_or("missing stock code bank")?
        .windows(4)
        .position(|w| w[0] == 0xa9 && (0x81..=0x89).contains(&w[1]) && w[2..] == [0x48, 0xab])
        .ok_or("missing packed DBR initializer")?;
    let mut twin = rom.to_vec();
    twin[at + 1] &= 0x7f;
    sfc::fix_lorom_checksum(&mut twin)?;
    Ok(twin)
}

/// The cold stub enables MEMSEL and jumps to the high mirror. Change just one
/// of the two conditions; the same instructions and table bytes remain visible.
pub(super) fn reset_twins(rom: &[u8]) -> Result<[Vec<u8>; 2], String> {
    let mut candidates = rom[..0x7fc0]
        .windows(9)
        .enumerate()
        .filter(|(_, code)| code[..6] == [0xa9, 1, 0x8d, 0x0d, 0x42, 0x5c] && code[8] == 0x80);
    let (at, _) = candidates
        .next()
        .ok_or("missing stock FastROM reset path")?;
    if candidates.next().is_some() {
        return Err("ambiguous FastROM reset path".into());
    }
    let mut disabled = rom.to_vec();
    disabled[at + 1] = 0;
    sfc::fix_lorom_checksum(&mut disabled)?;
    let mut low_code = rom.to_vec();
    low_code[at + 8] = 0;
    sfc::fix_lorom_checksum(&mut low_code)?;
    Ok([disabled, low_code])
}
