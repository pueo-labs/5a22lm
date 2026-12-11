//! Cold-boot each battery state observed between the real save stores.
use super::{Path, Y, buttons, emu, sfc};
use crate::{ref_model::crc16_ccitt, scene_tiles};
const SELECT: u16 = 1 << 2;
const L: u16 = 1 << 10;
const FIRST: usize = 16;
const STRIDE: usize = 64;
const USED: usize = 49;
const RESERVED: usize = FIRST + 2 * STRIDE;

pub(super) fn legacy() -> Vec<u8> {
    let mut sram = vec![0xff; 2048];
    sram[..8].copy_from_slice(&[0xca, 1, 255, 4, 0, 0, !4, 255]);
    sram
}

#[derive(Clone, Copy)]
pub(super) struct Archived<'a> {
    pub pair: u8,
    pub ids: [u16; 2],
    pub line: &'a str,
}

fn boot(
    core: &Path,
    rom: &[u8],
    battery: &[u8],
    record: Option<Archived<'_>>,
    authored: bool,
) -> Result<(), String> {
    let mut mounted = battery.to_vec();
    let keys = if authored {
        &[SELECT, super::X][..]
    } else {
        &[SELECT][..]
    };
    let run = emu::drive_battery(core, rom, 48, |f| buttons(f, keys), &mut mounted)?;
    if mounted != battery || run.wram_prefix(0x47)?[0x46] != 5 {
        return Err("cold boot altered the battery or failed to open the case file".into());
    }
    let frame = emu::crop_black(
        run.frame
            .as_ref()
            .ok_or("missing archived curator screen")?,
    );
    scene_tiles::verify_caption(&frame, 18, "FILED  WINCH KEY")?;
    let (label, text) = match record {
        Some(rec) if !authored => ("FILED LIVE CURATOR TURN", rec.line),
        Some(rec) if rec.pair == 1 => ("AUTHORED CURATOR NOTE", "LAMP AND KEY BEAR THE GULL"),
        Some(_) => ("AUTHORED CURATOR NOTE", "BELL AND KEY SHARE TWIN CUTS"),
        None => ("AUTHORED CURATOR NOTE", "NO NOTE REQUESTED"),
    };
    scene_tiles::verify_caption(&frame, 20, label)?;
    scene_tiles::verify_caption(&frame, 22, text)
}

pub(super) fn no_turn(core: &Path, rom: &[u8]) -> Result<(), String> {
    let mut battery = vec![0xff; 2048];
    let run = emu::drive_battery(
        core,
        rom,
        110,
        |f| buttons(f, &[super::LEFT, super::A, Y]),
        &mut battery,
    )?;
    if run.wram_prefix(0x47)?[0x46] != 3
        || battery[FIRST..FIRST + 10] != [0xcb, 2, 1, 4, 0, 0, 0, 0, 0, 0]
    {
        return Err("independent solve did not publish an empty-turn case file".into());
    }
    boot(core, rom, &battery, None, false)
}

fn fix_crc(record: &mut [u8]) {
    let crc = crc16_ccitt(&record[1..47], 0xffff);
    record[47..49].copy_from_slice(&crc.to_le_bytes());
}

// Model an already-used second slot before replacing it. The source
// generation zero remains newer when the alternate generation is 255.
pub(super) fn seed_older_slot(battery: &mut [u8]) {
    battery.copy_within(FIRST..FIRST + USED, FIRST + STRIDE);
    let old = &mut battery[FIRST + STRIDE..FIRST + STRIDE + USED];
    old[2] = 255;
    fix_crc(old);
}

pub(super) struct Replay<'a> {
    pub core: &'a Path,
    pub rom: &'a [u8],
    pub trace_rom: &'a [u8],
    pub identity: &'a [u8; 32],
}

impl Replay<'_> {
    pub(super) fn check(
        &self,
        prior: &[u8],
        previous: Option<Archived<'_>>,
        new: Archived<'_>,
        keys: &[u16],
        done: u32,
    ) -> Result<Vec<u8>, String> {
        let pair = new.pair;
        let seen = if pair == 1 { 5 } else { 6 };
        let mut body = [0; USED];
        body[..6].copy_from_slice(&[0xcb, 2, pair - 1, seen, pair + 1, pair]);
        body[6..8].copy_from_slice(&new.ids[0].to_le_bytes());
        body[8..10].copy_from_slice(&new.ids[1].to_le_bytes());
        body[10] = 1;
        body[15..47].copy_from_slice(self.identity);
        fix_crc(&mut body);
        let base = FIRST + STRIDE * usize::from(pair - 1);
        let mut expected = prior.to_vec();
        expected[base..base + USED].copy_from_slice(&body);
        let controller = |f| {
            if pair == 2 && (done + 6..done + 9).contains(&f) {
                super::X
            } else if pair == 2 && (done + 18..done + 21).contains(&f) {
                super::B
            } else if (done + 34..done + 37).contains(&f) {
                L
            } else if (done + 46..done + 49).contains(&f) {
                Y
            } else {
                buttons(f, keys)
            }
        };
        let mut trace_battery = prior.to_vec();
        let run = emu::drive_battery(
            self.core,
            self.trace_rom,
            done + 70,
            controller,
            &mut trace_battery,
        )?;
        let ram = run.wram_prefix(131072)?;
        if trace_battery != expected
            || (pair == 2 && ram[0x3520] != 3)
            || ram[0x46] != 3
            || ram[0x154a..0x154c] != (50 * RESERVED as u16).to_le_bytes()
        {
            return Err(format!(
                "live save trace, verdict or expected journal differs: pair {pair}, view {}, trace {:?}, actual {:?}, expected {:?}",
                ram[0x46],
                &ram[0x154a..0x154c],
                &trace_battery[base..base + USED],
                body
            ));
        }
        let mut normal = prior.to_vec();
        let solved = emu::drive_battery(self.core, self.rom, done + 70, controller, &mut normal)?;
        if normal != expected || solved.wram_prefix(0x47)?[0x46] != 3 {
            return Err("ordinary and instrumented live case save disagree".into());
        }
        boot(self.core, self.rom, prior, previous, false)?;
        let mut partial = prior.to_vec();
        for (i, (offset, val)) in std::iter::once((0, 0))
            .chain((1..USED).map(|n| (n, body[n])))
            .chain(std::iter::once((0, body[0])))
            .enumerate()
        {
            partial[base + offset] = val;
            let start = 0x1e000 + i * RESERVED;
            if ram[start..start + RESERVED] != partial[..RESERVED] {
                return Err(format!("live save differs after store {}", i + 1));
            }
            // Reconstruct the interrupted battery only from the observed stores.
            let mut cut = prior.to_vec();
            cut[..RESERVED].copy_from_slice(&ram[start..start + RESERVED]);
            boot(
                self.core,
                self.rom,
                &cut,
                if i == USED { Some(new) } else { previous },
                false,
            )?;
        }
        boot(self.core, self.rom, &normal, Some(new), true)?;
        if pair == 2 {
            for offset in 0..USED {
                let mut corrupt = normal.clone();
                corrupt[base + offset] ^= 1;
                boot(self.core, self.rom, &corrupt, previous, false)?;
            }
            for (offset, value) in [
                (3, 4),
                (4, 7),
                (5, 1),
                (6, 0),
                (8, 0),
                (10, 2),
                (12, 1),
                (15, !body[15]),
            ] {
                let mut corrupt = normal.clone();
                corrupt[base + offset] = value;
                fix_crc(&mut corrupt[base..base + USED]);
                boot(self.core, self.rom, &corrupt, previous, false)?;
            }
        }
        Ok(normal)
    }
}

pub(super) fn identity(pack: &[u8], mapping: &[u8]) -> [u8; 32] {
    let mut identity = pack.to_vec();
    identity.extend_from_slice(mapping);
    sfc::sha256_bytes(&identity)
}
