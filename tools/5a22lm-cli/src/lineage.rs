//! Offline design briefs for the known sibling examples.
use crate::{rombuild, sfc};
use std::path::Path;

struct Brief {
    game: &'static str,
    interaction: &'static str,
    scene: &'static str,
    replay: &'static str,
}

const BRIEFS: &[Brief] = &[
    Brief {
        game: "notice_board",
        interaction: "Help a neighbor by reading postings and finding a missing object.",
        scene: "Draw the copper kettle in a dusk shop with warm 4bpp highlights and a high contrast text row.",
        replay: "Read both clues, return the kettle, then repeat with an invalid posting and confirm the ending stays locked.",
    },
    Brief {
        game: "museum",
        interaction: "Deduce the missing exhibit from the curator's clues.",
        scene: "Draw three distinct display cases in Mode 1, with glass reflections behind readable silhouettes.",
        replay: "Solve all three cases with the model off and on; compare exhibit IDs and final verdicts.",
    },
    Brief {
        game: "comet_dispatch",
        interaction: "Steer a dispatch through the active routing wave and reflect between runs.",
        scene: "Draw an orbital chart with a Mode 7 overview between waves, returning to the action view before control resumes.",
        replay: "Feed the same timed turns with and without the intermission and compare each position and score.",
    },
    Brief {
        game: "intermission_club",
        interaction: "Choose a prop and a grievance, then perform the suggestion.",
        scene: "Stage the comedian in a small Mode 1 basement with separate foreground heads and readable prop silhouettes.",
        replay: "Perform the same three presses, cancel a pending line and check the chosen prop survives.",
    },
    Brief {
        game: "low_water",
        interaction: "Revisit a village resident who remembers the player's choice.",
        scene: "Give the dock and gardens distinct dusk palettes and reserve cartridge SRAM for versioned village state.",
        replay: "Visit, choose, cold boot and revisit; verify the remembered choice with model on and off.",
    },
    Brief {
        game: "nowhere_am",
        interaction: "Tune in to a different local station edition on the next boot.",
        scene: "Draw a warmly lit radio dial against a layered night skyline, with readable captions for every station ident.",
        replay: "Compare two cold boots and the fixed-seed override, including the visible edition and sign-off.",
    },
    Brief {
        game: "pi_harness",
        interaction: "Compose a studio prompt with the pad and inspect the response.",
        scene: "Redraw the editing desk with separate Mode 1 keyboard and text areas.",
        replay: "Type, correct and cancel the same prompt; compare committed text and ensure the cancelled result stays hidden.",
    },
    Brief {
        game: "prompt_painter",
        interaction: "Compose a picture from a subject and scene choices using the pad.",
        scene: "Draw a new 4bpp harbor atlas with a reserved highlight palette for the selected subject.",
        replay: "Repeat one composition with the same controls and verify that its subject remains visible when inference is skipped.",
    },
    Brief {
        game: "pulse_deck",
        interaction: "Keep the groove playing while choosing a bounded pattern mutation.",
        scene: "Draw the groovebox pads in 4bpp and highlight the active step with a small tilemap update.",
        replay: "Request then cancel a mutation; compare step order with the uninterrupted baseline and measure audio continuity when available.",
    },
    Brief {
        game: "signal_chat",
        interaction: "Ask a compact question of a radio host whose station facts stay consistent.",
        scene: "Draw the host's lamplit desk behind a separate foreground transcript using Mode 1.",
        replay: "Ask about the host and the station, cancel mid-answer, and compare the authored identity before and after cancellation.",
    },
    Brief {
        game: "signal_voice",
        interaction: "Trigger a station cue and follow a short captioned radio line.",
        scene: "Draw a receiver with a bright tuning needle, maintaining caption contrast throughout the cue.",
        replay: "Trigger and cancel a line, then compare caption order and measure cue timing when the audio track is available.",
    },
    Brief {
        game: "turtle",
        interaction: "Waddle, nibble and tuck into the shell while an optional thought arrives.",
        scene: "Draw a pond with a layered reed bank and try a Mode 7 water view between inference steps.",
        replay: "Replay waddle, nibble and tuck both while waiting and with thoughts disabled; compare position and shell state.",
    },
];

pub(crate) fn write(source: &Path, output: &Path) -> Result<String, String> {
    let source = source.canonicalize().map_err(|e| e.to_string())?;
    let key = source
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or("expected sibling example directory")?;
    let brief = BRIEFS
        .iter()
        .find(|b| b.game == key)
        .ok_or("unrecognized sibling example; expected a named game under examples")?;
    let filename = format!("{key}.inc");
    let bytes = sfc::read_capped(&source.join(&filename), 2 * 1024 * 1024)?;
    let plan = format!(
        "# {key} on the SNES\n\nSource {filename}, SHA256 {}.\n\n## Player interaction\n\n{}\n\n## Proposed scene\n\n{}\n\n## Controller regression check\n\n{}\n\n## Platform budget\n\nStart with stock LoROM and 128 KiB WRAM. Measure inference and VBlank separately. Reserve the hardware multiplier during inference. Keep Mode 7 calculations outside inference. Use original assembly and asset layouts. Game code owns progression, scoring and save validation. Use original SPC700 assembly for native audio and check its output with a controller replay. Record emulator, cartridge hash and route before publishing measurements.\n",
        sfc::sha256_hex(&bytes),
        brief.interaction,
        brief.scene,
        brief.replay
    );
    rombuild::publish_file(output, plan.as_bytes(), false)?;
    Ok(format!(
        "Wrote the {key} design brief to {}",
        output.display()
    ))
}
