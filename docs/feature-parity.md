# Feature parity with `ricohlm`

This document lists every feature `ricohlm` has and the SNES counterpart planned here. It inventories [`pueo-labs/ricohlm` at `226f112`](https://github.com/pueo-labs/ricohlm/tree/226f112c595388775720f1a1ff604cc18ac45b4d) (main, Dec 8 2026, 1:48 PM PT), read locally.

**Rule.** Every component starts from its `ricohlm` counterpart and then uses the SNES hardware as fully as possible: super everything. Same structure, with "super" upgrades wherever the hardware supports them. Every speed figure stays labeled: nothing here has been measured on a SNES.

**Status** is *planned* for every row: this repository has docs only. Wave numbers refer to [ROADMAP.md](../ROADMAP.md). "Differs" means the SNES forces a different shape; the reason is in the last column.

## 1. Repository structure and documents

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 1 | [`README.md`](https://github.com/pueo-labs/ricohlm/blob/main/README.md): tagline, intro, homebrew notice, capture table, Highlights, Quickstart, Core Constraints, Documentation, License | `README.md` with the same sections in the same order | 1 | planned (docs) | Capture table arrives with the first emulator captures. |
| 2 | [`PRINCIPLES.md`](https://github.com/pueo-labs/ricohlm/blob/main/PRINCIPLES.md): 6 goals, non-goals | `PRINCIPLES.md`, same goals renumbered for the 5A22 | 1 | planned (docs) | Adds Rust-only host tooling and commercial-capacity goals. |
| 3 | [`ROADMAP.md`](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): waves 1 to 25, optional lanes, parity ladder, CI note | `ROADMAP.md` with the same waves | 1 | planned (docs) | Adds the starting-point rule at the top and a Super games table. |
| 4 | [`AGENTS.md`](https://github.com/pueo-labs/ricohlm/blob/main/AGENTS.md) and [`CLAUDE.md`](https://github.com/pueo-labs/ricohlm/blob/main/CLAUDE.md) (`@AGENTS.md`) | `AGENTS.md` and `CLAUDE.md`, same baseline block | 1 | planned (docs) | 65816 in place of 6502. |
| 5 | [`LICENSE`](https://github.com/pueo-labs/ricohlm/blob/main/LICENSE) Apache-2.0 | Apache-2.0 | 1 | done | none |
| 6 | [`.gitignore`](https://github.com/pueo-labs/ricohlm/blob/main/.gitignore), [`.gitattributes`](https://github.com/pueo-labs/ricohlm/blob/main/.gitattributes) | copied; `.gitignore` also lists `*.sfc` and `*.smc` | 1 | done | Adds SNES image extensions. |
| 7 | [`docs/architecture.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/architecture.md) | [docs/architecture.md](architecture.md) | 1 | planned (docs) | LoROM layout, 128 KiB WRAM, PPU multiplier instead of mapper. |
| 8 | [`docs/math.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md) | [docs/math.md](math.md) | 1 | planned (docs) | Signed multiply, so no offset-binary correction. Adds a model-sizing survey (section 5). |
| 9 | [`docs/research.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/research.md) | [docs/research.md](research.md) | 1 | planned (docs) | Sources merged in (ricohlm keeps sources inside research too). |
| 10 | [`docs/prior-art.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/prior-art.md) | [docs/prior-art.md](prior-art.md) | 1 | planned (docs) | none |
| 11 | [`docs/verification.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/verification.md) | verification receipts | 5 | planned | Written when receipts exist. |
| 12 | [`docs/harness-and-evals.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | harness and evals | 17 to 20 | planned | Larger context makes longer stress runs possible. |
| 13 | [`docs/kit-guide.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/kit-guide.md) | 65816 kit guide | 10 | planned | WRAM workspace and DMA copy contracts. |
| 14 | [`docs/captures.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/captures.md) gallery | capture gallery | 9 | planned | SNES resolutions (256x224). |
| 15 | [`docs/next-frontier.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/next-frontier.md) | next frontier | 16 | planned | SA-1 optional track added. |
| 16 | [`docs/homebrew-release-policy.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/homebrew-release-policy.md) | release policy | 9 | planned | SNES flash carts in place of NES. |
| 17 | `docs/decisions.md` (none in ricohlm) | [docs/decisions.md](decisions.md) | 1 | planned (docs) | Extra: records SNES design calls and scope changes. |
| 18 | this document (none in ricohlm) | `docs/feature-parity.md` | 1 | planned (docs) | Extra, requested by the owner for parity planning. |

## 2. Model, math and verification

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 19 | [`stories260K` unmodified, int8 per-row scales](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md) | same checkpoint, same rule | 3 | planned | Same. |
| 20 | [`tok512.bin` tokenizer on cart](https://github.com/pueo-labs/ricohlm/tree/main/src/kernels/tokenizer.inc) | same tokenizer, 65816 BPE encoder | 3 | planned | WRAM holds the whole tokenizer without banking. |
| 21 | [Float and integer host references](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/src/ref_model.rs) | same references in Rust | 3 | planned | Reused unchanged in logic. |
| 22 | [Parity ladder T0 kernel, T1 layer, T2 token, T3 model fidelity](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | same ladder | 3 to 4 | planned | T0 runs on an emulator because `sim65` cannot run 65816 (row 34). |
| 23 | [Evidence tags and receipts](https://github.com/pueo-labs/ricohlm/blob/main/docs/verification.md) | `[source]` `[reported]` `[measured]` `[derived]` `[estimate]` | 1 | planned (docs) | Same discipline. |
| 24 | [Quarter-square matvec `matvec_qsq`](https://github.com/pueo-labs/ricohlm/blob/main/src/kernels/matvec_qsq.inc) | PPU signed multiplier matvec | 3 | planned | Super upgrade: signed hardware multiply with no wait and no table, 2.6x cheaper per MAC than quarter-square ([reported] by elya-snes). |
| 25 | [MMC5 matvec `matvec_mmc5` with offset-binary correction and row sums](https://github.com/pueo-labs/ricohlm/blob/main/src/kernels/matvec_mmc5.inc) | not needed | n/a | not applicable | The PPU multiplier is signed, so there is no correction and no 7,024-byte row-sum table. |
| 26 | [RMSNorm, RoPE, softmax, SiLU, rescale, sampler, CRC-16](https://github.com/pueo-labs/ricohlm/tree/main/src/kernels) | same kernels in 65816 | 3 | planned | 16-bit accumulator and index registers shorten multi-byte arithmetic. |
| 27 | [Boot ROM self-test and CRC-16 over banks](https://github.com/pueo-labs/ricohlm/blob/main/src/runtime/ricohlm_rt.inc) | same, over LoROM banks | 4 | planned | No mapper writes to arrange banks. |
| 28 | [Held-out PPL 5.707 eval, decoding bake-off (Min-P, DRY)](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | same evals | 17 to 20 | planned | Same. |
| 29 | [`RKV1` KV-prefix cache, constrained agent](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | same, in WRAM | 17 to 20 | planned | Super upgrade: 128 KiB WRAM holds prefixes of 256-position contexts. |

## 3. Cartridge, memory and platform

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 30 | [SXROM/MMC1 target](https://github.com/pueo-labs/ricohlm/blob/main/src/mapper_sxrom.inc) | LoROM SlowROM build | 4 | planned | No mapper chip. |
| 31 | [EWROM/MMC5 target](https://github.com/pueo-labs/ricohlm/blob/main/src/mapper_mmc5.inc) | LoROM FastROM build | 4 | planned | The SXROM/MMC5 pair becomes the SlowROM/FastROM pair of one image. |
| 32 | [KV cache in 32 KiB PRG-RAM across 4 banks, 340 B/position, 84 positions](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | KV cache in one WRAM array, 256 positions planned | 4 | planned | Super upgrade: 128 KiB WRAM, about 3x the context. |
| 33 | [CPU block copies](https://github.com/pueo-labs/ricohlm/tree/main/src) | DMA bulk copies | 4 | planned | Super upgrade: DMA moves one byte per 8 master clocks, up to about 5x an `MVN` copy ([derived]). |
| 34 | [`sim65` runs the auditor and T0 kernels](https://github.com/pueo-labs/ricohlm/blob/main/.github/workflows/ci.yml) | emulator that supports 65816 | 2 | planned, **differs** | `sim65` emulates 6502 and 65C02 only. Which emulator drives the 65816 auditor headlessly is chosen and recorded in Wave 2. |
| 35 | [MesenCE 2.2.1 independent suite](https://github.com/pueo-labs/ricohlm/blob/main/test/emu/mesen_verify.lua) | MesenCE SNES plus `ares` or `bsnes` | 5 to 6 | planned, **unverified** | Whether MesenCE's test runner drives SNES ROMs headlessly is still to be checked. |
| 36 | [Cycle counts from simulator counters](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | PPU H/V counter latch read on the console | 1 | planned | Measured on the machine itself. |
| 37 | [2A03 audio](https://github.com/pueo-labs/ricohlm/tree/main/src) | SPC700 sampled audio, optional telemetry sounds | 4 | planned | Super upgrade where sound is used. |
| 38 | NES 2.0 image format and raw payload | `.sfc` image with SNES header and checksum | 2 | planned | Different header. |
| 39 | Physical-board proof [ricohlm #3](https://github.com/pueo-labs/ricohlm/issues/3) | real console run through a flash cart | 6 | planned | Must pass before any Super game starts. |

## 4. Game, UX and kit

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 40 | [Story terminal, model inspector, palette toggle, progress bar, prompt presets, decoding controls, pad keyboard, settings](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | Super story terminal | 4 | planned | Super upgrade: more colors, layers, DMA text updates. |
| 41 | [Midnight Signal Act 1: live bursts, safe `B`-cancel, `MODEL: OFF`](https://github.com/pueo-labs/ricohlm/blob/main/src/game/midnight_signal.inc) | Super Midnight Signal Act 1 | 7 | planned | Shorter waits (estimated 3x to 9x faster). |
| 42 | [Two-path adventure, two endings, world and narration seeds](https://github.com/pueo-labs/ricohlm/blob/main/src/game/midnight_signal.inc) | Super Midnight Signal Act 2 | 8 | planned | 32 KiB battery SRAM. |
| 43 | [`MS01` checksummed save, `MS02` dual-slot power-loss-safe save](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | dual-slot save in cartridge SRAM with DMA copies | 8 | planned | Same power-loss property, DMA copies. |
| 44 | [English and kana-first Japanese editions](https://github.com/pueo-labs/ricohlm/blob/main/src/i18n) | English and Japanese Super Midnight Signal | 9 | planned | Larger VRAM for kana font tiles. |
| 45 | [Provenance-labeled captures](https://github.com/pueo-labs/ricohlm/blob/main/docs/captures.md) | same | 9 | planned | Same. |
| 46 | [Versioned runtime ABI `ricohlm_rt.inc` and bundle](https://github.com/pueo-labs/ricohlm/tree/main/src/runtime) | versioned 65816 runtime and bundle | 10 | planned | WRAM workspace. |
| 47 | [Rust host CLI `doctor`, `inspect`, `pack`, `convert`, `build`](https://github.com/pueo-labs/ricohlm/tree/main/tools/ricohlm-cli) | Rust host CLI `5a22lm-cli`, same verbs | 10 | planned | Same, Rust only. |
| 48 | [Full CLI: `all`, `audit`, `build-all`, `t0`, `t1t2`, `t3`, `replay`, `repro`, `hygiene`, `rom-check`, `preflight`, `playtest`, `speedrun`, `mesen-verify`, `mesen-midnight`](https://github.com/pueo-labs/ricohlm/tree/main/tools/ricohlm-cli) | same verbs in Rust | 5 to 25 | planned | `t0` and `audit` drive an emulator instead of `sim65`. |
| 49 | [Agentic game maker: `game-maker` verb and `skills/ricohlm-game-maker/SKILL.md`](https://github.com/pueo-labs/ricohlm/blob/main/skills/ricohlm-game-maker/SKILL.md) | `5a22lm-cli game-maker` and `skills/5a22lm-game-maker/SKILL.md` | 21 to 25 | planned | Reversed from an earlier exclusion ([decisions.md](decisions.md), D11). |
| 50 | [Agent harness `agent`: constrained logit-guided agent](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/src/agent.rs) | same on SNES | 17 to 20 | planned | Larger context. |
| 51 | [Foundry: custom-model utility](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/src/foundry.rs) | same | 16 | planned | Only if the owner opens a co-designed track. |
| 52 | [Cycle profiler, VBlank budget, lock-free pad queue](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | same, with H/V-counter timing | 21 to 25 | planned | NMI must respect the PPU multiplier latch. |
| 53 | [Host language: 100% Rust, crates `flate2` and `sha2`](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/Cargo.toml) | 100% Rust, same two crates at most | 2 | planned | Same. |

## 5. Super games: one SNES counterpart per ricohlm cartridge

ricohlm ships 17 build targets. The five stock and Midnight Signal targets are build variants of two cartridges; the other twelve are one cartridge each, so there are 13 cartridges and 13 Super versions below.

| # | ricohlm target(s) and file | Super SNES version | What the SNES adds | Wave | Status |
| --- | --- | --- | --- | --- | --- |
| 54 | `stock-sxrom`, `stock-mmc5`: [`src/rom_sxrom.s`](https://github.com/pueo-labs/ricohlm/blob/main/src/rom_sxrom.s), [`src/rom_mmc5.s`](https://github.com/pueo-labs/ricohlm/blob/main/src/rom_mmc5.s) | Super story terminal, SlowROM and FastROM builds | 256-position context in 128 KiB WRAM, DMA text updates, more colors | 4 | planned |
| 55 | `midnight-sxrom`, `midnight-mmc5`, `midnight-ja`: [`src/game/midnight_signal.inc`](https://github.com/pueo-labs/ricohlm/blob/main/src/game/midnight_signal.inc) | Super Midnight Signal, a two-act lighthouse radio adventure with two endings, EN and JA | shorter waits for live lines (estimate), more background layers for night scenes, 32 KiB battery SRAM for the dual-slot save, SPC700 radio static and music | 7 to 9 | planned |
| 56 | `notice-board`: [`examples/notice_board/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/notice_board) | Super Village Notice Board, the minimal kit consumer | WRAM workspace, DMA display copies | 10 | planned |
| 57 | `museum`: [`examples/museum/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/museum) | Super Museum of Missing Things, 3-exhibit logic mystery | more colors and layers for exhibits, SRAM receipt | 11 | planned |
| 58 | `comet-dispatch`: [`examples/comet_dispatch/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/comet_dispatch) | Super Comet Dispatch, 60 Hz orbital routing | Mode 7 for the orbital map, more sprites and colors | 11 | planned |
| 59 | `signal-chat`: [`examples/signal_chat/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_chat) | Super Midnight Desk, original-character chat | longer context per conversation, SPC700 host motif | 13 | planned |
| 60 | `prompt-painter`: [`examples/prompt_painter/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/prompt_painter) | Super Prompt Painter, tile scenes from prompts | 4bpp tiles and more palettes instead of 2bpp, Mode 7 rotation | 14 | planned |
| 61 | `signal-voice`: [`examples/signal_voice/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_voice) | Super Signal Voice, the character speaks generated lines | SPC700 sampled speech in place of 2A03 formant synthesis | 15 | planned |
| 62 | `intermission-club`: [`examples/intermission_club/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/intermission_club) | Super Intermission Club, two-room comedy | more colors and layers, SPC700 crowd and music | 21 to 25 | planned |
| 63 | `low-water`: [`examples/low_water/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/low_water) | Super Low Water Village, memory RPG village | larger tile maps, battery SRAM for memories | 21 to 25 | planned |
| 64 | `nowhere-am`: [`examples/nowhere_am/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/nowhere_am) | Super Nowhere AM, procedural spoken radio | SPC700 sampled speech in place of the `011` DAC, dual-slot SRAM boot counter | 21 to 25 | planned |
| 65 | `turtle`: [`examples/turtle/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/turtle) | Super TURTLE, cozy multi-day pond | Mode 7 water, more colors, SRAM for days | 21 to 25 | planned |
| 66 | `pulse-deck`: [`examples/pulse_deck/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/pulse_deck) | Super PULSE DECK, groovebox mutated by the live LLM | SPC700 8-voice sample synth in place of 4-channel 2A03 | 21 to 25 | planned |
| 67 | `pi-harness`: [`examples/pi_harness/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/pi_harness) | Super Agent Studio: on-screen keyboard, `tok512` encoder, voice, benchmark | larger keyboard layout, SPC700 voice, H/V-counter benchmark | 21 to 25 | planned |

**Where SNES upgrades do not apply.** Mode 7 helps only the map, scene and pond screens (rows 58, 60, 65); it costs the BG1/Mode 7 latch hazard with the PPU multiplier (D3), so Mode 7 screens are drawn outside inference. SPC700 speech is sampled audio and needs sample data in ROM; whether stock capacity holds it is checked in Wave 15. No Super game claims a bigger model: the model stays `stories260K` (D4).

## 6. Parity gaps and forced differences

| ricohlm feature | Why the SNES counterpart differs |
| --- | --- |
| `sim65` for the auditor and T0 | `sim65` runs 6502 and 65C02 only, not 65816. An emulator harness replaces it. |
| MesenCE headless suite | SNES headless test-runner support is unverified. |
| MMC5 multiplier | No MMC5 exists on SNES; the PPU multiplier replaces it and is signed. |
| Mapper bank switching | Plain LoROM decoding; no bank registers. |
| Python-to-Rust cutover (ricohlm Wave 12) | Not needed: host tooling is Rust from the start. |
