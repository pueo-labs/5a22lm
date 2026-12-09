# Principles

## Goals

1. **Run a published open checkpoint with zero training.** `stories260K` exactly as released ([karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K), MIT), quantized by the same int8 per-row rule `ricohlm` published in its [math doc](https://github.com/pueo-labs/ricohlm/blob/main/docs/math.md). If the rule changes, the receipts change with it. Keeping the rule identical makes every result comparable with `ricohlm`.
2. **Prove every token.** The cartridge output must match a host integer reference bit for bit, and that reference must stay close to the float model by a published, measured margin. No speed number without its parity status next to it.
3. **Honest speed.** Every figure is tagged `[source]`, `[reported]` (a third party's own measurement, not reproduced here), `[measured]` (by this repo's committed tooling), `[derived]` or `[estimate]`. Speeds are NTSC only, quoted for SlowROM and FastROM separately, and never extrapolated to PAL.
4. **Real hardware, honestly.** A real-console claim is made only after a run on a real console with the cartridge or flash cart, ROM speed and console region written down. Emulator results are labeled as emulator results, and one emulator is never enough: parity must hold in at least two emulators of different lineage.
5. **Stock 5A22 first.** The baseline target has no enhancement chip. Coprocessors are separate, opt-in tracks (see [docs/decisions.md](docs/decisions.md)).
6. **Commercial capacities.** ROM and RAM sizes come from boards that existed, not theoretical maxima.
7. **Readable 65816.** One person should be able to read the forward pass end to end. Every kernel has a comment block stating its contract, its register widths, its cycle count and the math it implements.
8. **Privacy by construction.** No network, no telemetry, no analytics. The cartridge has no way to phone home and the host tools never do.
9. **Terminal look.** Green or amber text on true black. No neon, no magenta.

## Non-goals

- **Training, fine-tuning, distillation or quantization-aware retraining** in the baseline. A co-designed model (for example ternary) is a documented frontier, not this project's first question.
- **A chat assistant.** It writes tiny stories, slowly, and that is the point.
- **Speed records.** A custom model will be faster; this project optimizes only within the constraint of an unmodified open checkpoint.
- **Any compute on the cartridge beyond the cartridge's own memory and its mapping logic** in the baseline. SA-1 is a possible later track; Super FX is out of scope because it is not 65816 code.
- **Anything other than 65816 assembly on the target.** Host tooling may be any language that adds no dependencies beyond its own standard library; nothing on the cartridge may be anything else. Data tables produced by the host converter are allowed.
- **Dependencies beyond the toolchain.** The assembler and linker, one or more verification emulators, and the standard library of the host tools language. No packages, no frameworks.
- **Emulator-only shortcuts** that real boards cannot do: relying on emulator RAM sizes, unbuilt mappings or timing a real cartridge lacks.
- **Committing weights, ROM images or copyrighted firmware.**
- **Telemetry or network access of any kind.**
