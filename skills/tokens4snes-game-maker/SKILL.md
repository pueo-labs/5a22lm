---
name: tokens4snes-game-maker
description: Scaffold and replay a Tokens4SNES game scene or plan its SNES follow-on from a staged Tokens4NES example using the offline Rust CLI.
---

Start from the player action and the payoff. Use the [game design field guide](../../docs/model-game-design.md) to choose a grounded line, bounded proposal, authored response or intermission. Keep clues, scores, legal actions and saves under game control. Identify the fact that a player can change and the on-screen difference that would prove the change worked. For a musical proposal, lock the rest of the score and compare an audible edit with a simple authored rule. [Two-bar example and listening recipe](../../docs/good-measure.md#play-with-the-cadence)

For a new game, follow the [offline maker quickstart](../../docs/game-maker.md). The shipped starter is a playable authored archive. Change the native scene source and independently specify the intended caption. A broken expectation should identify the differing pixel. Verify again into a fresh output directory and keep earlier receipts. Report the ROM and core digests, pad route, frame of the visible change and whether the same scene survived cancellation. To propose a sibling follow-on, pass its staged game directory to the lineage verb and inspect the resulting design brief.

For a bounded cosmetic action, scaffold with `--with-pin`, edit the two label names, then replay an accepted pin and a folded offer in authored and live play. Compare the offered name with the kept pin in the public screen-player trace. [Pin recipe](../../docs/game-maker.md#give-a-posting-a-pin)

For a custom scene, draw the silhouette and choose the field, ink and highlight first. Allocate the actual 4bpp/2bpp tiles, BG/OBJ priorities, palettes, VRAM, CGRAM and OAM for that view. Leave room for translated prompts and check the longest rendered line in each supported locale. Measure controller and dirty upload work in the busiest VBlank before adding decorative updates. Record model context length, maximum output, WRAM use and audio service only where those features are used. Keep the PPU multiplier and its shared latch reserved throughout inference. See the [hardware decisions](../../docs/decisions.md) and the [runtime calling convention](../../docs/feature-parity.md#using-the-stock-lifecycle-controller).

Use the executable and paths as separate arguments. The released workflow needs staged local tools and inputs. Derive receipts from real controller replays. A green emulator receipt establishes that particular route and frame; player impressions, physical timing and audio quality need their own evidence.
