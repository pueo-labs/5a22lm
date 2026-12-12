//! Counterbalanced local play kit with a separate reveal key.
use super::{emu, mode, sfc};
use std::{
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
};

const PERMUTATIONS: [[usize; 3]; 6] = [
    [1, 2, 0],
    [0, 2, 1],
    [2, 0, 1],
    [2, 1, 0],
    [0, 1, 2],
    [1, 0, 2],
];
const SETS: [&str; 4] = ["snail", "moth", "suitcase", "clock"];
const LABELS: [&str; 3] = ["a", "b", "c"];

fn play_order(group: usize, case: usize) -> [usize; 3] {
    let mut label_for_condition = [0; 3];
    for (label, condition) in PERMUTATIONS[group].into_iter().enumerate() {
        label_for_condition[condition] = label;
    }
    PERMUTATIONS[(group + case) % 6].map(|condition| label_for_condition[condition])
}

pub(super) fn options(args: &[String]) -> Result<Option<(PathBuf, usize)>, String> {
    let one = |key| -> Result<Option<&str>, String> {
        let mut matches = args.iter().enumerate().filter(|(_, s)| *s == key);
        let Some((at, _)) = matches.next() else {
            return Ok(None);
        };
        if matches.next().is_some() {
            return Err(format!("duplicate {key}"));
        }
        args.get(at + 1)
            .filter(|v| !v.is_empty() && !v.starts_with("--"))
            .map(|v| Some(v.as_str()))
            .ok_or_else(|| format!("missing value for {key}"))
    };
    let out = one("--auditions")?;
    let order = one("--audition-order")?;
    match (out, order) {
        (None, None) => Ok(None),
        (None, Some(_)) => Err("--audition-order needs --auditions".into()),
        (Some(path), order) => {
            let value = order
                .unwrap_or("1")
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=6).contains(n))
                .ok_or("--audition-order must be 1 through 6")?;
            Ok(Some((PathBuf::from(path), value - 1)))
        }
    }
}
pub(super) fn publish(
    out: &Path,
    order: usize,
    rom: &[u8],
    clips: &[emu::RgbImage],
    fixture: bool,
) -> Result<(), String> {
    if clips.len() != 12 {
        return Err("expected four setups and three rendered tags".into());
    }
    let assignment = PERMUTATIONS[order];
    let sources = ["generated", "strong authored", "swapped premise"];
    crate::maker::publish_receipt(out, |dir| {
        let store = |path: &Path, bytes: &[u8]| {
            fs::write(path, bytes).map_err(|e| format!("write {}: {e}", path.display()))
        };
        let mut key = String::from("cartridge\tsource\tsha256\n");
        for (index, &control) in assignment.iter().enumerate() {
            let mut cart = rom.to_vec();
            mode(&mut cart, control as u16, 8192)?;
            let file = format!("stage-{}.sfc", LABELS[index]);
            store(&dir.join(&file), &cart)?;
            writeln!(
                key,
                "{file}\t{}\t{}",
                sources[control],
                sfc::sha256_hex(&cart)
            )
            .unwrap();
        }
        let mut ballot = String::from(
            "set\ttrial\tcartridge\tframe\twould_play_another_yes_no_unsure\twords_or_timing_you_remember\n",
        );
        for (case, name) in SETS.iter().enumerate() {
            let order_in_set = play_order(order, case);
            for (trial, &index) in order_in_set.iter().enumerate() {
                let file = format!("{name}-{}.png", LABELS[index]);
                let clip = &clips[3 * case + assignment[index]];
                store(&dir.join(&file), &emu::encode_png(clip)?)?;
                writeln!(
                    ballot,
                    "{name}\t{}\tstage-{}.sfc\t{file}\t\t",
                    trial + 1,
                    LABELS[index]
                )
                .unwrap();
            }
        }
        let checkpoint = if fixture {
            "Synthetic fixture. Use the pinned model kit for a preference session."
        } else {
            "Pinned stories260K stock model."
        };
        let guide = format!(
            "# Intermission Club play card\n\n{checkpoint}\n\nChoose one premise or play all four. Read the three rows for that premise in ballot.tsv from top to bottom. The A, B and C filenames identify the cartridge. Open each one from reset. Leave the reveal file closed until the ballot is finished.\n\nFor the snail stay in the matinee. For the moth press Right once. For the suitcase press Select once. For the clock press Select, release, then press Right. Press A for the setup. Wait for the house-tag prompt and press Y in every trial. Keep the ordinary emulator speed and the same input sequence for each version. A tips the hat while you wait. B selects the house fallback and Select leaves the room, so record an interrupted trial separately.\n\nAfter the tag, compare the proposed callback with the premise. Use Left or Right to choose and A to deliver. Would you play one more set from this comic? Record yes, no or unsure and a short reason before opening the next cartridge. Leave listener identities off the ballot.\n\nFor a shorter reading, use the PNG listed on each row. Record that you read frames rather than playing. Frames capture the tag and artwork and omit the actual wait, interaction and sound. The reveal file maps each cartridge to the condition after voting.\n"
        );
        store(&dir.join("PLAY.md"), guide.as_bytes())?;
        store(&dir.join("ballot.tsv"), ballot.as_bytes())?;
        store(&dir.join("reveal-after-playing.tsv"), key.as_bytes())
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permutations_cover_all_label_assignments_and_reject_incomplete_options() {
        for case in 0..4 {
            let roles: Vec<_> = (0..6)
                .map(|group| play_order(group, case).map(|label| PERMUTATIONS[group][label]))
                .collect();
            for expected in PERMUTATIONS {
                assert_eq!(roles.iter().filter(|r| **r == expected).count(), 1);
            }
        }
        for perm in PERMUTATIONS {
            let mut sorted = perm;
            sorted.sort();
            assert_eq!(sorted, [0, 1, 2]);
            assert_eq!(PERMUTATIONS.iter().filter(|p| **p == perm).count(), 1);
        }
        for tokens in [
            &["--auditions"][..],
            &["--audition-order", "2"],
            &["--auditions", "a", "--audition-order", "7"],
            &["--auditions", "a", "--auditions", "b"],
        ] {
            let args: Vec<_> = tokens.iter().map(|s| s.to_string()).collect();
            assert!(options(&args).is_err());
        }
    }
}
