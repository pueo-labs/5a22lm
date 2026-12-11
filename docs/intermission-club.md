# Super Intermission Club

Pick a premise, give it a setup and let the room breathe. At the matinee a
snail delivers the mail and a moth ushers the audience to its seats. At the
last train cabaret a suitcase travels alone and the station clock asks for
a raise. Each set has three beats. The final line depends on whether you
can call back the premise this audience actually heard.

| Acorn Hall matinee | Last Train Cabaret |
| --- | --- |
| ![The emcee delivers the snail postman's punchline to the crowd beneath the green curtains of a miniature woodland theater](screens/intermission-matinee.png) | ![Station windows and a clock overlook the late show's suitcase callback. The back row asks for an encore](screens/intermission-cabaret.png) |

| Controller | On stage |
| --- | --- |
| Left or Right | Pick one of two premises. After the tag, pick the thing to call back. |
| A | Open the set, deliver its tag, then land the callback. Press again after the ending for a fresh set. |
| B | Fold the set or leave the set list. |
| Select | Change rooms. The curtain, background and audience change together. A pending line and its sound end at the door. |
| Start | File a finished set in the current room. |
| X | Open the room's three most recent filed sets. Left or Right cycles the pages. |

The front row tips its hats during the pause. Deliver the next line once
the prompt changes. Holding A through the pause leaves the next beat in
your hands. A fresh early A gets a reminder. The right callback brings
up the back row, and the wrong one gets a folding chair and silence.
In the stereo recording the tag gets a double clap, followed by a second
reaction when the callback lands. [Listen to the matinee set](audio/intermission-matinee.wav)

## Cartridge

The [NES Intermission Club](https://github.com/pueo-labs/ricohlm/tree/main/examples/intermission_club)
supplies the three-press performance, separate all-ages and late rooms,
and immediate cancellation. This 32 KiB LoROM has original sets, two Mode 1
background layers, a 16 by 16 emcee, ten audience sprites with two costume
palettes and a finite BRR double handclap. One room gives the line 22
gameplay fields and the other gives it 30. Both can wait indefinitely for
the next press. The SNES DSP plays the room's applause from an original
sample; the cabaret plays it at a higher pitch.

```sh
"$cli" build --target intermission-club --out build/intermission.sfc
"$cli" rom-check build/intermission.sfc --intermission
"$cli" console-bench --suite intermission --core "$core" \
  --capture build/intermission-matinee.png --late-capture build/intermission-cabaret.png \
  --wav build/intermission-matinee.wav
```

Each room owns two nine-byte records, 16 bytes apart in the 2 KiB battery.
Each record has a room-specific commit marker, a generation, three premise
and ending IDs, and the four complementary bytes. Zero denotes an empty
history entry. Start invalidates the destination first and commits it last.
The next boot selects the latest valid generation for that room. These IDs
refer to authored lines; no language model runs in this edition.

The controller bench plays all four setups to both endings. It compares
38,912 stage pixels per captured frame against the original two layers,
the emcee and all ten audience members. It checks the two encore poses,
the quiet pose, held and fresh A edges, stereo reactions and a room switch
during an audible tag. A diagnostic that deliberately retains the old
pause must fail the isolation check. The save bench traces every actual
store across five commits, reboots the ordinary cartridge at all 50 cut
points, checks the displayed set lists and tries loading the other room's
otherwise valid records.

The next experiment is an optional bounded generated tag compared with this
authored answer and an unrelated premise at the same pacing. Its measured
wait, permitted room vocabulary and listener preference remain open.
[Native performance](../examples/intermission_club/club.s) |
[Set list format](../examples/intermission_club/club_list.inc) |
[Two-core replay](../tools/5a22lm-cli/src/club.rs) |
[Game issue](https://github.com/pueo-labs/tokens4snes/issues/9)
