# Designing games with a model on the console

Start with the thing a player wants to do twice. Build the best small version you can without a model, then ask where understanding a player differently, remembering a real detail, or making an editable creative suggestion would improve it. The playable game is the product; the inspector is a separate tool. This is a design guide, not a claim that every example has shipped.

## Draw the boundary first

- **Rules and procedural generation:** Use them for legal moves, outcomes, clue truth, timing, saves, and things that need variation but not interpretation. A seeded generator may do these better than a model.
- **Model or bounded agent:** Give it a few relevant, current facts and a goal. Prefer one line or one small proposal with a scene/version ID over a long chat transcript. Trust neither its facts nor its implied actions. The game chooses what can be displayed or applied, and owns the consequences. A stale, late or rejected output never edits a new scene or save.
- **Player:** Keep controls, cancellation, and the good authored experience available. An intermission should be worth playing or watching even if the player never waits for a reply. A useful creative app also needs audition, reject, retry and undo where they fit.

[Smith, Whitehead and Mateas's Tanagra work](https://users.soe.ucsc.edu/~ejw/papers/smith-tanagra-fdg2010.pdf) is a useful non-LLM comparison: a design tool can propose possibilities while explicit constraints keep them usable. Borrow that division of labor, not its solver or software.

## Prove the addition, then prove it fits

Freeze a scenario and a strong authored control. Change **one meaningful fact or intent** while keeping the visual setup and word cues as similar as possible. Compare the outputs without labeling which came from the model. Count good, wrong, bland, late and missing responses; do not discard waits from the score. Keep a fair authored fallback when the model loses. Show human or player feedback for taste and legibility; a replay harness verifies continuity, timing and behavior, not delight.

Record exact ROM and model artifacts, target and emulator versions, normal-speed time to a useful reply, worst busy frame, controller-to-visible response, and audio continuity. Capture title, ordinary play, busy/cancel and the payoff with diagnostic overlays off. Plant wrong-scene/stale-output and no-model failures. Keep results from emulator and real hardware separate; label a proposed technique as a hypothesis until measured. Use original or properly cleared material and do not treat a playable build as permission to distribute it.

## SNES worked design directions

| Example | Leave in rules | Make the model earn its wait |
| --- | --- | --- |
| Super Notice Board | Posted facts, quest state, controller movement and rewards | One line that understands what changed since the last visit, not a lexical restatement. Reorder two events while preserving the setting and names. |
| A Good Measure | Guitar voices, legal edits, sequencer, audition, keep/cull and volatile set memory | A short proposal that answers a real musical instruction. Keep the melody and beat-four rest, then compare “leave space” against “have the bass answer the pickup.” Put two musical versions on equal playback settings. Never ask the model to stream audio. |
| Super Comet Dispatch | Flight, time-critical controls, contact and scoring | Let it interpret the sortie when the player has time to care. Compare an honest between-segment speech slot against live generation and choose the one that preserves play. |

Don't upscale the NES pictures. Pick a focal silhouette, scene-specific lighting and an original sound palette; use [SNES layers](https://snes.nesdev.org/wiki/Backgrounds) and [DMA](https://snes.nesdev.org/wiki/DMA_registers) only where they serve the scene. Measure busy-frame VRAM/CGRAM/OAM updates, WRAM scratch and sound servicing on the declared stock configuration. Preserve input/audio and choose a bounded pause before claiming concurrent inference. Start with a single editable Notice Board beat and the [maker acceptance](https://github.com/pueo-labs/tokens4snes/issues/20). The bench and the proposal can be verified before physical-console evidence; keep existing hardware and release decisions separate.

## Three cartridge decisions you can replay

**An exhibit guide.** In The Ferry Chest, inspect the maker marks, turn two exhibits on the stand, then ask what they have in common. The input names only the inspected pair. The model chooses two words. The game supplies the evidence and decides whether the claim is true. Both tested pairs chose WE SAW, with different scores. The authored guide can already explain the clue. Before giving the model more time, test whether players can identify the object pair from its line and whether they prefer it to the authored one. B cancels, and a partially generated replacement leaves the previous completed note available to file. [Controls, editable source and exact replays](ferry-chest.md)

**A volunteer's glance.** In The Vanishing Act the model's entire output is which table the volunteer watches. Move right, ring the bell, return left and swap the prop. All three volunteers can be fooled this way. Repeat a left silk cue before swapping instead, and only the learned volunteer looks away. A 32-byte decision table lets a visible gaze change before the player risks the swap. Game code owns the catch, the reveal and the best show. The relevant playtest is whether a player can read the glance and plan a recovery. [Three policy controls and cartridge builds](model-lab.md#comparing-the-volunteers)

**An orbital sign-off.** In Comet Dispatch, play the whole shift under the time-critical controls. After the score appears, A starts a fresh shift immediately. X asks for a sign-off. Flight has stopped by then, so the game can switch the chart from Mode 7 to Mode 1 and hand the multiplier to the model. The cartridge chose WE HAD for three rescues and WE SAW for three misses, followed by the same authored THE SIGNAL. Changing one flight fact can change a model-chosen verb. A blind comparison with a good authored line still has to justify the wait. The existing verifier checks the score against the authored cart, cancels after the first word and checks that the next shift is clear. [Normal controller route, model inputs, timings and captures](comet-dispatch.md#optional-stock-radio)

## Giving a long generation wait its own game

At Cape Orion the lighthouse is both scenery and an invitation. A player who looks up from the text can leave it sweeping, or answer four alternating low and high beams with Y. A missed flash costs only that attempt. The watch log, ending choice and generated reply have independent state. This lets a player stop mid-challenge the instant a word catches their eye. [Controls and measured replays](verification.md#playing-the-lighthouse-sweep-during-inference)

The game loads the lamp graphics with the scene. A successful or missed press changes one BG3 tilemap word during VBlank. The 5A22 spends the rest of the frame on inference. This follows the SNES restriction on VRAM writes and the timing of automatic controller reads. [PPU memory access](https://snes.nesdev.org/wiki/Reading_and_writing_PPU_memory) · [Controller reading](https://snes.nesdev.org/wiki/Controller_reading)

For other long waits, give the player one thing worth watching with the controller down and one small action they can abandon on any beat. In Cape Orion two gulls hang in the wind beyond the tower. Their wings move out of phase, using the same four resident maps as the sweep. The beam gives the player a readable rhythm and the radio text has its own row. A short reply can interrupt any point in this loop. Compare idle, playing and leaving mid-action on the same prompt before carrying the idea into another game.
