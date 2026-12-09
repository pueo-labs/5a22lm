# SNES optimization playbook

How the 65816 kernels and the cartridge around them should use the stock machine. Every item is a rule for later waves. None of it has been measured on our matrices yet. Tags are the same ones as [research.md](research.md). The bench that replaces the estimates is still Wave 1's open measurement.

Checked again on Dec 8, 2026 against the SNESdev pages for [Timing](https://snes.nesdev.org/wiki/Timing) (revised May 14, 2026) and [Multiplication](https://snes.nesdev.org/wiki/Multiplication) (revised Mar 3, 2026), the W65C816S datasheet, fullsnes, and the elya-snes report. cc65 V2.19 (`555282497c3ecf8b313d87d5973093af19c35bd5`) is the assembler. Its `--version` string says `V2.18 - Git 5552824`, which is what that release publishes.

## 1. Multiply

1. The inner product uses the PPU multiplier. Write the 16-bit signed factor to `$211B` low byte then high byte, write the signed 8-bit factor to `$211C`, and read `$2134-$2135` on the next instruction. There is no wait. [source] SNESdev Multiplication.
2. One int8 times one int8 fits in 16 bits (`127 * 127 = 16129`). Put the activation, sign-extended, on the 16-bit port and the weight on the 8-bit port. The high product byte `$2136` is only the sign. [derived]
3. The row sum still needs a software accumulator. The longest dot product in this checkpoint is bounded by 2,774,188, which fits in a signed 24-bit sum (the limit is 8,388,607). [source] the bound is ricohlm's, restated in [math.md](math.md).
4. The 5A22 unsigned multiplier at `$4202/$4203` stays a bench comparison. It needs up to 8 CPU cycles of wait, and the read instruction's own cycles count toward that wait. It is the wrong default for a signed int8 rule. [source] SNESdev Multiplication.
5. Do not insert padding NOPs after `$211C`. The product is ready immediately. [source] same page: "way too fast for the S-CPU to ever read the result too soon."

## 2. Where each byte lives

6. Run the inner loop from FastROM: header speed bit set, `MEMSEL` (`$420D`) set, code linked in banks `$80` and up. Opcode fetch is then 6 master clocks. [source] SNESdev Timing.
7. Stream weights from that same FastROM. Do not stage a matrix in WRAM. WRAM is 8 master clocks per byte no matter what `MEMSEL` says. [source] SNESdev Timing. ROM size is not the constraint. Operand movement is. [reported] elya-snes, and [math.md](math.md) section 2.
8. Keep the hot vectors (the current activation, the accumulator, the direct page) in the low 8 KiB WRAM mirror at `$0000-$1FFF`. Direct-page and absolute addressing reach them without a long access. The KV cache lives in the rest of `$7E/$7F`, 256 positions planned. [source] memory map. [decision](decisions.md) D6.
9. Set the data bank to the weight bank for the duration of a matrix. One matrix stays inside one 32 KiB LoROM bank, and no weight row crosses a bank edge. [decision](decisions.md) D2.
10. Bulk copies that are not WRAM-to-WRAM use DMA, one byte per 8 master clocks. DMA cannot move WRAM to WRAM. Use `MVN` for those, and keep them off the token path. [source] fullsnes. A 32 KiB DMA is about 12 ms. [derived] [research.md](research.md) section 2.4.

## 3. The inner loop

11. In the MAC loop the accumulator is 16-bit and the index registers are 8-bit. A 16-bit index adds a cycle to indexed addressing. [source] W65C816S datasheet, the "add 1 when X=0" note on the cycle table. [reported] elya-snes measured the same choice.
12. Unroll only as far as a measurement says to. The multiply itself is no longer the cost. Moving the two operands is. [reported] elya-snes: int8 did not beat their ternary kernel, because of the loads.
13. Skip a zero weight only when a measured branch is cheaper than the load. Do not assume this checkpoint is sparse.
14. No self-modifying stub in the baseline. ROM cannot be written. A stub copied to WRAM runs at 8 master clocks, slower than FastROM indexed code, unless a later measurement says otherwise. This is the opposite of ricohlm's RAM matvec stub.
15. ca65 is invoked with `.p816` and `.smart`, so `REP` and `SEP` change the operand width the assembler emits. A wrong width is a silent 65816 bug. The blank ROM already uses this.

## 4. Interrupts, Mode 7, and the screen

16. Reset enters emulation mode. The first three instructions are `SEI`, `CLC`, `XCE`, then a `SEP` or `REP` that makes the register widths known. `rom-check` rejects an image whose reset vector does not start that way.
17. NMI and HDMA must not write `$210D-$2114` or `$211B-$2120` between the two `$211B` writes. Those addresses share the Mode 7 latch. [source] SNESdev Multiplication. The NMI handler may read the automatic joypad registers at `$4218` and set a cancel flag. The main loop finishes the current operand pair, then honors the flag. HDMA is off during inference.
18. Mode 7 screens (the orbital map, the painter, the pond) are drawn only while the multiplier is idle. [decision](decisions.md) D3.
19. Joypad serial registers are 12-clock accesses. Use the automatic read. Do not bit-bang `$4016`. [source] SNESdev Timing.
20. Time a kernel by latching the PPU H/V counters (`$2137`, then `$213C/$213D`) and measuring the frame, not by trusting an emulator cycle counter. [source] SNESdev. [reported] elya-snes used this method.

## 5. Audio and the SPC700

21. The MAC loop does not touch the APU. A driver is uploaded once. Later tokens poke the four communication ports `$2140-$2143`. Sampled speech replaces ricohlm's 2A03 formant synth, and only on the cartridges that speak. Whether the sample data fits the spare ROM is checked when that cartridge is built, not assumed.

## 6. What we will not do in the baseline

22. Weights encoded as immediate operands (`LDA #weight` then `STA $211C`) are faster in the elya-snes report, and the expanded form is about 1.3 MB, which fits a LoROM. [estimate] [prior-art.md](prior-art.md). It is generated code. The language rule is hand-written assembly plus data tables, so this stays an experiment until a principles change.
23. The SA-1's 16x16 multiply-accumulate is a separate ROM after the stock cartridge has a real-hardware receipt. It cannot see WRAM or the PPU multiplier. Super FX is out of scope because it is not 65816. [decision](decisions.md) D5.
24. No bigger checkpoint. The super upgrade is context, DMA, layers, and audio around `stories260K`. [decision](decisions.md) D4 and D10.

## 7. How a kernel change is accepted

A kernel change lands only with all of these:

- T0 still matches the integer reference on the edge vectors (zeros, all 127, all -127, one nonzero) and on random vectors.
- The NMI-between-operand-writes test still passes.
- `docs/math.md` gains the new cycle count, tagged `[measured]`, with the emulator or the counter method named.
- The parity tier is printed next to any seconds-per-token figure.
