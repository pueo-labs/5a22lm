# Super Pulse Deck

**Night Ferry** is an eight-bar live groove for a stock 32 KiB SlowROM cartridge. It starts playing as soon as the sampler is ready. The four rows show the kick, plucked bass, metal tick and pitched glass. The moving column is the sixteenth note you are hearing. The eight lamps above it show where you are in the phrase.

![Night Ferry performing a glass answer with the bass pinned](screens/pulse-deck.png)

| Controller | What you hear |
| --- | --- |
| A | Queue an answer for the next downbeat. The glass moves into the spaces between the beats. An unpinned bass answers a fifth higher on two steps. |
| B | Queue the original voicing. Press this before the downbeat to cancel an audition. A pinned bass keeps its current part. |
| X | Pin or release the bass you are hearing. The PIN lamp follows the switch immediately. |
| Left / Right | Queue House or Break. House leans on the half-bar kick. Break displaces the kick and metal ticks against the same bass pulse. |
| Start | Return to bar one on the next downbeat. The clock keeps running. |

Try pinning the bass with X, then pressing A just before the end of a bar. The QUEUED lamp comes on. At the downbeat it goes dark and the ANSWER lamp comes on. Listen for the change on the right while the bass holds its part. Press B to hear the original against the same rhythm. The [captured controller performance](audio/pulse-deck.wav) also includes an unpinned answer, an undo and a restart.

## Build and replay

From the repository root:

```sh
cargo build --release --manifest-path tools/5a22lm-cli/Cargo.toml
cli=tools/5a22lm-cli/target/release/5a22lm-cli
"$cli" build --target pulse-deck
"$cli" pulse-check --core /path/to/core_libretro.so --capture build/deck.png --wav build/deck.wav
```

The build produces `build/pulse-deck.sfc` without model files. A separate native SPC700 program reads its own timer, selects pitches and keys four finite BRR samples on the S-DSP. Timer 0 divides the nominal 8 kHz input by 125. Eight 64 Hz ticks make one sixteenth, for 120 BPM. Eight bars contain 128 steps. The 65816 reads the joypad and draws the SPC's committed state in Mode 1. An epoch on the audio ports publishes a complete requested voicing. The SPC applies the last accepted request on a bar boundary. [S-SMP timer and ports](https://snes.nesdev.org/wiki/S-SMP) · [S-DSP registers](https://snes.nesdev.org/wiki/S-DSP_registers)

The score and samples are original. The 6,000-byte audio RAM upload includes 2,160 BRR bytes, including one silent END block for each instrument. The remaining space holds code, the directory, control and pitch tables, and padding. Voices use dry stereo. The cartridge needs no SRAM. The linker rejects a graphics or audio image that reaches the cartridge header. The NES sibling puts its synthesizer in the NMI; the SNES composition keeps playing on its independent sound processor. [NES counterpart](https://github.com/pueo-labs/ricohlm/tree/main/examples/pulse_deck)

## Emulator receipts

The replay holds the score and renderer fixed and compares actual stereo PCM against an untouched performance on the same core. Pinning leaves the kick, bass and metal tick intact, while the glass answers on the right. Undo restores the original mix after the previous notes finish ringing. An independent route changes to Break and back, then cancels a pending edit before it can sound. Six framebuffer checks cover the committed and queued lamps, the bass pin, groove selection, bar number and every step cell. An uninterrupted 1,150-frame run follows all eight bars and the natural wrap into the next phrase.

Both emulators executed ROM SHA256 `8bd70a8557b56481bb1355ecb72aa91ddebf0286d146cc39b508b8d0dd9ae937`. The 590-frame edit route recorded 78 consecutive steps. Its four downbeat commits fell at game frames 122, 242, 362 and 482. Ten downbeats across the edit and genre routes passed the stereo energy check, including the restart. An oversized 24 KiB audio-bank control failed linking against the same header reservation.

| Exact changed PCM samples, left / right | Snes9x | Mesen-S |
| --- | ---: | ---: |
| Pinned bass, glass answer | 0 / 12,530 | 0 / 12,291 |
| Original after undo and release | 0 / 0 | 0 / 0 |
| Unpinned bass and glass answer | 8,105 / 18,256 | 8,098 / 18,077 |
| Break groove against House | 12,803 / 12,830 | 12,671 / 12,684 |

Each comparison uses its own interior window on the same core. The pending-command and cancelled-genre windows allow up to two least-significant PCM counts while the SPC services the mailbox. The linked 9.81-second Snes9x WAV contains 314,466 stereo pairs at 32,040 Hz. No phase or sample alignment between different emulators is assumed.

**Remaining model work.** This build plays authored material. Issue #13 still calls for a stock model director, replay of the same generated token IDs against Rust while this sequencer runs, and a listening comparison against the authored answers. The presented replay covers emulation. Physical playback can be checked later. [Pulse Deck issue](https://github.com/pueo-labs/tokens4snes/issues/13)

## Glass echo on the ferry

Build with `build --target pulse-deck --echo`. On this edition the glass part returns once in the right speaker, 32 ms after its original note. The kick, bass and hat stay dry. The SPC700 enables the effect at score step four, after the new echo delay has settled. The uploader clears a dedicated 4,096-byte stereo buffer at $2000 through $2FFF before playback. The cartridge uses zero feedback, a single positive FIR tap, and routes only voice three to the echo bus. [Listen to the opening bars](audio/pulse-glass-echo.wav) · [DSP register definitions and startup timing](https://snes.nesdev.org/wiki/S-DSP_registers)

Run `pulse-check --echo --core <libretro.so>` on the 32 KiB cartridge with SHA-256 `f8c5063403fbaf4b3842085e5d79cffeb1b8b8f0b9493b818f97d4ee00834de3`. One control disables the glass send. A second also removes the glass instrument from every score row, allowing the bench to isolate its dry waveform. Each core reproduced the same 21 step reports across all three boots. The isolated return correlated with the dry waveform at a lag of 1,024 output sample pairs (1.00000 on both cores, rounded to five decimals). At zero lag the correlations were -0.00478 on Snes9x and -0.00412 on Mesen-S. In the comparison window the left speaker had zero samples differing by more than two PCM counts. The right speaker had 2,601 on Snes9x and 2,599 on Mesen-S. The original dry build and its recorded performance remain reproducible.
