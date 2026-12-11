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
| After the last note | A keeps the take. B culls it and starts the alternate riff. Pressing both chooses Cull. The choice waits until you press a button. |
| With a keeper in the studio | A takes it outside. B culls it and returns to writing. |
| After the family hears it | A plays the complete keeper again, with a fresh lead-in. B returns home with it. |
| In either room | Start rests or wakes the musician. Rest stops playback, dims the room and keeps the caption readable. Waking starts the current take from its first note. |

Unattended, the studio holds the A or B choice after a take and stays quiet.
Nothing replays on its own. Rest and wake with Start to hear the same take
again. The family show starts only when you ask. There are two authored takes, Rain on Tin and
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
`aa7b043298f320cbd13dda9c1919598395a4965af2ea5425a974f3ee28f38f44`.
Snes9x 1.63 and Mesen-S both replayed the studio, family performance and full
encore. They also exercised an early Keep, Cull with conflicting buttons, an
alternate take, sleep during a note, waking, returning home with the keeper,
and an unattended studio that holds its choice for 520 frames without
replaying. Each checked room frame also verifies the footer controls. The
screenshots come from the Snes9x framebuffer.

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
[PCM checks](../tools/tokens4snes-cli/src/measure_listen.rs)

## Play with the cadence

The optional composition cartridge extends each studio take to two bars of
eighth notes. Listen once, press X to open the notebook, then press Left to
leave space or Right to ask the bass to answer. The musician plays the
whole phrase again. Compare the two versions of Rain on Tin below. Listen
for the first half of beat three in the second bar, about 2.3 seconds in.
Once you like a take, press A to keep it and A again to play it outside.
With the notebook open after a take, the footer shows the edit keys and,
on the line below, A KEEP and B TRY ANOTHER. The family hears the edit you
kept.

[Hear the bass answer](audio/measure-bass-answer.wav) |
[Hear the same guitarist leave space](audio/measure-leave-space.wav)

![Open studio notebook during the replay, with the bass answer on A shown beneath the guitarist](screens/measure-cadence.png)

The notebook starts with the fitted policy. Y cycles through the fitted
policy, the contour rule and the authored bass. Each audition uses the same
guitar notes, bass recording and pulse. The fitted policy reads the two
pickup notes and an earlier bass note from the finished performance. The
65816 adds six feature weights per candidate and picks a rest, G2 or A2.
Only the first eighth of bar two's third beat is editable. The SPC700
receives that event when it starts the next performance. The other fifteen
events, including the pickup and final silence, stay in the written score.

The Rust trainer fits an 84-byte perceptron table on twelve original two-bar
motifs. Six further motifs are reserved for checking the two requests.
Exact copies and transpositions are rejected across the ledger. The contour
rule leaves space on request. For a bass answer it chooses A2 after a rising
pickup, G2 after a fall, and the earlier bass pitch after a level pickup.
The authored comparison also leaves space when asked and otherwise plays the
pitch already on the page. [Scores and target edits](../test/measure/edits.tsv) |
[Training and comparisons](../tools/tokens4snes-cli/src/measure_policy.rs) |
[Cartridge chooser](../examples/good_measure/cadence.inc)

| Held-out request | Fitted | Contour rule | Authored |
| --- | ---: | ---: | ---: |
| Leave space | 6/6 | 6/6 | 6/6 |
| Bass answer | 6/6 | 6/6 | 1/6 |

These counts measure agreement with written targets. The fitted policy tied
the simple contour rule. Their Snes9x bass-answer WAVs are byte-identical
for both studio tunes, so the fitted policy stays an optional comparison. Rain gets an
A2 answer and Oak gets G2. The original written pitches were G2 and A2
respectively. Both rooms use one DSP voice. The composition build takes
2,208 bytes of ARAM, including the same two BRR instrument samples.

```sh
"$CLI" build --target good-measure --composition --out build/good-measure-composition.sfc
"$CLI" console-bench --suite measure --composition --core "$CORE" \
  --capture build/measure-cadence.png --wav build/measure-bass-answer.wav \
  --space-wav build/measure-leave-space.wav --auditions build/measure-listening
```

The 32 KiB composition cartridge has SHA-256
`7f0ab4a388564c5bced07aff39b5273f713d429f20531a969f03ca4fadf8290f`.
Snes9x 1.63 and Mesen-S replayed all twelve combinations of released tune,
chooser and request. Before each edit they also checked the open notebook's
chooser line and both footer rows. The notebook capture and linked WAVs come from Snes9x. Four diagnostic score substitutions also render each remaining
held-out motif with both fitted edits. The listener checks the DSP audio
against every note and rest. Controls try to change a locked note, submit a
stale revision and play an invalid bass. Zeroing all weights separately tests
whether a legal but irrelevant proposal fails the musical target. Another
controller route takes the fitted keeper outside and checks the replay.

For a listening comparison, supply a fresh directory to `--auditions`.
Listen to the four numbered clips for Rain, then the four for Oak. Write
down which bass reply fits best, which clips sound alike and where the
musician leaves room. Open `reveal-after-listening.tsv` after recording
your choices. Each set contains the three policies' bass answers and one
space control. Human preference results have yet to be collected. This set covers one
thumbpicked style. Section returns, softer endings and a full song with a
recognizable recurring motif remain open in issue #42.

## Cartridge budget and remaining work

The music bank uses 2,080 bytes of ARAM at $0200-$0A1F. That includes the
driver, two event lists, pitch and venue tables, the DSP directory, and 1,728
bytes for the two original one-shot BRR sounds. The Rust packer synthesizes
their attacks and decays. One DSP voice alternates the guitar and bass
patches, with echo disabled. A frame can change one 2-byte tilemap entry
for the picking hand. Scene changes transfer 1,216 bytes of background map
under forced blank. The two rooms and lettering share 544 Mode 1 tiles
(17,408 bytes), with a separate caption palette for the resting room.
[Original artwork](../tools/tokens4snes-cli/src/measure_art.rs) |
[Instrument and cartridge packer](../tools/tokens4snes-cli/src/measure.rs) |
[BRR format and end flags](https://snes.nesdev.org/wiki/BRR_samples)

The playable slice establishes one volatile keeper and a family show with a
repeatable score. The longer concert, thirteen distinct arrangements, a
listener preference study, edits beyond one bass event and a measured session
under concurrent inference remain on the roadmap. [Game design](https://github.com/pueo-labs/tokens4snes/issues/40) |
[Art and listening](https://github.com/pueo-labs/tokens4snes/issues/41) |
[Composition comparison](https://github.com/pueo-labs/tokens4snes/issues/42) |
[Runtime and memory](https://github.com/pueo-labs/tokens4snes/issues/43)
