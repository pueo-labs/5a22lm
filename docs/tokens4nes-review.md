# Lessons from `Tokens4NES`

Reviewed live on the `main` branch of [pueo-labs/Tokens4NES](https://github.com/pueo-labs/Tokens4NES) on Dec 8, 2026 (PT): README, ROADMAP, PRINCIPLES, every document under `docs/`, the file tree, and all open and closed issues and pull requests.

## What `Tokens4NES` is

- **Purpose:** run the unmodified TinyStories `stories260K` checkpoint, quantized to int8 by a fixed written rule, on a stock NES in hand-written 6502 assembly: no cloud, no microcontroller, no FPGA coprocessor, only the mapper chip of a period cartridge (MMC1 "SXROM" or MMC5 "EWROM").
- **Goals (PRINCIPLES):** a published checkpoint with zero training; every token proven against a host integer reference; honest real-hardware claims; period mapper hardware only; readable 6502.
- **Non-goals (PRINCIPLES):** training or quantization-aware retraining; a chat assistant; speed records; any cartridge compute beyond the mapper; emulator-only shortcuts; committing weights or ROMs.
- **Size today:** a full code repository. It holds the assembly runtime and kernels, 17 ROM targets (a game, a synthesizer, an agent studio and others), a Rust host CLI of roughly 490 KB of source, a pure-6502 language-rule auditor, an Apache-2.0 license and a CI workflow with a pinned cc65 commit and an independent-emulator job. This repo deliberately starts smaller.
- **State:** all headline numbers come from simulation, its own Rust NES emulator and MesenCE 2.2.1. Physical NTSC NES proof is an open issue (#3), and the main project issue (#1) is open.

## Key technical insights

| Topic | What it does | Source in `Tokens4NES` |
| --- | --- | --- |
| Model | dim 64, hidden 172, 5 layers, 8 heads, 4 KV heads, vocab 512, 259,328 matrix weights | `docs/math.md` section 1 |
| MACs per token | 259,328 + 640 (t + 1) | `docs/math.md` section 1 |
| Quantization | int8 weights, one scale per row; int8 activations, one scale per vector; 24-bit accumulators (bound 2,774,188 < 2^23); 16-bit Q4.11 residual stream | `docs/math.md` section 2 |
| Integer multiply | quarter-square tables with biased unsigned accumulation, zero-column skipping, self-modified `abs,Y` reads; 64.45 cycles per MAC measured | `docs/math.md` section 3, `docs/harness-and-evals.md` section 2 |
| MMC5 multiplier | unsigned 8x8 at `$5205/$5206`, with an offset-binary and sign-split identity, 1.45x faster than MMC1 | `docs/next-frontier.md` section 1 |
| Memory | 512 KiB PRG-ROM in 32 banks; 32 KiB battery PRG-RAM in four windows; KV cache 340 bytes per position, so 84 positions max | `docs/architecture.md`, `ROADMAP.md` |
| Mapper hazards | MMC1's 5-write serial register means NMI must never touch mapper registers; SXROM needs the fixed bank mirrored in banks 15 and 31 | `docs/architecture.md` section 1.1 |
| Tokenizer | `tok512` BPE vocabulary file, hash-pinned | `docs/research.md` |
| Speed | 11.5 to 16.2 s to first token and 15.1 to 21.9 s per token (MMC5 to SXROM), in emulation | `README.md`, `docs/harness-and-evals.md` |
| Fidelity | held-out perplexity 5.707 int8 against 5.721 float; top-1 agreement 94.92% held-out; KL mean 0.0082; zero residual saturation | `docs/harness-and-evals.md` section 1 |
| How it is tested | parity ladder: T0 kernels bit-exact under `sim65`; T1 layer activations and T2 token ids bit-exact in ROM builds; T3 integer model against float, teacher-forced; independent MesenCE 2.2.1 runs; hash-pinned inputs | `ROADMAP.md`, `docs/verification.md` |
| Agent-playable angle | a `--json` CLI (`doctor`, `inspect`, `run`, `eval`, ...), a ROM preflight, a headless playtest and speedrun harness, an agent-friendly game maker skill, and a reusable game-AI runtime ABI shared by 12 cartridges | `README.md`, `docs/kit-guide.md`, `docs/harness-and-evals.md` |
| Prior art | a table of NES, Game Boy, C64 and Apple II language models quoting each project's own hardware status | `docs/prior-art.md` |
| Per-phase profile | attention 46.7%, FFN 43.6%, classifier 7.6%, NMI 4.2% of CPU time | `docs/harness-and-evals.md` section 2.1 |
| Roadmap ideas | ternary weights with table-lookup accumulation (about 6 cycles per MAC), constant-state layers, an `--mcp` adapter for the CLI | `docs/next-frontier.md` |

## What it gets right

1. **One sharp question and written non-goals.** "Can a standard checkpoint, unmodified, run on this machine?" rules out a dozen tempting detours.
2. **Every number carries its provenance.** `[source]`, `[measured]`, `[derived]`, `[estimate]` tags on a page of math is the habit this repo copies, and extends with `[reported]` and `[unverified]`.
3. **The parity ladder.** Bit-exact against a host integer reference, then the reference against float with published gates (top-1 agreement, KL, saturation counter).
4. **Bounds are derived, not hoped for.** Accumulator headroom, the quarter-square identity and the residual range are proven on the page.
5. **Hash-pinned inputs and a pinned toolchain.** Weights and tokenizer by SHA-256; assembler by commit. No binaries committed.
6. **An independent emulator.** Its own emulator and MesenCE 2.2.1 must agree.
7. **Honest hardware labeling.** Real-console proof is a named open issue, and captures are labeled as emulator frames.
8. **Designing around slowness.** A 60 Hz supervisor with bounded generation, a power-loss-safe save format and cancel-to-idle rules, instead of a blank screen.
9. **Measured budgets.** A cycle profile per phase, an NMI cycle budget against the vblank window, a KV address map.

## What is weak, stale or wrong

1. **Scope drift from its own principles.** PRINCIPLES lists "a chat assistant" and "speed records" as non-goals and says a person should be able to read the forward pass, while the README leads with 17 cartridges, a game maker and a reusable kit, and the forward pass alone is a 32 KB include file. The core question (does it run on a real NES?) is still open while the surface area grew.
2. **Stale documents after the Rust cutover.** `docs/architecture.md` and `ROADMAP.md` still describe `tools/convert/convert.py`, `tools/reference/*.py` and `tools/build.py`, while the file tree contains only Rust and `docs/harness-and-evals.md` says Python is forbidden. History and current state are mixed in one long ROADMAP.
3. **Headline speed is emulator speed.** 15.1 to 21.9 s per token is measured in its own harness, expressed as "NTSC-equivalent headless cycles", and the real-board issue is open. The README does say so, but the table headline reads as fact.
4. **Two fidelity tables, two corpora, similar names.** The receipt corpus reports top-1 96.67% and KL 0.004820; the held-out corpus reports 94.92% and 0.008199. Each is labeled, but a reader can easily quote the wrong one.
5. **A self-written emulator verifying self-written ROMs** shares blind spots. MesenCE covers the gap, but the baseline note in ROADMAP records an MMC5 MesenCE run that timed out for an unknown cause, and the final state is spread across several waves.
6. **A loose prior-art citation.** The Game Boy Color row links a GitHub topic page rather than a repository, and the "8x to 11x faster" comparison crosses CPUs and clocks without a common unit.
7. **A large host tool.** The Rust CLI is far bigger than the cartridge kernels it checks, which is a lot of surface for a project that says "no dependencies"; a `Cargo.lock` is committed and we did not audit its contents.
8. **The 84-position context cap** is a real RAM limit, but nothing in the docs ranks it against the cost of other features.

## What carries over to Tokens4SNES

| Carries over | How |
| --- | --- |
| The checkpoint, tokenizer and hashes | Same files, same SHA-256 pins |
| The int8 rule, activation scaling, 24-bit accumulators, residual format | Reused as written (D1) |
| The parity ladder T0 to T3 and its gates | Same names, same thresholds, new harness |
| Provenance tags | Extended |
| Pinned assembler, two emulators | ca65 pinned; MesenCE plus a second lineage |
| No committed weights or ROMs | Same |
| The power-loss-safe save idea | Reused with SNES SRAM (D6) |
| Design around the pace | Same, with a better pace |
| Non-goals | Mostly the same (see PRINCIPLES) |

## What the SNES changes

| Area | NES | SNES | Consequence |
| --- | --- | --- | --- |
| Mapper | MMC1 or MMC5, bank registers, serial-write hazard | plain LoROM or HiROM address decoding, 24-bit addressing | no bank-switch code in the inner loop; no NMI-versus-mapper hazard; instead a different hazard: the PPU multiplier latch (D3) |
| Multiply | tables, or MMC5 unsigned multiplier | signed 16x8 PPU multiplier with no wait | simpler arithmetic rule; no offset-binary correction or row sums |
| RAM | 2 KiB plus 32 KiB in 8 KiB windows | 128 KiB flat WRAM at 8 clocks per byte | KV cache is one array; 256 positions plan; WRAM is as slow as SlowROM, so FastROM helps less than the clock suggests |
| Bulk copy | CPU loop | DMA at 8 clocks per byte | KV and SRAM copies are cheap |
| Kernel test | `sim65` (6502 only) | `sim65` cannot run 65816 | a new headless harness is needed first (Wave 2) |
| Timer | cycle counter in simulator | console-side PPU H/V counter latch | measured on the machine itself |
| ROM | 512 KiB in 32 banks | 512 KiB LoROM, room to spare | layout freedom; not the constraint |
| Time to first token | 11.5 to 16.2 s | an estimated 2 to 5 s | more of the interface can wait on the model |
| Prior art | one custom-trained NES model | a custom ternary model already reports several tokens per second | the contribution is the unmodified checkpoint, not "first LLM" |

## Keep the host tool small

The first thing to avoid copying is the size of the host tool. This repo adds one thing at a time, in the order the roadmap gives, and each addition has to remove an uncertainty.

**Superseded (Dec 8, 2026, 7:00 and 7:02 PM PT).** The owner asked for feature parity with Tokens4NES, including its host CLI, kit and agent tooling, and for Rust-only host tooling like Tokens4NES. The host CLI is therefore mirrored, not cut; see [decisions.md](decisions.md), D8 and D11.
