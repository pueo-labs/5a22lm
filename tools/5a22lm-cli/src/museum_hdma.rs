//! Read-only check of the linked Museum turntable's channel 1 programming.
use crate::sfc;

const MAP_UPLOAD_END: &[u8] = &[0xa2, 0, 8, 0x8e, 5, 0x43, 0xa9, 1, 0x8d, 0x0b, 0x42];
const VBLANK_ENABLE: &[u8] = &[
    0xad, 0x12, 0x42, 0x30, 0xfb, 0xad, 0x12, 0x42, 0x10, 0xfb, 0xa9, 2, 0x8d, 0x0c, 0x42,
];

pub(crate) fn verify(rom: &[u8]) -> Result<String, String> {
    sfc::BoardProfile::Museum.verify(rom)?;
    let live = rom.len() == 512 * 1024;
    let bank = if live { 0x8f } else { 0 };
    let start = if live { 15 * 32768 } else { 0 };
    let program = rom
        .get(start..start + 0x7f90)
        .ok_or("missing Museum program bank")?;
    let mut anchors = program
        .windows(MAP_UPLOAD_END.len())
        .enumerate()
        .filter(|(_, w)| *w == MAP_UPLOAD_END);
    let at = anchors
        .next()
        .ok_or_else(|| format!("missing Museum chart upload in bank ${bank:02X}"))?
        .0
        + MAP_UPLOAD_END.len();
    if anchors.next().is_some() {
        return Err(format!("ambiguous Museum chart upload in bank ${bank:02X}"));
    }
    let addr = 0x8000 + at;
    let setup = program.get(at..).ok_or("truncated Museum register setup")?;
    if !setup.starts_with(&[0x9c, 0x10, 0x43, 0xa9])
        || setup.get(5..9) != Some(&[0x8d, 0x11, 0x43, 0xa2])
        || setup.get(11..14) != Some(&[0x8e, 0x12, 0x43])
    {
        return Err(format!(
            "unsupported Museum HDMA channel setup at ${bank:02X}:{addr:04X}"
        ));
    }
    let target = 0x2100 + u16::from(setup[4]);
    if target != 0x2105 {
        return Err(format!(
            "Museum HDMA at ${bank:02X}:{addr:04X} targets ${target:04X}, expected BGMODE $2105"
        ));
    }
    let table_bank: &[u8] = if live {
        &[0xa9, 0x8f, 0x8d, 0x14, 0x43]
    } else {
        &[0x9c, 0x14, 0x43]
    };
    let tail = &setup[14..];
    if !tail
        .strip_prefix(table_bank)
        .is_some_and(|t| t.starts_with(VBLANK_ENABLE))
    {
        return Err(format!(
            "unexpected Museum HDMA table bank or channel enable at ${bank:02X}:{addr:04X}"
        ));
    }
    let table = u16::from_le_bytes([setup[9], setup[10]]);
    let data = table
        .checked_sub(0x8000)
        .and_then(|off| program.get(usize::from(off)..usize::from(off) + 7));
    if data != Some(&[127, 7, 1, 7, 1, 1, 0]) {
        return Err(format!(
            "unsupported Museum split table at ${bank:02X}:{table:04X}, expected 128 upper Mode 7 lines then Mode 1 and terminator"
        ));
    }
    Ok(format!(
        "Museum chart channel 1 at ${bank:02X}:{addr:04X} uses direct HDMA to BGMODE $2105, table ${bank:02X}:{table:04X}, 128 upper Mode 7 lines then Mode 1"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_chart_rejects_a_rechecksummed_latch_target_and_broken_split() {
        let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let rom = crate::museum::image(&repo, &[]).unwrap();
        verify(&rom).unwrap();
        let at = rom
            .windows(MAP_UPLOAD_END.len())
            .position(|w| w == MAP_UPLOAD_END)
            .unwrap()
            + MAP_UPLOAD_END.len();
        let table = usize::from(u16::from_le_bytes([rom[at + 9], rom[at + 10]]) - 0x8000);
        for (offset, value, why) in [
            (at + 4, 0x1b, "$211B"),
            (at + 4, 0x0d, "$210D"),
            (at, 0xea, "channel setup"),
            (table + 6, 0x80, "split table"),
            (at + 10, 0x7f, "split table"),
        ] {
            let mut bad = rom.clone();
            bad[offset] = value;
            sfc::fix_lorom_checksum(&mut bad).unwrap();
            assert!(verify(&bad).unwrap_err().contains(why));
        }
    }
}
