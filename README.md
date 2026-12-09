# 5a22lm

**An open-weight transformer running on a stock Super Nintendo cartridge in 100% hand-written 65816 assembly.**

The stock Ricoh 5A22 (a 65C816 core) is planned to run the unmodified TinyStories `stories260K` checkpoint in int8 on a plain LoROM cartridge (SlowROM or FastROM), with no cloud API, no MCU, and no FPGA coprocessor. `5a22lm` is the SNES sibling of [`ricohlm`](https://github.com/pueo-labs/ricohlm), which runs the same checkpoint on a NES, and starts from it: same checkpoint, same quantization rule, same parity ladder, same structure. The SNES adds a signed hardware multiplier in the PPU, 128 KiB of work RAM, DMA and HDMA, and plain cartridge ROM mapping with no bank-switching hardware.

> **Status: docs and research only.** There is no code, no ROM, no emulator run and no measured number in this repository yet. Every speed figure below is an estimate with its arithmetic shown in [docs/math.md](docs/math.md). Nothing has run on a real console.

> **Independent homebrew, made with love for the SNES.** SNES and Super Famicom describe compatibility only; 5a22lm is not affiliated with or endorsed by Nintendo. Build locally from source and verified inputs; no Nintendo ROMs, firmware, logos, or assets are needed.

## Highlights

- **Same model, same rule as ricohlm:** unmodified `stories260K`, int8 per-row scales, verified token by token against a host integer reference.
- **Estimated speed, not measured:** about 2.6 s/token (FastROM, tuned PPU multiplier) to 4.8 s/token (SlowROM, textbook form) at position 50, against ricohlm's measured 15.1 to 21.9 s/token in emulation ([docs/math.md](docs/math.md) section 4).
- **Longer context:** 256 positions planned in 128 KiB WRAM, against 84 on the NES.
- **Feature parity and Super games:** every ricohlm feature, cartridge and game has a planned SNES counterpart, with super upgrades where the hardware supports them ([docs/feature-parity.md](docs/feature-parity.md)).
- **Honest prior art:** not the first language model on a SNES. [elya-snes](https://github.com/Scottcjn/elya-snes) runs a custom-trained ternary model at a reported several tokens per second. The question here is ricohlm's: can a standard open Llama checkpoint run as published? ([docs/prior-art.md](docs/prior-art.md))

## Quickstart

Nothing to build yet. The planned toolchain mirrors ricohlm: `ca65`/`ld65` (cc65), `cargo` (Rust), and local copies of `stories260K.bin` + `tok512.bin` (MIT, [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K)).

## Core Constraints

- **65816 assembly on cart:** All ROM code is hand-written ca65 65816 assembly plus converted data tables, enforced by a 65816 auditor.
- **Rust on host:** All host tooling is Rust, mirroring ricohlm; no Python.
- **Stock cartridge only:** Plain LoROM with cartridge SRAM; SA-1 is a separate optional track.
- **No committed binaries:** ROMs, weights, and saves stay out of git and releases.

## Documentation

- [Feature Parity with ricohlm](docs/feature-parity.md) - every ricohlm feature and cartridge, its SNES counterpart, Super games, and forced differences
- [Architecture](docs/architecture.md) | [Math](docs/math.md) | [Research](docs/research.md) | [Prior Art](docs/prior-art.md) | [Roadmap](ROADMAP.md) | [Principles](PRINCIPLES.md)
- [Decisions](docs/decisions.md) | [ricohlm review](docs/ricohlm-review.md)

## License

Apache 2.0 ([LICENSE](LICENSE)). Independent homebrew project, not affiliated with or endorsed by Nintendo. Upstream model files (`stories260K.bin`, `tok512.bin`) are separate MIT-licensed inputs not redistributed here.
