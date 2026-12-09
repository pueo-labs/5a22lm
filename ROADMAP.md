# Roadmap

Small milestones, each with an exit test. Status: **M0 only**. Nothing after it has started. Anything marked "needs hardware" waits on a console and flash cart; no purchase is implied.

The order follows `ricohlm`'s parity ladder: kernel (T0), layer (T1), token (T2), model fidelity (T3). See [docs/lessons-from-ricohlm.md](docs/lessons-from-ricohlm.md).

## M0. Docs and research [DONE]

README, principles, hardware budget with cited numbers, design decisions, prior-art review, sources list. Every speed figure is an estimate.

## M1. Primitive cost table

A bench cartridge with no model. Measure wall master clocks per multiply-accumulate for: quarter-square tables, 5A22 `$4202/$4203`, PPU `$211B/$211C` (textbook and tuned), each on SlowROM and FastROM, using the PPU H/V counter latch as the timer.
**Exit:** the table in [docs/hardware-budget.md](docs/hardware-budget.md) section 3 is replaced by `[measured]` numbers from two emulator lineages that agree within 1%, and the gap to the third-party figures is written down. Decide D3 on the data.

## M2. Host reference and a test harness

Port the `ricohlm` integer reference (D1) and converter to produce SNES-layout data tables. Choose the headless 65816 kernel harness (D7). No ROM code except test stubs.
**Exit:** the host integer model reproduces `ricohlm`'s published fidelity numbers on the same prompts (held-out perplexity 5.707, zero residual saturation), and one 65816 test stub runs headless under the chosen emulator and reports a cycle count.

## M3. Kernel parity (T0)

Matrix-vector, RMSNorm, softmax, SiLU, RoPE, argmax, sampler, CRC-16, tokenizer, each bit-exact against the host on random and edge vectors (all `127`, all `-127`, zeros, one nonzero).
**Exit:** all kernels pass; each has a contract comment with cycle count; the PPU-multiplier latch rules from D3 are tested with an NMI firing between operand writes.

## M4. One token (T1, T2)

Full forward pass for one token, then eight tokens for each of five prompts.
**Exit:** per-layer activations and token ids match the host bit for bit; zero residual saturation.

## M5. Boot ROM and terminal

Valid header and checksum, a green-on-black terminal, a prompt chooser, live generation with a progress indicator that stays responsive while the CPU computes.
**Exit:** SlowROM and FastROM images boot in two emulators; tokens match the host; ROM image checks pass (header map mode, ROM size, SRAM size, checksum).

## M6. Context and saves

256-position context (D6), power-loss-safe SRAM save with version and checksum.
**Exit:** a 256-token run matches the host; a save cut at every write boundary reloads either the old or the new state, never a mixture.

## M7. Speed receipts

Measured seconds per token at positions 1, 50, 128, 255, SlowROM and FastROM, with parity status beside each number.
**Exit:** [docs/hardware-budget.md](docs/hardware-budget.md) section 7 carries measured numbers and the estimate error is stated.

## M8. Real hardware (needs hardware)

Run the frozen M7 ROM on a real console through a flash cart; record console region and revision, cart, ROM speed and the ROM's SHA-256.
**Exit:** token ids and CRC match the host on real hardware, or the discrepancy is documented. Only then may the README say "runs on a real SNES".

## Optional lanes, not scheduled

- **512-position context** via a larger SRAM board or a smaller KV format.
- **SA-1 track** (D5): estimate 0.33 to 0.65 s per token. Needs the SA-1 timing facts verified first.
- **Co-designed ternary model** (D4): a separate project question.
- **Agent-friendly host CLI** with `--json` receipts and a controller-replay test, modeled on `ricohlm`'s, only after M7 and only if the no-dependency rule holds.
- **Game and demo cartridges** built on the generation core, only after M8.
