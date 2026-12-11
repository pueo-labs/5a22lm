# System Architecture

This document defines the hardware-honest architecture of Tokens4SNES on a stock Ricoh 5A22 and a commercial LoROM cartridge with battery SRAM and no enhancement chip. It covers the SlowROM and FastROM views of one image, the ROM table, the memory map, the runtime contract, the 60 Hz console, and the verification seams. It starts from [`Tokens4NES`'s architecture](https://github.com/pueo-labs/Tokens4NES/blob/main/docs/architecture.md) and changes only what the SNES forces.

**Playable implementation.** Both stock board builds execute all five layers from a 512 KiB LoROM. The terminal encodes the 512-piece vocabulary, updates its transcript by DMA and accepts controller input during generation. The lighthouse game shares the inference kernels, restores a scene prefix from ROM bank $0E and runs its scene in bank $0F. It keeps four filings in a two-slot battery journal. Eight adjacent 32-byte records hold versioned token IDs so the next broadcast can be staged outside the four visible generations. The reference and two independent emulators agree on the eight-token radio replay. [Cartridge builds and verification](verification.md)

The Ricoh 5A22 runs original ca65 assembly from `src/`. The audio processor runs the project's SPC700 receiver program. Rust tools pack weights, assemble the cartridge and drive the replay suite. Section 2 describes the compact placement algorithm. Decision D20 records the comparison against a 2 MiB board. [Decision D19](decisions.md#d19-direct-page-for-stock-compact-projections) records the direct page and interrupt contract of the compact stock kernels.

## 1. Dual-Build Strategy (Stock Cartridge, No Enhancement Chip)

Both builds are one LoROM image. The stock header bytes are `$20` (SlowROM) and `$30` (FastROM): SNESdev lays `$FFD5` out as `001smmmm`, and map mode 0 with that high prefix is those two bytes ([source] [SNESdev: ROM header](https://snes.nesdev.org/wiki/ROM_header)). `rom-check` rejects any other map byte. The stock chipset byte is `$00` (ROM), `$01` (ROM and RAM), or `$02` (ROM, RAM, and battery). `rom-check` rejects a coprocessor chipset ([source] same page, `$FFD6`). The stock destination byte is `$00` or `$01`. SNESdev says those two codes are always NTSC, and that most other codes are treated as PAL, with the discrepancies never settled ([source] same page, `$FFD9`). `rom-check` rejects any other destination. The header speed bit says whether that ROM is 120 ns. On a LoROM board, cartridge pin A23 is not connected, so banks `$80-$BF` select the same ROM address lines as banks `$00-$3F` ([source] [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map)). `MEMSEL` (`$420D` bit 0) selects the speed of the `$80` view: 6 master clocks when the bit is set, 8 when it is clear ([source] [SNESdev: Timing](https://snes.nesdev.org/wiki/Timing)). The FastROM build sets the header bit, leaves a trampoline in bank `$00`, and jumps to the `$80` view of the same bytes. `rom-check` requires that `STA $420D` and that jump in the first 96 bytes at the reset vector, each as an instruction. The store counts when the previous instruction is `LDA #` and that immediate has bit 0 set. A store of zero does not, and the accumulator is not tracked through any other instruction. The last straight-line write to `$420D` is the one that counts. `STZ`, a read-modify-write, or a long store clears it. A `JML` ends that path, so bytes after that opcode are not read. So do `JMP`, `BRA`, `BRL`, a conditional branch, `RTS`, `RTL`, `BRK`, `COP`, `STP`, and an indirect jump. The flags are not tracked, and the target is not followed. A `JSL` returns, so the walk continues. An RTI opcode ends that path too. The byte triple `8D 0D 42` inside an operand does not count, and neither does a `JML` opcode that is only the operand of another instruction. Bytes later in the image do not count. The SlowROM build leaves `MEMSEL` clear. The blank ROM is the SlowROM shape. This plan uses the `$80` banks as a speed view, which is what a ROM under 1 MiB needs. It does not depend on the disputed extra capacity above 2 MiB ([research.md](research.md) section 2.2).

There is no mapper. The 65816 program bank and data bank are the bank switch. This pair replaces Tokens4NES's SXROM/MMC5 pair ([docs/feature-parity.md](feature-parity.md), rows 30 and 31). The kernels, forward pass, tokenizer, terminal, inspector, SPC700 audio, and SRAM session are the same on both builds.

## 2. ROM Allocation (512 KiB LoROM, 16 x 32 KiB Banks)

The former sketch placed a layer in a single 32 KiB bank. Each layer actually needs 45,312 weight bytes plus 1,200 scale bytes before norms. The tied embedding alone occupies one entire 32 KiB window. A stock layout must allocate matrices individually.

The Rust `layout` verb dry-runs the production compact placement using the pinned checkpoint and tokenizer. It reserves bank 00, places each complete matrix and each separate scale block by descending byte length with stable ties, and fills the first bank with enough room. It reads the placed ranges back and compares each to its canonical bytes. Run the verb for every tensor address in both mappings. The placement test rejects overlaps, a tensor crossing a bank edge, a classifier on the vector bank and a changed payload.

| Bank | Candidate allocation | Remaining bytes |
| --- | --- | ---: |
| 00 | Reset, code, header and vectors reserved | 0 for payload |
| 01 | 32,768 bytes of tied embedding and classifier weights | 0 |
| 02 | 32,723 payload bytes | 45 |
| 03 through 08 | 32,728 payload bytes in each bank | 40 each |
| 09 | 26,208 payload bytes | 6,560 |
| 0A through 0F | Six unassigned windows for code, graphics, font or audio | 196,608 |

Total payload is 288,067 bytes including the 14,080-byte LUT. The candidate keeps a whole matrix within one bank. The pack test establishes byte placement. The banked probe now links Wq and W2 in bank 03 and executes from bank 00 or its FastROM mirror. The scaled probe also reads the Wq scales from bank 03 and W2 scales from bank 05. The live terminal and radio use these same canonical data banks.

The reset vectors and the header live at the top of bank `$00`. The CPU fetches them from `$00:FFE0-$00:FFFF`, and the header sits at `$00:FFC0-$00:FFDF`, which is file offset `$007FC0` in a LoROM image ([source] [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map), [SNESdev: ROM header](https://snes.nesdev.org/wiki/ROM_header)). Bank `$0F` is the last 32 KiB of a 512 KiB file. It is not the vector bank. LoROM has no fixed last bank the way SXROM does. The last 64 bytes of bank `$00` (`$FFC0-$FFFF`) are the only bytes the hardware demands. The FastROM trampoline is a handful of those bytes: set `MEMSEL`, then `JML` into the `$80` view. Every other bank is reached with `JML` or `JSL`. The candidate assigns the embedding to bank 01 and leaves bank 00 available for the header, vectors and code.

Banks `$80-$BF` also contain the low 8 KiB WRAM mirror and the I/O ports. Banks `$C0-$FF` do not. A matrix runs with the data bank in `$80-$BF` so one bank value sees the weights, the mirror, and the multiplier ([65816-optimization.md](65816-optimization.md) section 3.1). The same rule fits the 512 KiB file (fast view `$80-$8F`) and a 2 MiB file (fast view `$80-$BF`).

The 2 MiB comparison reserves $8000-$AFFF for code in each of 64 banks, with header and vectors in bank zero. Weight and two-byte scale rows start at matrix-specific offsets from $B000. Row `r` selects bank `r % 64` and the shared slot for `r / 64`. Norms, LUTs and the tokenizer occupy upper free space in banks 01, 02 and 03. The tool reports each bank's payload. The 63 specialized kernels fit below $A000 in banks 01 through 3F. Separate assembly assertions cover the occupied code extent and each slot's complete weight row. The host rejects header collisions, crossed windows, overlaps and a damaged readback.

A host walk of all seven matrices reads the same 45,312 weight and 1,200 scale bytes per layer. Reading each row immediately followed by its scale gives 1,070, 1,199, 1,199, 1,199 and 727 bank transitions in compact layers zero through four and 599 in each sliced layer. These count consecutive operands in that specified order. Absolute-long scale loads can reach another bank without changing DBR. The counts therefore cannot price CPU bank-register instructions or predict full-layer time. [Layout selection and measured rows](decisions.md#d20-keep-the-512-kib-compact-layout-for-stock-stories260k)

## 3. Memory Map (128 KiB WRAM + Cartridge SRAM)

### 3.1 Work RAM (`$7E:0000-$7F:FFFF`, 128 KiB)

- Activation vectors, logits, token buffer, display shadow, stack and direct page: 16 KiB reserve ([estimate]).
- KV cache: 320 to 340 bytes per position, 256 positions in the stock builds, 337 to 358 at most in WRAM ([docs/math.md](math.md) section 3). Section 6.2 stores that budget as five layer blocks so a walk stays inside one WRAM bank.
- Tokens4NES's 2 KiB internal RAM plus 32 KiB banked PRG-RAM becomes one flat 128 KiB.
- Section 6.2 places the desk inside this reserve and the KV array in the rest of WRAM. [math.md](math.md) section 3 still owns the 16 KiB figure until a measured map replaces it.

### 3.2 Cartridge SRAM (`$70:0000-$70:7FFF`, 32 KiB)

Battery-backed settings, dual-slot power-loss-safe saves, game receipts and world state. DMA can copy between SRAM and WRAM at 8 master clocks per byte.

## 4. Modern Features on Retro Hardware

The terminal design has five parts. The controller, tokenizer, transcript and context gauge run on the cartridge. The post-turn cache inspector shows five layer counts. It keeps the transcript and inspector in separate BG1 tilemaps.

1. **Interactive Prompt Studio + on-ROM BPE tokenizer:** the same curated receipt presets, an on-screen keyboard controlled by the SNES pad, and on-cart greedy BPE encoding and decoding.
2. **Deterministic decoding controls:** greedy default for T2 receipts, temperature and top-k with a visible 16-bit LFSR seed, optional repetition penalty.
3. **Dual-view 60 Hz console:** the period palette, a field with cream ink and a highlight; Story Terminal with header, scrolling viewport, progress bar and footer telemetry; Model Inspector with top-4 candidates, KV utilization against the 256 cap, saturation counter and self-test badge.
4. **Optional SPC700 telemetry audio:** key click, layer tick, end chime, muted by default.
5. **Battery-backed session persistence and boot self-test:** settings and last receipt CRC in a checksummed SRAM header; ROM manifest CRC on cold boot.

Super upgrades: DMA for text and display copies, 256-position context, and a real SNES picture. The stock terminal and Super Midnight Signal use the period palette. Every other Super game is redrawn with 4bpp backgrounds and sprites, not a widened NES tile. Mode 7 is used only while the multiplier is idle. The agent surface is the harness in [feature-parity.md](feature-parity.md): context budget, KV-prefix cache, constrained tools, and evals. A chat cart is one consumer of that harness.

## 5. Verification Seams (T0, T1, T2, T3)

- **T0 (kernel parity):** each 65816 kernel against the host integer reference. `sim65` cannot run 65816. The small Rust 65816 core in the CLI runs that comparison today. A local libretro harness (mesen-s, bsnes, snes9x) has checked the matrix bench's result rows, a blank picture, and the scalar kernel result windows. That harness is not in CI. Decision D7 still names MesenCE, and ares or bsnes, as the two lineages, and a console H/V read is still the clock proof.
- **T1 (layer parity):** per-layer digests in a WRAM diagnostic area, read by the emulator runner.
- **T2 (token parity):** token IDs and running CRC-16 per generated token, against `IntTransformer`.
- **T3 (model fidelity):** `IntTransformer` against `FloatTransformer` on the fixed receipt corpus.

## 6. Runtime contract

The stock machine has three memories and one signed multiplier, and each one already has a job. ROM is the library: weights, lookup tables, the tokenizer, frozen prefixes, and code. WRAM is the working set: a small desk plus the KV array. SRAM is the notebook: token ids, the state card, and authored game state. The multiplier is free only while the picture leaves it alone. A token takes seconds ([math.md](math.md) section 4, [estimate]), so the 60 Hz frame is the cursor and the pad. The model runs in the gaps the picture does not need.

Section 2 and issue #28 choose how many 32 KiB windows the library uses. This section is the contract a 512 KiB packing and a 2 MiB packing both satisfy. The converter writes logical tables (D18). The compact packer assigns a bank and address to each range. The terminal and radio builds check the packed bytes against the same tables.

### 6.1 One bank, three windows

A LoROM bank in `$80-$BF` shows three windows at once ([source] [SNESdev: Memory map](https://snes.nesdev.org/wiki/Memory_map)):

| Window | What the inner loop uses it for |
| --- | --- |
| `$0000-$1FFF` | The low 8 KiB WRAM mirror. Hot vectors, the stack, and the ordinary game direct page. |
| `$2000-$5FFF` | I/O. The signed multiplier is `$211B`, `$211C`, and `$2134-$2136`. |
| `$8000-$FFFF` | One 32 KiB ROM window. The matrix being streamed. |

One data-bank value reaches all three with absolute addressing. The inner loop does not change the data bank, does not use a 24-bit address, and does not stage the matrix in WRAM. WRAM stays 8 master clocks per byte whatever `MEMSEL` says, so a copied matrix would be slower than the ROM it came from (optimization rules 6 and 7). ROM size is not the constraint. Operand movement is.

The compact terminal and live radio borrow D=$2100 during matrix multiplication, use short operands for multiplier ports and keep the activation and accumulator at absolute low-WRAM addresses. DBR selects the weight bank. Each matrix call restores its caller's D and DBR. The terminal interrupt handler uses long addresses and leaves both registers untouched. The radio variant also preserves the interrupted registers while moving the beam, cursor or flash tiles. Both are checked by interrupting between the two M7A operand writes and comparing the resulting signed product and register state. [Decision D19 and reproduction](decisions.md#d19-direct-page-for-stock-compact-projections)

A weight row, a KV record, and a DMA burst each end before their window ends. A long address that passes `$xx:FFFF` continues at the next bank's `$0000` ([source] W65C816S). `$0000` of a LoROM bank is the mirror or I/O, not the next ROM byte. The program bank stays put when the program counter wraps, and `MVN` keeps the banks named in its operand ([source] same). DMA uses a 24-bit source pointer ([source] fullsnes). A burst therefore names a bank, a start in `$8000-$FFFF`, and a length that stops at or before `$FFFF`. The longest burst is the 32 KiB window.

### 6.2 The desk and the KV array

The mirror is not faster RAM. Direct-page and stack accesses are 8 master clocks, the same as the rest of WRAM ([source] [research.md](research.md) section 2.1). The win is the addressing: absolute and direct-page operands reach the mirror from the weight bank, and a long pointer is reserved for the KV array.

The low mirror has 8,192 bytes. For issue #29, count elements at the
width that `IntTransformer::forward_inner` actually consumes. The table
gives payload sizes for materialized buffers. The [stock working map](decisions.md#working-ram-during-a-stock-token) gives the concrete addresses and lifetimes used by the terminal and radio.

| Role | Bytes | Lifetime or calculation |
| --- | ---: | --- |
| Direct page and stack | 256 + 256 | Existing blank-ROM convention, with initial S at `$01FF`. An interrupt can arrive during a matrix. |
| Residual | 128 | 64 signed Q11 words, live across attention and feed-forward work. |
| Normalized activation | 64 + 2 | 64 signed bytes plus mantissa and exponent, retained across Wq/Wk/Wv or W1/W3. |
| Query, key and value | 128 + 64 + 64 | 64, 32 and 32 signed words before RoPE and requantization. |
| KV record | 68 | 32 signed K bytes, 32 signed V bytes and four scale bytes. |
| Attention output | 128 | 64 signed words across eight heads, then quantized for Wo. |
| Attention score and probability arrays | 512 + 256 | One head at position 255, 256 signed Q6 words and 256 unsigned bytes. |
| Feed-forward products | 344 + 344 | W1 and W3 each produce 172 signed Q11 words. Both are live when SwiGLU starts. |
| Gated feed-forward output | 344 + 172 + 2 | 172 signed words, then 172 signed bytes and a scale pair for W2. An in-place gate needs a parity check before budgeting reuse. |
| Dense row accumulator | 4 | Signed raw dot. Rescale needs its own intermediate workspace. |
| Logits | 1,024 | 512 signed words for the sampler and inspector. |
| Live token IDs and state card | 512 + 48 | 256 u16 IDs and up to 24 u16 card IDs. |
| One queued nametable row | 64 | 32 tile entries, retained until VBlank can consume the queue. |

The table spans several phases. It excludes kernel temporaries, queue metadata
and terminal text, so summing it gives neither a peak nor a proven amount of
free mirror space. The other 8 KiB of the 16 KiB reserve
(`$7E:2000-$7E:3FFF`) is outside the mirror. For the direct-page decision,
compare both D settings on the same row with the display running, record D,
DBR and width restoration across an interrupt, and verify stack and scratch
addresses against the linked map.

The KV array is layer-major, because a walk has to stay inside one 64 KiB WRAM bank. `MVN` takes a source bank and a destination bank and is not asked to leave either. One layer is 32 K bytes, a K scale, a K exponent, 32 V bytes, a V scale, and a V exponent: 68 bytes ([derived] from the 340-byte record in [math.md](math.md) section 3). At 256 positions a layer block is 256 times 68 = 17,408 bytes [derived].

The 16 KiB reserve puts the first block at `$7E:4000` [plan]. `$7E:4000` through `$7E:FFFF` is 49,152 bytes [derived], which holds two blocks (34,816 bytes) and leaves 14,336 bytes of pad so a third block does not cross into `$7F`. `$7F:0000` holds the other three blocks (52,224 bytes) and leaves 13,312 bytes [derived]. The pad plus that tail is 27,648 bytes, which is also 131,072 minus 16,384 minus 87,040 [derived]. The first-token ROM now writes the position-zero record to each of those five layer blocks. The full-context terminal replay verifies 87,040 resident bytes and the five layer counts on two independent emulators. [Terminal replay](verification.md#terminal-cache-inspector) The two physical WRAM banks and their 8 KiB system-bank mirror are described in the [SNESdev memory map](https://snes.nesdev.org/wiki/Memory_map).

Shrinking the reserve does not make the trained context of 512 fit. With the reserve set to zero, 512 positions are still 32,768 bytes short at 320 bytes per position and 43,008 bytes short at 340 ([derived] 163,840 and 174,080, minus 131,072). [math.md](math.md) section 3 already has the larger gap once the 16 KiB reserve is kept: 49 to 59 KiB beyond WRAM. Context stays 256 (D6).

### 6.3 Copies, the picture, and the session

DMA moves one byte per 8 master clocks and cannot move WRAM to WRAM ([source] [research.md](research.md) section 2.4). It is how a ROM or SRAM block lands in WRAM, and how a small WRAM buffer lands in VRAM, CGRAM, or OAM. `MVN` is the WRAM-to-WRAM move, at about 46 master clocks per byte from FastROM code ([derived] [65816-optimization.md](65816-optimization.md)). Five layer records are 5 times 68 times 46, about 15,640 master clocks, about 0.73 ms at the 21,477,273 Hz master clock [derived]. That copy is once per token, off the MAC path. A ROM-to-WRAM DMA of one full layer block is 17,408 times 8 = 139,264 master clocks, about 6.5 ms at the same clock [derived]. The KV array starts empty, so that figure is the cost of a resident block, not a per-token tax.

A frozen prefix is a read-only table. The host RKV1 blob stays position-major and is not a ROM bank (issue #25). A cart table, once the packer exists, stores the same bytes layer-major so each burst lands in one WRAM bank and inside one LoROM window. The host receipt's three prefixes are 15 positions. One layer of that is 15 times 68 = 1,020 bytes, and five layers are 40,800 master clocks, about 1.9 ms at the same clock [derived]. That is a boot copy.

The picture waits for the multiplier. Mode 7, HDMA, and any write in the safe range `$210D-$2114` and `$211B-$2120` run only while the multiplier is idle (optimization rules 17 and 18, D3). The terminal NMI acknowledges VBlank, waits for the automatic controller poll to start and finish, and reads the result at `$4218`. B sets a cancel flag. The radio NMI also writes the beam and cursor tiles using separate PPU ports. The main thread publishes the caption during VBlank. [Input and render replay](verification.md#playing-the-lighthouse-sweep-during-inference) A token is long enough that a layer boundary is a fine progress tick. Keeping that work out of NMI is the point: a handler that also runs a game layer has been reported at 17.2% of the frame ([reported] elya-snes, cited in [65816-optimization.md](65816-optimization.md) section 6). The terminal stays Mode 1, on the period palette, so the multiplier is free for the whole story. Mode 7 screens (the orbital map, the painter, the pond) draw between inference steps.

SRAM is `$70:0000-$70:7FFF`, 32 KiB, at SlowROM timing, so nothing hot lives there ([source] fullsnes, restated in [65816-optimization.md](65816-optimization.md)). The session record is the host `A22S` version 2 layout: two SHA-256s, the scene id, the LFSR, top-k, a generation counter, the state card, the turns as u16 token ids, and a CRC-16. The host encoder's empty record is 85 bytes. Two slots mean a torn write leaves the previous record. A KV snapshot does not fit: 32,768 / 340 = 96 positions ([math.md](math.md) section 3). Reloading a story re-runs the prompt. Authored scores, clues, and progression live in the rest of SRAM. The 65816 updates them every frame. The model sees the frozen prefix, a 16 to 24 token state card, and the turns that fit in the remaining budget (D6, [math.md](math.md) section 2.1).

### 6.4 What this machine refuses

Each refusal is a slower idea on this bus.

- A matrix staged in WRAM pays 8 clocks twice, once to arrive and once to be read. Streaming FastROM pays 6 once (rules 6 and 7).
- A self-modified stub in WRAM fetches its opcodes at 8 clocks. The same bytes in the `$80` view cost 6. This is the opposite of Tokens4NES's RAM stub (rule 14).
- The SPC700 does not see WRAM or the multiplier. Audio is one driver upload, then four bytes on `$2140-$2143` between tokens (rule 21). Sampled speech is a later cartridge, checked for ROM space when that cartridge is built.
- The SA-1 cannot see WRAM or the PPU multiplier, so the one-bank trick does not transfer. It stays a separate ROM after the stock cartridge has its reproducible emulator baseline (D5). Super FX is a different instruction set.
- Weights encoded as immediate operands are generated code. The language rule is hand-written assembly plus data tables (rule 22).
- A framebuffer in WRAM duplicates VRAM. The CPU keeps one nametable row and lets the PPU hold the screen.

### 6.5 Benchmark mode

The assistant cartridge keeps a benchmark mode beside the pad session. A round is the five stations, one step each, inside the 256-token budget. The mode runs 3 rounds. Each station records the gap, whether the phrase was scored, the tool, the context length, and the CRC-16/CCITT of the token ids, low byte first, init `$FFFF`. The rounds must match. That match is the proof the loop repeats. The console clock is an H/V latch around one round. This revision does not have that latch.

The host `agent` verb runs the same 3 rounds on the integer reference. `all` runs the model-free copy: one fixed script, 3 times, and the rounds agree, including that token CRC. The model receipt stays out of CI. The measured gaps, lengths, and CRCs are in [feature-parity.md](feature-parity.md). The host milliseconds there are a host time. They are not a console time and not a seconds-per-token figure.

The same model-free rule also runs as 65816 instructions. `all` assembles that script and checks the core's records against `agent::run`: the 3-round agreement, the step cap, a context miss, a turn that keeps its tail, a newer turn that fills the room, a negative gap, and a second round that must diverge. That run is a cartridge trace of the script. The model is not on that cartridge. The core's bus clocks are not read. The cartridge strobes `$2137` and stores `$213C` and `$213D` at WRAM `$07B8` through `$07C7`, `$07D0` through `$07DB`, and `$07E0` through `$07F7` around the first round of the first scripted case. `all` reads the 16 bytes at `$07B8`, the 12 bytes at `$07D0`, and the 24 bytes at `$07E0` as zero on the host core. A zero read is not a latch and not a console time. Local `emu` splits the BUILD clear into the opening latch, the 48-word zero, and the init stores. The round procedure is the span both cores share. Spans inside it differ by core and those gaps cancel, so the record does not publish one number for them. The figures are in [65816-optimization.md](65816-optimization.md). That round is not the five-station model round. The latch around a five-station model round is not built.

The pad screen is a separate ROM in `all`. It is 27 glyphs, 26 keys, and 38 scripted buttons. The cursor clamps. The prompt is PAD, CRC-16 AEE4. The current key is gold `$129F`, and the other keys are cream `$433D` on field `$38C2`. BG mode is 0 and the tiles are 2bpp, the same arrangement as the blank title. The cartridge writes that nametable to the VRAM ports while the screen is blank, writes the BG1 scroll pair once, and does not write `$211B-$2120`. The multiplier product reads as 0. The core does not draw the picture. The buttons are the script, not a live controller. That run is a cartridge trace of the script. It is not a model trace and not a console time. The cartridge strobes `$2137` and stores `$213C` and `$213D` at WRAM `$0600` and `$0604` around that upload. `all` reads those eight bytes as zero on the host core. A zero read is not a latch and not a console time. Local `emu`, when the cores are installed, shows the same nametable as cream and gold on the blue field. mesen-s and snes9x match the host nametable and agree on the upload span in [65816-optimization.md](65816-optimization.md). bsnes does not publish system RAM. That picture is an emulator framebuffer, not a console photo, and it is not in CI. That span is not the matrix bench and not a per-MAC figure.

## 7. Platform decisions and outstanding comparisons

| Open issue | What it may change | What it has to keep |
| --- | --- | --- |
| #22, the clock half | Which multiply form the forward pass builds, once a per-MAC console figure exists. | The three forms stay exact. The current ROM latches each row, and the spans that agree do not choose a form. A kernel change still needs the acceptance list in optimization.md section 7. |
| #28, the layout | D20 selects the 512 KiB placement in section 2. | Section 6. One matrix in one `$8000-$FFFF` window. Data bank in `$80-$BF`. The packer returns bank plus address. |
| #29, the direct page | D19 selects `$2100` for the compact game matrix. | Absolute hot-vector addressing, register restoration, latch ownership and the game stack bounds. |

`stories260K` int8 stays the checkpoint (D1, D4, D10, D18). The super upgrade on this board is the context, the DMA, the layers, and the audio around that checkpoint.
