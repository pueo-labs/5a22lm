# Make a Notice Board cartridge

Stage the release build of `5a22lm-cli`, ca65 and ld65 on PATH, and a locally installed SNES libretro core. A shell variable named CLI below points to the executable. The starter includes all assembly, the linker map and five independently editable screen expectations. The CLI supplies the dusk room artwork. The cartridge fits one 32 KiB LoROM bank. The shared controller occupies 28 bytes at direct page $1200. The room uses 4bpp tiles, one tilemap and 16 colors. This scene uses the authored archive and needs no model files, credentials or connection.

```sh
CLI="$PWD/tools/5a22lm-cli/target/release/5a22lm-cli"
CORE=/usr/lib/libretro/snes9x_libretro.so
"$CLI" game-maker scaffold --project my-village
"$CLI" game-maker verify --project my-village --core "$CORE" --out first-replay
```

Change the line labeled `lamp` in `my-village/examples/notice_board/notice.s` to `THE HANDLE IS UNDER THE LAMP`, retaining its assembly directive and quotes. Change the third line of `my-village/test/notice/captions.txt` to that same text. Use up to 28 uppercase letters, spaces or periods per line.

```sh
"$CLI" game-maker verify --project my-village --core "$CORE" --out edited-replay
"$CLI" game-maker verify --project my-village --core "$CORE" --out repeat-replay
cmp edited-replay/notice.sfc repeat-replay/notice.sfc
cmp edited-replay/receipt.txt repeat-replay/receipt.txt
```

Each run rebuilds from the named assembly, plays the route with a controller and checks the rendered captions, room pixels and clue state. A deliberately invalid posting must leave the ending locked. The verifier also drives 31 mixed-controller checkpoints with seed 5A22, including all twelve buttons, held presses and conflicting actions. At every checkpoint it compares the three HUD rows and the authored clue and ending state. The scaffold regression check plants reversed A+B priority and requires this route to reject the changed cartridge. The receipt identifies the ROM, emulator core, buttons, frame numbers and capture. Open `notice.ppm` to see the edited line at frame 48. The frame numbers describe this replay on an emulator. A player can read at their own pace.

A caption mismatch after a source edit gives the first differing pixel. Check the expected caption against the intended story beat. If assembly fails, check that both ca65 and ld65 are installed; a linker segment overflow means code and assets exceeded the bank map. Each receipt directory must be fresh so earlier captures remain available. For a second emulator, repeat the command with its core and a new receipt directory.

## Plan a SNES follow-on

Point the CLI at one of the twelve named game directories in a staged Tokens4NES checkout. Each brief identifies its assembly input by digest and records a player interaction to keep, a scene to redraw for the SNES and a controller regression to run. Proposed functionality still needs a cartridge and a replay.

```sh
"$CLI" game-maker lineage --source ../Tokens4NES/examples/comet_dispatch --out comet-plan.md
```

The [game design field guide](model-game-design.md) covers grounded lines, bounded creative suggestions and intermissions. The same workflow is available as an optional [repository-local maker skill](../skills/5a22lm-game-maker/SKILL.md).

For another backend, follow the [65816 kit guide](kit-guide.md) for prompt-bank addressing, fragment ownership and cancellation during a step.
