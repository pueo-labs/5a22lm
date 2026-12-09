# 5a22lm

**An open-weight transformer running on a stock Super Nintendo cartridge in 100% hand-written 65816 assembly.**

`5a22lm` is the SNES sibling of [`ricohlm`](https://github.com/pueo-labs/ricohlm), which runs the unmodified TinyStories `stories260K` checkpoint on a NES. The SNES CPU is the Ricoh 5A22, a 65C816 core with joypad I/O and a built-in 8x8 multiplier and divider. The goal is the same checkpoint, quantized by the same written rule, on a console that has a real hardware multiplier, 128 KiB of work RAM and plain cartridge ROM mapping with no bank-switching hardware.

> **Status: docs and research only.** There is no code, no ROM, no emulator run and no measured number in this repository yet. Every speed figure below is an estimate with its arithmetic shown in [docs/hardware-budget.md](docs/hardware-budget.md). Nothing has run on a real console.

## Why the SNES

| Question | NES (`ricohlm`) | SNES (`5a22lm`, planned) |
| --- | --- | --- |
| Multiply | none; quarter-square tables, or MMC5's unsigned 8x8 | signed 16x8 to 24 bit in the PPU multiplier, readable immediately, plus an unsigned 8x8 in the 5A22 |
| Work RAM | 2 KiB internal plus 32 KiB battery PRG-RAM in 8 KiB bank windows | 128 KiB WRAM in one continuous range, plus optional cartridge SRAM |
| Weight ROM access | mapper bank switching (MMC1 or MMC5) | plain LoROM, 24-bit addressing, no bank-switching registers |
| Context | 84 positions (KV cache limited by RAM) | about 256 planned, 337 at most in WRAM alone (estimates) |
| Speed at position 50 | 15.1 to 21.9 s/token, measured in emulation by `ricohlm` | about 2.6 to 4.8 s/token, **estimated** |

Sources and math for every row are in [docs/hardware-budget.md](docs/hardware-budget.md).

## The honest goal

Run `stories260K` exactly as published, int8 with per-row scales, token for token against a host integer reference, on a stock 5A22 with no enhancement chip. Report speed with its parity status next to it, label emulator results as emulator results, and say plainly when something is an estimate.

This is not the first language model on a SNES. [elya-snes](https://github.com/Scottcjn/elya-snes) runs a custom-trained ternary model at a reported several tokens per second, and [snes-gpt](https://github.com/vabruzzo/snes-gpt) runs a 4,064-parameter name generator. What this project adds is the question `ricohlm` asks: can a standard open Llama checkpoint, never designed for the console, run as published? See [docs/prior-art.md](docs/prior-art.md).

## What carries over and what changes

See [docs/lessons-from-ricohlm.md](docs/lessons-from-ricohlm.md). In short: the quantization rule, the parity ladder (kernel, layer, token, model fidelity), the receipts discipline and the "emulator is not hardware" labeling carry over. The mapper, the multiply kernel, the KV layout, the save format and the headless test harness all change.

## Documents

- [PRINCIPLES.md](PRINCIPLES.md): goals and non-goals
- [ROADMAP.md](ROADMAP.md): small milestones, each with an exit test
- [docs/hardware-budget.md](docs/hardware-budget.md): cited SNES numbers, ROM, RAM and speed math
- [docs/decisions.md](docs/decisions.md): design calls and why
- [docs/lessons-from-ricohlm.md](docs/lessons-from-ricohlm.md): review of `ricohlm` and what this repo takes from it
- [docs/prior-art.md](docs/prior-art.md): earlier language models and neural nets on SNES and other 8 and 16-bit machines
- [docs/sources.md](docs/sources.md): every source, with what it is used for

## License

Apache 2.0 ([LICENSE](LICENSE)). Independent homebrew project. SNES and Super Famicom describe compatibility only; this project is not affiliated with or endorsed by Nintendo, and uses no Nintendo ROMs, firmware or assets. Upstream model files are separate MIT-licensed inputs ([karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas)) and are not redistributed here.
