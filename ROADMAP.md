# Tokens4SNES roadmap

> **Starting-point rule.** For every component, refer to the NES one (`ricohlm`) and use all of that as a starting point, then use the SNES hardware as fully as possible: super everything. Each wave below names the `ricohlm` part it starts from and the SNES hardware it pushes: the PPU multiplier, FastROM, DMA and HDMA, WRAM, SRAM, Mode 7 and layers, SPC700 audio, and SA-1 where it is optional. [docs/feature-parity.md](docs/feature-parity.md) lists every `ricohlm` feature with its counterpart here.

**Super Midnight Signal** is the working direction: the SNES itself runs a tiny open-weight transformer, and the player meets an original night-shift radio host in a polished controller-first cartridge. Give them a useful creative prompt or a short adventure worth replaying, not a text benchmark wearing a title screen. The 65816 owns real-time state, valid choices and display; the model generates bounded dialogue and flavor, never game authority. Stock cartridge hardware, original 65816 product code and no external compute remain hard constraints. Host-only conversion, training and emulation keep their own boundaries. No weights or ROM images in git.

Super Midnight Signal also proves a second deliverable: a **reusable 65816 game-AI kit**, with the stock transformer runtime, a bounded game harness and an independent example ROM. The kit is source and a reproducible integration recipe, not a bundled service.

Order of the waves follows `ricohlm`: the platform first, then one good scene, then the small game, then the kit and the other cartridges. Wave 6 freezes the reproducible emulator baseline. The owner will test that image on a physical console later. Development continues through the later waves while that test is pending.

## Playable checkpoint and upcoming waves

Cape Orion has English and Japanese authored routes, an optional live English receiver with greedy and pulse-timed sampling, and a four-entry battery journal that can redisplay filed broadcasts from their saved token IDs. Picture Letters learns a whole-print lighting palette from captions. Its six supported lighting edits preserve the drawn subject, and its three-postcard gallery survives an interrupted save. Per-tile shape and palette prediction from text remains open in [#7](https://github.com/pueo-labs/tokens4snes/issues/7). The terminal, Action Desk, Village Notice Board, Picture Letters, The Vanishing Act rehearsal and the first [Museum case](docs/ferry-chest.md) also build today. The Museum keeps a solved case in battery SRAM. Its 32 KiB authored and 512 KiB live editions share a five-angle Mode 7 turntable. The live curator scores two words and the game supplies the inspected evidence. [Build and play](README.md) · [Reproduce the emulator checks](docs/verification.md)

| Work wave | Issues and exit evidence |
| --- | --- |
| Stock platform evidence | #16, #17, #22, #28, #44, #45, #46, #48. Compare layouts and kernels against identical model states, qualify render budgets and verify dynamic HDMA and hot reads. Stock preflight compares all 75 canonical ranges with the finished cartridge on both board mappings. |
| Runtime and bounded agents | #1, #14, #18, #24 through #27. Extend the cache inspector with decoding controls, finish saved context and compare on-cart choices. Replay prompts and legal actions through actual controller input. |
| Playable lighthouse and reusable kit | #2, #3, #15, #19, #20. The four bilingual day-watch callbacks use the last valid filing. The maker covers all twelve posting and evidence combinations, and a separate scheduling fixture catches a Mode 7 write inside a signed multiply. Extend coverage to the actual game routes as each new cart lands. Compare the same authored outcomes with inference enabled and disabled. |
| Game library | #4 through #13 and #55. Build each game's independent play loop, native audiovisual work and save behavior. Museum inspections and case filing, Picture Letters galleries, and the predictive volunteer in The Vanishing Act have controller replays. Verify input remains responsive through each game's longest generated burst. |
| Audio and model research | #8, #21, #23, #39 through #43, #52. Build on native SPC700 playback. Test each model proposal against a stock board budget and the playable baseline. |
| Release review | #49. Document rights for the exact distribution. The physical-console run remains a separate owner milestone. |

## Platform evidence and decision history

A 512 KiB diagnostic now executes the complete first position. The sequence diagnostic accepts up to 256 positions with resident KV. All five receipt prompts now have 16-position layer dumps and running token CRCs on both local cores. A single packed image per mapping now accepts two controller replays through the cartridge tokenizer and produces different verified continuations. The cartridge decodes the resulting IDs and uploads the prompt and continuation by DMA. The local terminal build waits for Start and accepts D-pad movement, A to type and B to erase. The first piece and the completed turn both have pixel receipts. A native VBlank handler lets B interrupt inference and restore the draft. The cancellation replay edits and resubmits that draft. The 256-position FastROM AQ resubmission has matched the final scrolled screen and FULL gauge on both cores. The post-turn inspector exposes the committed position count for each layer. Remaining terminal work includes presets, decoding controls and other board configurations. The timing and layout experiments below qualify the production kernel independently.

1. **Qualify the matrix measurement before freezing the packed format.** Issue #22. `mac-check` runs the textbook, zero-latch, and latch-chain forms on width 64 and 172, on a small Rust 65816 core, and checks the integer dot product including the overflow fix-up count. A flag-only NMI keeps the sum. An NMI that writes `$211B` changes it. The host bus-model clocks are not a seconds-per-token number. The earlier ROM's whole-bench span is recorded in [docs/65816-optimization.md](docs/65816-optimization.md). The current ROM latches each row. Section 9 records which of those spans the cores agreed on. A span that includes all of scanline 240 is named there and not corrected. Two counted spins before the first latch are further start phases. That section records them. A separate image stores the field byte beside each latch and does not correct the spans. That section records it. No per-MAC figure is published, and it is not a console measurement. bsnes does not publish system RAM. #22 stays open. The span does not choose a kernel, so it still gates a measured speed claim and the layout choice.
2. **Qualify the compact layout and decide the direct page.** Issues #28 and #29. The working compact map is 512 KiB. Decision D19 selects D=$2100 for its terminal and radio matrix kernels under the measured caller and interrupt contract. `convert` writes canonical-v1 logical tables and does not choose a bank (D18). The layout dry-run now packs and reads back all canonical bytes in nine data banks. A diagnostic links those banks and executes Wq and W2 from the compact candidate. The compact layout runs the stock terminal and the live Midnight Signal relay. A final comparison with the 2 MiB candidate remains open. The runtime contract both layouts have to meet is [docs/architecture.md](docs/architecture.md) section 6. The comparison with a 2 MiB sliced layout stays in #28. Two independent emulators measured a 30-byte stack high-water mark during the eight-token radio route on both stock mappings and 28 to 29 bytes on its cancel-and-file route. [D19 stack and DMA bounds](docs/decisions.md#stack-and-dma-scratch-on-the-live-radio-cartridge)
3. **`stories260K` stays the baseline.** The maintainer chose stock cartridge fit and working on-console inference as the selection criteria. The playable target is the verified stories260K LoROM. Candidates in #21 and #23 need a feasible board and context budget plus a playable parity replay before promotion (D18). Issue #39 now has an opt-in [Rust model lab](docs/model-lab.md) with corpus preparation, integer-path calibration and candidate ROM replay.
4. **Then the rest of the platform.** The converter, `t3`, `t0`, `fixup`, `rom-check`, the attention bench, and `prefill` are in the CLI. What each one checks, and what it does not choose, is in [docs/feature-parity.md](docs/feature-parity.md). The stock map byte is `$20` or `$30`. The stock chipset byte is `$00`, `$01`, or `$02`. The FastROM claim is the first 96 bytes at the reset vector, read as instructions. An RTI opcode ends that path. `STA $420D` counts only when the previous instruction is `LDA #` with bit 0 set, and the last straight-line write is the one that counts. A `JML`, `JMP`, `BRA`, `BRL`, conditional branch, `RTS`, `RTL`, `BRK`, `COP`, or `STP` ends that path. The checked transfer must reach the upper LoROM window of a high bank after enabling MEMSEL. The walker does not follow its target. The stock destination byte is `$00` or `$01`. A local libretro harness has matched the matrix bench, the scripted agent round, the pad upload, the period picture, and the scalar kernel result windows. Snes9x and Mesen-S CI cold boot the title, compare seven kernel images and replay live controller input. The native auditor (#17), packed-ROM multiply comparison and remaining preflight checks (#16) are open. #33, #34, and #35 are closed. #36 records the documented SlowROM budget.
5. **Games and the agent harness follow their software prerequisites.** Issues #1 through #15, and #18 through #20, and #24 through #27. Issues #40 through #43 are a later guitar scene. Their model integration follows the first exact checkpoint token in #17. Host receipts for context, tool choice, a KV prefix blob, one position-255 stress run, and a five-station tool loop are already in the CLI. The assistant benchmark runs that loop for 3 rounds, and the rounds agree. The model-free rule also runs on the 65816: `all` checks that script against `agent::run`. That is a cartridge trace of the script, not of the model, and not a console time. The cartridge stores an H/V latch around the first round of the first scripted case. `all` reads zeros on the host core, and that is not a console time. mesen-s and snes9x agree on the round procedure. Spans inside it differ by core and those gaps cancel, so [docs/65816-optimization.md](docs/65816-optimization.md) does not publish one number for them. That round is not the five-station model round. The pad screen also runs on the 65816: `all` checks 38 scripted buttons against the same composer. The prompt is PAD. That is a cartridge trace of the script, not a live controller, not a model trace, and not a console time. The core does not draw the picture. The cartridge stores an H/V latch around the VRAM upload. `all` reads zeros on the host core, and that is not a console time. The emulator span is in [docs/65816-optimization.md](docs/65816-optimization.md). It is not the matrix bench and not a per-MAC figure. They do not start those cartridges. #18, #25, #26, and #27 stay open. The fixed-scene ROM now restores RKV1 directly by DMA. Three FastROM scene prefixes match the cold integer reference. The numbers are in [docs/verification.md](docs/verification.md#fixed-scene-prefix-replay). Dialogue carts keep authored clues and instant controls with the model off.

Why this order: a converter that freezes 512 KiB banks, or 2 MiB sliced banks, before an assembled row has matched the dot product would pack the weights twice. The logical tables do not freeze that map. A bigger checkpoint before the remaining measurement would pack the weights twice on a board the games cannot use yet.

| Issues | When | Why |
| --- | --- | --- |
| #22, then #28 | This measurement, then the layout | One assembled matrix before any bank map is frozen. `mac-check` is the parity half. The earlier whole-bench span and the current per-row spans are recorded. A per-MAC figure and a console read are still open. #22 stays open. |
| #30, #31, #32 | This revision, docs only | Latch wording, the three forms, and both overheads. They do not pick a kernel. |
| #36 | Documentation complete | D5 cites Nintendo, fullsnes and SnesLab. The optional board uses a SlowROM S-CPU budget for game-pak fetches. |
| #29 | Compact cartridge direct page selected | D19, rule 8, the real NMI operand-write probes and radio stack replays establish the register and memory contract. |
| #21 and #23 | Stock target decided, candidate research open | The first [paired tiny1m study](docs/math.md#paired-tiny1m-candidate-study) shows a quality gain and a cache cost. A [weight-only control](docs/math.md#raw-story-weight-only-control) reproduces the raw-story float loss in #21. The byte denominator, full integer candidates and game tradeoff remain open under D18. The [Qwen2 board study](docs/math.md#qwen2-stock-board-and-bias-study) found a 192-position bank-local cache limit and 14 biases outside their proposed scale range. |
| #38 | Repository renamed in place | Tokens4SNES keeps the existing CLI, ROM filenames and release tag. [Cutover checks](https://github.com/pueo-labs/tokens4snes/issues/38). |
| #39 | Stock-shaped candidates | Expand the model lab from gain calibration to training additional model parameters, then measure independent dialogue quality and native parity. The 64-gain optimizer resumes byte for byte. |
| #16, #17 | Kernels, then preflight | The host reference, T3, the scalar kernels, `rom-check`, the attention bench (#33), the fix-up count (#35), and the classifier skip (#34) are in. A local libretro harness has matched the matrix bench, the scripted agent round, the pad upload, the period picture, and the scalar kernel result windows. CI runs the Snes9x cold boot, seven kernel images and live prompt replay. The live tokenizer feeds all five layers, and Snes9x CI checks a scrolling 17-position keyboard replay. Remaining platform work includes the packed-ROM multiply choice, native auditor parity, dynamic HDMA and the save layout. Receipts are in [docs/feature-parity.md](docs/feature-parity.md). |
| #37 and #54 | Source comparison and emulator experiment complete | The programming manual and the datasheet differ on same-page indexed reads with X=0. Section 9 of [the optimization study](docs/65816-optimization.md) records both sources. Both emulators price the same-page 16-bit index like a crossing read in the isolated #54 test. |
| #1 to #15, #18 to #20, #24 to #27 | Follow the software milestones below | Games, the agent harness, and evals. The host context policy, tool receipt, KV prefix blob, and position-255 stress run are in. #18, #25, #26, and #27 stay open. The numbers are in [docs/feature-parity.md](docs/feature-parity.md). |
| #40 to #43 | After the exact token in #17 | A later guitar scene. It does not start in this revision. |

## Execution order and acceptance evidence

| Wave | Next experiment or deliverable | Evidence to advance |
| --- | --- | --- |
| 1, #22 and #37 | Measure the same checkpoint-derived width-64 and width-172 operands in each multiply form. Separate wrapper, reprime, bank and display costs. Keep a worst-case fix-up row. | Both ROM paths return exact sums. Record digest, core, start phase, field and elapsed frames. Reject ambiguous intervals. The host trace verifies synthetic operand addresses and MEMSEL. Three forced-blank phases now compare all three forms on real Wq and W2 matrices. The compact chain leads at BOS. Measure bank switches, live display work and other inputs before promoting it. |
| 2 and 3, #28, #29 and #17 | Price the compact layout and bank-sliced candidate including row scales, direct page and scratch. Pack the reversible baseline. Integrate the checked 512-piece encoder with live input and connect on-cart normalization and residual updates. The banked probe checks the 64-word embedding and two scaled projections at positions 0, 50 and 255. The token-driven path now runs full-width attention RMSNorm and all three layer-zero query, key and value projections on cartridge. Rotary position encoding and packed query/KV records match the reference. At BOS, the value mix, output projection and attention residual also match. The complete BOS layer-zero feed-forward trace and final residual now match. All five layers and the tied classifier now produce the first greedy token on both stock mappings. Layer-zero cache replay now matches all eight heads at positions 1, 50 and 255. The sequence diagnostic now appends and reads all five layers on the cartridge with full residual dumps at the first sixteen positions and CRCs at every layer on longer runs. | Two packs agree byte for byte. Link map fits. Compare accumulator, rescale, encoded IDs and first checkpoint token with Rust. |
| 4 and 5, #1, #16 and #17 | Bring up the stock terminal, layer dumps and controller replays. The visible keyboard diagnostic now verifies 16 real auto-read samples under emulation and rejects a stale sample sequence. CI cold boots the title in Snes9x 1.63, rejects a swapped title and compares seven scalar kernel images. CI also replays live JOY1 transitions through the keyboard and checks its full framebuffer. The second hosted job repeats the model-free checks in Mesen-S. Extend coverage to the native auditor and packed checkpoint input. | Both stock builds pass T1/T2. Corrupt layer, token, replay and invalid header controls each fail for the expected reason. |
| 6 | Freeze one tested image. Record board, region, cart, digest and save configuration on physical hardware. | Compare token IDs and CRC to the frozen reference. Archive the emulator receipt now and append physical observations when available. |
| 7 to 9, #2 and #44 | Prove one Midnight Signal scene, then both endings, torn saves and EN/JA replays. For native scene packing, measure sparse, dense and delayed uploads during ordinary pad input. | Cold boot to first useful frame, worst frame and cancel latency, matching solutions with the model off, and labeled captures. |
| 10 to 12, #3 to #5 and #15 | Notice Board and the first Museum case use the kit. Museum still needs its live curator, turntable and battery case file. Comet Dispatch follows. Host tools already use Rust. | Replay common lifecycle cases with relocated direct page. Build the two reference games against the same kit. |
| 13 to 16, #6 to #8 and #39 | Deliver Desk, Painter and Voice in order. Use the approved native SPC700 path for audio. The two-pitch pad diagnostic and a timed Midnight Signal tuning cue pass on two cores. The [voice study](docs/voice-and-portrait.md) measures three recorded utterances and replays a 3.505-second BRR sample on two cores. A 128-byte duration model now reduces held-out Japanese phone timing error and replays on the 65816. A stock speech diagnostic plays and interrupts two orders of the same three BRR units. The portrait follows acknowledged audio events. Generating unfamiliar lines and testing intelligibility remain open. Expand the separately named student experiment. | Game-specific replay, SRAM and audio evidence. Keep optional model work separately reproducible. |
| 17 to 20, #18 and #24 to #27 | Compare held-out quality, late-context retention, cache restore and tool choice. Use those receipts for competing model proposals #21 and #23. | Fixed corpus, digest, position and seeds. Compare cold fill, resident prefix and save replay separately. Measure actual pad-to-reply time. |
| 21 to 25, #9 to #14, #19 and #20 | Use the hardened kit for the remaining six games. Exercise route fuzzing, save cuts and maker scaffolds. For A Good Measure (#40 to #43), prototype one riff, blind listening, native art, volatile set memory and audio timing before expanding the set. | Deterministic routes and cancel, title-specific playtests, audio under inference load, and an independently buildable scaffold. |
| 26 to 28, #45 to #48 | Replay regressions and audit inputs, save parsing, CI and model integrity. Compare paired K/V loads (#45), rounded softmax mass (#46), three-product RoPE (#47) and dead terms (#48) separately against the scalar reference. | Record scratch high-water mark, exact intermediate bytes, saturation and T1/T2 before timing. A changed rounding rule needs its own fidelity evaluation. Preserve negative results. |

Issue #47 now runs the sign-aware three-product rotary kernel on both stock mappings and checks its packed Q/K and token results against the four-product oracle. The eight-token T1/T2 radio replay saves 27 emulator frames. [Rotary comparison](docs/math.md#three-product-rotary-study-and-the-bos-identity).

Issue #48 now has an exhaustive host rounding check and two assembled attention regressions. Mesen-S and Snes9x both matched the 16 output words. The 256-key control reaches 48,514 before its final shift. The five checkpoint histories now report rejection frequency per layer. A 35-position visible replay measures the combined cutoff. Four-way replays isolate the two cutoffs, including the complete receiver with the flash challenge. Per-layer timing and scratch high-water measurements remain open. See [the attention bounds](docs/math.md#rounded-attention-weights-and-accumulator-width).

SA-1 (#36) and PAL have separate verification requirements. A stock NTSC result settles neither. Host-only arithmetic research can run before Wave 28. Promotion to the cartridge waits on the packed baseline.

At BOS the stock agent proposal diagnostic (#27) now ranks five real checkpoint logits on the 65816. A five-row classifier matches the full classifier in both mappings. The FastROM action diagnostic now scores all 30 phrase tokens for AQ on cartridge and switches from SAY to HOLD. Both cores match the fixed-point Rust tree. The playable action desk now supports B to interrupt, editing the draft and A to accept an allowlisted observation. After acceptance, X runs a second bounded turn using the original prompt and the station observation. Remaining game tests include solution and score with model assistance enabled and disabled. [Phrase measurements](docs/math.md#native-full-phrase-action-likelihood).

Issue #24 now has a dependency-free Rust `eval` for the stock model. It checks the same 300 held-out excerpts at full context and four recent-window sizes with zero or four sinks. The full-context float BPB is 0.817696 and the integer BPB is 0.823991. The integer top-one agreement misses the preliminary target. The five-strategy stock sampler study is measured. The terminal now offers native greedy DRY. The separate flagship and the remaining save/replay work stay open. [Context measurements](docs/math.md#teacher-forced-quality-by-retained-context).

Issue #52 adds an Afterimage Sessions prototype alongside the Wave 21 to 25 music work. Its first slice is a replayable 16-bar arrangement with an authored control. D8 approves native SPC700 audio. The controller diagnostic exercises an acknowledged mailbox. A bar-clock sequencer and atomic pattern changes remain open. See [native agent research](docs/native-agent-research.md).

Issue #49 spans Wave 9 and the release checks in Waves 21 to 27. Source is the default release. Review screenshot provenance and asset rights for each exact candidate, and reject a missing rights record or unexpected binary at the publishing entry point. The emulator checks continue to build local test ROMs.

## How a wave lands

The build contract is [docs/feature-parity.md](docs/feature-parity.md) section 7. The kernel rules are [docs/optimization.md](docs/optimization.md). A wave is on main only when all of these are true:

1. Its acceptance checks are in CI and that CI is green. New tests are judged by CI, not by the author.
2. A bug-hunt pass on the wave added a regression test for each defect. Planted failures stay planted.
3. A security pass: no shell-string commands, no symlink walks out of the source tree or out of a tracked text file, no skipped oversize text file, capped reads, SHA-256 before a model is trusted, crates limited to `sha2` and `flate2`, GitHub-hosted runners, no `cancel-in-progress`.
4. Docs changed by the wave land in the same commit. A math or table change updates [docs/math.md](docs/math.md). A cycle count follows the kernel acceptance rule in the playbook.
5. The next wave does not start against a red main.

After the cartridge list is built, Waves 26 to 28 run the bug hunt, the security review, and the measured optimization pass a second time. One pass inside each feature wave is not the last pass.

## Baseline and engineering envelope

- The Wave 2 platform is on main: blank SlowROM, the Rust CLI, and CI. A local libretro harness has receipts for the matrix bench, the scripted agent round, the pad upload, the period picture, and the scalar kernel result windows. Those receipts are emulator results. They are not in CI, they are not MesenCE or ares, and they are not a console run. No per-MAC figure is published from them. Every speed here is an **[estimate]** from [docs/math.md](docs/math.md), at the 5% overhead assumption unless a sentence says 15%.
- Lead with plain LoROM (SlowROM and FastROM builds) for player acceptance. There is no mapper chip to program: the cartridge decodes addresses directly. The counterpart of `ricohlm`'s SXROM and MMC5 pair is the SlowROM and FastROM pair of one LoROM image.
- Estimated speed at position 50 for `stories260K`, at the 5% overhead assumption: about 2.6 s/token (FastROM, tuned PPU multiplier) to 4.8 s/token (SlowROM, textbook form). At ricohlm's 15% the same clocks are about 2.8 to 5.2 s. ricohlm measured 15.1 to 21.9 s/token in emulation. Title and authored setup should be immediate; avoid making controls, essential clues, or progression wait for inference. Measure **confirm to useful visible fragment**, not just steady-state tokens/s.
- RAM: 128 KiB WRAM against the NES's 2 KiB plus 32 KiB banked PRG-RAM. KV is 320 to 340 bytes per position, so 256 positions fit with room to spare ([docs/math.md](docs/math.md) section 3).
- The NMI handler must not touch the PPU multiplier's operand registers, and neither may HDMA ([docs/decisions.md](docs/decisions.md), D3).
- NTSC only; do not extrapolate to PAL.

## Wave 1 (Stage 0): docs, research and architecture [DONE for the docs; primitive cost table open]

Starts from: [`ricohlm` Wave 1](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md), and its [research](https://github.com/pueo-labs/ricohlm/blob/main/docs/research.md), [math](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md) and [architecture](https://github.com/pueo-labs/ricohlm/blob/main/docs/architecture.md). Pushes: the PPU signed multiplier, FastROM, WRAM, DMA.

- Done: README, roadmap, principles, agent rules, [platform research](docs/research.md) with sources, [prior art](docs/prior-art.md), [math and model sizing](docs/math.md), [architecture](docs/architecture.md), [decisions](docs/decisions.md), [ricohlm review](docs/ricohlm-review.md) and [feature parity](docs/feature-parity.md).
- Open: wall master clocks per multiply-accumulate (issue #22). The current ROM latches each row. The spans the cores agreed on are in [docs/65816-optimization.md](docs/65816-optimization.md). Those spans are not a per-MAC figure and not a console measurement. `mac-check` remains the parity half. #22 stays open.

**Exit:** docs and architecture are complete, internally consistent, and every claim is tagged `[source]`, `[reported]`, `[measured]`, `[derived]` or `[estimate]`; the per-MAC table is replaced by `[measured]` numbers from two emulator lineages that agree within 1%. Decide D3 on the data.

## Wave 2 (Stage 1): language-rule auditor, converter and blank boot ROM [platform in CI; logical tables in the CLI]

Starts from: [`ricohlm` Wave 2](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): the pure-6502 auditor, the converter and the blank NES 2.0 boot ROM. Pushes: 24-bit addressing and LoROM layout; Rust-only host tooling.

- **65816 language-rule auditor** with planted violations. `sim65` cannot run 65816. The rules run in `5a22lm-cli audit` now, and `tools/audit/auditor.s` assembles. The pinned emulator runs that binary in Wave 5 (D14).
- **Blank LoROM boot ROM** with a valid SNES header and checksum, booting to a period title screen. The README picture is a mesen-s frame of that title and of the pad bench. It is not a game, not a model run, and not a console photo. `build --target blank` and `rom-check` cover the ROM. CI on GitHub-hosted runners runs `cargo test`, clippy, and `5a22lm-cli all`, which includes `mac-check`.
- **Weight and tokenizer converter** in Rust. `convert` writes canonical-v1 signed row-major tables, SHA-256 pins for `stories260K.bin` and `tok512.bin`, no MMC5 row-sum table, no quarter-square table, and no ROM bank map (D18, [docs/math.md](docs/math.md) section 2.1). The packer still waits on issue #28.

**Exit:** auditor passes on the tree and catches all planted violations (met for R1-R6); blank LoROM assembles with a valid header and checksum (met); converter manifest is byte-for-byte reproducible across two runs (met on the host, including a synthetic checkpoint in CI; the pinned checkpoint runs when `models/` is present and is skipped when it is not). The per-MAC bench from Wave 1 is still open and still blocks any measured speed claim and any packed layout.

## Wave 3 (Stages 2 and 3): T3 integer reference and T0 65816 kernels [host reference in the CLI; kernels open]

Starts from: [`ricohlm` Wave 3](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its kernels (`src/kernels/`). Pushes: the PPU signed multiplier (no offset-binary correction), 16-bit accumulator and index registers, DMA for bulk copies.

- **Float and integer host references** in Rust, the same rules as `ricohlm`'s (`ref_model.rs`). `t3` runs the gate. It is not part of `all`, because CI has no weight file.
- **65816 kernels**: `t0` runs CRC-16/CCITT, the 16-bit LFSR, signed argmax, unsigned division, a signed 16-by-16 shift-add, round-half-up shifts, softmax, SwiGLU, RoPE, RMSNorm, the sampler, a synthetic BPE tokenizer, and a 512-logit sampler scan on the Rust 65816 core. The vectors and the canonical LUT bytes live in the math bench ROM. The tokenizer bench is a second ROM with a 12-piece vocabulary and does not hold `tok512.bin`. The scan bench is a third ROM. It walks nine rows of 512 logits, and the kept top-k list is at most 8. There is no model and no bank map. The shift-add proves the scalar kernels. It is not the production matrix product. The short sampler rows are at most 8 logits: greedy ties, the repetition penalty (including a duplicate recent token and a negative logit), and an LFSR top-k draw. A fourth bench rescales a textbook PPU dot on rows of at most 4 and matches `rescale_acc`. Local `emu` compares those result windows to the host on mesen-s and snes9x and is not in CI. Still open: choosing the packed-ROM matvec (the three forms in `mac-check` are not a choice) and integrating the checked 512-piece cartridge encoder with live input.

**Exit:** T3 passes its gate with zero residual saturation (met on the host when the pinned checkpoint is present; CI skips that test when `models/` is absent); T0 passes for every kernel (open: the scalar kernels above match, including RMSNorm, the short-row sampler, the synthetic tokenizer, a 512-logit scan whose kept list is at most 8, and a short-row textbook rescale; the packed-ROM matvec is not chosen, and the full-vocabulary encoder is verified separately by `tokenize`); measured cycles/MAC replace estimates in `docs/math.md` (open, still gated by issue #22; the bench span is not that replacement); the PPU-multiplier latch rules are tested with an NMI firing between operand writes (met in `mac-check`).

## Wave 4 (Stages 4 and 5): full LoROM ROMs, modern UX and T1/T2 parity [IN PROGRESS]

Starts from: [`ricohlm` Wave 4](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): story terminal, model inspector, palette toggle, progress bar, prompt presets, decoding controls, settings persistence, boot self-test. Pushes: 128 KiB WRAM (256-position context), DMA and HDMA for display updates, more colors and background layers for the terminal, FastROM.

- **Story Terminal and Model Inspector**, the period palette, live progress bar, prompt presets and an on-screen pad keyboard with the on-cart tokenizer, sampling and repetition controls, optional SPC700 telemetry audio.
- **SlowROM and FastROM builds** of the stock terminal.
- **Independent emulator check** with MesenCE and a second lineage (`ares` or `bsnes`). A local libretro command already runs mesen-s, bsnes, and snes9x on the matrix bench, the blank ROM, the pad screen, the scripted agent round, and the scalar kernel windows. That command is not in CI. It is not MesenCE and not ares. It does not meet this exit.

**Exit:** T1 and T2 pass on both builds in two emulators; measured seconds per token are published with their parity tier and harness label.

## Wave 5: verification infrastructure [PLANNED]

Starts from: [`ricohlm` Wave 5](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and [`.github/workflows/ci.yml`](https://github.com/pueo-labs/ricohlm/blob/main/.github/workflows/ci.yml). Pushes: nothing hardware-specific; this is tooling.

- The verify half is already on main. `.github/workflows/ci.yml` runs `cargo test`, clippy, and `5a22lm-cli all` (auditor, blank ROM, `mac-check`, `t0`, hygiene) on GitHub-hosted runners, with cc65 pinned. The same workflow builds or restores Snes9x and replays the model-free cartridge fixtures. A second hosted workflow builds Mesen-S from its pinned source revision, checks the title and kernels and replays the live controller. Stock checkpoint runs use separately supplied model files. No `cancel-in-progress`.
- ROM preflight (`rom-check`), `.sfc` inspection and payload packing, controller replay with negative controls, hygiene check, all in Rust.

**Exit:** CI is green on `main` at the revision being claimed; each check has a planted failure it rejects.

## Wave 6: freeze the reproducible platform [PLANNED]

Starts from: [`ricohlm` Wave 6](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its open physical-board issue [#3](https://github.com/pueo-labs/ricohlm/issues/3). Pushes: real console timing, SlowROM and FastROM on a flash cart.

- Strict mode-separated independent-emulator suite (token-only and controller) with fail-closed negative controls.
- Run the frozen ROM on a real console through a flash cart; record console region and revision, cart, ROM speed and the ROM's SHA-256.

**Software exit:** rebuild the same candidate, match the reference IDs and CRC in independent emulators, and retain its digest and replay. The physical follow-up records the observed IDs and CRC and any discrepancy. A real-console success claim requires a matching physical run.

## Wave 7: play one good scene [authored route playable]

Starts from: [`ricohlm` Wave 7](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md), Midnight Signal Act 1. Pushes: shorter waits for generated lines (estimated 3x to 9x faster), more colors and layers for the scene.

The standalone Midnight Signal build now provides the English and Japanese operator-stamp and maintenance-cadence routes with both authored endings. The Mode 1 landscape and interface run on independent emulators. An optional stock image now generates an eight-token radio fragment. While it runs, D-pad changes the selection, A files the chosen ending, and B skips the radio. Both emulator lineages match the reference. The four-phase lighthouse beam sweeps during play and during native inference. Both editions retain the last four filings across resets. The live cartridge now lets the player switch between model and tape at the title with Y. All four clue and ending combinations produce identical saved logbooks on the standalone tape cartridge and in both modes of the live cartridge. The receiver now streams up to 24 tiles as the model generates them. Its eight-token T1/T2 replay shows a first nonblank piece by frame 648 on FastROM and 766 on SlowROM, from X at frame 55. A word and then the entire line can be read while the two filing choices stay available. Both languages pass the same controller and save checks. The Japanese build carries its own kana font and identifies the live model as English.

Zero-wait controller-first title, Act 1 choice, bounded live bursts, safe layer-boundary `B`-cancel, explicit no-result messaging, instant `MODEL: OFF` authored mode.
**Exit:** a scripted pad replay reaches the Act 1 choice and a live burst in two emulators; `B`-cancel leaves zero stale tokens; `MODEL: OFF` shows only authored text; parity tier recorded for every generated line.

## Wave 8: finish the small game [two endings and byte-cut save replays verified]

Starts from: [`ricohlm` Wave 8](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): two-path adventure, two endings, checksummed battery save. Pushes: 32 KiB battery SRAM, DMA save copies, SPC700 music.

Two-path adventure with Act 2 decision and two distinct endings, separate world and narration seeds, model inspector, power-loss-safe dual-slot save.
Both endings are reachable by replay. The diagnostic stops the filing routine after every byte written, then the regular cartridge displays the old or new log on reboot. Testing covers the first five filings and counter wrap. Generated-line history and the model inspector remain open. [Save recovery receipts](docs/verification.md#interrupting-the-logbook-writer).

## Wave 9: package the claimed scope [EN and JA replays and captures available]

Starts from: [`ricohlm` Wave 9](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): English and Japanese editions and provenance-labeled captures. Pushes: larger font capacity in VRAM, more palettes.

English and Japanese editions sharing the interaction contract; captures labeled with emulator and ROM digest, never presented as console photos.
**Exit:** EN and JA editions pass the same replay suite; every capture names its emulator and ROM SHA-256.

## Wave 10: share the reusable core [authored starter and maker available]

Starts from: [`ricohlm` Wave 10](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md) and its [kit guide](https://github.com/pueo-labs/ricohlm/blob/main/docs/kit-guide.md). Pushes: WRAM for the runtime's workspace, DMA for save and display copies.

Versioned 65816 transformer runtime and ABI, an unrelated starter ROM (Village Notice Board), kit guide with memory, frame and cancel contracts, and the Rust host CLI verbs `doctor`, `inspect`, `pack`, `convert`, `build`.
The relocatable 65816 lifecycle controller now passes all eight shared ABI cases at two WRAM direct pages on the Rust CPU, Mesen-S and Snes9x. Super Village Notice Board uses the same controller at D=$1200 in an independent cartridge. Its authored archive and invalid-source replay pass. The [kit guide](docs/kit-guide.md) covers prompt banks, cancellation at backend return and fragment ownership. Cape Orion consumes one token at a time through the same ABI and publishes its live row with DMA. [Pinned-model replay](docs/verification.md#live-model-through-the-game-kit). [Calling convention](docs/feature-parity.md#using-the-stock-lifecycle-controller).
The offline maker scaffolds this scene and replays a changed authored fact twice. The editable project, expected captions and build receipts are described in the [quickstart](docs/game-maker.md).
Active Notice Board HUD updates peak at 80 bytes on the tested route. The [VBlank measurements](docs/verification.md#notice-board-active-display-budget) include the return to Mira on two cores.

**Exit:** Super Village Notice Board uses the kit with no Midnight Signal code copied; the converter output is byte-for-byte reproducible.

## Wave 11: grow by using the kit in different games [PLANNED]

Starts from: [`ricohlm` Wave 11](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md): Museum of Missing Things and Comet Dispatch. Pushes: see the Super games table below.

Both reference games on the unmodified kit, with MODEL ON and OFF giving identical puzzle solutions and scores.
**Exit:** Super Museum and Super Comet Dispatch build on the unmodified kit and give identical solutions and scores with MODEL ON and OFF.

## Super games: one SNES counterpart for every ricohlm cartridge

Every ricohlm cartridge gets a "Super" SNES version. Game and showcase work follows emulator parity and its kit prerequisites; the Super stock terminals in Wave 4 are the platform itself, not a showcase. The kit-based showcase cartridges also wait until the kit (Wave 10) is proven by the two reference games (Wave 11). Details are in [docs/feature-parity.md](docs/feature-parity.md), games section.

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

These mirror `ricohlm`'s later waves. Each follows its listed software and kit prerequisites.

| Lane | Status and plan |
| --- | --- |
| **Wave 12: Rust host cutover** | Not needed as a cutover: host tooling is Rust from the first commit (D8). Starts from [ricohlm Wave 12](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md). Pushes: no hardware. |
| **Wave 13:** Super Midnight Desk (original-character chat) | Planned. Starts from [`signal_chat`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_chat). Pushes: WRAM context, SPC700 host motif. |
| **Wave 14:** Super Prompt Painter | Picture Letters draws four-ink prints from editable captions and reopens three saved postcards. Spatial composition, multi-layer scenes and idle rotation remain open. Starts from [`prompt_painter`](https://github.com/pueo-labs/ricohlm/tree/main/examples/prompt_painter). Pushes: 4bpp tiles, more palettes, Mode 7 outside inference. |
| **Wave 15:** Super Signal Voice | A separate stock diagnostic plays two orders of shared speech units while a portrait follows the SPC700. Free-text pronunciation and audio during live inference remain open. Starts from [`signal_voice`](https://github.com/pueo-labs/ricohlm/tree/main/examples/signal_voice). Pushes: SPC700 sampled speech in place of 2A03 formant synthesis. |
| **Wave 16:** Custom-model utility (foundry) | Issue #39 has a corpus preparer, scalar and 64-channel gain fits, matched fact-choice training and native replay. Both supervised trials lost a development fact pair. A full student trainer and blind comparison remain open. Starts from [`ricohlm` #2](https://github.com/pueo-labs/ricohlm/issues/2). Pushes: no hardware. |
| **Waves 17 to 20:** independent emulator suite, 65816 performance, evals, KV-prefix cache, constrained agent | Snes9x and Mesen-S run in CI. Stock caches and tool choices have controller replays. The native auditor, broader evals and agent studio remain open. Starts from [`docs/harness-and-evals.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md). Pushes: 128 KiB WRAM, which makes KV-prefix caching more useful. |
| **Waves 21 to 25:** hardened runtime, power-loss-safe save, full-game emulator suite, preflight, playtest and speedrun, game-maker skill, remaining Super games | The maker scaffolds and verifies a complete Notice Board route. Cape Orion, the stage, Picture Letters and The Ferry Chest have battery recovery replays. The remaining games and route comparisons are open. Starts from the same waves in [`ricohlm`](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md). Pushes: 32 KiB battery SRAM, DMA, SPC700, Mode 7 where a game uses it. |
| SA-1 track | Optional and separately labeled. Starts from the stock 5A22 kernel (no ricohlm coprocessor counterpart exists). Pushes: SA-1's 10.74 MHz 65C816 and 40-bit multiply-sum. Estimate 0.33 to 0.65 s/token on the SA-1's own cycles, with neither overhead. S-CPU ROM fetches on that board use the documented SlowROM budget (D5, issue #36). Needs the owner's decision. |
| PAL timing | Independent compatibility work with separate receipts, not inferred from NTSC. |
| **Wave 26: second bug hunt** | After the cartridge list builds. Replay every planted failure, add a regression for each new defect, and do not weaken a check to get green. |
| **Wave 27: second security review** | Re-read the CLI, the CI workflow, and the ROM for the gate in "How a wave lands". Fix causes. No new crate without a stated need. |
| **Wave 28: measured optimization** | Run the playbook in [docs/optimization.md](docs/optimization.md) against the real kernels. Replace estimate rows in [docs/math.md](docs/math.md) with measured clocks. Keep the parity tier beside every speed. |

## The parity ladder

The float reference (`FloatTransformer`) and integer reference (`IntTransformer`) are implemented in Rust under `tools/5a22lm-cli/`, the same as `ricohlm`'s `ref_model.rs`. `FloatTransformer` matches llama2.c `run.c` on `stories260K.bin` + `tok512.bin`; `IntTransformer` implements [docs/math.md](docs/math.md) bit for bit. Neither is linked into any ROM.

1. **T0 kernel parity:** each 65816 kernel (PPU-multiplier matvec, RMSNorm, softmax, SiLU, RoPE, argmax, sampler, CRC-16, tokenizer) matches `IntTransformer` bit for bit on randomized and edge-case vectors (all-127, all-minus-127, zeros, single nonzero).
2. **T1 layer parity:** per-layer activations of the built `.sfc` ROMs, dumped from the emulator harness, match `IntTransformer` bit for bit.
3. **T2 token parity:** the ROM's generated token IDs and running CRC-16 match `IntTransformer` for every receipt prompt.
4. **T3 model fidelity:** `IntTransformer` against `FloatTransformer`: top-1 agreement, max logit difference, mean and max KL divergence, teacher forced, on a fixed multi-prompt corpus, plus zero residual saturation.

**No speed number without its parity status next to it.** **No real-hardware claim without a real-hardware run.**

**CI.** Because this repository is public, GitHub Actions CI runs on GitHub-hosted runners (`ubuntu-latest`) with no self-hosted runners, building pinned cc65 V2.19 from source or cache and never needing Nintendo ROMs or commercial firmware. The workflow is `.github/workflows/ci.yml`. It runs the Rust tests, clippy, and `5a22lm-cli all`. There is no `cancel-in-progress`.

## New creative tracks

- [The Vanishing Act, #55](https://github.com/pueo-labs/tokens4snes/issues/55) now includes a three-trick playable rehearsal, a 32-byte gaze policy and a native bell. Three matched controller traces distinguish the learned volunteer from two playable authored controls in both emulators. Best catch counts survive cold boot and interrupted writes. Longer tricks, differentiated visual tells, saved encore seeds and player preference remain open.
- [Prompt Painter, #7](https://github.com/pueo-labs/tokens4snes/issues/7) adds free-text picture generation, with a native composition control and a learned generator measured on unfamiliar prompts.
