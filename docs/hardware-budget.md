# SNES hardware budget

Every number carries one of these tags:

- **[source]** read from a primary or reference source, linked.
- **[reported]** a third party's own measurement, not reproduced by this repo.
- **[measured]** measured by this repo's committed tooling. *Nothing is tagged this yet.*
- **[derived]** follows by arithmetic from other tagged numbers on this page.
- **[estimate]** arithmetic on stated assumptions, not a measurement.
- **[unverified]** a claim we could not confirm from a primary source.

Region is NTSC throughout. Nothing here is extrapolated to PAL.

## 1. Clocks and bus cycles

| Fact | Value | Tag and source |
| --- | --- | --- |
| Master clock (NTSC) | 945/44 MHz, about 21.4773 MHz | [source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing) |
| CPU | Ricoh 5A22 (a 65C816 core plus joypad I/O, multiplier, divider, DMA) | [source] [SNESdev: Main Page](https://snes.nesdev.org/wiki/Main_Page), [fullsnes](https://problemkaputt.de/fullsnes.htm) (CPU 5A22, pinout section) |
| One CPU cycle | 6, 8 or 12 master clocks depending on the region accessed | [source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing) |
| FastROM access | 6 clocks (3.58 MHz), banks `$80` and up, enabled by `MEMSEL` (`$420D` bit 0) | [source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing), [fullsnes](https://problemkaputt.de/fullsnes.htm) (Memory Control) |
| SlowROM access | 8 clocks (2.68 MHz) | [source] same |
| WRAM access | 8 clocks (2.68 MHz), whatever `MEMSEL` says | [source] same; [fullsnes](https://problemkaputt.de/fullsnes.htm) ("The SNES doesn't include any fast RAM") |
| Most I/O registers (`$21xx`, `$42xx`) | 6 clocks | [source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing) |
| Joypad serial registers | 12 clocks | [source] same |
| Internal cycles (no memory access) | 6 clocks | [source] same |
| FastROM needs | ROM of 120 ns or faster, declared in header `$FFD5` bit 4 | [source] [fullsnes](https://problemkaputt.de/fullsnes.htm) (MEMSEL), [SNESdev: ROM header](https://snes.nesdev.org/wiki/ROM_header) |
| Scanline | 1,364 master clocks, 40 of them lost to DRAM refresh (1,324 usable) | [source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing) |
| Frame (NTSC, approximation) | 262 lines, 357,368 clocks, 346,888 available to the CPU | [source] same |
| Fraction of wall time the CPU can use | 346,888 / 357,368 = 97.07% | [derived] |
| Vertical blank | 37 lines (224-line mode), 48,988 clocks | [source] same |

The 65816 has no multiply instruction ([SNESdev: Multiplication](https://snes.nesdev.org/wiki/Multiplication)).

Instruction cycle counts used in this repo come from the [W65C816S datasheet, Table 5-4](https://www.westerndesigncenter.com/wdc/documentation/w65c816s.pdf) (cycle counts assume M and X are 8-bit; add a cycle for 16-bit M or X, and one for direct-page low byte not zero). Examples we rely on: `LDA al,x` 5 cycles, `STA abs` 4, `LDA abs` 4, `ADC dp` 3, `MVN` 7 per byte moved. Each cycle costs 6, 8 or 12 master clocks as above, so one instruction's wall time depends on where its opcode, operand and data live.

## 2. Memory

### 2.1 Work RAM

- 128 KiB WRAM at `$7E:0000-$7F:FFFF`; the first 8 KiB is also mirrored into the low half of banks `$00-$3F` and `$80-$BF` ([source] [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map)).
- Accessed at 8 clocks per byte ([source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing)). Direct-page and stack accesses are therefore not faster than other WRAM accesses.
- WRAM-to-WRAM DMA is not possible ([source] [fullsnes](https://problemkaputt.de/fullsnes.htm), Work RAM Access).

### 2.2 ROM maps

| Map | Bank size | Practical ROM limit | Notes | Source |
| --- | --- | --- | --- | --- |
| LoROM | 32 KiB (upper half of each bank) | 2 MiB in banks `$00-$3F`/`$80-$BF`; the wiki quotes up to 4 MiB with banks `$40-$7D` | System area (I/O, WRAM mirror) is in the same bank, so no bank register changes are needed to reach I/O. About 1,500 games. | [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map), [fullsnes](https://problemkaputt.de/fullsnes.htm) |
| HiROM | 64 KiB | 4 MiB | Linear view of the whole ROM at `$C0-$FF`. About 500 games. | same |
| ExHiROM | 64 KiB | the wiki says up to 4 MiB more, minus 64 KiB for the RAM banks | Only two commercial games use it, 5 MB and 6 MB (Dai Kaiju Monogatari 2, Tales of Phantasia). | [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map), [fullsnes](https://problemkaputt.de/fullsnes.htm) |

The sources disagree slightly on the LoROM ceiling (2 MiB plain, 4 MiB with the high banks mapped twice). It does not matter for this project: the baseline ROM is well under 1 MiB.

Header: title and map mode at `$FFC0-$FFD5`, chipset at `$FFD6`, ROM size at `$FFD7` as `1 << n` KiB, RAM size at `$FFD8` as `1 << n` KiB, checksum and complement at `$FFDC-$FFDF`. In the ROM file it sits at `$7FC0` (LoROM), `$FFC0` (HiROM) or `$40FFC0` (ExHiROM) ([source] [SNESdev: ROM header](https://snes.nesdev.org/wiki/ROM_header), [fullsnes](https://problemkaputt.de/fullsnes.htm) cartridge header).

### 2.3 Cartridge SRAM

- Most boards carry 0, 2, 8 or 32 KiB of SRAM; a few games carry 64 or 128 KiB, mapped in 32 KiB chunks at banks `$70`, `$71` and so on ([source] [fullsnes](https://problemkaputt.de/fullsnes.htm), LoROM Mapping).
- LoROM boards with SRAM map it at `$70-$7D:0000-$7FFF` on newer boards (lower 32 KiB of each bank), or the whole 64 KiB on older boards ([source] same).
- HiROM boards map SRAM through `$6000-$7FFF` windows, 8 KiB at a time ([source] same).
- Header `$FFD8` declares the size.

### 2.4 DMA and HDMA

- General-purpose DMA moves one byte per 8 master clocks, and the cartridge must answer within normal memory access time ([source] [fullsnes](https://problemkaputt.de/fullsnes.htm), External DMA; [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing)).
- Compare `MVN` at 7 CPU cycles per byte, which is at least 42 master clocks per byte ([derived] from the datasheet cycle count and the 6-clock minimum). DMA is therefore at most about 5 times faster than a CPU block move for bulk copies ([derived]).
- Bulk copy costs [derived]: 32 KiB is 262,144 clocks, about 12.2 ms; 160 KiB is 1,310,720 clocks, about 61 ms.
- DMA reaches WRAM through the `$2180` port, and can move data between cartridge SRAM and WRAM ([source] [fullsnes](https://problemkaputt.de/fullsnes.htm), Work RAM Access).
- HDMA transfers one unit (at most 4 bytes) per scanline ([source] [fullsnes](https://problemkaputt.de/fullsnes.htm), DMA section). Not needed for inference. See the PPU multiplier hazard below.

## 3. Multiply and divide

| Unit | Operation | Wait | Notes | Source |
| --- | --- | --- | --- | --- |
| 5A22 multiplier (`$4202` x `$4203` to `$4216/$4217`) | unsigned 8 x 8 to 16 bit | 8 CPU cycles; the reading instruction's own fetch cycles count toward the wait | writing `$4203` again before it finishes corrupts the result; shares result registers with the divider | [source] [SNESdev: Multiplication](https://snes.nesdev.org/wiki/Multiplication), [fullsnes](https://problemkaputt.de/fullsnes.htm) (Maths) |
| 5A22 divider (`$4204-$4206`) | unsigned 16 / 8 to 16-bit quotient and remainder | 16 CPU cycles | divide by zero returns `$FFFF` | [source] [fullsnes](https://problemkaputt.de/fullsnes.htm) |
| PPU multiplier (`$211B` x `$211C` to `$2134-$2136`) | **signed 16 x 8 to 24 bit** | none: readable immediately | shares hardware with Mode 7; writing `$211B` twice (low byte then high byte) uses a latch shared with the BG1 scroll registers and the Mode 7 registers, so an interrupt or HDMA write to those in between corrupts the product; unusable while Mode 7 is rendering | [source] [SNESdev: Multiplication](https://snes.nesdev.org/wiki/Multiplication), [fullsnes](https://problemkaputt.de/fullsnes.htm) |

`ricohlm` needs an offset-binary correction and sign-splitting to use MMC5's unsigned multiplier. The PPU multiplier is signed, takes one 16-bit operand and one 8-bit operand, and costs no wait, so the signed `[-127, 127]` int8 rule can be used directly ([derived]).

### Reported cost per multiply-accumulate (third party, not reproduced)

[elya-snes](https://github.com/Scottcjn/elya-snes) reports wall master clocks per multiply-accumulate for its own test kernels, measured under the `ares` emulator, calibrated by its author against hand-derived 65816 timings (reported agreement within 0.06%). Same numbers appear in its README under "int8 does not beat ternary on the SNES".

| Primitive | SlowROM | FastROM |
| --- | ---: | ---: |
| software 8 x 8 shift-add | 1503.9 | 1327.2 |
| quarter-square tables | 570.9 | 467.6 |
| PPU multiplier, textbook form | 333.8 | 274.1 |
| 5A22 `$4202/$4203` | 317.3 | 261.8 |
| **PPU multiplier, tuned** | **220.5** | **179.2** |
| ternary sign-separated gather (different model) | 109.2 | 86.5 |

[reported] These are not our numbers and they were measured on a different model's matrix shapes. Reproducing this table on our own kernels is milestone M1 in the [roadmap](../ROADMAP.md). They are used below only to bound an estimate.

## 4. The model

`stories260K` ([source] [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K), header values restated in `ricohlm`'s [math doc](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md)): dim 64, hidden 172, 5 layers, 8 heads, 4 KV heads, vocab 512 (tied classifier), trained context 512, 260,032 parameters of which 259,328 are matrix weights.

Multiply-accumulates per token at position `t` ([derived], same derivation as `ricohlm`):

    MACs(t) = 259,328 + 640 * (t + 1)

| Position | MACs per token |
| ---: | ---: |
| 0 | 259,968 |
| 50 | 291,968 |
| 255 | 423,168 |
| 511 | 587,008 |

## 5. ROM budget

`ricohlm` measured the converted checkpoint: 266,352 bytes of int8 weights plus 2-byte per-row scales, and 1,408 bytes of norm gains ([source] [ricohlm math.md](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md), section 2.1). Its extra 7,024-byte row-sum table exists only for the MMC5 offset-binary correction, so the SNES needs none of it.

| Item | Bytes | Tag |
| --- | ---: | --- |
| int8 weights and per-row scales | 266,352 | [source] ricohlm |
| RMSNorm gains | 1,408 | [source] ricohlm |
| `tok512.bin` tokenizer | 6,227 | [source] [Hugging Face file listing](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K) |
| **Data total** | **273,987 (267.6 KiB)** | [derived] |

A 512 KiB (4 Mbit) LoROM holds the data with about 240 KiB left over for code, tables and a font. Storing weights sign-extended to 16 bits (a possible kernel layout) doubles the weights to about 520 KB and still fits in 1 MiB ([derived]). **ROM size is not the constraint on the SNES; operand movement is.**

## 6. RAM budget

Per position the KV cache holds K and V for every layer, 32 bytes each (4 KV heads x head size 8), int8: 2 x 32 x 5 = 320 bytes ([derived]). `ricohlm` budgets 340 bytes per position ([source] [ricohlm ROADMAP](https://github.com/pueo-labs/ricohlm/blob/main/ROADMAP.md)); this repo plans with 340 until its own layout fixes the number.

Assumption: 16 KiB of the 128 KiB WRAM is reserved for stack, direct page, activation vectors, token buffers and the display shadow ([estimate], to be replaced by a measured map).

| Context | KV bytes at 340 B/pos | Fits in WRAM (112 KiB after reserve)? |
| ---: | ---: | --- |
| 84 (`ricohlm`) | 28,560 | yes |
| **256 (baseline plan)** | **87,040 (85 KiB)** | **yes, with 27 KiB spare** |
| 337 | 114,580 | the most that fits ([derived] 114,688 / 340) |
| 512 (trained context) | 174,080 (170 KiB) | no; needs about 58 KiB beyond WRAM |

Cartridge SRAM is 32 KiB on most boards ([source] fullsnes, above), which cannot hold 58 KiB, so the full 512 positions would need a 64 KiB or 128 KiB SRAM board, which is rarer ([source] same). The baseline therefore caps context at 256 and treats 512 as an optional lane.

SRAM use in the baseline: the saved story (token ids and sampler state), a version byte and a checksum. A KV snapshot does not fit in 32 KiB (32,768 / 340 = 96 positions). Copying 32 KiB between WRAM and SRAM by DMA is about 12 ms ([derived], section 2.4).

## 7. Speed estimates

**All of this section is [estimate].** The model is:

    seconds per token = MACs(t) x (wall master clocks per MAC) x (1 + overhead) / 21,477,273

- Wall clocks per MAC: the reported PPU-multiplier figures above, bracketed by the best case (tuned, FastROM, 179.2) and a pessimistic case (textbook, SlowROM, 333.8).
- Overhead: 5% for RMSNorm, softmax, SiLU, RoPE, sampling and activation quantization. This is an assumption; no source gives it for this machine.
- The reported per-MAC figures already include DRAM refresh because they are wall-clock measurements; the 97.07% figure in section 1 is not applied a second time.

| Kernel (reported clocks per MAC) | s/token at position 50 | s/token at position 255 | tokens/s at position 50 |
| --- | ---: | ---: | ---: |
| PPU tuned, FastROM (179.2) | 2.56 | 3.71 | 0.39 |
| PPU tuned, SlowROM (220.5) | 3.15 | 4.56 | 0.32 |
| 5A22 `$4202`, SlowROM (317.3) | 4.53 | 6.56 | 0.22 |
| PPU textbook, SlowROM (333.8) | 4.76 | 6.91 | 0.21 |
| quarter-square tables, SlowROM (570.9) | 8.15 | 11.81 | 0.12 |

Worked example, PPU tuned, SlowROM, position 50: 291,968 x 220.5 x 1.05 / 21,477,273 = 3.15 s.

**Headline: about 2.6 to 4.8 s per token at position 50 on a stock 5A22 with the PPU multiplier, roughly 0.2 to 0.4 tokens per second.** `ricohlm` measured 15.1 s/token (MMC5) to 21.9 s/token (SXROM) over a 70-token run in emulation ([source] [ricohlm harness-and-evals](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md)). The estimated gain is about 3x to 9x ([derived]: 15.08 / 4.76 = 3.2, 21.87 / 2.56 = 8.5), and the multiplier is most of it: the quarter-square row is the same technique `ricohlm` uses, and the PPU multiplier cuts its per-MAC cost by 2.6x on SlowROM ([derived] 570.9 / 220.5).

What would make these wrong: our kernel may not reach the reported primitive costs on 64 to 172-wide matrices; the 5% overhead may be low; attention at long context is not a clean MAC count; real hardware may differ from the emulator. Milestone M1 exists to replace this table with measurements.

### Co-designed ternary model, for context

elya-snes reports 6.88 tokens/s (SlowROM) and 7.85 (FastROM) for its custom ternary model, 102,400 ternary weights, 3 layers and 20 positions of context, in a README that also says it has never run on real hardware ([reported]; its project page quotes slightly different figures, 7.03 and 8.02). That is a different, smaller model; it shows what co-design buys (about 2x per MAC, [reported]) and what it costs (a trained model with a 20-token context). It is outside this project's baseline.

## 8. Bigger checkpoints

Parameter counts below are derived from the file sizes in the [tinyllamas listing](https://huggingface.co/api/models/karpathy/tinyllamas/tree/main?recursive=1) and the llama2.c config table in the [llama2.c README](https://github.com/karpathy/llama2.c#models), assuming the llama2.c float32 format with a 28-byte header.

| Checkpoint | Parameters | int8 weights | int4 weights | Verdict |
| --- | ---: | ---: | ---: | --- |
| `stories260K` | 260,032 | 253 KiB | 127 KiB | baseline |
| `stories15M` (dim 288, 6 layers, vocab 32,000) | 15,204,000 | 14.5 MiB | 7.2 MiB | see below |
| `stories42M` | about 41.8 M | about 40 MiB | about 20 MiB | far beyond any ROM map |
| `stories110M` | about 109.6 M | about 105 MiB | about 52 MiB | far beyond any ROM map |

`stories15M` in detail, all [derived]:

- Matrix weights: 15,187,968, of which 9,216,000 (61%) are the 32,000-entry token embedding that is also the classifier.
- MACs per token at position 50: 15,364,224, about 53 times `stories260K`.
- ROM at int4: 7,593,984 bytes of weights, 99,712 bytes of per-row scales (49,856 rows x 2 B), and the 433,869-byte llama2.c tokenizer, about 8.13 MB in total, against an ExHiROM ceiling of 8,323,072 bytes (8 MiB minus 64 KiB). That leaves about 190 KB for code. The largest commercial ROMs found in the sources above are 6 MB, so it breaks principle 6.
- KV cache: 6 layers x 2 x 288 = 3,456 bytes per position, so 256 positions need 864 KiB, against 128 KiB of WRAM. At most about 33 positions fit in WRAM.
- Speed at position 50, with the same model as section 7: about 135 s/token (FastROM, tuned) to 166 s/token (SlowROM, tuned), plus int4 unpacking cost that is not estimated.
- int4 quality for this checkpoint is unmeasured here. [unverified]

**Conclusion: `stories15M` does not fit the principles** (ROM above the largest commercial map, KV 7x larger than WRAM, minutes per token). The SNES upgrade over the NES that this repo commits to is the same checkpoint with about 3x more context and several times the speed. A bigger *useful* model requires a co-designed one (see [docs/decisions.md](decisions.md), D4). We know of no open llama2.c-format checkpoint between 260K and 15M parameters. [unverified]

## 9. Coprocessor options

| Option | What it is | Fits baseline? | Source |
| --- | --- | --- | --- |
| **SA-1** | a second 65C816 on the cartridge at 10.74 MHz (4 times the S-CPU's 2.68 MHz), 2 KiB on-chip I-RAM, up to 256 KiB shared BW-RAM, its own signed 16 x 16 multiplier with a 40-bit multiply-sum mode; cannot see the SNES's WRAM or PPU registers (so no PPU multiplier); 35 games | No (separate track). Code stays 65816 assembly. | [SA-1, Super Famicom wiki](https://wiki.superfamicom.org/sa-1), [fullsnes](https://problemkaputt.de/fullsnes.htm) (SA-1 sections) |
| **Super FX (GSU)** | a RISC-like processor with 16-bit registers and its own instruction set, 10.7 or 21.4 MHz, 10 games | No. It is not 65816 code. | [SNESdev: Super FX](https://snes.nesdev.org/wiki/Super_FX), [fullsnes](https://problemkaputt.de/fullsnes.htm) (GSU), [cycle times](https://wiki.superfamicom.org/super-fx-cycle-times) |
| DSP-1 and other fixed-firmware chips | fixed-function math | No. [reported] by elya-snes to be slower than the PPU multiplier on bus transfer alone. | [elya-snes](https://github.com/Scottcjn/elya-snes) |

SA-1 multiply-sum timing: 6 SA-1 cycles per operation ([source] fullsnes, SA-1 Arithmetic Maths). The arithmetic unit alone would allow 10.74 MHz / 6 = 1.79 million MAC/s, or 0.16 s per token at position 50, but that ignores operand loads and ROM timing. Assuming 12 to 24 SA-1 cycles per MAC overall gives 0.33 to 0.65 s per token (1.5 to 3 tokens/s) ([estimate] on the stated assumption, not a measurement). SA-1 ROM and BW-RAM access timing and the SA-1 flash cart behavior are [unverified] here; confirm in the SNES Development Manual, Book II, before relying on any SA-1 number.

## 10. Tools and carts (all [source] unless noted)

- Assemblers: **ca65/ld65** support the 65816 ([cc65 ca65 docs](https://cc65.github.io/doc/ca65.html), Zlib license); **asar** assembles 65816, SPC700 and Super FX ([asar](https://github.com/RPGHacker/asar)); **WLA-DX** supports 65816 ([WLA-DX](https://github.com/vhelin/wla-dx)). The [SNESdev tools page](https://snes.nesdev.org/wiki/Tools) says only ca65 currently has full debugging support in Mesen.
- Emulators: **MesenCE** (GPL-3.0, supports SNES) ([MesenCE](https://github.com/nesdev-org/MesenCE)); **ares** and **bsnes** (accuracy-focused, bsnes lineage) ([ares](https://github.com/ares-emulator/ares), [bsnes](https://github.com/bsnes-emu/bsnes)). `sim65` simulates only 6502 and 65C02, so it cannot test 65816 code ([sim65 docs](https://github.com/cc65/cc65/blob/master/doc/sim65.sgml)).
- Flash carts: **FXPAK Pro** advertises ROM sizes up to 128 Mbit (96 Mbit implemented) and supports SA-1 and Super FX ([vendor page](https://krikzz.com/our-products/cartridges/fxpak-pro.html), [sd2snes](https://sd2snes.de/blog/about)). elya-snes reports building for a Kaico Super DSP flash cart ([reported]).
- Whether MesenCE's headless Lua test runner works for SNES ROMs is [unverified]; `ricohlm` uses it for NES.

## 11. Unverified list

1. Real-hardware behavior of every number on this page.
2. The reported per-MAC costs on our own matrix shapes.
3. The 5% non-MAC overhead and the 16 KiB WRAM reserve.
4. SA-1 ROM, BW-RAM and I-RAM access timing, and any SA-1 throughput.
5. Whether MesenCE's test runner, or `ares`, can drive headless SNES parity runs.
6. int4 quality of `stories15M`.
7. That no open checkpoint exists between 260K and 15M parameters in llama2.c format.
8. Whether the largest commercial SNES ROM is 6 MB (only two ExHiROM titles and an S-DD1 ceiling were checked).
9. The PPU multiplier's latch behavior when NMI or HDMA writes interleave (documented by SNESdev, untested here).
