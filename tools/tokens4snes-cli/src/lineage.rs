//! Offline design briefs for the known sibling examples.
#[allow(unused_imports)]
use crate::sfc::PlainCanonical;
use crate::{rombuild, sfc};
use std::{fs, path::Path};

struct Brief {
    game: &'static str,
    wrapper: &'static str,
    interaction: &'static str,
    scene: &'static str,
    replay: &'static str,
}

const BRIEFS: &[Brief] = &[
    Brief {
        game: "game_image", wrapper: "rom.s",
        interaction: "Take the field glass to the alley and the twilight sky, then develop both prints for the field book.",
        scene: "Redraw the brass sight in 4bpp around a separate picture tilemap. Keep the last developed print visible until the new tiles and palette are ready for VBlank.",
        replay: "Develop the alley, start the sky, cancel, then finish it. Check the first print survives cancellation and the survey count advances exactly once for each site.",
    },
    Brief {
        game: "game_speech", wrapper: "rom.s",
        interaction: "Send a fishing boat's call and see the pier keeper light the beacon when the call finishes.",
        scene: "Draw a dusk pier behind the boat in Mode 1. Send bounded phoneme cues to original SPC700 code and animate the beacon from the acknowledged completion.",
        replay: "Switch calls, cut one with B, then transmit the complete second call. Compare spoken cue order, captured PCM and the first visible beacon against the cancelled route.",
    },
    Brief {
        game: "imagine", wrapper: "rom.s",
        interaction: "Type a short picture idea, develop it, then remix or repeat the same seed.",
        scene: "Redraw a print workshop with a 4bpp paper surface, a legible keyboard and separate SNES ink ramps. Let the drawing model fill a bounded tile buffer.",
        replay: "Type one familiar and one held-out subject. Compare repeat-seed pixels, remix, cancel mid-draw and restore the draft. Keep recognizability a separate player judgement.",
    },
    Brief {
        game: "tin_roof", wrapper: "rom.s",
        interaction: "Read the wind, cover a rooftop lane with a doubles partner and return the shuttle in a race to five.",
        scene: "Redraw the sunset roofs in Mode 1, with a legible foreground wind pennant and contrasting OBJ silhouettes for the shuttle and both partners.",
        replay: "Play the same launch and wind with the learned partner and the rules partner. Check the receiving lane, block, score and restart while ordinary movement and shot timing stay responsive.",
    },
    Brief {
        game: "voice_booth", wrapper: "rom.s",
        interaction: "Type a line for Pip, hear its local electronic voice and watch the radio portrait speak.",
        scene: "Redraw the desk radio in 4bpp and drive a small set of mouth poses from the speech cues actually acknowledged by the SPC700.",
        replay: "Speak a familiar and an unfamiliar word, compare displayed mouth events with phone order and captured PCM, then stop and start a different line.",
    },
    Brief {
        game: "notice_board",
        wrapper: "rom_notice_sxrom.s",
        interaction: "Choose a village board and press A to read a posting, with an authored notice available when the model is off.",
        scene: "Draw the copper kettle in a dusk shop with warm 4bpp highlights and a high contrast text row.",
        replay: "Read each board with the model off, start a rumor and cancel it with B. Verify the selected board and authored posting remain visible without a stale token.",
    },
    Brief {
        game: "museum",
        wrapper: "rom_museum_sxrom.s",
        interaction: "Deduce the missing exhibit from the curator's clues.",
        scene: "Draw three distinct display cases in Mode 1, with glass reflections behind readable silhouettes.",
        replay: "Inspect and accuse across the six NES cases with the model off and on. Compare the three exhibit choices, clue IDs and final verdicts.",
    },
    Brief {
        game: "comet_dispatch",
        wrapper: "rom_comet_sxrom.s",
        interaction: "Steer a dispatch through the active routing wave and reflect between runs.",
        scene: "Draw an orbital chart with a Mode 7 overview between waves, returning to the action view before control resumes.",
        replay: "Feed the same timed turns with and without the intermission and compare each position and score.",
    },
    Brief {
        game: "intermission_club",
        wrapper: "rom_club_sxrom.s",
        interaction: "Choose a prop and a grievance, then perform the suggestion.",
        scene: "Stage the comedian in a small Mode 1 basement with separate foreground heads and readable prop silhouettes.",
        replay: "Perform the same three presses, cancel a pending line and check the chosen prop survives.",
    },
    Brief {
        game: "low_water",
        wrapper: "rom_lowwater_sxrom.s",
        interaction: "Revisit a village resident who remembers the player's choice.",
        scene: "Give the dock and gardens distinct dusk palettes and reserve cartridge SRAM for versioned village state.",
        replay: "Visit, choose, cold boot and revisit; verify the remembered choice with model on and off.",
    },
    Brief {
        game: "nowhere_am",
        wrapper: "rom_nowhere_sxrom.s",
        interaction: "Tune in to a different local station edition on the next boot.",
        scene: "Draw a warmly lit radio dial against a layered night skyline, with readable captions for every station ident.",
        replay: "Compare two cold boots and the fixed-seed override, including the visible edition and sign-off.",
    },
    Brief {
        game: "pi_harness",
        wrapper: "rom_pi_sxrom.s",
        interaction: "Compose a studio prompt with the pad and inspect the response.",
        scene: "Redraw the editing desk with separate Mode 1 keyboard and text areas.",
        replay: "Type, correct and cancel the same prompt; compare committed text and ensure the cancelled result stays hidden.",
    },
    Brief {
        game: "prompt_painter",
        wrapper: "rom_painter_sxrom.s",
        interaction: "Compose a picture from a subject and scene choices using the pad.",
        scene: "Draw a new 4bpp harbor atlas with a reserved highlight palette for the selected subject.",
        replay: "Repeat one composition with the same controls and verify that its subject remains visible when inference is skipped.",
    },
    Brief {
        game: "pulse_deck",
        wrapper: "rom_pulsedeck_sxrom.s",
        interaction: "Keep the groove playing while choosing a bounded pattern mutation.",
        scene: "Draw the groovebox pads in 4bpp and highlight the active step with a small tilemap update.",
        replay: "Request then cancel a mutation; compare step order with the uninterrupted baseline and measure audio continuity when available.",
    },
    Brief {
        game: "second_shift",
        wrapper: "rom_second_shift_sxrom.s",
        interaction: "Hear a sixteen-bar take to its ending, choose a hook and ask for space or lift in the next take.",
        scene: "Redraw the dance floor in Mode 1. Light the performers on downbeats and let a native SPC700 transport play the arrangement while the 65816 prepares a bounded edit.",
        replay: "Play to the final downbeat, select a new hook and request space or lift. Cancel a pending edit and replay the rules arrangement. Compare the captured downbeats, unchanged voices, ending mute and next take.",
    },
    Brief {
        game: "signal_chat",
        wrapper: "rom_chat_sxrom.s",
        interaction: "Ask a compact question of a radio host whose station facts stay consistent.",
        scene: "Draw the host's lamplit desk behind a separate foreground transcript using Mode 1.",
        replay: "Ask about the host and the station, cancel mid-answer, and compare the authored identity before and after cancellation.",
    },
    Brief {
        game: "signal_voice",
        wrapper: "rom_voice_sxrom.s",
        interaction: "Trigger a station cue and follow a short captioned radio line.",
        scene: "Draw a receiver with a bright tuning needle, maintaining caption contrast throughout the cue.",
        replay: "Trigger and cancel a line, then compare caption order and measure cue timing when the audio track is available.",
    },
    Brief {
        game: "turtle",
        wrapper: "rom_turtle_sxrom.s",
        interaction: "Waddle, nibble and tuck into the shell while an optional thought arrives.",
        scene: "Draw a pond with a layered reed bank and try a Mode 7 water view between inference steps.",
        replay: "Replay waddle, nibble and tuck both while waiting and with thoughts disabled; compare position and shell state.",
    },
];

pub(crate) fn write(source: &Path, output: &Path) -> Result<String, String> {
    let source = source.plain_canonicalize().map_err(|e| e.to_string())?;
    let key = source
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("expected sibling example directory")?;
    let brief = BRIEFS.iter().find(|b| b.game == key).ok_or_else(|| {
        format!("unrecognized sibling example {key:?}; expected a named game under examples")
    })?;
    let includes: &[&str] = match key {
        "game_image" => &["field_notes.inc", "notebook_art.inc"],
        "game_speech" => &["caller.inc", "harbor.inc"],
        "imagine" => &["decoder.inc"],
        "second_shift" => &["producer.inc", "producer_head.inc", "floor_chr.inc"],
        "tin_roof" => &["rally.inc", "actors.inc", "skyline.inc"],
        "voice_booth" => &["voice.inc", "art.inc", "sounds.inc"],
        _ => &[],
    };
    let mut local_inputs = Vec::new();
    if !includes.is_empty() {
        local_inputs.push(brief.wrapper.to_owned());
        local_inputs.extend(includes.iter().map(|name| (*name).to_owned()));
    } else {
        local_inputs.push(format!("{key}.inc"));
        // Older single-include exports remain usable. A present but unreadable
        // or dangling wrapper must still fail rather than silently disappear.
        match source.join(brief.wrapper).symlink_metadata() {
            Ok(_) => local_inputs.push(brief.wrapper.to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(format!("inspect {}: {e}", brief.wrapper)),
        }
    }
    let mut evidence = String::new();
    for name in &local_inputs {
        let path = source.join(name);
        let resolved = path
            .plain_canonicalize()
            .map_err(|e| format!("read {}: {e}", path.display()))?;
        if !resolved.starts_with(&source) {
            return Err(format!(
                "lineage input {} resolves outside the selected game",
                path.display()
            ));
        }
        let bytes = sfc::read_capped(&resolved, 2 * 1024 * 1024)?;
        evidence.push_str(&format!(
            "- `{name}` SHA-256 `{}`\n",
            sfc::sha256_hex(&bytes)
        ));
    }
    let plan = format!(
        "# {key} on the SNES\n\n## NES source evidence\n\n{evidence}\nThese are the local inputs to this curated brief. Compare edited gameplay against the interaction below.\n\n## Player interaction\n\n{}\n\n## Proposed scene\n\n{}\n\n## Controller regression check\n\n{}\n\n## Platform budget\n\nStart with stock LoROM and 128 KiB WRAM. Record token count, WRAM windows and maximum dirty upload per VBlank for this scene. Use original 65816 gameplay and inference code. Start the redraw with Mode 1 and the 15-bit palette. D3 gives the kernel ownership of $211B/$211C and their shared PPU latch. Schedule any Mode 7 changes in separate intervals while inference is idle. For sound, use original SPC700 assembly and test the CPU/APU command timing and audible result. Rebuild mapper and save assumptions for the chosen stock board. Game code validates saves and owns progression and scoring. Record the emulator, cartridge hash, controller route and result for each implementation.\n",
        brief.interaction, brief.scene, brief.replay
    );
    rombuild::publish_file(output, plan.as_bytes(), false)?;
    Ok(format!(
        "Wrote the {key} design brief to {}",
        output.display()
    ))
}

/// Record the entire staged library in one publication. The inventory
/// is independent of the built-in briefs, so a new title cannot disappear.
pub(crate) fn library(source: &Path, output: &Path) -> Result<String, String> {
    let source = source.plain_canonicalize().map_err(|e| e.to_string())?;
    let parent = output
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if parent
        .plain_canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(&source)
    {
        return Err("put the generated plan library outside the sibling examples directory".into());
    }
    let mut games = Vec::new();
    for entry in fs::read_dir(&source).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let ty = entry.file_type().map_err(|e| e.to_string())?;
        if ty.is_symlink() {
            return Err(format!(
                "symlink in sibling inventory: {}",
                entry.path().display()
            ));
        }
        if ty.is_dir() {
            games.push(entry.path());
        }
    }
    if games.is_empty() {
        return Err("no game directories in the sibling library".into());
    }
    games.sort();
    crate::maker::publish_receipt(output, |staged| {
        let mut index = String::from(
            "# SNES follow-on plans\n\n| Staged NES game | Plan SHA-256 |\n| --- | --- |\n",
        );
        for game in &games {
            let name = game
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("non-UTF-8 game directory")?;
            let file = format!("{name}.md");
            let plan = staged.join(&file);
            write(game, &plan)?;
            let bytes = sfc::read_capped(&plan, 64 * 1024)?;
            index.push_str(&format!(
                "| [{name}]({file}) | `{}` |\n",
                sfc::sha256_hex(&bytes)
            ));
        }
        rombuild::publish_file(&staged.join("index.md"), index.as_bytes(), false)
    })?;
    Ok(format!(
        "Published {} SNES follow-on plans to {}",
        games.len(),
        output.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scratch::Scratch;
    use std::fs;

    #[test]
    fn second_shift_records_local_sources_and_keeps_prior_plans() {
        let scratch = Scratch::new("lineage").unwrap();
        let source = scratch.path().join("second_shift");
        fs::create_dir(&source).unwrap();
        let files = [
            "producer.inc",
            "floor_chr.inc",
            "producer_head.inc",
            "rom_second_shift_sxrom.s",
        ];
        let out = scratch.path().join("plans with spaces").join("shift.md");
        for name in &files[..3] {
            fs::write(source.join(name), name).unwrap();
        }
        assert!(write(&source, &out).unwrap_err().contains(files[3]));
        assert!(!out.exists());
        fs::write(source.join(files[3]), files[3]).unwrap();
        write(&source, &out).unwrap();
        let plan = fs::read_to_string(&out).unwrap();
        for name in files {
            assert!(plan.contains(&format!(
                "`{name}` SHA-256 `{}`",
                sfc::sha256_hex(name.as_bytes())
            )));
        }
        assert!(
            plan.contains("sixteen-bar") && plan.contains("SPC700") && plan.contains("$211B/$211C")
        );
        fs::write(source.join("producer.inc"), "edited hook").unwrap();
        assert!(write(&source, &out).is_err());
        assert_eq!(fs::read_to_string(&out).unwrap(), plan);
        let next = scratch.path().join("edited.md");
        write(&source, &next).unwrap();
        let updated = fs::read_to_string(next).unwrap();
        assert!(updated.contains(&sfc::sha256_hex(b"edited hook")));
        assert!(!updated.contains(&sfc::sha256_hex(b"producer.inc")));
    }

    #[test]
    fn complete_library_includes_new_titles_and_refuses_partial_publication() {
        let scratch = Scratch::new("lineage-library").unwrap();
        let examples = scratch.path().join("examples");
        for (game, files) in [
            ("museum", &["museum.inc"][..]),
            ("game_speech", &["rom.s", "caller.inc", "harbor.inc"][..]),
        ] {
            let folder = examples.join(game);
            fs::create_dir_all(&folder).unwrap();
            for file in files {
                fs::write(folder.join(file), format!("{game} {file}")).unwrap();
            }
        }
        let output = scratch.path().join("first");
        library(&examples, &output).unwrap();
        let index = fs::read_to_string(output.join("index.md")).unwrap();
        let plans: Vec<_> = index
            .lines()
            .filter(|line| line.starts_with("| ["))
            .collect();
        assert_eq!(plans.len(), 2);
        for (row, game) in plans.iter().zip(["game_speech", "museum"]) {
            let plan = fs::read(output.join(format!("{game}.md"))).unwrap();
            assert!(
                row.contains(&format!("[{game}]({game}.md)"))
                    && row.contains(&sfc::sha256_hex(&plan))
            );
        }
        let existing = output.join("museum.md");
        let original = fs::read(&existing).unwrap();
        assert!(library(&examples, &output).is_err());
        assert_eq!(fs::read(existing).unwrap(), original);
        fs::create_dir(examples.join("new_untested_cart")).unwrap();
        let next = scratch.path().join("second");
        assert!(library(&examples, &next)
            .unwrap_err()
            .contains("new_untested_cart"));
        assert!(!next.exists());
        assert!(library(&examples, &examples.join("out")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn input_symlink_cannot_import_an_unrelated_file() {
        let scratch = Scratch::new("lineage-link").unwrap();
        let source = scratch.path().join("museum");
        fs::create_dir(&source).unwrap();
        let outside = scratch.path().join("other");
        fs::write(&outside, "unrelated").unwrap();
        let linked = source.join("museum.inc");
        std::os::unix::fs::symlink(outside, linked).unwrap();
        let out = scratch.path().join("museum.md");
        assert!(write(&source, &out).unwrap_err().contains("outside"));
        assert!(!out.exists());
    }
}
