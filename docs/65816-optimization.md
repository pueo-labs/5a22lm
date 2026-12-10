# 65816 optimization research

Deep research for the hot loops of `stories260K` int8 on the stock 5A22: matrix-vector products, attention dot products, softmax, RMSNorm, argmax and sampling. It extends the rule list in [optimization.md](optimization.md) with cycle math and a ranking. It changes no rule by itself. Anything here that should become a rule goes through [decisions.md](decisions.md) first.

**Status: research, Dec 9, 2026. The per-MAC cycle math below is not measured on a console.** A re-read of the SNESdev Timing page (last edited May 14, 2026) and Multiplication page (current revision 3 September 2025) does not change the bus model or the three multiply forms. `mac-check` matches the three forms to the integer dot product on synthetic rows. That match is parity, not a clock measurement. Section 9 records one H/V latch span for the whole assembled bench. That span is not a per-MAC figure and it does not replace the tables below. Tags are the ones in [research.md](research.md): [source] is a primary or expert document, [derived] is arithmetic or a host simulation of a documented rule, [reported] is a third party's number, [estimate] is a model, [unverified] means no source confirmed it. Seconds-per-token figures use the formula in [math.md](math.md) section 4 and are all [estimate].

Sources used throughout, with short names:

- **WDC**: [W65C816S datasheet](https://www.westerndesigncenter.com/wdc/documentation/w65c816s.pdf), March 13, 2024 revision, the opcode cycle table and its notes 1 to 17.
- **SNESdev Timing** and **SNESdev Multiplication**: [snes.nesdev.org/wiki/Timing](https://snes.nesdev.org/wiki/Timing), [snes.nesdev.org/wiki/Multiplication](https://snes.nesdev.org/wiki/Multiplication).
- **fullsnes**: [problemkaputt.de/fullsnes.htm](https://problemkaputt.de/fullsnes.htm) (text version `fullsnes.txt`), sections "SNES Memory Control", "SNES Maths Multiply/Divide", "M7xx - Write-twice mechanism for Mode 7", "SNES Timings", "SNES DMA Transfers", "SNES Cart SA-1".
- **elya-snes**: [github.com/Scottcjn/elya-snes](https://github.com/Scottcjn/elya-snes) README, measured in the `ares` emulator by its author.
- **ricohlm**: [`docs/math.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md) section 3, [`src/kernels/`](https://github.com/pueo-labs/ricohlm/tree/main/src/kernels), [`docs/harness-and-evals.md`](https://github.com/pueo-labs/ricohlm/blob/main/docs/harness-and-evals.md).
- **ca65**: [ca65 Users Guide](https://cc65.github.io/doc/ca65.html).

## 1. The bus model every number below uses

One CPU cycle costs 6, 8 or 12 master clocks depending on what it touches ([source] SNESdev Timing; fullsnes "SNES Memory Control"):

| Cycle touches | Master clocks |
| --- | ---: |
| ROM at `$80:8000` and up with `MEMSEL` (`$420D`) bit 0 set (FastROM) | 6 |
| ROM otherwise (SlowROM, and all of banks `$00-$7F`) | 8 |
| WRAM, any bank, any `MEMSEL` | 8 |
| Most I/O, including `$21xx` PPU ports and `$42xx` CPU ports | 6 |
| Internal cycles (no bus access) | 6 |
| `$4016/$4017` joypad serial ports | 12 |

The CPU also stops for 40 of every 1,364 master clocks for DRAM refresh, about 2.9% ([source] SNESdev Timing), and for every DMA and HDMA byte ([source] fullsnes "CPU Clock Notes"). Rendering a picture does not stop the CPU. elya-snes measured the same PPU-multiplier MAC at 220.5 clocks with the screen on in BG mode 1 and in forced blank ([reported]).

A cycle count is therefore not enough. Each kernel below is counted byte by byte: every opcode and operand fetch is a ROM cycle, every data access is charged at its own region, and internal cycles are 6. That is the method elya-snes reports agreeing with its emulator to within 0.06% ([reported]). Our counts are bus-only. To compare them with elya-snes wall figures, multiply by 1364 / 1324 = 1.030 for refresh.

### 1.1 What the width flags and direct page cost

From the WDC opcode table notes ([source] WDC, notes 1, 2, 4 and 8):

- **16-bit data (M=0 or X=0) adds 1 cycle** to every instruction that moves data through that register, and 1 byte to immediates.
- **`REP` and `SEP` are 3 cycles** each (one opcode, one operand, one internal). A width flip and flop inside a loop is 6 cycles, 36 master clocks.
- **The direct-page penalty is 1 cycle whenever the low byte of D (DL) is not zero.** It applies to every direct-page mode. A page-aligned D costs nothing.
- **Indexed absolute and `(dp),Y` reads add 1 cycle when X=0** (16-bit index), or when the index crosses a page, or on any write (note 4). With 8-bit index registers, `abs,X` and `abs,Y` reads cost the same as plain `abs` unless a page is crossed. `dp,X` has no such cycle. elya-snes measured this as a 20% cut from narrowing the index registers on a gather kernel ([reported]).
- **A and the index registers have separate width flags.** The best inner loops below run M=0 (16-bit A) and X=1 (8-bit X and Y) for a whole matrix, with zero width changes inside it ([derived] from the notes above; [reported] elya-snes reached the same split).
- **`XBA` is 3 cycles.** **Taken branches add 1 cycle.** In native mode a taken branch across a page adds nothing (note 6 applies only to emulation mode).

## 2. The multiplier facts that decide the kernel

1. **PPU multiplier.** `$211B` (M7A) is a signed 16-bit factor written as two bytes, `$211C` (M7B) is a signed 8-bit factor, and `$2134-$2136` holds the signed 24-bit product. **Writing either M7A or M7B recomputes the product, and it is readable on the very next access** ([source] SNESdev Multiplication; fullsnes: "the PPU maths start on any M7A/M7B write"). fullsnes notes it also works with D = `$2100`, reading `$2134` as direct-page `$34`.
2. **The write-twice latch.** Each write of a byte `new` to `$211B` does `M7A = new * 256 + old; old = new`, and **a write to `$211C` also sets `old`** ([source] fullsnes "M7xx - Write-twice mechanism", "211Ch: also affects M7_old"). `old` is shared by `$210D-$210E` and `$211B-$2120` only. `$210F-$2114` use a different latch ([source] fullsnes, same section).
3. **Mode 7 conflict.** In BG mode 7 the multiplier is only usable in vblank or forced blank. In modes 0 to 6 it is free at all times ([source] fullsnes "M7A/M7B Port Notes"; SNESdev Multiplication).
4. **5A22 multiplier.** `$4202 x $4203` unsigned 8 x 8 to `$4216-$4217`, started by the `$4203` write, ready 8 CPU cycles later regardless of clock speed. The read instruction's own fetch cycles count toward the wait (3 for `abs`, 4 for `long`). If the top N bits of `$4202` are zero the result is ready N cycles earlier. Writing `$4203` again before it finishes corrupts the result ([source] SNESdev Multiplication; fullsnes "SNES Maths Multiply/Divide").
5. **A 16-bit store writes the low byte first, at the lower address.** `STA abs` with M=0 drives `DBR,AA` with the data low byte and then `DBR,AA+1` with the data high byte ([source] WDC table entry 1a). So a 16-bit store to `$211A` writes `$211A` then `$211B`, and one to `$211C` writes `$211C` then `$211D`.

elya-snes's headline finding frames everything else: **"The multiply was never the variable."** With the PPU unit, all of its 214-clock MAC is data movement ([reported] elya-snes). Every technique below is about moving fewer bytes, through cheaper regions, with fewer fetched instruction bytes.

## 3. The matvec kernel: two exact designs

The repo's current estimate uses elya-snes's tuned PPU figure, 179.2 clocks per MAC FastROM and 220.5 SlowROM ([math.md](math.md) section 4). Both designs below are exact int8 dot products, bit for bit, with no change to the quantization rule.

### 3.1 Shared setup

- **Direct page at `$2100`.** Every multiplier port becomes a 2-byte direct-page instruction instead of a 3-byte absolute one, which saves one fetched byte (6 or 8 clocks) per port access. DL is `$00`, so there is no penalty ([derived] WDC note 2; fullsnes confirms direct-page access to `$21xx` works).
- **Data bank = the weight bank, in `$80-$BF`.** Those banks map FastROM at `$8000-$FFFF`, the I/O ports at `$2000-$5FFF`, and the low 8 KiB WRAM mirror at `$0000-$1FFF` ([source] fullsnes memory map). One DBR value reaches weights, ports and the activation vector with plain `abs` addressing. Banks `$C0-$FF` have no I/O window and are unsuitable.
- **A=16, X=8 for the whole matrix**, set once with `REP #$20` / `SEP #$10`.
- **Activations `x_q[0..n-1]` live at a fixed address in `$0000-$1FFF`.**
- **24-bit row sum: 16 bits in A plus a high byte fixed up on signed overflow.** Each summand fits in signed 16 bits, so after `CLC` / `ADC` the V flag says the 16-bit sum wrapped. A `BVS` to an out-of-line fix-up (increment the high byte if the wrapped result is negative, decrement it if positive, then branch back) keeps the full sum exact. Not taken, `BVS` is 2 cycles. An earlier host script reported 1.8% of MACs on random int8 data. On this repository's `Acc24`, the all-127 row of length 64 takes the fix-up 16 times out of 64, which is 25%. `5a22lm-cli fixup` counts the same accumulator on `stories260K`. Weight matrices, query-key dots excluded: 551,624 of 96,470,016 true-product MACs (0.571%) and 553,401 latch-chain MACs (0.573%). Counting the length-8 query-key dots as well, those dots add 4,690,560 MACs and zero fix-ups, and the rates become 0.545% and 0.547%. The corpus is the five receipt prompts at 48 greedy steps plus one 132-token held-out paragraph, SHA-256 `bfbc53f9172b400962fad9df520940fff1102cc11776799b628c3dfe1c2d0516`. No matrix kind is over 10%. `wk` is the hottest kind at 1.577%. One `w1` row reaches 20 of 64 (31.25%), so the fix-up path stays required. The latch-chain partial and the true product disagree by a few thousand fix-ups in 96 million, so the rate does not choose between those forms. This is a host count on the integer reference, not a console measurement and not an emulator clock ([measured] host). This replaces ricohlm's biased-unsigned `bcc / inc` ([source] ricohlm math.md 3.1), because the signed product needs no bias.

Percents below are truncated, the same way `fixup` prints them.

| Kind | MACs | True-product fix-ups | Latch-chain fix-ups |
| --- | ---: | ---: | ---: |
| wq | 7,618,560 | 73,259 (0.961%) | 72,997 (0.958%) |
| wk | 3,809,280 | 60,089 (1.577%) | 60,127 (1.578%) |
| wv | 3,809,280 | 4,690 (0.123%) | 4,823 (0.126%) |
| wo | 7,618,560 | 36,889 (0.484%) | 36,948 (0.484%) |
| w1 | 20,474,880 | 148,074 (0.723%) | 148,224 (0.723%) |
| w3 | 20,474,880 | 142,331 (0.695%) | 142,581 (0.696%) |
| w2 | 20,474,880 | 5,771 (0.028%) | 5,769 (0.028%) |
| classifier | 12,189,696 | 80,521 (0.660%) | 81,932 (0.672%) |
| qk | 4,690,560 | 0 | 0 |

### 3.2 Design A: zero-latch, 16-bit operands

Weights stored as 16-bit words `(junk, W)` in ROM, activations as words `(x, 0)` in WRAM, X=0:

```
    ldx a:W_ROW+2*j    ; (lo = any, hi = W[i][j])
    stx z:$1A          ; $211A <- junk (M7SEL, harmless outside Mode 7), $211B <- W: M7A = W*256 + old
    ldy a:XW+2*j       ; (lo = x[j], hi = 0)
    sty z:$1C          ; $211C <- x[j] (product ready), $211D <- 0, so old = 0 for the next MAC
    clc
    adc z:$35          ; 16-bit read of $2135-$2136 = (256*W*x) / 256 = W*x exactly
    bvs fix_j
```

Because the previous `$211D` write left `old = 0`, `M7A = 256 * W` exactly and the middle and high product bytes are `W * x` ([derived] from section 2, items 2 and 5). Cost per MAC, FastROM: `ldx` 3 fetches + 2 ROM bytes = 30, `stx` 2 + 2 I/O = 24, `ldy` 3 fetches + 2 WRAM = 34, `sty` 24, `clc` 12, `adc` 2 fetches + 2 I/O = 24, `bvs` 12: **160 bus clocks**. SlowROM: **196**. ROM cost: the weights double to 518,656 bytes ([derived] 2 x 259,328). The 16-bit index penalty is irrelevant here because the operands are absolute; see section 3.4.

### 3.3 Design B: latch chain, 8-bit operands (fastest found)

Weights as plain bytes, activations as plain bytes, X=1:

```
.a16
.i8
    ldx a:W_ROW+j      ; W[i][j], DBR = this row's bank
    stx z:$1B          ; M7A = W*256 + u(x[j-1])   (old was left by the previous STY)
    ldy a:XQ+j         ; x[j]
    sty z:$1C          ; product P = (256*W + u(x[j-1])) * x[j]; old = x[j]
    clc
    adc z:$35          ; A += floor(P / 256) = W*x[j] + floor(u(x[j-1]) * x[j] / 256)
    bvs fix_j
```

**The trick.** A single write to `$211B` leaves the previous byte in M7A's low half. Here that byte is always `x[j-1]`, because the only latch writes are this loop's own. The error term `floor(u(x[j-1]) * x[j] / 256)` depends **only on the activation vector, never on the weights**, so it is the same for every row. Call its sum over a row `E`. Running the same row code once on an all-zero weight row yields exactly `E`. Each row's true dot product is its sum minus `E`. Prime the latch before the first row with `sty z:$1C` of `x[n-1]`, so every row, including the first, starts from the same `old` ([derived]).

A host simulation of the documented latch rule matched the plain integer dot product on 4,800 rows (lengths 64 and 172, random, all 127, all -127 with random signs, one nonzero) with zero mismatches ([derived] simulation, not hardware; section 9).

Cost per MAC, FastROM: `ldx` 4 fetch-or-ROM cycles = 24, `stx` 2 fetches + 1 I/O = 18, `ldy` 3 fetches + 1 WRAM = 26, `sty` 18, `clc` 12, `adc` 2 fetches + 2 I/O = 24, `bvs` 12: **134 bus clocks, 15 code bytes**. SlowROM: **166**. ca65 V2.19 assembles this sequence to 15 bytes (`AE ll hh 86 1B AC ll hh 84 1C 18 65 35 70 rr`) ([derived] assembled on the host).

Extra costs: refresh x1.030, about 3 clocks per MAC of per-row overhead (save the sum, switch DBR, call and return) on 64-wide rows, and one zero row per distinct input vector (21 per token, about 0.6% of MACs) are still [estimate]. The fix-up piece inside the total below is the old allowance of about 2 clocks per MAC, from the 1.8% random rate times about 111 clocks for a taken `BVS`. At the measured weight-matrix latch-chain count, 553,401 of 96,470,016, that same taken cost is 0.637 clocks per MAC ([derived] `2 * 553401 / 96470016 / 0.018`, truncated to three decimals). The published total stays **143 wall clocks per MAC FastROM, 176 SlowROM**, because replacing 2 with 0.637 moves it by about 1.4 clocks and does not choose a kernel. Those totals are still set against the 179.2 and 220.5 the repo assumes.

Parity risk: the result is only exact if nothing else writes `$210D-$210E` or `$211B-$2120` during the whole matrix, not only between two `$211B` writes. That makes the NMI rule stricter (section 6).

### 3.4 Layout that makes absolute operands possible

Both designs use X and Y as data registers, so no index register is left for the weight pointer. The weight row is reached by **DBR plus a fixed absolute address**: rows that share a code path sit at the same address in different banks.

- **Bank-sliced layout.** Row `r` of a matrix goes to bank `$80 + (r mod 64)` at address `base + (r div 64) * n`. The 64 rows of one slot run the same unrolled code, one per DBR value. Changing DBR between rows is `ldx #bank`, `phx`, `plb`, 9 cycles ([source] WDC cycle counts), which is negligible per row.
- **ROM cost.** 64 banks of 32 KiB is a 2 MiB LoROM ([derived]). That is a common commercial size and below the 6 MB maximum in [research.md](research.md) section 2.2. The 3,192 rows of width 64 need about 50 slots, and the 320 rows of width 172 need 5. At 15 code bytes per MAC plus an out-of-line fix-up of about 10 bytes, that is about 50 x 1.6 KiB + 5 x 4.2 KiB = about 101 KiB of unrolled code ([estimate]). ROM is not the constraint ([source] optimization.md rule 7).
- **Readability.** The unrolled code is one `.repeat` block per row width, a ca65 directive in hand-written source ([source] ca65 `.REPEAT`). The weights stay a data table. This is not rule 22's weights-as-immediates, which put the weights in the instruction stream.
- **Loop alternative.** Without the layout, a counted loop needs an index register, which forces Design A's 16-bit index or a width flip. The loop then pays about 2 cycles per MAC for `dex` / `bne` at 2x unroll, plus the index cost: about 12 more clocks per MAC ([estimate]).

### 3.5 Attention dot products

`q . k_t` and `sum_t a_t v_t` read the KV cache in WRAM banks `$7E-$7F`, which have no I/O window, and at runtime addresses, so neither the bank-sliced layout nor Design B applies directly. With D at `$2100` the ports stay reachable from any DBR. Storing K and V as `(junk, value)` words lets Design A's zero-latch store pair work with a 16-bit index. That is about 170 to 180 clocks per MAC ([estimate]). At position 50 attention is 32,640 of 291,968 MACs (11%). At position 255 it is 163,840 of 423,168 (39%), so the attention kernel matters more as the story grows ([derived] from [math.md](math.md) section 1 shapes).

The `t0` attention bench runs one head on the Rust 65816 core and does not choose that word layout. The length-8 query-key dot is the textbook PPU form: sign-extend q onto `$211B`, write k to `$211C`, and add the low 16 bits at `$2134`. Direct page is `$2100` only inside that loop. Positions 1, 50, and 255 are 2, 51, and 256 keys. Packed int8 KV is 340 bytes per position, so the 112 KiB budget holds 337 positions and the 256 cap fits. Word-sized K and V are 660 bytes per position and hold 173, which is under 256, so they are not chosen. The bench prints that run's host bus-model total. It is not a clocks-per-MAC figure. The 170 to 180 clock word figure stays an estimate. Latch-chain's 134 and 166 clock figures do not apply directly, because WRAM has no I/O window. This bench does not choose the packed-ROM multiply form.

## 4. Memory placement

- **FastROM** needs three things: header byte `$FFD5` bit 4 set, `MEMSEL` bit 0 set, and code and weights linked at `$80:8000` and up ([source] fullsnes "420Dh - MEMSEL"). It needs 120 ns ROM, against 200 ns for SlowROM ([source] fullsnes). For Design B it cuts the bus count from 166 to 134 (19%) ([derived]). elya-snes measured only 14% on its engine "because the engine's operands live in WRAM and WRAM is 8 master clocks whatever MEMSEL says" ([reported]). Design B reads one WRAM byte per MAC, so it keeps most of the gain.
- **Hot code in FastROM, never copied to WRAM.** A WRAM copy of Design B fetches its 15 code bytes at 8 clocks instead of 6, adding 30 clocks per MAC ([derived]). Self-modifying code (ricohlm's RAM stub, which wins on the NES because its RAM is as fast as anything else) loses here. This confirms [optimization.md](optimization.md) rule 14.
- **Tables** (exp, rsqrt, SiLU, RoPE) belong in FastROM too: a table byte read from ROM is 6 clocks, against 8 from WRAM.
- **SRAM** at `$70:0000` is SlowROM-region timing, 8 clocks, so nothing hot goes there ([source] fullsnes speed areas: only banks `$80-$FF` follow `MEMSEL`).

## 5. Other techniques, with their cycle math

| Technique | Cycle math | Verdict |
| --- | --- | --- |
| Quarter-square tables (ricohlm's NES kernel) | 570.9 SlowROM, 467.6 FastROM ([reported] elya-snes) | Out. The PPU multiplier is signed and has no wait. |
| 5A22 `$4202/$4203` alone | 8-cycle wait; unsigned, so needs ricohlm's bias and row-sum correction; 317.3 / 261.8 ([reported]) | Out as the main path. |
| Both multipliers interleaved | Hiding the 8-cycle wait does not remove the operand loads, stores and accumulate, which are the cost (section 2) | No gain expected ([estimate]). Not worth the complexity. |
| Two weights packed into one M7A | 16-bit factor x int8 gives overlapping partial products; not separable exactly | Out on parity. |
| Pre-packed `(x, W)` words, one 16-bit store per MAC | 136.0 FastROM lower bound, but building the pairs at runtime costs more than it saves ([reported] elya-snes footnote 2) | Out. |
| Weights as immediates (`ldx #W`) | Saves 12 clocks per MAC on Design B (2-byte `ldx #` instead of 3-byte `ldx abs` plus a ROM byte) ([derived]) | Out under the language rule ([optimization.md](optimization.md) rule 22). |
| Zero-activation skip | ricohlm measured 3.3% exact zeros ([source] ricohlm harness-and-evals). A per-MAC `beq` costs more than 3.3% of 134 clocks. | Out for row-major kernels. |
| Classifier skip during prompt prefill | ricohlm skips the 512 x 64 classifier for prompt tokens with bit-identical KV state ([source] ricohlm math.md section 3.3). That is 32,768 MACs, 11.2% of a position-50 token. | **In on the host reference.** `prefill` skips final RMSNorm and the classifier except on the last prompt token. KV CRC and 8 greedy token ids match. |
| `MVN` / `MVP` | 7 cycles per byte (WDC table): 3 fetches + read + write + 2 internal, about 46 clocks per byte for WRAM to WRAM from FastROM code ([derived]) | Only for WRAM to WRAM, which DMA cannot do ([source] fullsnes). |
| General DMA | 8 clocks per byte plus channel setup; stops the CPU ([source] fullsnes) | For VRAM, CGRAM, OAM and SRAM copies, between tokens. |
| HDMA | Runs every scanline, even in forced blank ([source] fullsnes), and steals cycles mid-line. elya-snes measured an HDMA sky at 2.33% of the model's time ([reported]). | Off during inference, as rule 17 says. Writes to `$210D-$210E` or `$211B-$2120` would also break Design B. |
| `JMP (abs,X)` / `JSR (abs,X)` dispatch | 6 and 8 cycles ([source] WDC table) | Fine for picking a slot routine once per row. Never per MAC. |
| `PHB` / `PLB` | 3 and 4 cycles ([source] WDC table) | Fine per row, as in section 3.4. |
| Stack as a pointer (`PLA`/`PLX` walking a vector) | Fast reads, but any NMI pushes over the data | Out while NMI is enabled. |

## 6. Interrupts and the screen during compute

- **NMI cost is the second-largest lever after the kernel.** elya-snes measured 61,302 clocks per frame inside its NMI handler with its game layer running, 17.2% of the frame ([reported]). ricohlm budgets at most 2,200 CPU cycles per frame for its NMI, about 7.4% ([source] ricohlm math.md). An NMI that only acknowledges `$4210`, reads the auto-joypad result at `$4218` and sets a flag costs about 50 to 100 cycles, under 0.2% of a 357,368-clock frame ([estimate]).
- **Auto-joypad** runs in hardware for 4,224 master clocks after vblank starts ([source] fullsnes, auto-joypad section). Read `$4218` only after `$4212` bit 0 clears. Never bit-bang `$4016`, which is 12-clock I/O ([source] SNESdev Timing).
- **The NMI must save and restore D and DBR** (`phd`, `phb` ... `plb`, `pld`), because the kernel runs with D at `$2100` and DBR on a weight bank. It must not write `$210D-$210E` or `$211B-$2120` at all while a matrix is in flight. Scroll updates wait until the matrix ends.
- **Forced blank does not speed up the CPU** ([reported] elya-snes, section 1). Keep the display on for the terminal. Turn off HDMA and Mode 7 during inference.
- **IRQ.** No H/V IRQ during inference. The only other per-line tax is refresh.

## 7. Non-MAC kernels

These must stay bit-identical to the host integer reference that ricohlm and this repo share ([decisions.md](decisions.md) D1). So the formats stay ricohlm's: Q6 attention scores with a 768-entry uint16 exp table, a Q4.11 residual, the `LUT_RSQRT` and `LUT_SQ256` tables for RMSNorm, and the 8 x 256 SiLU table ([source] ricohlm math.md and `src/kernels/*.inc` headers). Changing a format means new receipts on both repos. The SNES gains are in how fast the same values are computed:

- **Squares for RMSNorm** can come from the PPU multiplier: two `$211B` writes, one `$211C` write and one 16-bit read, under 100 clocks with D at `$2100`. The table result and the multiplier result are the same integer, so either matches the reference ([derived]). With 64 squares per norm this is noise either way. Pick whichever reads more clearly.
- **16-bit table reads.** With A=16, one `lda abs,X` (X=1, no page cross) returns a uint16 exp or rsqrt entry in 5 cycles, against two 8-bit reads and a combine on the 6502 ([source] WDC). Page-align each table so no read crosses a page ([derived] WDC note 4).
- **Argmax over 512 logits.** Greedy decoding, which every T2 receipt uses, needs only argmax, never softmax over the vocabulary. ricohlm's `argmax_512` already works this way ([source] ricohlm `sampler.inc`). On a 16-bit compare it is about 512 x 15 cycles, about 2 ms ([estimate]).
- **Division.** The 5A22 divider is unsigned 16 / 8 in 16 cycles ([source] fullsnes). Use it only where its truncation matches the reference exactly. ricohlm's reciprocal tables avoid division entirely, so they stay the default.
- **The overhead factor.** [math.md](math.md) section 4 shows 5% and ricohlm's 15% side by side. The 5% figure is an assumption. The 15% figure is ricohlm's ([source] ricohlm math.md, "Non-MAC overhead ... ~15%"). On the SNES the MACs get cheaper, so the non-MAC share should rise, not fall. 15% is the safer planning figure until a measurement replaces both. Section 8 quotes the 5% column and names the 15% pair beside it.

## 8. Ranking for this model

Each gain is that technique's own effect on the repo's formula at position 50, FastROM unless noted, holding the rest of Design B fixed. Baseline is the repo's current 2.56 s ([math.md](math.md) section 4). All of it is [estimate].

| Rank | Technique | Effect per MAC | Estimated s/token effect | Main source |
| ---: | --- | --- | --- | --- |
| 1 | **Latch-chain kernel (Design B)** with bank-sliced layout and unrolled per-slot code | 179.2 to about 143 wall clocks | **2.56 to 2.10 s (-18%)**, 3.15 to 2.60 s SlowROM | fullsnes latch rule, WDC table, section 3.3 |
| 2 | **Lean NMI, no HDMA, no Mode 7** during inference | avoids up to 17.2% of each frame | avoids up to +0.4 s per token against a game-style NMI | elya-snes measured NMI and HDMA share |
| 3 | **FastROM** (`MEMSEL`, header bit, `$80+` link) | 176 to 143 wall | 2.52 to 2.10 s (-17%) | SNESdev Timing, fullsnes MEMSEL |
| 4 | **No width changes in the hot loop**, A=16 with X=8 | avoids +36 per MAC | avoids 2.10 to 2.57 s | WDC notes 1 and 8 |
| 5 | **Latch chain over zero-latch** (Design B over A) | 170 to 143 wall | 2.44 to 2.10 s (-14%) | section 3.2 and 3.3 |
| 6 | **Classifier skip during prefill** | 32,768 fewer MACs per prompt token | 11.2% fewer MACs on a position-50 prompt token, none while generating. The host-reference wall time is in [math.md](math.md) and is not this estimate | ricohlm math.md 3.3, `prefill` |
| 7 | **Page-aligned D at `$2100`** for the ports | -12 per MAC; a misaligned D would cost +18 | 2.26 to 2.10 s (-7%) | WDC note 2, fullsnes `D=2100h` note |
| 8 | **Signed-overflow fix-up** instead of a per-MAC 24-bit add | 0.637 clocks per MAC on the measured weight-matrix latch-chain rate, against about 30 for adding a high byte on every MAC. The old allowance was about 2, from a 1.8% random rate | the naive 24-bit form is still the expensive one. The 2.10 s planning figure is unchanged, because the 143-clock total still includes the old 2 | section 3.1, `fixup` on the integer reference |

Combined estimate for Design B, position 50: **2.10 s per token FastROM, 2.60 s SlowROM** with the repo's 5% overhead, or 2.30 s and 2.84 s with ricohlm's 15%. At position 255: 3.25 s FastROM and 4.01 s SlowROM. For comparison, the repo's current figures are 2.56, 3.15 and 3.71 ([derived] same formula, attention at 179.2 and 220.5).

## 9. How these were checked, and what is not verified

- **Checked on the host, and the check now lives in the repository.** `mac-check` applies fullsnes's write-twice rule (`M7A = new * 256 + old`, `$211C` also sets `old`, the product read as bits 8 to 23) and runs the textbook, zero-latch, and latch-chain forms. The latch model matches 4,800 random rows. The assembled bench ROM matches nine rows (widths 64 and 172, the edge vectors, and the fix-up counts) on the small Rust 65816 core. A flag-only NMI keeps every row. An NMI that writes `$211B` changes at least one. The fast run takes fewer host bus clocks than the slow run. Those clock totals are the host bus model, not a seconds-per-token figure, and they are not an emulator wall clock. The fix-up rate on `stories260K` activations is the host count in section 3.1, not the earlier script's 1.8%. **[unverified] on hardware.**
- **[measured] H/V latch of the assembled bench, two libretro cores, Dec 9, 2026.** The bench takes the slow path (`$000E` is 0). It strobes `$2137`, then reads `$213C` and `$213D` twice each, and stores the four bytes at `$0020` before the rows and at `$0024` after them. Only bit 0 of each high byte is the counter. A counter is accepted when H is 0 through 339 and V is 0 through 261. Clocks are `V * 1364 + H * 4`. The span adds one frame of `262 * 1364` only when the end is earlier than the start. mesen-s stored `64640000` then `7372E6E6`, which is H 100 V 0 to H 115 V 230. snes9x stored `9F9E0000` then `AEAEE6E6`, which is H 159 V 0 to H 174 V 230. Both spans are 313780 master clocks, and neither span added a frame. The other high-byte bits differ by core and are not part of the count. The harness stopped when work RAM `$0010` became 1, after 2 frames. Mesen-S was asked for power-on RAM "All 0s". Snes9x fills work RAM with `$55` at load, so the harness cleared it before the first frame. bsnes returns null from `retro_get_memory_data`, so it supplied no latch and no result table. The nine 4-byte result records matched the host integer rows on both cores that published work RAM. The blank ROM framebuffer was phosphor green on black: mesen-s 256 by 239, bsnes 256 by 224, snes9x 256 by 224. This is not a console measurement, not a host bus-model clock, and not a seconds-per-token figure. The bench runs all three multiply forms, so the span does not choose one. Issue #22 stays open.
- **[measured] H/V latch of the pad VRAM upload, two libretro cores, Dec 9, 2026.** The pad ROM takes the slow path (`MEMSEL` is cleared). The screen is forced blank. It strobes `$2137`, then reads `$213C` and `$213D` twice each, and stores the four bytes at `$0600` before the nametable, tile, and palette writes and at `$0604` after them. Direct page stays `$0000`, so the addresses are absolute. Only bit 0 of each high byte is the counter. A counter is accepted when H is 0 through 339 and V is 0 through 261. Clocks are `V * 1364 + H * 4`. The span adds one frame of `262 * 1364` only when the end is earlier than the start. mesen-s stored `3C3D5958` then `54542A2A`, which is H 316 V 89 to H 84 V 42. snes9x stored `18185A5A` then `85842A2A`, which is H 24 V 90 to H 133 V 42. Both ends are earlier in the frame than their starts, so both spans add one frame, and both spans are 292332 master clocks. That is less than one frame of 357368, so the added frame is the boundary between those two counters. A further wrap is not visible in two latches. The other high-byte bits differ by core and are not part of the count. The harness ran 8 fixed frames and did not stop on the done flag. Mesen-S was asked for power-on RAM "All 0s". Snes9x fills work RAM with `$55` at load, so the harness cleared it before the first frame. bsnes returns null from `retro_get_memory_data`, so it supplied no latch. The host core stores eight zero bytes at `$0600`. Those zeros are not this span. The nametables matched the host on both cores that published work RAM. The picture was phosphor green and amber on black. This is the upload, not the matrix bench above, not a per-MAC figure, not a host bus-model clock, not a seconds-per-token figure, and not a console measurement. Issue #22 stays open.
- **[measured] H/V latch of the first scripted agent round, two libretro cores, Dec 9, 2026.** The agent-loop ROM takes the slow path. It does not program the PPU. The first round of the first case is three steps: gap 256 keeps the first token, gap 255 keeps the phrase, and the done tool stops the loop. It strobes `$2137`, then reads `$213C` and `$213D` twice each, at thirteen addresses. Direct page stays `$0000`. `$07E8` is the start of the round procedure. On the first step only, `$07B8` is the end of the opening latch, `$07BC` is the end of the 48-word zero, and `$07C0` is the end of the init stores. `$07C4` is the end of the proposal load, and `$07D0` is the end of the tool choice. `$07D4` is the end of the append, and `$07D8` is the end of the assemble. `$07E0` is the end of that step's note. `$07E4` is the end of the second step. `$07EC` is after the record store. `$07F0` and `$07F4` include the calls around the procedure. Later steps take a gate and then the plain path, so they do not execute the stores at `$07D0`, `$07D4`, and `$07D8`. They call the load mark and skip its store. They do not call the clear. Later cases do not write those bytes. Only bit 0 of each high byte is the counter. Clocks are `V * 1364 + H * 4`. The span adds one frame of `262 * 1364` only when the end is earlier than the start. The first two steps stay inside one frame. The done step crosses into the next frame. Both cores read the round procedure as 120056 master clocks. mesen-s reads `5958C5C4` then `5F5E1716`, H 89 V 197 to H 95 V 23. snes9x reads `9494C5C4` then `9A9A1716`, H 148 V 197 to H 154 V 23. Both add one frame, and the span is under one frame of 357368, so the added frame is that one boundary. mesen-s reads the opening latch as `5958C5C4` then `A9A8C5C4`, H 89 V 197 to H 169 V 197, 320 master clocks. snes9x reads it as `9494C5C4` then `DADAC5C4`, H 148 V 197 to H 218 V 197, 280 master clocks. Those differ by 40, on the same scanline. 40 master clocks is the DRAM refresh pause quoted above. The stores between those two reads are straight line. These two latches do not show a different instruction stream. mesen-s reads the 48-word zero as `A9A8C5C4` then `1617CECE`, H 169 V 197 to H 278 V 206, 12712 master clocks. snes9x reads it as `DADAC5C4` then `4647CECE`, H 218 V 197 to H 326 V 206, 12708 master clocks. Those differ by 4, one H count. The long clear is not where the 40 sits. mesen-s reads the init as `1617CECE` then `A5A4CFCE`, H 278 V 206 to H 165 V 207, 912 master clocks. snes9x reads it as `4647CECE` then `D6D6CFCE`, H 326 V 206 to H 214 V 207, 916 master clocks. Those differ by 4 in the other direction. The three spans add to the clear: mesen-s 13944 master clocks, snes9x 13904. The load differs by 4, mesen-s `A5A4CFCE` then `2223D0D0` for 1864 master clocks, snes9x `D6D6CFCE` then `5253D0D0` for 1860. The choice differs by 4 the other way, mesen-s `2223D0D0` then `0607D1D0` for 1252, snes9x `5253D0D0` then `3737D1D0` for 1256. The append differs by 40, mesen-s `0607D1D0` then `6E6ED3D2`, H 262 V 209 to H 110 V 211, 2120 master clocks, and snes9x `3737D1D0` then `A9A8D3D2`, H 311 V 209 to H 169 V 211, 2160. The assemble differs by 40 the other way, mesen-s `6E6ED3D2` then `A8A8E2E2`, H 110 V 211 to H 168 V 226, 20692 master clocks, and snes9x `A9A8D3D2` then `D9D8E2E2`, H 169 V 211 to H 217 V 226, 20652. The note is 1304 master clocks on both cores: mesen-s `A8A8E2E2` then `9998E3E2`, H 168 V 226 to H 153 V 227, and snes9x `D9D8E2E2` then `CACAE3E2`, H 217 V 226 to H 202 V 227. The second step is 34984 master clocks on both: mesen-s `9998E3E2` then `2120FDFC`, H 153 V 227 to H 33 V 253, and snes9x `CACAE3E2` then `5252FDFC`, H 202 V 227 to H 82 V 253. The rest differs by 40. mesen-s reads `2120FDFC` then `5F5E1716`, H 33 V 253 to H 95 V 23, 43896 master clocks. snes9x reads `5252FDFC` then `9A9A1716`, H 82 V 253 to H 154 V 23, 43936 master clocks. The gaps inside the procedure cancel. The outer pair differs by 4: mesen-s `2021C4C4` then `F6F61716`, H 288 V 196 to H 246 V 23, 121228 master clocks, and snes9x `5051C4C4` then `27271716`, H 336 V 196 to H 295 V 23, 121232 master clocks. A previous ROM, without the marks at `$07B8` and `$07BC`, agreed on 2156 for the append and 20652 for the assemble, and its procedure differed by 40. This ROM moves those gaps. Those older numbers are not this measurement. Another strobe in this round would move the same 40. This record stops there. The shared 120056 is the whole first round of the first case. It is not a pure tool time. A further wrap is not visible in two latches. The whole script set the done flag during frame 11 on both cores. The other high-byte bits differ by core and are not part of the count. The harness stopped when work RAM `$0010` became 1. Mesen-S was asked for power-on RAM "All 0s". Snes9x fills work RAM with `$55` at load, so the harness cleared it before the first frame. bsnes returns null from `retro_get_memory_data`, so it supplied no latch. The eight result records matched the host on both cores that published work RAM. The host core stores 16 zero bytes at `$07B8`, 12 zero bytes at `$07D0`, and 24 zero bytes at `$07E0`. Those zeros are not these spans. This is the scripted round, not the five-station model round, not the pad upload, not the matrix bench, not a per-MAC figure, not a host bus-model clock, not a seconds-per-token figure, and not a console measurement. Issue #22 stays open.
- **[unverified]** That real consoles and accurate emulators implement `old` exactly as fullsnes describes for single writes to `$211B`. The SNESdev page documents the same rule ("M7A = (value << 8) | mode7_latch"). The Rust core follows that rule. An independent emulator has not.
- **Checked on the host.** The overflow fix-up rate on `stories260K` activations is section 3.1. An earlier random-data script reported 1.8%. The console and the emulators have not run this count.
- **[unverified]** The per-row overhead (3 clocks per MAC) and the unrolled code size (about 101 KiB).
- **[unverified]** Whether the 16-bit `$211A` store in Design A is harmless on hardware outside Mode 7. fullsnes describes M7SEL as a Mode 7 display setting only.
- **Cross-check of sections 1 and 2, Dec 9, 2026.** Anomie's register doc (rev 1157, 12 Jul 2007) and memory map (rev 1126, 21 Apr 2007) were read, and the SNESdev Timing, Multiplication, and MMIO pages and the fullsnes MEMSEL and CPU-clock sections were read again. The Eyes and Lichty programming manual was still not available. The SNESdev forum threads and the Super Famicom wiki timing pages were not opened. The WDC opcode-cycle notes in section 1.1 were not opened as a second copy. Issue #37 stays open for those. No rule changes.
- **Citation pass, Dec 10, 2026.** Anomie's timing doc rev 1160 (21 Dec 2008) was read in the snes-docs-ja copy. Its clock section names bit 0 of `$420D`, and a pause of 40 cycles on each scanline. The pause begins about 536 cycles after the scanline start: 538 on the first scanline of the first frame, then the multiple of 8 that comes closest to 536. That start is Anomie's position. This repository has not measured it, and it is not an H/V latch span in this file. Anomie's memory map rev 1160, note 2, also names bit 0. Anomie's register doc rev 1157 draws `$420D` as `-------f`, the low bit. No copy opened this pass says bit 1. The WDC datasheet dated 13 Mar 2024, absolute entry 1a, puts Data Low on `DBR,AA` and Data High on `DBR,AA+1`. Section 2.16 says a 16-bit value takes two memory cycles. That sequence is the ordinary absolute bus cycle. The PPU write-twice protocol stays the separate rows above. The Eyes and Lichty manual was still not available. The other opcode-cycle notes were not re-read. #37 stays open. No rule changed.
- **Opcode-note pass, after the citation pass above.** The WDC datasheet dated 13 Mar 2024 was read at page 43, notes 1, 2, 4, 5, 6, and 8, and against Table 5-7. Note 1 adds one immediate byte and one cycle when M=0 or X=0. The extra cycle is the data-high cycle on the modes that cite the note. The same note says `REP` and `SEP` are always 3 cycles, VPA is low on the third cycle, and the address bus is PC+1. Note 8 is that added cycle. The two notes do not make a fourth cycle. Note 2 adds one cycle when DL is not 0, on every direct-page mode in the table. Note 4 adds one cycle for a page cross, a write, or X=0. It is cited on `a,x`, `a,y`, and `(d),y`. It is not cited on `d,x` or on `al,x`. When X=1 or E=1, that cycle contains an invalid address. Note 5 adds one cycle if the branch is taken. Note 6 adds one more only for a taken branch that crosses a page while E=1. Entry 20 lists those relative branches as 2, 3, and 4 cycles. Entry 19b lists `XBA` as 3 cycles. Entry 19a lists 25 implied opcodes, including the register transfers, as 2 cycles, and it does not cite note 1. The line in section 1.1 about every instruction that moves data is wider than entry 19a. Table 7-1 row C, in the W65C816S column, says a branch across a page adds no cycles. Note 6 still adds one when E=1. No cycle count in this file was changed. The Eyes and Lichty manual was not available. #37 stays open. No rule changed.

| Fact in sections 1 and 2 | First source already cited | Second source this pass | Result |
| --- | --- | --- | --- |
| FastROM 6 master clocks, SlowROM and WRAM 8, most I/O 6, internal cycles 6, joypad serial 12. WRAM stays 8 in banks `$80-$BF`. | SNESdev Timing | Anomie memory map speed table; fullsnes CPU clock table | Agree. fullsnes and Anomie both charge the whole `$4000-$41FF` window at 12 clocks, which includes `$4016/$4017`. |
| `MEMSEL` is bit 0 of `$420D`. Memory-2 is `$80-$BF:$8000-$FFFF` and `$C0-$FF:$0000-$FFFF`. | fullsnes `420Dh`; SNESdev MMIO shows the enable in bit 0 and says banks `$80-$FF` | Anomie timing rev 1160; memory map rev 1160 note 2; register doc rev 1157 diagram `-------f` | Agree on bit 0. fullsnes says bits 7-1 are unused and bit 0 selects 3.58 MHz. An earlier line of this table attributed bit 1 to the memory map. The rev 1160 note says bit 0. This repo keeps bit 0. |
| DRAM refresh takes 40 of every 1,364 master clocks. | SNESdev Timing | Anomie timing rev 1160, Clocks and Refresh | Agree on a pause of 40 per scanline. Anomie calls them cycles in the master-clock section. SNESdev calls them 40 of 1,364 master clocks. Anomie's start, about 536 cycles into the scanline, is not a figure measured here. The manual was not available. |
| 16-bit M or X adds a cycle, `REP`/`SEP` are 3, direct-page costs 1 when DL is not 0, indexed reads add 1 when X is 16-bit or a page is crossed, writes always add it, `dp,X` does not, `XBA` is 3, a taken branch adds 1, and a native-mode page cross adds none. | WDC opcode table notes 1, 2, 4, 5, 6, and 8 | WDC datasheet 13 Mar 2024, Table 5-7 entries 6a, 7, 13, 16a, 18, 19a, 19b, and 20, and Table 7-1 row C | Agree for those notes. Note 1's extra cycle is the data-high cycle on the modes that cite it, plus one immediate byte. Entry 19a stays 2 cycles and does not cite note 1. `REP` and `SEP` are always 3. Note 8 is that third cycle, and the two notes do not make 4. Note 4 is on `a,x`, `a,y`, and `(d),y`, not on `d,x` or `al,x`. Notes 5 and 6 and entry 20 give 2, 3, or 4 cycles. Table 7-1's 816 cell adds none for a page-crossing branch. Note 6 still adds one when E=1. Entry 19b lists `XBA` as 3. The manual was not available. |
| `$211B` is signed 16-bit, `$211C` is signed 8-bit, `$2134-$2136` is the signed 24-bit product, readable on the next access. | SNESdev Multiplication; fullsnes | Anomie `$211B-$211E` and `$2134-$2136` | Agree on the immediate product. Anomie says "supposedly no important delay" and describes the Mode 7 reading as `A*(B>>8)`, which is the same 24-bit product used as 8.8 fixed point. |
| A write of `new` does `value = new * 256 + old` and then `old = new`. `$211C` updates `old`. `old` is shared by `$210D-$210E` and `$211B-$2120`, and not by `$210F-$2114`. | fullsnes write-twice section; SNESdev Multiplication gives the `$211B` formula and names `$210D/$210E` | Anomie `$210D`, `$210F-$2114`, `$211B-$2120` | Agree. Anomie gives one `Prev` for `$211B-$211E`, shared with `$210D/$210E`, not shared with `$210F-$2114`, and says `$211F/$2120` use the same write. |
| Mode 7 can use the multiplier only in vblank or forced blank. Modes 0 to 6 can use it during the picture. | fullsnes; SNESdev Multiplication | Anomie `$2134` | Agree on Mode 7. Anomie says the product may not work during Mode 7 rendering and does not mention modes 0 to 6. |
| `$4203` starts an unsigned 8x8 multiply that is ready 8 CPU cycles later at either ROM speed. High zero bits in `$4202` finish earlier. A second `$4203` write before it finishes corrupts the result. | SNESdev Multiplication | Anomie `$4202/$4203`; SNESdev MMIO says "up to 8 cycles" | Agree on 8 CPU cycles. Anomie's parenthetical 48 master clocks assumes every CPU cycle is 6 master clocks, so it is not the rule for a SlowROM cycle. The early-out and the corrupt rewrite are not in Anomie. |
| A 16-bit store writes the low byte first, at the lower address. | WDC table entry 1a | WDC datasheet 13 Mar 2024, absolute entry 1a, and section 2.16 | Agree for that entry. Cycle 4 is Data Low at `DBR,AA`. Cycle 4a is Data High at `DBR,AA+1`. A 16-bit value takes two memory cycles. This is the bus sequence. The PPU write-twice rows above are a separate protocol. The manual was not available. |

## 10. SA-1 track (optional, mostly unverified)

From fullsnes "SNES Cart SA-1" ([source]):

- A 65C816 at 10.74 MHz (half the master clock) that reaches memory at that rate "or less, if the SNES does simultaneously access cartridge memory".
- fullsnes says the SNES CPU's 3.58 MHz FastROM mode "may not be used in combination with the SA-1" ([source] fullsnes, one document). [SnesLab's SA-1 Hardware Behavior page](https://sneslab.net/wiki/SA-1_Hardware_Behavior) (Vitor Vilela, retrieved Dec 2026) says FastROM can be enabled and that the SA-1 pauses during an actual FastROM read rather than crashing ([source]). The two disagree. [decisions.md](decisions.md) D5 records that. S-CPU work on an SA-1 board is priced as SlowROM until it is measured. Issue #36 stays open.
- 2 KiB I-RAM at 10.74 MHz. SA-1 DMA rates are 10.74 MHz ROM to I-RAM and 5.37 MHz for anything involving BW-RAM, which suggests BW-RAM is half speed **[unverified]** for CPU access.
- Arithmetic unit: `$2250` mode (0 multiply, 1 divide, 2 multiply-sum, and writing mode 2 clears the sum). MA (`$2251-$2252`) is signed 16-bit and kept after a multiply. MB (`$2253-$2254`) is signed 16-bit, destroyed after use, and the write to `$2254` starts the operation. Multiply-sum takes 6 SA-1 cycles. The 40-bit sum is at `$2306-$230A`. The overflow flag only trips on 40-bit overflow.

A row-major multiply-sum loop: x as sign-extended words in I-RAM and W as sign-extended words in ROM, one 16-bit store to MA and one to MB per MAC. That is about 18 to 20 SA-1 cycles per MAC if I/O and ROM run without waits **[unverified]**, or 0.51 to 0.57 s per token at position 50 ([estimate], inside the repo's 0.33 to 0.65 s range). The multiply-sum keeps the sum in hardware, so there is no software 24-bit accumulator. It is **[unverified]** whether the next MAC's MA write may land during the 6-cycle operation, and how much the SNES CPU slows the SA-1 when it fetches from the cartridge. The SNES side should run from WRAM while the SA-1 computes.

## 11. ca65 practice and measurement

- `.p816` plus `.smart` tracks `REP` / `SEP` and sets immediate operand sizes. The manual warns that smart mode "cannot trace the execution flow", so every label reached by a branch or a call starts with explicit `.a8`/`.a16`/`.i8`/`.i16` ([source] ca65 `.SMART`, `.A16`, `.I16`). These directives emit no code.
- **Width macros.** One macro per state change (for example `A16` expanding to `rep #$20` then `.a16`) keeps the assembler and the CPU in step. A wrong width is a silent bug that shifts every later operand byte.
- **Address-size prefixes.** `z:` forces direct page, `a:` absolute, `f:` far. With D at `$2100`, write `stx z:$1B`, never `stx $211B`, which would assemble as absolute and cost one more fetch.
- **`.assert`** at assembly time for every layout invariant: tables page-aligned, no weight row crossing a bank, slot code fitting its bank.
- **Measuring.** The repo's rule 20 (latch the H/V counters, `$2137` then `$213C/$213D`) stays the reference method. The local `emu` verb reads that latch from the assembled benches. The spans in section 9 are those reads. Mesen's debugger has a performance profiler that reports cycles per function ([source] [Mesen docs](https://www.mesen.ca/docs/debugging/performanceprofiler.html)), plus an event viewer and a trace logger, and Mesen 2 covers the SNES ([source] [Mesen2 README](https://github.com/SourMesen/Mesen2)). bsnes-plus adds SA-1 debugging ([source] [bsnes-plus README](https://github.com/devinacker/bsnes-plus)). Whether MesenCE runs SNES ROMs headless is still open ([research.md](research.md) section 7). The libretro cores used for section 9 are not MesenCE and not ares.

## 12. Corrections and gaps in the current docs

1. Rule 17 now states the shared latch as `$210D-$210E` and `$211B-$2120`, keeps `$210D-$2114` as the broader safe default, and says a latch-chain matrix forbids any write to the shared range. Applied in [optimization.md](optimization.md). Not measured on a console.
2. Rule 11 now limits the extra index cycle to `abs,X`, `abs,Y`, and `(dp),Y` reads when the index is 16-bit or the access crosses a page, and to indexed writes, and not to `dp,X`. Applied. The A=16, X=8 conclusion is unchanged. [source] WDC note 4.
3. Rules 1 and 2 now name the textbook, zero-latch, and latch-chain forms, with their bus-clock counts and the condition that none is the baseline. Applied.
4. Rule 8 keeps the hot vectors on the direct page. Design B wants D at `$2100` and the vectors at absolute low-WRAM addresses. That is issue #29, not a fix. The bench ROM sets D to `$2100` only because it has no hot vectors (D18).
5. [math.md](math.md) section 4 and section 5 now show the 5% assumption and ricohlm's 15%. Both are still unmeasured. 15% is the safer planning figure.
6. [architecture.md](architecture.md) section 2 plans a 512 KiB, 16-bank LoROM. The bank-sliced layout wants 64 banks (2 MiB). That is issue #28, not an error. The converter waits on it (D18).
7. D5 now records the FastROM disagreement. fullsnes says FastROM may not be used with an SA-1. SnesLab says it can, and the SA-1 pauses on the FastROM read. Unresolved. Issue #36 stays open. S-CPU work on an SA-1 board is priced as SlowROM until measured.
