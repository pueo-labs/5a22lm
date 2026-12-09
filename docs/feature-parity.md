# Feature parity with `ricohlm`

This document lists every feature `ricohlm` has and the SNES counterpart planned here. It inventories [`pueo-labs/ricohlm` at `226f112`](https://github.com/pueo-labs/ricohlm/tree/226f112c595388775720f1a1ff604cc18ac45b4d) (main, Dec 8 2026, 1:48 PM PT), read locally.

**Rule.** Every component starts from its `ricohlm` counterpart and then uses the SNES hardware as fully as possible: super everything. Same checkpoint, same int8 rule, same parity ladder, same cartridges, same Rust verbs. The SNES changes the machine under them: signed PPU multiply, 128 KiB WRAM, DMA, FastROM, layers, Mode 7, and SPC700. A row is done only when its acceptance check in section 7 is green in CI.

**Live NES tree.** Re-read at `226f112` on Dec 8, 2026. That commit is still `origin/main`. It is the inventory below: 17 build targets, the Rust CLI verbs in section 7, and the kit ABI. ricohlm's own roadmap calls waves 1 through 25 done in emulation. Physical NES proof is still issue #3. This repo does not start its Super games until its own Wave 6 receipt exists.

**This revision.** Wave 2 platform is in the tree: blank SlowROM LoROM, header and checksum, Rust rules R1-R6 with a planted self-test, `tools/audit/auditor.s` assembling, hygiene, and GitHub-hosted CI. `mac-check` assembles one matrix bench and matches three PPU multiply forms to the integer dot product on a small Rust 65816 core. That is the parity half of issue #22. A local emulator receipt for the same bench is in [65816-optimization.md](65816-optimization.md) section 9. It does not choose a kernel. `convert` writes canonical-v1 logical tables and does not place them in a ROM bank, because the layout (issue #28) and the direct-page rule (issue #29) are not decided (D18). The float and integer host references and the T3 gate are in `t3`. `t0` matches CRC-16, LFSR-16, signed argmax, softmax, SwiGLU, RoPE, RMSNorm, the short-row sampler, a synthetic BPE tokenizer, a 512-logit sampler scan whose kept list is at most 8, a short-row rescale after the textbook PPU dot, and one attention head at positions 1, 50, and 255. The rescale and the attention head use the textbook dot and do not choose the packed-ROM multiply form. Packed int8 KV holds 256 positions. Word KV holds 173 and is not chosen. `fixup` counts signed 16-bit overflows on the integer reference for the receipt prompts and one held-out paragraph. No matrix kind is over 10%, and the count does not choose the multiply form. `prefill` skips final RMSNorm and the classifier on prompt tokens other than the last. KV CRC and 8 greedy token ids match. The 32,768 MACs are 11.2% of a position-50 token. The host wall time is not a console time. The lineage context check is in `all`. `tools` is the lineage receipt for first-token choice: half a nat agrees on 100 of 200 scripted points, and the 95 percent gap falls back on 189. #26 and #27 stay open. `prefix` is the lineage KV blob: three prefixes, 15 positions, 5238 bytes, and 32 greedy tokens match a cold prefill on token ids and KV CRC. Resume is the copy plus the last prefix token. It is not a ROM bank. #25 stays open. `stress` is one teacher-forced prompt through position 255: the first 48 positions are top-1 47/48 and the last 48 are 45/48. Cold fill, a resident prefix blob, and a token-id replay match on 16 greedy tokens. Replay is not a warm hit. The token-id save stores the model SHA-256 and the tokenizer SHA-256, and a mismatch is rejected. On-cart DRY is not in that receipt. #18 stays open. Local `agent` walks five stories260K stations inside a 256-token budget for 3 rounds, and the rounds agree. SEE gap 486 crc ED9E, SAY gap 663 crc 9459, PLAY gap 291 crc 7273, and WANT gap 601 crc CBF4 are at least half a nat, so each keeps the first token, which is HOLD. HOLD gap 185 crc 8112 is under half a nat and scores the phrase, which is SAY. Context lengths in station order are 23, 23, 25, 24, and 24. Three release runs on this machine stayed between 110.04 ms and 115.51 ms for the three rounds together (0.11004 s to 0.11551 s). That is the host integer reference, not a console time, not a cartridge trace, and not a seconds-per-token figure. MODEL ON versus MODEL OFF is not in it. The 512-piece cartridge encoder and every cartridge below are not built yet. The kernel rules they must follow are in [optimization.md](optimization.md).

## 1. Repository structure and documents

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 1 | [`README.md`](https://github.com/pueo-labs/ricohlm/blob/main/README.md): tagline, intro, homebrew notice, capture table, Highlights, Quickstart, Core Constraints, Documentation, License | `README.md` with the same sections, plus a four-frame picture of the blank title | 1 | partial | The picture is rendered from the tile bytes in `src/rom_blank.s`. It is not an emulator capture. The local `emu` verb checks a live framebuffer for phosphor on black and does not write a new picture. |
| 2 | [`PRINCIPLES.md`](https://github.com/pueo-labs/ricohlm/blob/main/PRINCIPLES.md): 6 goals, non-goals | `PRINCIPLES.md`, same goals renumbered for the 5A22 | 1 | planned (docs) | Adds Rust-only host tooling and commercial-capacity goals. |
| 3 | [`ROADMAP.md`](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): waves 1 to 25, optional lanes, parity ladder, CI note | `ROADMAP.md` with the same waves | 1 | planned (docs) | Adds the starting-point rule at the top and a Super games table. |
| 4 | [`AGENTS.md`](https://github.com/pueo-labs/ricohlm/blob/main/AGENTS.md) and [`CLAUDE.md`](https://github.com/pueo-labs/ricohlm/blob/main/CLAUDE.md) (`@AGENTS.md`) | `AGENTS.md` and `CLAUDE.md`, same baseline block | 1 | planned (docs) | 65816 in place of 6502. |
| 5 | [`LICENSE`](https://github.com/pueo-labs/ricohlm/blob/main/LICENSE) Apache-2.0 | Apache-2.0 | 1 | done | none |
| 6 | [`.gitignore`](https://github.com/pueo-labs/ricohlm/blob/main/.gitignore), [`.gitattributes`](https://github.com/pueo-labs/ricohlm/blob/main/.gitattributes) | copied; `.gitignore` also lists `*.sfc` and `*.smc` | 1 | done | Adds SNES image extensions. |
| 7 | [`docs/architecture.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/architecture.md) | [docs/architecture.md](architecture.md) | 1 | partial | LoROM layout, 128 KiB WRAM, PPU multiplier instead of mapper. Section 6 is the runtime contract: one `$80` bank sees the mirror, the multiplier, and the weight window. Section 2 stays the 512 KiB plan until #28 and #29. The packer is not built. |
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
| 20 | [`tok512.bin` tokenizer on cart](https://github.com/pueo-labs/ricohlm/tree/main/src/kernels/tokenizer.inc) | same tokenizer, 65816 BPE encoder | 3 | partial | A synthetic 12-piece encoder matches `bpe_encode` on the Rust core. The 512-piece file is not in a cartridge ROM yet. WRAM can hold that file without banking. |
| 21 | [Float and integer host references](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/src/ref_model.rs) | same references in Rust | 3 | planned | Reused unchanged in logic. |
| 22 | [Parity ladder T0 kernel, T1 layer, T2 token, T3 model fidelity](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | same ladder | 3 to 4 | partial | T3 and the scalar T0 kernels match on the Rust core, including a 512-logit sampler scan, a short-row textbook rescale, and one attention head at positions 1, 50, and 255. The emulator cross-check is still open because `sim65` cannot run 65816 (row 34). |
| 23 | [Evidence tags and receipts](https://github.com/pueo-labs/ricohlm/blob/main/docs/verification.md) | `[source]` `[reported]` `[measured]` `[derived]` `[estimate]` | 1 | planned (docs) | Same discipline. |
| 24 | [Quarter-square matvec `matvec_qsq`](https://github.com/pueo-labs/ricohlm/blob/main/src/kernels/matvec_qsq.inc) | PPU signed multiplier matvec | 3 | planned | Super upgrade: signed hardware multiply with no wait and no table, 2.6x cheaper per MAC than quarter-square ([reported] by elya-snes). |
| 25 | [MMC5 matvec `matvec_mmc5` with offset-binary correction and row sums](https://github.com/pueo-labs/ricohlm/blob/main/src/kernels/matvec_mmc5.inc) | not needed | n/a | not applicable | The PPU multiplier is signed, so there is no correction and no 7,024-byte row-sum table. |
| 26 | [RMSNorm, RoPE, softmax, SiLU, rescale, sampler, CRC-16](https://github.com/pueo-labs/ricohlm/tree/main/src/kernels) | same kernels in 65816 | 3 | partial | CRC-16, the LFSR, argmax, softmax, SwiGLU, RoPE, RMSNorm, the short-row sampler, and a 512-logit scan match the integer reference. The scan walks all 512 logits. The kept top-k list is at most 8. A short-row rescale after the textbook dot matches. One attention head at positions 1, 50, and 255 matches `attend_head` on the same core. Packed int8 holds 256 positions. Word KV holds 173 and is not chosen. The packed-ROM matvec is still `mac-check`, and none of the three forms is chosen. The synthetic tokenizer is row 20. |
| 27 | [Boot ROM self-test and CRC-16 over banks](https://github.com/pueo-labs/ricohlm/blob/main/src/runtime/ricohlm_rt.inc) | same, over LoROM banks | 4 | planned | No mapper writes to arrange banks. |
| 28 | [Held-out PPL 5.707 eval, decoding bake-off (Min-P, DRY)](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | same evals | 17 to 20 | planned | Same. |
| 29 | [`RKV1` KV-prefix cache, constrained agent](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | host lineage blob in `prefix` | 17 to 20 | partial | Three prefixes, 340 bytes per position, 5238 bytes together. Resume copies the blob and runs the last token. Not a ROM bank, not a DMA time, not a hardware match, and not the flagship size. #25 stays open. |

## 3. Cartridge, memory and platform

| # | ricohlm feature | SNES counterpart | Wave | Status | Difference or upgrade |
| --- | --- | --- | --- | --- | --- |
| 30 | [SXROM/MMC1 target](https://github.com/pueo-labs/ricohlm/blob/main/src/mapper_sxrom.inc) | LoROM SlowROM build | 4 | planned | No mapper chip. |
| 31 | [EWROM/MMC5 target](https://github.com/pueo-labs/ricohlm/blob/main/src/mapper_mmc5.inc) | LoROM FastROM build | 4 | planned | The SXROM/MMC5 pair becomes the SlowROM/FastROM pair of one image. |
| 32 | [KV cache in 32 KiB PRG-RAM across 4 banks, 340 B/position, 84 positions](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) | KV cache in one WRAM array, 256 positions planned | 4 | planned | Super upgrade: 128 KiB WRAM, about 3x the context. |
| 33 | [CPU block copies](https://github.com/pueo-labs/ricohlm/tree/main/src) | DMA bulk copies | 4 | planned | Super upgrade: DMA moves one byte per 8 master clocks, up to about 5x an `MVN` copy ([derived]). |
| 34 | [`sim65` runs the auditor and T0 kernels](https://github.com/pueo-labs/ricohlm/blob/main/.github/workflows/ci.yml) | emulator that supports 65816 | 2 | planned, **differs** | `sim65` emulates 6502 and 65C02 only. Which emulator drives the 65816 auditor headlessly is chosen and recorded in Wave 2. |
| 35 | [MesenCE 2.2.1 independent suite](https://github.com/pueo-labs/ricohlm/blob/main/test/emu/mesen_verify.lua) | MesenCE SNES plus `ares` or `bsnes` | 5 to 6 | planned, **unverified** | Whether MesenCE's test runner drives SNES ROMs headlessly is still to be checked. |
| 36 | [Cycle counts from simulator counters](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md) | PPU H/V counter latch read on the console | 1 | partial | mesen-s and snes9x agree on 313780 master clocks for the whole matrix bench. The method and the raw bytes are in [65816-optimization.md](65816-optimization.md). bsnes does not publish system RAM. Not a console read. #22 stays open. |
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
| 47 | [Rust host CLI `doctor`, `inspect`, `pack`, `convert`, `build`](https://github.com/pueo-labs/ricohlm/tree/main/tools/ricohlm-cli) | Rust host CLI `5a22lm-cli`, same verbs | 2 to 10 | partial | `doctor`, `audit`, `hygiene`, `build`, `rom-check`, `mac-check`, `convert`, `t3`, `agent`, `emu`, and `all` exist. `agent`'s model receipt and `emu` are local. `inspect` and `pack` wait on the bank map (D18). |
| 48 | [Full CLI: `all`, `audit`, `build-all`, `t0`, `t1t2`, `t3`, `replay`, `repro`, `hygiene`, `rom-check`, `preflight`, `playtest`, `speedrun`, `mesen-verify`, `mesen-midnight`](https://github.com/pueo-labs/ricohlm/tree/main/tools/ricohlm-cli) | same verbs in Rust | 5 to 25 | planned | `t0` and `audit` drive an emulator instead of `sim65`. |
| 49 | [Agentic game maker: `game-maker` verb and `skills/ricohlm-game-maker/SKILL.md`](https://github.com/pueo-labs/ricohlm/blob/main/skills/ricohlm-game-maker/SKILL.md) | `5a22lm-cli game-maker` and `skills/5a22lm-game-maker/SKILL.md` | 21 to 25 | planned | Reversed from an earlier exclusion ([decisions.md](decisions.md), D11). |
| 50 | [Agent harness `agent`: constrained logit-guided agent](https://github.com/pueo-labs/ricohlm/blob/main/tools/ricohlm-cli/src/agent.rs) | host lineage chooser in `tools` | 17 to 20 | partial | Five whole-word phrases. Half a nat agrees on 100/200. The 95 percent gap falls back on 189. Not the flagship, and not MODEL ON versus MODEL OFF. #27 stays open. |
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
| 67 | `pi-harness`: [`examples/pi_harness/`](https://github.com/pueo-labs/ricohlm/tree/main/examples/pi_harness) | Super Agent Studio: on-screen keyboard, `tok512` encoder, voice, benchmark | larger keyboard layout, SPC700 voice, H/V-counter benchmark. The host half is 3 agreeing rounds with a token CRC on each station. The pad screen and the H/V latch are not built. | 21 to 25 | partial |

**Where SNES upgrades do not apply.** Mode 7 helps only the map, scene and pond screens (rows 58, 60, 65); it costs the BG1/Mode 7 latch hazard with the PPU multiplier (D3), so Mode 7 screens are drawn outside inference. SPC700 speech is sampled audio and needs sample data in ROM; whether stock capacity holds it is checked in Wave 15. No Super game claims a bigger model: the model stays `stories260K` (D4).

## 6. Parity gaps and forced differences

| ricohlm feature | Why the SNES counterpart differs |
| --- | --- |
| `sim65` for the auditor and T0 | `sim65` runs 6502 and 65C02 only, not 65816. An emulator harness replaces it. |
| MesenCE headless suite | SNES headless test-runner support is unverified. |
| MMC5 multiplier | No MMC5 exists on SNES; the PPU multiplier replaces it and is signed. |
| Mapper bank switching | Plain LoROM decoding; no bank registers. |
| Python-to-Rust cutover (ricohlm Wave 12) | Not needed: host tooling is Rust from the start. |

## 7. Acceptance, so a row can turn done

Wave numbers are the same ones as [ROADMAP.md](../ROADMAP.md). "Super" on a game means the hardware in the games table, not a bigger model. The model stays `stories260K` on every row.

### CLI verbs

Each verb prints a result and returns a non-zero exit code on failure. `--json` is one object. `--repo-root` selects the checkout.

| Verb | NES behavior this must match | Super or forced difference | Wave | Done when |
| --- | --- | --- | --- | --- |
| `doctor` | tools present, pinned SHA-256 of `stories260K.bin` and `tok512.bin` | ca65 and ld65, no sim65 | 2 | CI runs it. Model hashes are checked when the files are passed. |
| `audit` | rules R1-R5, planted failures, auditor binary runs | R6 requires `.p816`. The binary assembles now and runs under the pinned emulator in Wave 5 (D14). SA-1 and Super FX operands are rejected on the stock tree, including a leading zero, an underscore, or a literal expression. A character constant is a literal. A same-file `.define`, equate, or `.set` of a literal is folded, including one step through a known name. A name assigned again, or `.undef`, is rejected. A `.charmap` applies from that line on, and a same-directory quoted include is folded in source order. A `.repeat` index is tried when the count is a literal up to 4096. A wider count that uses the index is rejected. A `.macro`, `.mac`, or parenthesized `.define` argument is substituted from the call. `.ident` of a literal name, `.concat`, or `.sprintf` is folded. A `.sprintf` field wider than 64 is rejected. A comparison, `.and`, `.or`, `.xor`, `&&`, `||`, or `.not` is folded. `.hiword` and `.loword` fold. `.defined` and `.def` are 1 after the symbol's line, and a label on that line counts. `.const` is 1 for a constant. `.sizeof` of an earlier `.byte`, `.byt`, `.word`, `.dbyt`, or `.res` is that many bytes. A struct's size is the sum of its fields. A union's size is the widest field. `.org` changes the offset and not the size. `.tag` uses that size. A field's `.sizeof` is the field's width. `.blank` and `.tcount` fold. `.strlen` is the byte count of one string. `.strat` is the byte at an index, read through the current `.charmap`. `.left`, `.right`, and `.mid` fold when the slice is one constant. `.definedmacro` is 1 after `.endmacro` or `.endmac`, and 0 after `.delmacro`. A `.macro` line in a body is text. `.if`, `.else`, `.elseif`, and `.repeat` decide whether the macro is defined. `.match` compares token types. `.xmatch` also compares values, after `.concat`, `.ident`, or `.left` splices. `.max` and `.min` fold two constants. `.string` is the decimal of a constant, or the spelling of one name. A name with a letter is rejected inside `.xmatch` and `.strat`. `.ismnemonic` and `.ismnem` are 1 when the name is a mnemonic for the CPU selected so far. This ca65 reports `.ismnemonic(adc)` as 0. `.p816` and `.setcpu "65816"` select the 65816 set. A macro that changes the CPU is applied as the body is scanned. `.referenced` and `.ref` are 1 after a use of that symbol. A label, the left side of an equate, `.defined`, `.sizeof`, `.ifdef`, and the check itself are not uses. `.ifconst`, `.ifnconst`, `.export`, `.constructor`, `.destructor`, and `.interruptor` are uses. A macro body counts when it is scanned. A dead `.if` or `.repeat` does not. `.asize` and `.isize` are 8 or 16. `.a8`, `.a16`, `.i8`, and `.i16` set them in 65816 mode. `.smart` makes `rep` and `sep` do the same. Bit 5 is the accumulator and bit 4 is the index. A 6502 line reads 8 and keeps the 65816 width. An uncertain arm rejects a width it could change. A `.byte`, `.byt`, `.word`, `.addr`, `.dbyt`, `.faraddr`, `.dword`, or `.res` is read as 65816 code. Leading one-byte opcodes are skipped, and the next instruction is the one that is judged. An absolute or long operand in the window is rejected. A relocatable byte inside that operand is rejected. The instruction may finish on the next data line or `.res`. A later instruction in the same bytes is not read. A long address uses all 24 bits. A long address whose bank byte is a concrete non-zero value is outside the window. `$7E3000` is a different bank | 2, executed in 5 | Planted R1-R6 fail, the real tree passes, `auditor.s` assembles. A source file past 2 MiB is rejected. A symlink is rejected and not followed. A fifo, socket, or device is rejected and not opened. An `.include` with `..`, a backslash, or an absolute path is rejected. An unquoted `.include` or `.incbin` is rejected. `.autoimport`, `.forceimport`, and `.macpack` are rejected |
| `hygiene` | no weights, ROMs, Python, em dash, en dash, emoji, `cancel-in-progress` | also rejects `.sfc` and `.smc`, and a self-hosted runner. Names are raw git paths | 2 | CI. A newline in a name is still scanned. A trailing space or dot cannot hide the suffix. A name that is not UTF-8 fails closed. A text file past 2 MiB is rejected. A text symlink is rejected and not followed. A text fifo is rejected and not opened |
| `build --target blank` | ricohlm's first boot ROM, retargeted | 32 KiB SlowROM LoROM, phosphor "5A22LM", checksum, `SEI/CLC/XCE` then `CLD`, stack `$01FF`, direct page 0, data bank, init-page register clear, vertical scroll `$FF` | 2 | `rom-check` passes in CI |
| `rom-check` | header, vectors, digests, no clobber of a bad image | LoROM geometry, checksum identity, reset contract, 8 MiB cap, FastROM bit, SRAM header, NMI absolute and direct-page latch writes, including read-modify-write | 2 | rejects a flipped byte, a 512-byte copier header, a bare FastROM bit, a zero RAM size on a RAM chipset, an NMI `STA $211B`, an NMI `STZ $211B`, an NMI `STA` long,X of `$211B` in bank zero, an NMI `STA $1B` read as D=$2100, an NMI `INC $211B`, and an NMI `DEC $1B` read as D=$2100. The read stops at 8 MiB, and a non-file is rejected. HDMA, bank-crossing weights, and the save layout are not checked |
| `mac-check` | no NES counterpart; the Wave 1 per-MAC measurement | three PPU forms, widths 64 and 172, edge vectors, NMI latch hazard, on the small Rust 65816 core | 1, parity half | the integer dot product matches, including fix-up counts, on the host core and on the nine result records in mesen-s and snes9x. The H/V span is 313780 master clocks on both, slow path. bsnes does not publish system RAM. Host bus clocks stay the host model. Not a console measurement. #22 stays open |
| `convert` | per-row int8, tokenizer, LUTs, byte-identical across two runs | canonical-v1 signed row-major tables. No MMC5 row-sum table, no quarter-square table, and no ROM bank map (D18) | 2 | two runs, same manifest hash, on a synthetic checkpoint in CI. The pinned checkpoint runs when `models/` is present |
| `build` of both stock terminals | story terminal and model inspector | SlowROM and FastROM of one LoROM, 256-position context, DMA text | 4 | T1 and T2 in two emulators |
| `t0` | each kernel bit-exact, including edge vectors | CRC-16, LFSR-16, signed argmax, division, multiply, shifts, softmax, SwiGLU, RoPE, RMSNorm, the short-row sampler, a synthetic BPE tokenizer, and a 512-logit scan on the Rust 65816 core. The kept top-k list is at most 8. A short-row textbook rescale matches `rescale_acc`. One attention head at positions 1, 50, and 255 matches `attend_head`. Packed int8 holds 256 positions. Word KV holds 173 and is not chosen. No bank map, and no choice of multiply form. The 512-piece cartridge encoder is still open. The dot product is `mac-check` | 3 | CI for those kernels. NMI-between-operands is `mac-check` |
| `t3` | top-1, KL, logit gap, zero residual saturation | same gates, same prompts, host reference | 3 | the pinned checkpoint when `models/` is present. Not inside `all`, because CI has no weight file |
| `t1t2` | layer digests and token ids plus CRC-16 | dumped from the SNES harness | 4 | both speed builds |
| `build-all` | all present targets | the Super list in section 5, as each wave adds one | 4 to 25 | every target that exists |
| `replay` | fail-closed pad replay and negative controls | SNES pad | 6 | a planted false pass is rejected |
| `midnight` | Act 1, two endings, cancel, `MODEL: OFF`, EN and JA | shorter waits, SRAM, SPC700 | 7 to 9 | the replay suite |
| `kit` | Notice Board, Museum, Comet Dispatch | Mode 7 map on Comet Dispatch only, outside inference | 10 to 11 | solutions and scores identical with MODEL ON and OFF |
| `research` | Desk, Painter, Voice, then the later carts the NES CLI folds in | SPC700 speech, 4bpp tiles | 13 to 25 | each cart's own replay |
| `eval` | held-out PPL, long-context stress, decoding bake-off, top-k parity | host `stress` through position 255 on one prompt. First 48 positions are top-1 47/48. Last 48 are 45/48. Replay is not a warm hit. The token-id save stores both SHA-256s and rejects a mismatch. Not held-out PPL, not on-cart DRY, and not a console time. #18 stays open | 17 to 20 | partial host receipt |
| `run` | host integer generation, KV prefix save and load | prefix lives in the WRAM-sized cache | 17 to 20 | token ids match `t2` |
| `agent` | constrained tool agent inside the context cap | cap is 256, still not the trained 512 | 17 to 20 | host: five stations, 3 rounds, one step, budget 256. The rounds agree. A gap of at least half a nat keeps the first token. HOLD gap 185 scores the phrase. Token CRCs are ED9E, 9459, 8112, 7273, CBF4 in station order SEE, SAY, HOLD, PLAY, WANT. Three release runs stayed between 110.04 ms and 115.51 ms. Not a console time and not a cartridge trace. MODEL ON versus MODEL OFF is not in the receipt. Invalid calls are still rejected by the tool rule |
| `foundry` | `prepare`, `smoke-export`, `eval`, custom hashes explicit | only if the owner opens the co-designed track (D4) | 16 | smoke export refuses a silent hash change |
| `game-maker` | `scaffold`, `tokenize`, `verify`, `create`, `prompt` | scaffolds 65816 and the kit ABI | 21 to 25 | scaffold verifies with no network in the default provider |
| `playtest`, `speedrun` | graph coverage and a budgeted route bench | SNES routes | 21 to 25 | negative controls fail closed |
| `mesen-verify`, second emulator | independent lineage | MesenCE plus `ares` or `bsnes`, headless support still unverified | 5 to 6 | local `emu` runs mesen-s, bsnes, and snes9x. Not in CI. bsnes does not publish system RAM. Token ids are not in that run |
| `pack` | payload extract for a programmer | LoROM image, no copier header | 9 | round-trip hash |
| `all` | the pipeline above | audit, blank build, `mac-check`, `t0`, `context`, the model-free tools rule, the model-free prefix rule, the model-free stress rule, the model-free agent rule, hygiene. `convert`, `t3`, `fixup`, `prefill`, the tools receipt, the prefix receipt, the stress receipt, the agent receipt, and `emu` stay separate | 2 onward | CI |

### Kit ABI

The NES runtime exports `RICOHLM_ABI_VER = $01` with `rt_init`, `rt_begin_job`, `rt_step`, `rt_get_fragment`, and `rt_cancel`. States are not-init, ready, busy, fragment, done, cancel, context-full, and error. Refusals return carry set and do not clobber the in-flight job. Fragments are read once. Cancel is checked at every layer boundary.

The SNES ABI keeps those calls, those states, and those refusal rules. `RT_MAX_CONTEXT` becomes 256. Cancel is still checked at layer boundaries, and the NMI path only sets the flag (optimization rule 17), because the PPU multiplier latch replaces the NES "NMI must not touch the mapper" rule. Zero page is not the NES map. The direct page holds the ABI words. The low 8 KiB mirror holds activations. The KV array is one block in WRAM. The first consumer is Super Village Notice Board, with no Midnight Signal code copied. Acceptance is the same lifecycle suite ricohlm runs under `sim65`: not-ready, bad argument, context full, busy preserved, read-once, cancel, and epoch wrap. Here it runs on the Wave 5 emulator.

### Picture

The NES carts are 2bpp. A Super cart is the same game drawn again for this machine, at 256x224.

- Backgrounds default to Mode 1: two 4bpp layers and one 2bpp layer. A scene may use another mode when it needs it.
- Sprites are 4bpp, 8x8 and 16x16, on the sprite layer, inside the per-line limit.
- The stock terminal and Super Midnight Signal stay phosphor green or amber on true black.
- The other games use real SNES palettes. No neon, no magenta, no stretched NES tile, no Nintendo art.
- Mode 7 (orbital map, painter turn, pond) runs only while the multiplier is idle (D3, D17).

### Agent stack

This is not a chat product with extra menus. The harness is the feature, and a conversation is one client of it.

- Context is engineered: a visible budget, a hard cap at 256 positions, and a KV-prefix cache so a repeated prefix is not prefilled again. The host reference keeps 4 sinks plus a recent window at the original positions, puts the state card back after the prefix, and stores token ids in a two-slot checksummed save with no KV snapshot. Version 2 of that record also stores the model SHA-256 and the tokenizer SHA-256, and a mismatch is rejected. That save is not a cartridge image. The flagship budget is not in this check. A separate host blob stores packed int8 KV for a prefix: version 1, the model hash, the prefix-id CRC, and 340 bytes per position. Three prefixes, 15 positions, 5238 bytes, then 32 greedy tokens, match a cold prefill on token ids and KV CRC. Resume is the copy plus one forward of the last prefix token. That blob is not a ROM bank and not the token-id save. #25 stays open.
- Tools are constrained. A call outside the grammar is rejected. The 65816 keeps scores, clues, and progression. On the host reference, five phrases have distinct whole-word first tokens. A gap of half a nat (256 at Q6.9) agrees with full-phrase scoring on 100 of 200 scripted points. The gap that reaches 95 percent falls back on 189 of them. That is not the flagship receipt, and MODEL ON versus MODEL OFF is not in it. #27 stays open. The same rule walks five stories260K stations in `agent` for 3 rounds, and the rounds agree. A wide gap keeps the first token, and HOLD gap 185 scores the phrase. Token CRCs in station order are ED9E, 9459, 8112, 7273, and CBF4. That walk is not a cartridge trace.
- Evals sit beside the games: token parity, held-out fidelity, a decoding bake-off, and the game check that MODEL ON and MODEL OFF produce the same solution and the same score. On the host reference, one teacher-forced prompt through position 255 is top-1 47/48 on the first 48 positions and 45/48 on the last 48. A token-id replay matches that cold fill and is not a warm hit. The save stores the model SHA-256 and the tokenizer SHA-256 and rejects a mismatch. On-cart DRY is not in that receipt. #18 stays open.
- Host verbs `run`, `agent`, `eval`, and `game-maker` are that harness from the keyboard side. Super Agent Studio is the same harness on the pad, with the on-cart tokenizer, the benchmark, and spoken read-aloud. The benchmark's host half is the 3 agreeing rounds above. The pad screen and the H/V latch around a round are not built.
- Midnight Desk and Signal Voice are two carts that talk. They do not define the agent work.

### Games, and what super means for each

The behavior contract does not change. The model never owns clues, scores, or progression. `MODEL: OFF` shows only authored text. `B` cancels at a layer boundary and leaves no stale tokens. Saves survive a power cut at any byte: the old slot or the new slot is valid. The picture follows the section above.

| Super cartridge | Must still do | What the SNES adds | Wave |
| --- | --- | --- | --- |
| Stock terminal, SlowROM and FastROM | presets, pad keyboard, on-cart tokenizer, greedy default, temperature, top-k, repetition penalty, inspector, phosphor green or amber | 256-position context, DMA text, more layers | 4 |
| Super Midnight Signal, EN and JA | Act 1 choice, two endings, separate seeds, dual-slot save | battery SRAM via DMA, background layers, SPC700 radio | 7 to 9 |
| Super Village Notice Board | three boards, bounded live burst, instant model-off | WRAM workspace, DMA copies | 10 |
| Super Museum of Missing Things | puzzle answers identical with the model on or off | more colors, SRAM receipt | 11 |
| Super Comet Dispatch | 60 Hz routing, identical score with the model on or off | Mode 7 orbital map between inference steps | 11 |
| Super Midnight Desk | original character, motif, visible context budget, cancel | longer context, SPC700 motif | 13 |
| Super Prompt Painter | authored tiles, grammar, repeat-seed identical picture | 4bpp tiles, Mode 7 only while idle | 14 |
| Super Signal Voice | speaks a generated line, and a control that does not | SPC700 samples instead of 2A03 formants | 15 |
| Super Intermission Club | two rooms, isolated state | layers, SPC700 | 21 to 25 |
| Super Low Water Village | remembered consequence | larger maps, battery SRAM | 21 to 25 |
| Super Nowhere AM | new show each boot, repro counter, spoken lines | SPC700 speech, dual-slot counter | 21 to 25 |
| Super TURTLE | multi-day pond, the pace is the point | Mode 7 water between steps, SRAM | 21 to 25 |
| Super PULSE DECK | groove keeps running while the model thinks | SPC700 8-voice samples instead of four 2A03 channels | 21 to 25 |
| Super Agent Studio | on-screen keyboard, tok512 encode, benchmark tab | H/V-counter benchmark, SPC700 read-aloud. The host 3-round receipt already agrees. | 21 to 25 |

### Review gate on every wave

Before a wave is pushed to main:

1. CI on that revision is green. The author does not certify their own new tests. CI does.
2. Bug hunt: each defect found in the wave gets a regression test. Planted failures stay planted.
3. Security: the CLI does not build shell strings, does not follow symlinks while scanning source or tracked text, rejects a fifo without opening it, rejects a text file past the read cap, pins model hashes before trusting them, and adds no crate beyond `sha2` and `flate2`. Workflows stay on GitHub-hosted runners with no `cancel-in-progress`.
4. A number-format or table change updates [math.md](math.md) in the same commit. A cycle-count change follows section 7 of [optimization.md](optimization.md).
5. Speed text keeps its parity tier. Hardware text waits for Wave 6.

Waves 26, 27, and 28 in the roadmap are a second bug hunt, a second security pass, and a measured pass over the playbook, after the cartridge list exists. One pass during each wave is not the last pass.
