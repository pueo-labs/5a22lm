# A Good Measure

Boot into the home studio and let the first take play. Rain sits on the window
behind the desk. The guitarist picks three rising notes, leaves a space and
lets the bass answer. Once you have heard the whole take, you can keep it for
the family or try another. A keeper lasts for this powered session.

[Listen to the studio take and the backyard performance](audio/measure-session.wav).
The recording is the unedited stereo output of a 500-frame controller replay
on Snes9x 1.63. The first note starts about 0.07 seconds in. The backyard take
starts at about 4.33 seconds.

| Home studio | Family set |
| --- | --- |
| ![A musician with a guitar in a lamp-lit studio beside a rain-streaked window](screens/measure-studio.png) | ![The same guitarist on a wooden backyard platform beneath a string of lights, with four family members listening](screens/measure-yard.png) |

## One evening

| When | Controller action |
| --- | --- |
| While the take plays | Listen hands-free. X opens or closes the notebook. The picking hand follows the actual notes. |
| After the last note | A keeps the take. B culls it and starts the alternate riff. Pressing both chooses Cull. |
| With a keeper in the studio | A takes it outside. B culls it and returns to writing. |
| After the family hears it | A plays the complete keeper again, with a fresh lead-in. B returns home with it. |
| In either room | Start rests or wakes the musician. Rest stops playback, dims the room and keeps the caption readable. Waking starts the current take from its first note. |

Unattended, an unkept take repeats after 120 quiet video frames. The family
show starts only when you ask. There are two authored takes, Rain on Tin and
Hollow Oak. Each has twelve steps, nine attacks and three rests. Cold boot
starts with Rain on Tin and an empty keeper. The cartridge has no SRAM.

![The lamp and room colors are dimmed while the musician rests, with the wake control still legible](screens/measure-rest.png)

## Build and replay

Use the repository CLI and the path to a staged SNES libretro core.

```sh
"$CLI" build --target good-measure --out build/good-measure.sfc
"$CLI" console-bench --suite measure --core "$CORE" \
  --capture build/measure-studio.png --rest-capture build/measure-rest.png \
  --yard-capture build/measure-yard.png --wav build/measure-session.wav
```

The stock 32 KiB SlowROM cartridge is
`f6899a51dbab15fbf498669b9c10dd2c4887394cf5431ab0e37b294e6ae9a24d`.
Snes9x 1.63 and Mesen-S both replayed the studio, family performance and full
encore. They also exercised an early Keep, Cull with conflicting buttons, an
alternate take, sleep during a note, waking, returning home with the keeper,
and two unattended takes. The screenshots come from the Snes9x framebuffer.

The sound CPU owns the time. Timer 0 divides its nominal 8 kHz clock by 125,
then advances the phrase every 16 ticks. The 65816 sends a venue and take
through an acknowledged command port. The SPC700 keys the DSP directly,
then reports its event index and actual note to the game. On the backyard
route, both emulators reported steps at video frames 1, 16, 31, 46, 61, 76,
91, 106, 121, 136, 151 and 166 relative to the start command.
[SPC700 score player](../src/audio/measure.spcasm) |
[Game and controller source](../examples/good_measure/measure.s) |
[S-SMP timers and ports](https://snes.nesdev.org/wiki/S-SMP)

An independent stereo check detects the attacks in the recorded audio,
measures their times against the score and compares pitch energy at the
five possible notes. Rain on Tin runs A3, C4, E4, rest, C4, A3, G2, rest,
A3, E4, A2, rest. The yard uses the same notes with a quieter left channel.
Snes9x peak levels were 5120/5120 at the desk and 3901/5729 outside.
Mesen-S measured 5247/5247 and 3997/5872. Each captured note cleared the
audibility floor, stayed below clipping and left a quiet tail. Changing the
first note in the resident score to C4 made the listener reject the altered
cartridge at the first attack. The ears still decide whether the tone and
arrangement are worth keeping.
[PCM checks](../tools/5a22lm-cli/src/measure_listen.rs)

## Cartridge budget and remaining work

The music bank uses 2,080 bytes of ARAM at $0200-$0A1F. That includes the
driver, two event lists, pitch and venue tables, the DSP directory, and 1,728
bytes for the two original one-shot BRR sounds. The Rust packer synthesizes
their attacks and decays. One DSP voice alternates the guitar and bass
patches, with echo disabled. A frame can change one 2-byte tilemap entry
for the picking hand. Scene changes transfer 1,216 bytes of background map
under forced blank. The two rooms and lettering share 544 Mode 1 tiles
(17,408 bytes), with a separate caption palette for the resting room.
[Original artwork](../tools/5a22lm-cli/src/measure_art.rs) |
[Instrument and cartridge packer](../tools/5a22lm-cli/src/measure.rs) |
[BRR format and end flags](https://snes.nesdev.org/wiki/BRR_samples)

The playable slice establishes one volatile keeper and a family show with a
repeatable score. The longer concert, thirteen distinct arrangements, a
blind listening comparison, model-generated edits and a measured session
under concurrent inference remain on the roadmap. [Game design](https://github.com/pueo-labs/tokens4snes/issues/40) |
[Art and listening](https://github.com/pueo-labs/tokens4snes/issues/41) |
[Composition comparison](https://github.com/pueo-labs/tokens4snes/issues/42) |
[Runtime and memory](https://github.com/pueo-labs/tokens4snes/issues/43)
