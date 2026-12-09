# 5a22lm

**An open-weight transformer running on a stock Super Nintendo cartridge in 100% hand-written 65816 assembly.**

The stock Ricoh 5A22 (a 65C816 core) is planned to run the unmodified TinyStories `stories260K` checkpoint in int8 on a plain LoROM cartridge (SlowROM or FastROM), with no cloud API, no MCU, and no FPGA coprocessor. `5a22lm` is the SNES sibling of [`ricohlm`](https://github.com/pueo-labs/ricohlm), which runs the same checkpoint on a NES, and starts from it: same checkpoint, same quantization rule, same parity ladder, same structure. The SNES adds a signed hardware multiplier in the PPU, 128 KiB of work RAM, DMA and HDMA, and plain cartridge ROM mapping with no bank-switching hardware.

> **Status: Wave 2 logical tables, Wave 3 kernels in progress.** A blank SlowROM LoROM, the Rust CLI, canonical int8 tables, the integer-versus-float gate, and the first 65816 kernels are in the tree. The cartridge has no packed weights. A 512-logit sampler scan matches the integer reference, and its kept top-k list is at most 8. A short-row textbook rescale matches the integer reference and does not choose the packed-ROM multiply form. The 512-piece cartridge encoder and the games are not built. The tokenizer bench matches a 12-piece vocabulary. Every speed figure below is an estimate with its arithmetic shown in [docs/math.md](docs/math.md). Nothing has run on a real console.

> **Independent homebrew, made with love for the SNES.** SNES and Super Famicom describe compatibility only; 5a22lm is not affiliated with or endorsed by Nintendo. Build locally from source and verified inputs; no Nintendo ROMs, firmware, logos, or assets are needed.

## Highlights

- **Same model, same rule as ricohlm:** unmodified `stories260K`, int8 per-row scales, verified token by token against a host integer reference.
- **Estimated speed, not measured:** about 2.6 s/token (FastROM, tuned PPU multiplier) to 4.8 s/token (SlowROM, textbook form) at position 50, at the 5% overhead assumption. The same clocks at ricohlm's 15% are about 2.8 to 5.2 s. ricohlm measured 15.1 to 21.9 s/token in emulation ([docs/math.md](docs/math.md) section 4).
- **Longer context:** 256 positions planned in 128 KiB WRAM, against 84 on the NES.
- **Same games, SNES picture, full agent harness:** every ricohlm cartridge comes back as a Super version, redrawn with 4bpp layers and sprites. The terminal and Midnight Signal stay phosphor. The agent work is context, constrained tools, and evals, not a chat box ([docs/feature-parity.md](docs/feature-parity.md)).
- **Honest prior art:** not the first language model on a SNES. [elya-snes](https://github.com/Scottcjn/elya-snes) runs a custom-trained ternary model at a reported several tokens per second. The question here is ricohlm's: can a standard open Llama checkpoint run as published? ([docs/prior-art.md](docs/prior-art.md))

## Quickstart

Requires `ca65`/`ld65` from cc65 V2.19 and `cargo`. The model files are not needed for the blank ROM.

```bash
cargo test --manifest-path tools/5a22lm-cli/Cargo.toml
cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- all
```

`all` audits the tree, builds `build/blank.sfc`, runs `mac-check`, runs `t0`, runs the lineage context check, runs the model-free tools rule, runs the model-free prefix rule, runs the model-free stress rule, and runs hygiene. It does not need the model. `tools` is the 200-point lineage receipt and is not part of `all`. `prefix` is the lineage KV blob receipt: three prefixes, 32 greedy tokens, and the KV CRC match a cold prefill. Resume is a copy plus the last prefix token. The blob is not a ROM bank. It is not part of `all`. `stress` is one teacher-forced prompt through position 255, then cold fill, a resident prefix blob, and a token-id replay. Replay is not a warm hit. The token-id save stores the model SHA-256 and the tokenizer SHA-256 and rejects a mismatch. It is not part of `all`. `t0` matches CRC-16, the LFSR, signed argmax, softmax, SwiGLU, RoPE, RMSNorm, the short-row sampler, a synthetic BPE tokenizer, and a 512-logit sampler scan to the integer reference. The scan walks every logit. The kept top-k list is at most 8. A short-row rescale after the textbook PPU dot matches the integer reference. Rows are at most 4, and that bench does not choose the packed-ROM multiply form. `mac-check` assembles one matrix bench and matches three PPU multiply forms to the integer dot product. Its clock totals are the host bus model, not a seconds-per-token figure. `stories260K.bin` and `tok512.bin` (MIT, [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K)) are the inputs to `convert` and `t3`. Those verbs write and check canonical-v1 tables ([docs/math.md](docs/math.md) section 2.1). They are not part of `all`, and their pinned-checkpoint tests skip when the files are absent. `prefill` checks that skipping final RMSNorm and the classifier during prompt prefill keeps the KV CRC and the greedy token ids. Its host wall time is not a console time. It is not part of `all`. `doctor --model` and `--tokenizer` check their pinned SHA-256. The tables are not a ROM bank map.

## Core Constraints

- **65816 assembly on cart:** All ROM code is hand-written ca65 65816 assembly plus converted data tables, enforced by a 65816 auditor.
- **Rust on host:** All host tooling is Rust, mirroring ricohlm; no Python.
- **Stock cartridge only:** Plain LoROM with cartridge SRAM; SA-1 is a separate optional track.
- **No committed binaries:** ROMs, weights, and saves stay out of git and releases.

## Documentation

- [Feature Parity with ricohlm](docs/feature-parity.md) - every ricohlm feature, the Super picture, and the agent harness
- [Optimization](docs/optimization.md) - kernel rules for the 5A22 and the PPU multiplier
- [65816 Optimization Research](docs/65816-optimization.md) - cycle math, kernel designs and a ranked list for the hot loops
- [Architecture](docs/architecture.md) | [Math](docs/math.md) | [Research](docs/research.md) | [Prior Art](docs/prior-art.md) | [Roadmap](ROADMAP.md) | [Principles](PRINCIPLES.md)
- [Decisions](docs/decisions.md) | [ricohlm review](docs/ricohlm-review.md)

## License

Apache 2.0 ([LICENSE](LICENSE)). Independent homebrew project, not affiliated with or endorsed by Nintendo. Upstream model files (`stories260K.bin`, `tok512.bin`) are separate MIT-licensed inputs not redistributed here.
