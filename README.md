# Tokens4SNES

**A stock Super Nintendo inference project in hand-written 65816 assembly.** A 512 KiB diagnostic LoROM runs all five transformer layers, keeps the attention cache in SNES work RAM and feeds each generated token back into the next step. SlowROM and FastROM both begin with token IDs 403 and 407.

The stock Ricoh 5A22 (a 65C816 core) is planned to run the unmodified TinyStories `stories260K` checkpoint in int8 on a plain LoROM cartridge (SlowROM or FastROM), with no cloud API, no MCU, and no FPGA coprocessor. Tokens4SNES (formerly `5a22lm`) is the SNES sibling of [`ricohlm`](https://github.com/pueo-labs/ricohlm), which runs the same checkpoint on a NES, and starts from it: same checkpoint, same quantization rule, same parity ladder, same structure. The SNES adds a signed hardware multiplier in the PPU, 128 KiB of work RAM, DMA and HDMA, and plain cartridge ROM mapping with no bank-switching hardware.

> **Playable now.** The stock terminal accepts controller input, encodes it with the 512-piece tokenizer and streams generated text from all five transformer layers. B returns to the draft during inference. A 256-position FastROM replay matched the Rust reference, Mesen-S and Snes9x through the final token, with 87,040 live KV bytes and a token CRC of `74F4`. The first Midnight Signal cartridge plays both authored English endings on the SNES. The remaining waves, including game narration and the broader agent kit, are tracked in [ROADMAP.md](ROADMAP.md). Physical-console testing can follow the emulator work. See [verification receipts](docs/verification.md).

> **Independent homebrew, made with love for the SNES.** Tokens4SNES is not affiliated with, sponsored by, endorsed by, or licensed by Nintendo. SNES and Super Famicom identify the compatibility targets only. Build locally from source and verified inputs; no commercial game ROMs, Nintendo firmware, logos, or assets are required.

## Picture

Two cartridges draw a picture. These frames are mesen-s screenshots, with overscan removed and each pixel doubled. The field is BGR555 `$38C2`, the ink is `$433D`, the shadow is `$1840`, and the cursor is `$129F`.

| ![Blank LoROM, 5A22LM in cream on a blue field](docs/screens/boot.png) | ![Pad bench, scripted keyboard, gold cursor on M](docs/screens/pad.png) |
| ![The title from that blank frame](docs/screens/title.png) | ![The gold cursor from that pad frame](docs/screens/cursor.png) |

The pad bench draws AGENT, the prompt PAD, SCRIPT, NO MODEL, and NO TIME. The games are not built. Neither pictured ROM contains model weights. These frames are not a console photo. The checks behind them are in [docs/feature-parity.md](docs/feature-parity.md).

## Highlights

- **Same model, same rule as ricohlm:** unmodified `stories260K`, int8 per-row scales. The first greedy choice matches the Rust integer reference. The sequence diagnostic checks every greedy choice and every stored key/value record against Rust.
- **Estimated speed, not measured:** about 2.6 s/token (FastROM, tuned PPU multiplier) to 4.8 s/token (SlowROM, textbook form) at position 50, at the 5% overhead assumption. The same clocks at ricohlm's 15% are about 2.8 to 5.2 s. ricohlm measured 15.1 to 21.9 s/token in emulation ([docs/math.md](docs/math.md) section 4).
- **Longer context:** 256 positions planned in 128 KiB WRAM, against 84 on the NES.
- **Same games, SNES picture, full agent harness:** every ricohlm cartridge comes back as a Super version, redrawn with 4bpp layers and sprites. The terminal and Midnight Signal use that same period palette. The agent work is context, constrained tools, and evals, not a chat box ([docs/feature-parity.md](docs/feature-parity.md)).
- **Honest prior art:** not the first language model on a SNES. [elya-snes](https://github.com/Scottcjn/elya-snes) runs a custom-trained ternary model at a reported several tokens per second. The question here is ricohlm's: can a standard open Llama checkpoint run as published? ([docs/prior-art.md](docs/prior-art.md))

## Quickstart

Requires `ca65`/`ld65` from cc65 V2.19 and `cargo`. The model files are not needed for the blank ROM.

```bash
cargo test --manifest-path tools/5a22lm-cli/Cargo.toml
cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- all
```

`all` audits the tree, builds the blank ROM, and runs the host checks that do not need the model. The verb list, what each check covers, and what is still open are in [docs/feature-parity.md](docs/feature-parity.md). `stories260K.bin` and `tok512.bin` (MIT, [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K)) are the inputs to `convert` and `t3`. With both files present, run `cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- projection --scaled --kernel chain --emu` for the checkpoint projection check on the installed libretro cores. Use `projection --from-token --kernel chain --emu` to follow a token through its embedding, 64-lane RMSNorm, query/key/value projections, rotary position encoding and packed layer-zero KV record. At position zero the same cartridge completes the feed-forward sublayer and matches the final layer-zero residual. Run `sequence --count 16 --emu` for uninterrupted greedy generation. Use `sequence --live-pad` to enter two prompts on the emulated controller and run inference directly from the cartridge tokenizer. Supply a text prefix with `--prompt`; the host encodes those IDs before assembly. Run `first-token --emu` for the isolated first greedy choice. For an agent proposal, `first-token --tools-only --emu` computes only the five legal action logits and checks their ranking against the full Rust classifier. With the tokenizer alone, `tokenize --text "Once upon a time" --emu` compares every cartridge token ID with Rust. The [math notes](docs/math.md#compact-projection-probe) record the inputs, bounds and ROM digests.

### Play the keyboard prototype

With the pinned model and tokenizer in `models/`, build a local SlowROM image:

```sh
cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- build --target terminal
```

Open `build/terminal.sfc` in a SNES emulator. Move with the D-pad, type with A, erase with B, and press Start to run. The keyboard accepts up to three letters and waits for the player. The default build computes six positions including the prompt. Use `--count 6` through `--count 256` to choose the total position budget. The answer pane scrolls after sixteen 30-character lines. The CONTEXT gauge advances one mark per position used in the 256-position cache. Use `--count 16` for a short replay or `--fastrom --out build/terminal-fast.sfc` for the other stock mapping. Existing files require `--force` to replace. The first generated piece replaces the keyboard with the result pane. Later pieces appear there as the cartridge generates them. Press B while the cartridge is writing, or from the finished result, to edit the saved draft and start another turn.

For an optional repetition-aware terminal, add `--dry` to
`build --target terminal`. For a long local session, use
`--count 256 --fastrom`. Greedy DRY scores the same 512 logits after each
position and discounts tokens that would extend a repeated phrase. The host
comparison and native memory costs are in [the math notes](docs/math.md#native-greedy-dry).

### Play the Cape Orion night watch

Build `cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- build --target midnight`
and open `build/midnight.sfc`. Press A to take the watch. Choose whether to
check the operator stamp or count the service pulses. File a correction or
leave the tape unresolved. B goes back. This first English scene contains
the authored route and both endings in a 32 KiB SlowROM. It runs without
model files. X on the watch log plays an immediate written archive line
for the clue you inspected. Add `--model-on` to build `build/midnight-live.sfc` with the
stock checkpoint. X on the watch log requests an eight-token live relay.
While the relay is receiving, the D-pad still selects either filing and
A files it immediately. B skips only the radio reply. Both editions keep the four
most recent filings in battery SRAM. Press Select on the title screen to
read the logbook, newest night first.

### Play the village notice board

Build `build --target notice-board` with the same Rust CLI and open
`build/notice-board.sfc`. Left and Right select a posting, A reads it and B
folds it away. Read the missing-kettle and evening-lamp clues, then return
the kettle to Mira. This 32 KiB cartridge is an independent consumer of
the story kit with an authored archive backend. Its controller route and a
planted bogus posting run in two emulators. [Consumer source](examples/notice_board/notice.s).
Follow the [offline maker quickstart](docs/game-maker.md) to edit a posting and replay your own cartridge.

## Core Constraints

- **65816 assembly on cart:** All ROM code is hand-written ca65 65816 assembly plus converted data tables, enforced by a 65816 auditor.
- **Rust on host:** All host tooling is Rust, mirroring ricohlm; no Python.
- **Stock cartridge only:** Plain LoROM with cartridge SRAM; SA-1 is a separate optional track.
- **No committed binaries:** ROMs, weights, and saves stay out of git and releases.

## Documentation

- [Designing games with a model on the console](docs/model-game-design.md) - worked examples, hardware tradeoffs, and tests for whether the model improves play
- [Feature Parity with ricohlm](docs/feature-parity.md) - every ricohlm feature, the Super picture, and the agent harness
- [Optimization](docs/optimization.md) - kernel rules for the 5A22 and the PPU multiplier
- [65816 Optimization Research](docs/65816-optimization.md) - cycle math, kernel designs and a ranked list for the hot loops
- [Architecture](docs/architecture.md) | [Math](docs/math.md) | [Research](docs/research.md) | [Prior Art](docs/prior-art.md) | [Roadmap](ROADMAP.md) | [Principles](PRINCIPLES.md)
- [Decisions](docs/decisions.md) | [ricohlm review](docs/ricohlm-review.md)

## License

The project code is Apache-2.0 ([LICENSE](LICENSE)). The upstream checkpoint and tokenizer are separate inputs fetched locally from [TinyLlamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K); the project license does not cover those inputs. Releases are source-only by default. Locally generated test ROMs are not release artifacts. Public ROMs or physical cartridges require a separate [release review](https://github.com/pueo-labs/tokens4snes/issues/49).
