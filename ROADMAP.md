# 5a22lm roadmap

> **Starting-point rule.** For every component, refer to the NES one (`ricohlm`) and use all of that as a starting point, then use the SNES hardware as fully as possible: super everything. Each wave below names the `ricohlm` part it starts from and the SNES hardware it pushes: the PPU multiplier, FastROM, DMA and HDMA, WRAM, SRAM, Mode 7 and layers, SPC700 audio, and SA-1 where it is optional. [docs/feature-parity.md](docs/feature-parity.md) lists every `ricohlm` feature with its counterpart here.

**Super Midnight Signal** is the working direction: the SNES itself runs a tiny open-weight transformer, and the player meets an original night-shift radio host in a polished controller-first cartridge. Give them a useful creative prompt or a short adventure worth replaying, not a text benchmark wearing a title screen. The 65816 owns real-time state, valid choices and display; the model generates bounded dialogue and flavor, never game authority. Stock cartridge hardware, original 65816 product code and no external compute remain hard constraints. Host-only conversion, training and emulation keep their own boundaries. No weights or ROM images in git.

Super Midnight Signal also proves a second deliverable: a **reusable 65816 game-AI kit**, with the stock transformer runtime, a bounded game harness and an independent example ROM. The kit is source and a reproducible integration recipe, not a bundled service.

Order of the waves follows `ricohlm`: the platform first, then one good scene, then the small game, then the kit and the other cartridges. **Real-hardware proof (Wave 6) comes before showcase breadth (Waves 7 to 11 and the Super games).**

## What is next

The open issues do not pull the Super games forward. The parity half of the matrix bench is done. The logical tables and the host reference are in the CLI. What is still in front of a packed ROM is the clock half of that bench, then the layout.

1. **Finish the matrix measurement before packing weights.** Issue #22. `mac-check` runs the textbook, zero-latch, and latch-chain forms on width 64 and 172, on a small Rust 65816 core, and checks the integer dot product including the overflow fix-up count. A flag-only NMI keeps the sum. An NMI that writes `$211B` changes it. The host bus-model clocks are not a seconds-per-token number. Two emulator lineages and the H/V-counter timing are still open, and they still gate any measured speed claim and the layout choice.
2. **Then decide the layout and the direct page.** Issues #28 and #29. The 512 KiB map and direct-page rule 8 stay until that measurement. `convert` writes canonical-v1 logical tables and does not choose a bank (D18). The packer waits.
3. **`stories260K` stays the baseline.** Issues #21 and #23 propose `tiny1m` and `tinyqwen2m`. They disagree with each other, and neither table has been reproduced in this repository. D1, D4, and D10 stand until an in-repo eval and an owner decision. Issue #38, a rename, stays open for the same reason: the owner decides it, and this revision does not.
4. **Then the rest of the platform.** The Wave 2 converter exit is the canonical tables. The Wave 3 host reference and the T3 gate are in `5a22lm-cli t3`. `t0` matches CRC-16, LFSR-16, argmax, division, a signed 16-by-16 product, round-half-up shifts, softmax, SwiGLU, RoPE, RMSNorm, the sampler, a synthetic BPE tokenizer, and a 512-logit sampler scan on the Rust core. The short sampler rows cover greedy ties, the repetition penalty, and an LFSR top-k draw. The scan walks nine rows of 512 logits. Its kept top-k list is at most 8, so the draw is not 512-wide. The tokenizer cases are a 12-piece vocabulary: highest-index lookup, a strict merge on non-negative scores, an equal-score tie that keeps the earlier pair, an in-range byte fallback, and one UTF-8 piece. `tok512.bin` is not in that ROM. A short-row rescale after the textbook PPU dot matches `rescale_acc`. Each row is at most 4. That does not choose the packed-ROM multiply form. `fixup` counts signed 16-bit overflows on the integer reference: 0.571% of weight-matrix MACs, no kind over 10%, and it does not choose the multiply form. `rom-check` rejects a FastROM bit with no `STA $420D` and no high-bank call, a RAM chipset whose size byte is 0, and an NMI absolute store to the multiplier latch, including STZ absolute and STA long,X into bank zero. Read-modify-write of that latch (INC, DEC, ASL, LSR, ROL, ROR, TSB, TRB), absolute or direct page, is rejected too. The matrix bench NMI is the planted latch store. A direct-page store in that NMI is read as if D is $2100, so an offset of $1B is $211B. HDMA, bank-crossing weights, and the save layout are not checked. One attention head at positions 1, 50, and 255 matches the integer reference on the Rust core. The dot is the textbook length-8 product. Packed int8 holds 256 positions in the 112 KiB budget. Word KV holds 173 and is not chosen. That bench does not choose the packed-ROM multiply form, and its host bus clocks are not a seconds-per-token figure. `prefill` skips final RMSNorm and the classifier on prompt tokens other than the last. KV CRC and 8 greedy token ids match on the five receipt prompts and a 132-token held-out prefill. The skip is 32,768 MACs, 11.2% of a position-50 token. Host wall time is the integer reference, not a console time. Still open: that multiply-form choice (the dot product itself is `mac-check`), the emulator cross-check (#17), and the rest of preflight (#16). The prefill check's CI is green (run 48268007429) and #34 is closed. The attention bench CI is green (run 48266506752) and #33 is closed. Issue #36 stays open: fullsnes and a later hardware note disagree about FastROM beside an SA-1 (D5).
5. **Games and the agent harness wait for Wave 6.** Issues #1 through #15, and #18 through #20, #24 through #27. The platform pieces inside them (the bench, the 65816 core, context policy once a kernel exists, and the host tool receipt) are the exceptions. The lineage tool receipt scores five whole-word phrases. At half a nat it agrees on 100 of 200 points. The 95 percent gap falls back on 189. #27 stays open. The lineage KV prefix blob stores 340 bytes per position with the model hash and the prefix-id CRC. Three prefixes, 15 positions, 5238 bytes, then 32 greedy tokens, match a cold prefill on the host integer reference. Resume is the copy plus the last token. The blob is not a ROM bank. #25 stays open. `stress` runs one teacher-forced prompt through position 255. The first 48 positions are top-1 47/48 and the last 48 are 45/48. A token-id replay matches the cold fill and is not a warm hit. The token-id save is version 2. It stores the model SHA-256 and the tokenizer SHA-256, and a mismatch is rejected. It holds no KV. On-cart DRY is not in that receipt. #18 stays open. Dialogue carts keep authored clues and instant controls with the model off.

Why this order: a converter that freezes 512 KiB banks, or 2 MiB sliced banks, before an assembled row has matched the dot product would pack the weights twice. The logical tables do not freeze that map. A bigger checkpoint before the remaining measurement would pack the weights twice on a board the games cannot use yet.

| Issues | When | Why |
| --- | --- | --- |
| #22, then #28 and #29 | This measurement, then the layout | One assembled matrix before any bank map is frozen. `mac-check` is the parity half. Two emulators and the H/V counter are still open. |
| #30, #31, #32 | This revision, docs only | Latch wording, the three forms, and both overheads. They do not pick a kernel. |
| #36 | Stays open | fullsnes and SnesLab disagree on FastROM beside an SA-1 (D5). S-CPU work on that board is priced SlowROM until measured. |
| #21 and #23 | Open until an in-repo eval | They disagree with each other. D1, D4, and D10 stand (D18). |
| #38 | Open, owner decision | A rename. Links and CI stay on `5a22lm` until that decision. |
| #16, #17 | Kernels, then preflight | The host reference, T3, the scalar T0 kernels, the host fix-up count (#35), the first `rom-check` preflight (FastROM bit, SRAM header, NMI absolute latch store including STZ, STA long,X into bank zero, direct-page latch store read as D=$2100, and read-modify-write of that latch), the one-head attention bench (#33, CI run 48266506752), and the classifier skip on the host reference are in. The packed-ROM multiply form is not chosen. Word KV holds 173 positions and is not chosen. The 512-piece cartridge encoder, the emulator cross-check, HDMA, and the save layout are not. The prefill check's CI is green (run 48268007429) and #34 is closed. |
| #37 | Next research pass | Sections 1 and 2 were checked against Anomie, SNESdev, and fullsnes. Anomie calls `MEMSEL` bit 1. fullsnes and SNESdev call it bit 0, and this repo keeps bit 0. The Eyes and Lichty manual was not available. The WDC opcode notes were not opened again. #37 stays open. |
| #1 to #15, #18 to #20, #24 to #27 | After Wave 6 | Games, the agent harness, and evals. The lineage context policy is on the host: 4 sinks, a recent window, a state card, and a two-slot token-id save. #26 stays open. The flagship budget and a console resume are not in this check. The lineage tool receipt is on the host: five whole-word phrases, half a nat agrees on 100 of 200 points, and the 95 percent gap falls back on 189. #27 stays open. The flagship mode and MODEL ON versus MODEL OFF are not in that receipt. The lineage KV prefix blob is on the host: three prefixes, 5238 bytes, 32 greedy tokens match a cold prefill. Resume is the copy plus the last token. #25 stays open. The blob is not a ROM bank. DMA, the hardware match, and the flagship size are not in that receipt. `stress` is one teacher-forced prompt through position 255: top-1 47/48 early and 45/48 late. Token-id replay is not a warm hit. The token-id save is version 2 and rejects a model or tokenizer hash mismatch. It holds no KV. #18 stays open. On-cart DRY is not in that receipt. |

## How a wave lands

The build contract is [docs/feature-parity.md](docs/feature-parity.md) section 7. The kernel rules are [docs/optimization.md](docs/optimization.md). A wave is on main only when all of these are true:

1. Its acceptance checks are in CI and that CI is green. New tests are judged by CI, not by the author.
2. A bug-hunt pass on the wave added a regression test for each defect. Planted failures stay planted.
3. A security pass: no shell-string commands, no symlink walks out of the source tree or out of a tracked text file, no skipped oversize text file, capped reads, SHA-256 before a model is trusted, crates limited to `sha2` and `flate2`, GitHub-hosted runners, no `cancel-in-progress`.
4. Docs changed by the wave land in the same commit. A math or table change updates [docs/math.md](docs/math.md). A cycle count follows the kernel acceptance rule in the playbook.
5. The next wave does not start against a red main.

After the cartridge list is built, Waves 26 to 28 run the bug hunt, the security review, and the measured optimization pass a second time. One pass inside each feature wave is not the last pass.

## Baseline and engineering envelope

- The Wave 2 platform is on main: blank SlowROM, the Rust CLI, and CI. There is still no emulator receipt and no console run. Every speed here is an **[estimate]** from [docs/math.md](docs/math.md), at the 5% overhead assumption unless a sentence says 15%.
- Lead with plain LoROM (SlowROM and FastROM builds) for player acceptance. There is no mapper chip to program: the cartridge decodes addresses directly. The counterpart of `ricohlm`'s SXROM and MMC5 pair is the SlowROM and FastROM pair of one LoROM image.
- Estimated speed at position 50 for `stories260K`, at the 5% overhead assumption: about 2.6 s/token (FastROM, tuned PPU multiplier) to 4.8 s/token (SlowROM, textbook form). At ricohlm's 15% the same clocks are about 2.8 to 5.2 s. ricohlm measured 15.1 to 21.9 s/token in emulation. Title and authored setup should be immediate; avoid making controls, essential clues, or progression wait for inference. Measure **confirm to useful visible fragment**, not just steady-state tokens/s.
- RAM: 128 KiB WRAM against the NES's 2 KiB plus 32 KiB banked PRG-RAM. KV is 320 to 340 bytes per position, so 256 positions fit with room to spare ([docs/math.md](docs/math.md) section 3).
- The NMI handler must not touch the PPU multiplier's operand registers, and neither may HDMA ([docs/decisions.md](docs/decisions.md), D3).
- NTSC only; do not extrapolate to PAL.

## Wave 1 (Stage 0): docs, research and architecture [DONE for the docs; primitive cost table open]

Starts from: [`ricohlm` Wave 1](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md), and its [research](https://github.com/pueo-labs/ricohlm/blob/main/docs/research.md), [math](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md) and [architecture](https://github.com/pueo-labs/ricohlm/blob/main/docs/architecture.md). Pushes: the PPU signed multiplier, FastROM, WRAM, DMA.

- Done: README, roadmap, principles, agent rules, [platform research](docs/research.md) with sources, [prior art](docs/prior-art.md), [math and model sizing](docs/math.md), [architecture](docs/architecture.md), [decisions](docs/decisions.md), [ricohlm review](docs/ricohlm-review.md) and [feature parity](docs/feature-parity.md).
- Open: wall master clocks per multiply-accumulate, on two emulator lineages, using the PPU H/V counter latch as the timer (issue #22). `mac-check` is the parity half of that bench. It is not the clock measurement.

**Exit:** docs and architecture are complete, internally consistent, and every claim is tagged `[source]`, `[reported]`, `[measured]`, `[derived]` or `[estimate]`; the per-MAC table is replaced by `[measured]` numbers from two emulator lineages that agree within 1%. Decide D3 on the data.

## Wave 2 (Stage 1): language-rule auditor, converter and blank boot ROM [platform in CI; logical tables in the CLI]

Starts from: [`ricohlm` Wave 2](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): the pure-6502 auditor, the converter and the blank NES 2.0 boot ROM. Pushes: 24-bit addressing and LoROM layout; Rust-only host tooling.

- **65816 language-rule auditor** with planted violations. `sim65` cannot run 65816. The rules run in `5a22lm-cli audit` now, and `tools/audit/auditor.s` assembles. The pinned emulator runs that binary in Wave 5 (D14).
- **Blank LoROM boot ROM** with a valid SNES header and checksum, booting to a phosphor title screen. `build --target blank` and `rom-check` cover it. CI on GitHub-hosted runners runs `cargo test`, clippy, and `5a22lm-cli all`, which includes `mac-check`.
- **Weight and tokenizer converter** in Rust. `convert` writes canonical-v1 signed row-major tables, SHA-256 pins for `stories260K.bin` and `tok512.bin`, no MMC5 row-sum table, no quarter-square table, and no ROM bank map (D18, [docs/math.md](docs/math.md) section 2.1). The packer still waits on issue #28.

**Exit:** auditor passes on the tree and catches all planted violations (met for R1-R6); blank LoROM assembles with a valid header and checksum (met); converter manifest is byte-for-byte reproducible across two runs (met on the host, including a synthetic checkpoint in CI; the pinned checkpoint runs when `models/` is present and is skipped when it is not). The per-MAC bench from Wave 1 is still open and still blocks any measured speed claim and any packed layout.

## Wave 3 (Stages 2 and 3): T3 integer reference and T0 65816 kernels [host reference in the CLI; kernels open]

Starts from: [`ricohlm` Wave 3](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its kernels (`src/kernels/`). Pushes: the PPU signed multiplier (no offset-binary correction), 16-bit accumulator and index registers, DMA for bulk copies.

- **Float and integer host references** in Rust, the same rules as `ricohlm`'s (`ref_model.rs`). `t3` runs the gate. It is not part of `all`, because CI has no weight file.
- **65816 kernels**: `t0` runs CRC-16/CCITT, the 16-bit LFSR, signed argmax, unsigned division, a signed 16-by-16 shift-add, round-half-up shifts, softmax, SwiGLU, RoPE, RMSNorm, the sampler, a synthetic BPE tokenizer, and a 512-logit sampler scan on the Rust 65816 core. The vectors and the canonical LUT bytes live in the math bench ROM. The tokenizer bench is a second ROM with a 12-piece vocabulary and does not hold `tok512.bin`. The scan bench is a third ROM. It walks nine rows of 512 logits, and the kept top-k list is at most 8. There is no model and no bank map. The shift-add proves the scalar kernels. It is not the production matrix product. The short sampler rows are at most 8 logits: greedy ties, the repetition penalty (including a duplicate recent token and a negative logit), and an LFSR top-k draw. A fourth bench rescales a textbook PPU dot on rows of at most 4 and matches `rescale_acc`. Still open: choosing the packed-ROM matvec (the three forms in `mac-check` are not a choice) and a cartridge encoder for the 512-piece file.

**Exit:** T3 passes its gate with zero residual saturation (met on the host when the pinned checkpoint is present; CI skips that test when `models/` is absent); T0 passes for every kernel (open: the scalar kernels above match, including RMSNorm, the short-row sampler, the synthetic tokenizer, a 512-logit scan whose kept list is at most 8, and a short-row textbook rescale; the packed-ROM matvec is not chosen, and `tok512.bin` is not in a cartridge ROM); measured cycles/MAC replace estimates in `docs/math.md` (open, still gated by issue #22); the PPU-multiplier latch rules are tested with an NMI firing between operand writes (met in `mac-check`).

## Wave 4 (Stages 4 and 5): full LoROM ROMs, modern UX and T1/T2 parity [PLANNED]

Starts from: [`ricohlm` Wave 4](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): story terminal, model inspector, palette toggle, progress bar, prompt presets, decoding controls, settings persistence, boot self-test. Pushes: 128 KiB WRAM (256-position context), DMA and HDMA for display updates, more colors and background layers for the terminal, FastROM.

- **Story Terminal and Model Inspector**, green/amber toggle, live progress bar, prompt presets and an on-screen pad keyboard with the on-cart tokenizer, sampling and repetition controls, optional SPC700 telemetry audio.
- **SlowROM and FastROM builds** of the stock terminal.
- **Independent emulator check** with MesenCE and a second lineage (`ares` or `bsnes`).

**Exit:** T1 and T2 pass on both builds in two emulators; measured seconds per token are published with their parity tier and harness label.

## Wave 5: verification infrastructure [PLANNED]

Starts from: [`ricohlm` Wave 5](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and [`.github/workflows/ci.yml`](https://github.com/pueo-labs/ricohlm/blob/main/.github/workflows/ci.yml). Pushes: nothing hardware-specific; this is tooling.

- The verify half is already on main. `.github/workflows/ci.yml` runs `cargo test`, clippy, and `5a22lm-cli all` (auditor, blank ROM, `mac-check`, `t0`, hygiene) on GitHub-hosted runners, with cc65 pinned. The independent-emulator job does not exist yet. Cached model files arrive with the converter. No `cancel-in-progress`.
- ROM preflight (`rom-check`), `.sfc` inspection and payload packing, controller replay with negative controls, hygiene check, all in Rust.

**Exit:** CI is green on `main` at the revision being claimed; each check has a planted failure it rejects.

## Wave 6: reproduce and lock the platform, then real hardware [PLANNED; needs hardware]

Starts from: [`ricohlm` Wave 6](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its open physical-board issue [#3](https://github.com/pueo-labs/ricohlm/issues/3). Pushes: real console timing, SlowROM and FastROM on a flash cart.

- Strict mode-separated independent-emulator suite (token-only and controller) with fail-closed negative controls.
- Run the frozen ROM on a real console through a flash cart; record console region and revision, cart, ROM speed and the ROM's SHA-256.

**Exit:** token ids and CRC match the host on real hardware, or the discrepancy is documented. Only then may the README say "runs on a real SNES".

## Wave 7: play one good scene [PLANNED, after Wave 6]

Starts from: [`ricohlm` Wave 7](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md), Midnight Signal Act 1. Pushes: shorter waits for generated lines (estimated 3x to 9x faster), more colors and layers for the scene.

Zero-wait controller-first title, Act 1 choice, bounded live bursts, safe layer-boundary `B`-cancel, explicit no-result messaging, instant `MODEL: OFF` authored mode.
**Exit:** a scripted pad replay reaches the Act 1 choice and a live burst in two emulators; `B`-cancel leaves zero stale tokens; `MODEL: OFF` shows only authored text; parity tier recorded for every generated line.

## Wave 8: finish the small game [PLANNED, after Wave 6]

Starts from: [`ricohlm` Wave 8](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): two-path adventure, two endings, checksummed battery save. Pushes: 32 KiB battery SRAM, DMA save copies, SPC700 music.

Two-path adventure with Act 2 decision and two distinct endings, separate world and narration seeds, model inspector, power-loss-safe dual-slot save.
**Exit:** both endings reachable by replay; a power cut at every byte boundary of the save leaves the old or new save valid, as ricohlm tests for `MS02`.

## Wave 9: package the claimed scope [PLANNED, after Wave 6]

Starts from: [`ricohlm` Wave 9](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): English and Japanese editions and provenance-labeled captures. Pushes: larger font capacity in VRAM, more palettes.

English and Japanese editions sharing the interaction contract; captures labeled with emulator and ROM digest, never presented as console photos.
**Exit:** EN and JA editions pass the same replay suite; every capture names its emulator and ROM SHA-256.

## Wave 10: share the reusable core [PLANNED, after Wave 6]

Starts from: [`ricohlm` Wave 10](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its [kit guide](https://github.com/pueo-labs/ricohlm/blob/main/docs/kit-guide.md). Pushes: WRAM for the runtime's workspace, DMA for save and display copies.

Versioned 65816 transformer runtime and ABI, an unrelated starter ROM (Village Notice Board), kit guide with memory, frame and cancel contracts, and the Rust host CLI verbs `doctor`, `inspect`, `pack`, `convert`, `build`.
**Exit:** Super Village Notice Board uses the kit with no Midnight Signal code copied; the converter output is byte-for-byte reproducible.

## Wave 11: grow by using the kit in different games [PLANNED, after Wave 6]

Starts from: [`ricohlm` Wave 11](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): Museum of Missing Things and Comet Dispatch. Pushes: see the Super games table below.

Both reference games on the unmodified kit, with MODEL ON and OFF giving identical puzzle solutions and scores.
**Exit:** Super Museum and Super Comet Dispatch build on the unmodified kit and give identical solutions and scores with MODEL ON and OFF.

## Super games: one SNES counterpart for every ricohlm cartridge

Every ricohlm cartridge gets a "Super" SNES version. All game and showcase cartridges start **after Wave 6 (real-hardware proof)**; the Super stock terminals in Wave 4 are the platform itself, not a showcase. The kit-based showcase cartridges also wait until the kit (Wave 10) is proven by the two reference games (Wave 11). Details are in [docs/feature-parity.md](docs/feature-parity.md), games section.

| Super version | Starts from (ricohlm) | SNES hardware it pushes | Wave |
| --- | --- | --- | --- |
| Super stock terminals (SlowROM and FastROM) | `stock-sxrom`, `stock-mmc5` | PPU multiplier, FastROM, 128 KiB WRAM, DMA | 4 |
| Super Midnight Signal (EN, JA) | `midnight-sxrom`, `midnight-mmc5`, `midnight-ja` | WRAM context, 32 KiB SRAM, background layers, SPC700 audio | 7 to 9 |
| Super Village Notice Board | `notice-board` | WRAM workspace, DMA | 10 |
| Super Museum of Missing Things, Super Comet Dispatch | `museum`, `comet-dispatch` | layers and colors, Mode 7 orbital map, SRAM receipts | 11 |
| Super Midnight Desk, Super Prompt Painter, Super Signal Voice | `signal-chat`, `prompt-painter`, `signal-voice` | WRAM context, 4bpp tiles, SPC700 sampled speech | 13 to 15 |
| Super Intermission Club, Super Low Water Village, Super Nowhere AM | `intermission-club`, `low-water`, `nowhere-am` | layers and colors, battery SRAM, SPC700 sampled speech | 21 to 25 |
| Super TURTLE, Super PULSE DECK, Super Agent Studio | `turtle`, `pulse-deck`, `pi-harness` | Mode 7 water, SPC700 8-voice sample synth, H/V-counter benchmark | 21 to 25 |

## Optional research lanes and later waves

These mirror `ricohlm`'s later waves. All are planned, and all start after Wave 6.

| Lane | Status and plan |
| --- | --- |
| **Wave 12: Rust host cutover** | Not needed as a cutover: host tooling is Rust from the first commit (D8). Starts from [ricohlm Wave 12](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md). Pushes: no hardware. |
| **Wave 13:** Super Midnight Desk (original-character chat) | Planned. Starts from [`signal_chat`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_chat). Pushes: WRAM context, SPC700 host motif. |
| **Wave 14:** Super Prompt Painter | Planned. Starts from [`prompt_painter`](https://github.com/pueo-labs/ricohlm/tree/main/examples/prompt_painter). Pushes: 4bpp tiles, more palettes, Mode 7 outside inference. |
| **Wave 15:** Super Signal Voice | Planned. Starts from [`signal_voice`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_voice). Pushes: SPC700 sampled speech in place of 2A03 formant synthesis. |
| **Wave 16:** Custom-model utility (foundry) | Planned, only if the owner opens a co-designed track (D4). Starts from [`ricohlm` #2](https://github.com/pueo-labs/ricohlm/issues/2). Pushes: no hardware. |
| **Waves 17 to 20:** independent emulator suite, 65816 performance, evals, KV-prefix cache, constrained agent | Planned. Starts from [`docs/harness-and-evals.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md). Pushes: 128 KiB WRAM, which makes KV-prefix caching more useful. |
| **Waves 21 to 25:** hardened runtime, power-loss-safe save, full-game emulator suite, preflight, playtest and speedrun, game-maker skill, remaining Super games | Planned. Starts from the same waves in [`ricohlm`](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md). Pushes: 32 KiB battery SRAM, DMA, SPC700, Mode 7 where a game uses it. |
| SA-1 track | Optional and separately labeled. Starts from the stock 5A22 kernel (no ricohlm coprocessor counterpart exists). Pushes: SA-1's 10.74 MHz 65C816 and 40-bit multiply-sum. Estimate 0.33 to 0.65 s/token on the SA-1's own cycles, with neither overhead. FastROM beside an SA-1 is unresolved, so S-CPU work on that board is priced SlowROM until measured (D5, issue #36). Needs the owner's decision. |
| PAL timing | Independent compatibility work with separate receipts, not inferred from NTSC. |
| **Wave 26: second bug hunt** | After the cartridge list builds. Replay every planted failure, add a regression for each new defect, and do not weaken a check to get green. |
| **Wave 27: second security review** | Re-read the CLI, the CI workflow, and the ROM for the gate in "How a wave lands". Fix causes. No new crate without a stated need. |
| **Wave 28: measured optimization** | Run the playbook in [docs/optimization.md](docs/optimization.md) against the real kernels. Replace estimate rows in [docs/math.md](docs/math.md) with measured clocks. Keep the parity tier beside every speed. |

## The parity ladder

The float reference (`FloatTransformer`) and integer reference (`IntTransformer`) are planned in Rust under `tools/5a22lm-cli/`, the same as `ricohlm`'s `ref_model.rs`. `FloatTransformer` matches llama2.c `run.c` on `stories260K.bin` + `tok512.bin`; `IntTransformer` implements [docs/math.md](docs/math.md) bit for bit. Neither is linked into any ROM.

1. **T0 kernel parity:** each 65816 kernel (PPU-multiplier matvec, RMSNorm, softmax, SiLU, RoPE, argmax, sampler, CRC-16, tokenizer) matches `IntTransformer` bit for bit on randomized and edge-case vectors (all-127, all-minus-127, zeros, single nonzero).
2. **T1 layer parity:** per-layer activations of the built `.sfc` ROMs, dumped from the emulator harness, match `IntTransformer` bit for bit.
3. **T2 token parity:** the ROM's generated token IDs and running CRC-16 match `IntTransformer` for every receipt prompt.
4. **T3 model fidelity:** `IntTransformer` against `FloatTransformer`: top-1 agreement, max logit difference, mean and max KL divergence, teacher forced, on a fixed multi-prompt corpus, plus zero residual saturation.

**No speed number without its parity status next to it.** **No real-hardware claim without a real-hardware run.**

**CI.** Because this repository is public, GitHub Actions CI runs on GitHub-hosted runners (`ubuntu-latest`) with no self-hosted runners, building pinned cc65 V2.19 from source or cache and never needing Nintendo ROMs or commercial firmware. The workflow is `.github/workflows/ci.yml`. It runs the Rust tests, clippy, and `5a22lm-cli all`. There is no `cancel-in-progress`.
