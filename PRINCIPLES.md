# Principles

## Purpose

Tokens4SNES is a reference for running and integrating machine-learning models on a stock Super Nintendo. The first priority is the reusable part: the tools that train and fit custom models to the console, the evals that measure them, the integer reference that checks every native result, and the patterns for wiring a model into play. Original games come second and are held to a high bar. Each one explores a pattern and should be worth playing on its own.

The main line is custom models designed for this console, and tools that let others design and train their own. The published `stories260K` checkpoint is one reference option: it is easy to validate, so it anchors the text path's parity and evals. A custom model becomes a cartridge's default once it fits the board and beats the reference on the documented evals. Everything is written in two languages: 65816 and SPC700 assembly on the console, Rust on the host for training, conversion, evals and verification.

## Goals

1. **Custom models built for the console, plus a reference.** The project designs, trains and quantizes its own models in Rust to fit the console's ROM, work RAM and cycle budget, and ships the tools so others can do the same. The published `stories260K` checkpoint stays available exactly as released as an easy-to-verify reference, quantized by a rule written down in [docs/math.md](docs/math.md). If a rule changes, the receipts change with it.
2. **Prove every token.** The cartridge output must match a host integer reference bit for bit, and the integer reference must stay close to the float model by a published, measured margin. No speed number without its parity status next to it.
3. **Real hardware, honestly.** Real-hardware claims are made only after a run on a real console, with the board, ROM speed (SlowROM or FastROM) and flash cart or EPROM setup written down. Emulator results are labeled as emulator results.
4. **Period hardware only.** Plain LoROM or HiROM cartridges, plus the cartridge SRAM of commercial boards. Their capacities are taken from the commercial boards that existed, not from theoretical maxima. Coprocessor cartridges (SA-1) are a separate optional track, labeled as such.
5. **Readable 65816.** One person should be able to read the forward pass end to end. Every kernel has a comment block stating its contract, cycle count and the math it implements.
6. **Period picture.** The console's own 15-bit color, in the range of a 1991-1995 game: a field, an ink, and a highlight. No neon, and no phosphor terminal.

## Non-goals

- Changing the published reference checkpoint. Custom models from the [model lab](docs/model-lab.md) are separately identified, so the reference stays reproducible.
- Claims of general conversational competence without a held-out dialogue evaluation.
- Speed records for their own sake. Custom models can trade size and format for speed (elya-snes reports several tokens per second with a custom ternary model); here every speed result stays paired with its parity tier and an eval that shows what the trade cost in quality.
- Any compute in the cartridge beyond its memory and mapping logic, in the baseline.
- Emulator-only shortcuts that would not run on hardware (relying on emulator RAM sizes, unbuilt mappings or timing that real boards do not have).
- Committing weights, ROM images or copyrighted firmware.
- Host tooling in any language other than Rust. The repository is native assembly on the cartridge (65816 for gameplay and inference, SPC700 for audio) and Rust on the host, with no Python and no shell scripts beyond trivial CI glue. Rust crates are limited to the two `ricohlm` uses (`sha2`, `flate2`) and only where the same need exists ([docs/decisions.md](docs/decisions.md), D8).
