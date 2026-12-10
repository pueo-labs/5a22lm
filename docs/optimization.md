# SNES optimization playbook

How the 65816 kernels and the cartridge around them should use the stock machine. Every item is a rule for later waves. The per-form bus clocks below have not been measured on our matrices. Tags are the same ones as [research.md](research.md). The current ROM latches each row. The spans both cores agreed on are in [65816-optimization.md](65816-optimization.md) section 9. They are not divided by the width, and they do not replace the per-form bus clocks below. A second image forces bank $80 at reset. That section records it separately. It is one start phase. A span that includes all of scanline 240 is named and not corrected. The field is not in the latch. A separate image stores the field byte beside each latch and does not correct the spans. That section records it. Two counted spins delay the first latch on the slow path. Each spin is one start phase. That section records them separately.

Checked again on Dec 9, 2026 against the SNESdev pages for [Timing](https://snes.nesdev.org/wiki/Timing) (last edited May 14, 2026), [Multiplication](https://snes.nesdev.org/wiki/Multiplication) (current revision 3 September 2025), [Init code](https://snes.nesdev.org/wiki/Init_code) (last edited 17 February 2024), and [PPU registers](https://snes.nesdev.org/wiki/PPU_registers) (oldid 1507), the W65C816S datasheet, fullsnes, and the elya-snes report. An earlier note dated the Multiplication page Mar 3, 2026. That date was wrong. Nothing on the live pages changes the clocks or the multiply rules below. cc65 V2.19 (`555282497c3ecf8b313d87d5973093af19c35bd5`) is the assembler. Its `--version` string says `V2.18 - Git 5552824`, which is what that release publishes.

## 1. Multiply

1. The inner product uses the PPU multiplier. The product is ready on the next instruction. There is no wait. [source] SNESdev Multiplication. Three forms are exact for int8. None has been measured on a console, and none is the baseline until issues #28 and #29 decide the layout and the direct page. Bus clocks below are the host bus model in [65816-optimization.md](65816-optimization.md) section 3, not a seconds-per-token figure. `mac-check` matches all three to the integer dot product: the host latch model on 4,800 random rows, and an assembled bench of ten rows (widths 64 and 172, including the edge vectors) on the small Rust 65816 core. The width-172 zero-latch row is a counted loop in that 32 KiB bank.
   - Textbook. Sign-extend the activation onto `$211B` (low byte, then high byte `0` or `$FF`), write the weight to `$211C`, and read the product at `$2134`. The third-party textbook figure is 333.8 master clocks per MAC on SlowROM. [reported] elya-snes.
   - Zero-latch (Design A). Weights are 16-bit words `(junk, W)` and activations are `(x, 0)`. A 16-bit store to `$211A` writes junk and then `W`, so `M7A = W * 256 + old`. A 16-bit store to `$211C` writes `x` and then `0`, and that `0` leaves `old = 0`. The 16-bit read at `$2135` is `W * x`. About 160 bus clocks per MAC on FastROM and 196 on SlowROM. The weights double. [derived]
   - Latch-chain (Design B). Plain bytes. One write of `W` to `$211B` leaves the previous activation in the low half of `M7A`. The error `E` depends only on the activation vector, and an all-zero weight row produces `E`. The dot product is the raw row sum minus `E`. Prime `old` with `x[n-1]` before every row, including the first. About 134 bus clocks per MAC on FastROM and 166 on SlowROM. No other write to the shared latch may happen anywhere in the matrix (rule 17). [derived]
2. One int8 times one int8 fits in 16 bits (`127 * 127 = 16129`). The textbook form puts the activation, sign-extended, on the 16-bit port and the weight on the 8-bit port, and the high product byte `$2136` is only the sign of that one product. Zero-latch and latch-chain keep the same 16-bit product width: zero-latch reads it at `$2135`, and latch-chain reads `$2135` because the low byte holds the latched error. A long dot product still needs the software accumulator in rule 3. [derived]
3. The row sum still needs a software accumulator. The longest dot product in this checkpoint is bounded by 2,774,188, which fits in a signed 24-bit sum (the limit is 8,388,607). [source] the bound is ricohlm's, restated in [math.md](math.md).
4. The 5A22 unsigned multiplier at `$4202/$4203` stays a bench comparison. It needs up to 8 CPU cycles of wait, and the read instruction's own cycles count toward that wait. It is the wrong default for a signed int8 rule. [source] SNESdev Multiplication.
5. Do not insert padding NOPs after `$211C`. The product is ready immediately. [source] same page: "way too fast for the S-CPU to ever read the result too soon."

## 2. Where each byte lives

The cartridge these rules describe is [architecture.md](architecture.md) section 6. Rules 8 and 9 stay as written until issues #28 and #29.

6. Run the inner loop from FastROM: header speed bit set, `MEMSEL` (`$420D`) set, code linked in banks `$80` and up. Opcode fetch is then 6 master clocks. [source] SNESdev Timing.
7. Stream weights from that same FastROM. Do not stage a matrix in WRAM. WRAM is 8 master clocks per byte no matter what `MEMSEL` says. [source] SNESdev Timing. ROM size is not the constraint. Operand movement is. [reported] elya-snes, and [math.md](math.md) section 2.
8. Keep the hot vectors (the current activation, the accumulator, the direct page) in the low 8 KiB WRAM mirror at `$0000-$1FFF`. Direct-page and absolute addressing reach them without a long access. The KV cache lives in the rest of `$7E/$7F`, 256 positions planned. [source] memory map. [decision](decisions.md) D6.
9. Set the data bank to the weight bank for the duration of a matrix. One matrix stays inside one 32 KiB LoROM bank, and no weight row crosses a bank edge. [decision](decisions.md) D2.
10. Bulk copies that are not WRAM-to-WRAM use DMA, one byte per 8 master clocks. DMA cannot move WRAM to WRAM. Use `MVN` for those, and keep them off the token path. [source] fullsnes. A 32 KiB DMA is about 12 ms. [derived] [research.md](research.md) section 2.4.

## 3. The inner loop

11. In the MAC loop the accumulator is 16-bit and the index registers are 8-bit. A 16-bit index adds one cycle to `abs,X`, `abs,Y`, and `(dp),Y` reads when the index registers are 16-bit (the X flag is 0) or the access crosses a page, and it adds that cycle to every indexed write. It does not add the cycle to `dp,X`. [source] W65C816S datasheet, note 4 on the cycle table. [reported] elya-snes measured the same A=16, X=8 choice.
12. Unroll only as far as a measurement says to. The multiply itself is no longer the cost. Moving the two operands is. [reported] elya-snes: int8 did not beat their ternary kernel, because of the loads.
13. Skip a zero weight only when a measured branch is cheaper than the load. Do not assume this checkpoint is sparse.
14. No self-modifying stub in the baseline. ROM cannot be written. A stub copied to WRAM runs at 8 master clocks, slower than FastROM indexed code, unless a later measurement says otherwise. This is the opposite of ricohlm's RAM matvec stub.
15. ca65 is invoked with `.p816` and `.smart`, so `REP` and `SEP` change the operand width the assembler emits. A wrong width is a silent 65816 bug. The blank ROM already uses this.

## 4. Interrupts, Mode 7, and the screen

16. Reset enters emulation mode. The first three instructions are `SEI`, `CLC`, `XCE`. `rom-check` rejects an image whose reset vector does not start that way, and one whose fourth byte is not `CLD`. The cartridge images then execute `REP #$30` so the index is 16 bits for `LDX #$01FF` / `TXS`. A host arithmetic fixture may `REP #$20` instead, and `rom-check` does not reject that byte. A set index flag forces the high byte of X to 0, so an 8-bit `TXS` would leave the stack in page 0. [source] W65C816S datasheet, index register select. `$01FF` is the stack emulation mode already has, and it sits above direct page. Direct page is 0 and the data bank is the program bank before any I/O write. `NMITIMEN` and `HDMAEN` are cleared before other I/O. The blank ROM then writes the init-page register list, including vertical scroll `$FF`, `$FF` so the displayed offset is 0. A Work-RAM wipe by DMA waits for the DMA wave. [source] SNESdev Init code. A hardware reset already clears the decimal flag. The ROM does not rely on that. The host core's `ADC` and `SBC` stay binary.
17. The shared Mode 7 `old` latch is `$210D-$210E` and `$211B-$2120`. `$210F-$2114` uses a separate BG latch. [source] fullsnes, "M7xx - Write-twice mechanism for Mode 7". The older range `$210D-$2114` together with `$211B-$2120` is broader than the hardware and stays the safe default: NMI and HDMA do not write it during inference. A latch-chain kernel is stricter. No write to the shared range may happen anywhere in the matrix, not only between the two `$211B` writes. The NMI handler may read the automatic joypad registers at `$4218` and set a cancel flag. The main loop finishes the current operand pair, then honors the flag. HDMA is off during inference.
18. Mode 7 screens (the orbital map, the painter, the pond) are drawn only while the multiplier is idle. [decision](decisions.md) D3.
19. Joypad serial registers are 12-clock accesses. Use the automatic read. Do not bit-bang `$4016`. [source] SNESdev Timing.
20. Time a kernel by latching the PPU H/V counters (`$2137`, then `$213C/$213D`) and measuring the frame, not by trusting an emulator cycle counter. [source] SNESdev. [reported] elya-snes used this method. The assembled bench's latch span is in [65816-optimization.md](65816-optimization.md) section 9. It is one run of all three forms. It is not a per-MAC figure and not a console measurement.

## 5. Audio and the SPC700

21. The MAC loop does not touch the APU. A driver is uploaded once. Later tokens poke the four communication ports `$2140-$2143`. Sampled speech replaces ricohlm's 2A03 formant synth, and only on the cartridges that speak. Whether the sample data fits the spare ROM is checked when that cartridge is built, not assumed.

## 6. What we will not do in the baseline

22. Weights encoded as immediate operands (`LDA #weight` then `STA $211C`) are faster in the elya-snes report, and the expanded form is about 1.3 MB, which fits a LoROM. [estimate] [prior-art.md](prior-art.md). It is generated code. The language rule is hand-written assembly plus data tables, so this stays an experiment until a principles change.
23. The SA-1's 16x16 multiply-accumulate is a separate ROM after the stock cartridge has a reproducible emulator baseline. It cannot see WRAM or the PPU multiplier. Super FX is out of scope because it is not 65816. [decision](decisions.md) D5.
24. No bigger checkpoint. The super upgrade is context, DMA, layers, and audio around `stories260K`. [decision](decisions.md) D4 and D10.

## 7. How a kernel change is accepted

A kernel change lands only with all of these:

- T0 still matches the integer reference on the edge vectors (zeros, all 127, all -127, one nonzero) and on random vectors, for every multiply form the cartridge builds.
- The NMI test matches rule 17. A handler that only reads `$4218` and sets a cancel flag preserves the dot product on every form. A handler that writes the shared latch between the two `$211B` writes, or anywhere inside a latch-chain matrix, does not. `mac-check` runs both.
- `docs/math.md` gains the new cycle count, tagged `[measured]`, with the emulator or the counter method named.
- The parity tier is printed next to any seconds-per-token figure.
