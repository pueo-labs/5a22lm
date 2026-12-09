# Design decisions

Each call is made from the research in [hardware-budget.md](hardware-budget.md) and the review in [lessons-from-ricohlm.md](lessons-from-ricohlm.md). Each can be reopened when a measurement contradicts its reason.

## D1. Same checkpoint, same quantization rule as `ricohlm`

**Call:** `stories260K` unmodified, int8 weights with one scale per row, symmetric `[-127, 127]`, dynamic int8 activations, 24-bit accumulators, as written in `ricohlm`'s [math doc](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md).
**Why:** The two projects then answer the same question on two machines, and every host reference, fidelity gate and receipt format can be reused. Only the kernels change. The 24-bit accumulator bound (2,774,188 for the longest dot product, below 2^23) is a property of the model, not of the CPU.

## D2. LoROM first, FastROM as a second build

**Call:** Baseline is a LoROM image with battery SRAM declared and no enhancement chip, built twice: SlowROM and FastROM. Matrices are laid out so that no weight column crosses a 32 KiB bank boundary.
**Why:** LoROM is the most-used map (about 1,500 games against 500 for HiROM, [fullsnes](https://problemkaputt.de/fullsnes.htm)), keeps I/O and ROM in the same bank so no data-bank changes are needed for register access, and SRAM sits at `$70:0000` in one contiguous 32 KiB window. Weight data is under 300 KB, so LoROM's 32 KiB banks cost a padding rule, not capacity. FastROM needs 120 ns ROM and a header bit, and not every cart has it, so both builds are reported ([hardware-budget](hardware-budget.md) section 1). **Revisit** if measurement shows bank-crossing logic costs more than 2% of a token.

## D3. PPU signed multiplier as the baseline kernel

**Call:** The matrix-vector kernel uses `$211B/$211C` and reads `$2134-$2135`. The 5A22's `$4202/$4203` is a comparison kernel in M1, not the plan.
**Why:** It is signed, takes a 16-bit and an 8-bit operand, and needs no wait ([SNESdev](https://snes.nesdev.org/wiki/Multiplication)), so the symmetric int8 rule from D1 applies without the offset-binary correction `ricohlm` needs on MMC5. A third party reports it as the cheapest int8 primitive on the stock console, 2.6x cheaper than quarter-square tables ([reported], [hardware-budget](hardware-budget.md) section 3).
**Hazards recorded as rules:** the NMI handler and any HDMA must never write `$210D-$2114` or `$211B-$2120` while a multiplier operand pair is half written; main-thread code owns those registers during inference. Mode 7 is not used.

## D4. No custom or ternary model in the baseline; no bigger checkpoint

**Call:** The baseline stays on `stories260K`. The SNES "bigger model" upgrade is context (256 positions planned, against 84), not a bigger checkpoint. `stories15M` is documented as infeasible under the principles. A co-designed ternary model is a later, separately named track.
**Why:** `stories15M` needs about 8.13 MB of int4 ROM against a 6 MB commercial maximum, 864 KiB of KV against 128 KiB of WRAM, and minutes per token ([hardware-budget](hardware-budget.md) section 8). A co-designed ternary model is reported to be about 2x faster per MAC on the SNES ([reported], [elya-snes](https://github.com/Scottcjn/elya-snes)) but it is a different project: training, a custom vocabulary and a 20-token context in the report we found. **Decision for the owner:** whether the ternary track belongs in this repo or its own.

## D5. Coprocessors: none in the baseline; SA-1 opt-in later; Super FX out

**Call:** Baseline: stock 5A22, no enhancement chip. SA-1 is allowed as a separate track (`5a22lm-sa1`, same repository, its own ROM) after the baseline passes M7, because its code is still 65816 assembly. Super FX, DSP-1 and the other fixed-function chips are out of scope.
**Why:** The SA-1 is a 65C816 at 4x the S-CPU clock with a 40-bit multiply-sum unit ([SA-1 wiki](https://wiki.superfamicom.org/sa-1), [fullsnes](https://problemkaputt.de/fullsnes.htm)), so an estimated 0.33 to 0.65 s per token is plausible ([estimate]). But it cannot reach WRAM or the PPU multiplier, its memory timing is unverified here, it needs an SA-1 board or an FPGA flash cart, and it changes the project's central claim. The Super FX runs its own instruction set, which breaks "100% 65816 assembly on the target". **Decision for the owner:** whether to open the SA-1 track at all.

## D6. Context and state

**Call:** Baseline context cap is 256 positions in WRAM (85 KiB of KV at 340 B/position). SRAM stores the story as token ids with sampler state, a format version and a checksum. No KV snapshot in the baseline.
**Why:** 256 fits with 27 KiB spare; the trained context of 512 does not fit WRAM and a 32 KiB SRAM holds only 96 positions of KV ([hardware-budget](hardware-budget.md) section 6). Reloading a story means re-running the prompt, which `ricohlm` already accepts as an honest cost. Saves are written so a power cut at any point leaves either the old or the new save valid, the property `ricohlm` tests.

## D7. Toolchain and test harness

**Call:** ca65/ld65 pinned to a commit; MesenCE as the primary headless emulator; `ares` or `bsnes` as the second, independent lineage; cycle counts read on the console from the PPU H/V counter latch (`$2137`, then `$213C/$213D`) with the frame length measured, not assumed.
**Why:** ca65 is what `ricohlm` already uses and the only assembler with full Mesen debugging ([SNESdev tools](https://snes.nesdev.org/wiki/Tools)); asar and WLA-DX are viable fallbacks. `sim65` cannot run 65816, so the kernel-parity step needs a different headless harness; M2 chooses it. The H/V-counter timer method is how elya-snes reports its numbers ([reported]) and avoids trusting an emulator's cycle counter. **Unverified:** that MesenCE's test runner drives SNES ROMs headlessly; M2 confirms or replaces it.

## D8. Language rule and tooling hygiene

**Call:** Everything linked into the ROM is hand-written ca65 65816 assembly plus generated data tables. Host tools use only their language's standard library. No code is committed until M2.
**Why:** Same rule as `ricohlm`, minus its large host CLI, which is the first thing to cut (see [lessons-from-ricohlm.md](lessons-from-ricohlm.md), weaknesses). Smaller host tooling means less to audit for the no-dependency rule.

## D9. Docs-first repository

**Call:** No CI, no code, no ROM, no weights in this repository until M2. No bot, runner or release automation is configured.
**Why:** Nothing exists to test. Adding CI before code would only test the docs' links. A tagged release is a separate decision and needs hardware evidence.
