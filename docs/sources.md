# Sources

Primary or reference sources first. "Used for" says which claims in this repo rest on each.

## SNES hardware

| Source | Used for |
| --- | --- |
| [SNESdev Wiki: Timing](https://snes.nesdev.org/wiki/Timing) | master clock, 6/8/12-clock cycles, DRAM refresh, frame and vblank clock counts, DMA clocks per byte |
| [SNESdev Wiki: Memory map](https://snes.nesdev.org/wiki/Memory_map) | LoROM, HiROM, ExHiROM maps, WRAM banks and mirror |
| [SNESdev Wiki: Multiplication](https://snes.nesdev.org/wiki/Multiplication) | 5A22 unsigned 8x8, PPU signed 16x8, wait states, latch hazard, no multiply instruction |
| [SNESdev Wiki: ROM header](https://snes.nesdev.org/wiki/ROM_header) | header layout, ROM and RAM size bytes, checksum |
| [SNESdev Wiki: Tools](https://snes.nesdev.org/wiki/Tools) | assembler and emulator landscape, Mesen debugging with ca65 |
| [SNESdev Wiki: Super FX](https://snes.nesdev.org/wiki/Super_FX) | Super FX summary |
| [fullsnes (nocash SNES specs)](https://problemkaputt.de/fullsnes.htm) | memory map speeds, MEMSEL, multiply and divide registers, SA-1 and GSU register-level facts, SRAM mapping, game counts, header details |
| [WDC W65C816S datasheet](https://www.westerndesigncenter.com/wdc/documentation/w65c816s.pdf) | instruction cycle counts and the absence of a multiply instruction |
| [SA-1, Super Famicom Development Wiki](https://wiki.superfamicom.org/sa-1) | SA-1 speed, I-RAM, BW-RAM, what the SA-1 can and cannot see |
| [Super FX cycle times, Super Famicom Development Wiki](https://wiki.superfamicom.org/super-fx-cycle-times) | GSU instruction timing |

## Toolchain, emulators, carts

| Source | Used for |
| --- | --- |
| [cc65 / ca65 docs](https://cc65.github.io/doc/ca65.html), [cc65 repository](https://github.com/cc65/cc65) | 65816 support, Zlib license, `sim65` limited to 6502 and 65C02 |
| [asar](https://github.com/RPGHacker/asar), [WLA-DX](https://github.com/vhelin/wla-dx) | alternative assemblers |
| [MesenCE](https://github.com/nesdev-org/MesenCE) (GPL-3.0) | SNES-capable emulator, release 2.2.1 of Jun 5 2026 |
| [ares](https://github.com/ares-emulator/ares), [bsnes](https://github.com/bsnes-emu/bsnes) | accuracy-focused emulators |
| [FXPAK Pro](https://krikzz.com/our-products/cartridges/fxpak-pro.html), [sd2snes project](https://sd2snes.de/blog/about) | flash cart ROM size and coprocessor support (vendor claims) |

## Model and tokenizer

| Source | Used for |
| --- | --- |
| [karpathy/tinyllamas](https://huggingface.co/karpathy/tinyllamas) (MIT) | `stories260K`, `tok512.bin`, `stories15M` and larger, file sizes |
| [karpathy/llama2.c](https://github.com/karpathy/llama2.c) (MIT) | checkpoint format, config table, tokenizer size for the 32,000 vocabulary |

## Related projects

| Source | Used for |
| --- | --- |
| [pueo-labs/ricohlm](https://github.com/pueo-labs/ricohlm) | the NES project: quantization rule, parity ladder, budgets, measured NES speeds |
| [Scottcjn/elya-snes](https://github.com/Scottcjn/elya-snes), [project page](https://elyanlabs.ai/snes-llm.html) | reported per-MAC costs and SNES token rates |
| [vabruzzo/snes-gpt](https://github.com/vabruzzo/snes-gpt) | SNES name-generator prior art |
| [ErikPelli/nes-ai](https://github.com/ErikPelli/nes-ai), [sadovsky/mNESt](https://github.com/sadovsky/mNESt) | NES neural-net prior art |

## Not reachable this session

The NESdev Wiki returned an access error to automated fetches, so no NES-side clock fact is taken from it. The SNES Development Manual (Nintendo's official book) was not consulted; every SA-1 figure that depends on it is marked unverified in [hardware-budget.md](hardware-budget.md).
