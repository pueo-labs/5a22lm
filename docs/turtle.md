# Super TURTLE

Take the turtle around a little pond at dawn. The upper bank passes the
reeds, the lower bank skirts a patch of clover, and the two trails meet at a
fallen willow. Stop wherever you like. There is no timer or required route.

| At the pond | Controller |
| --- | --- |
| Walk | Hold Left or Right. At either end of the pond, Up picks the reed path and Down picks the clover path. |
| Stop and listen | A makes a pencil note about the current place. Each path has its own two-note call. A new observation replaces the pencil note. |
| Change your mind | B discards the pencil note. You can keep walking. |
| Keep this visit | Press Start with a pencil note to copy it into the journal and rest. The next walk starts at the willow in the opposite season. |
| Look under the log | Stop at the east end. After the call fades, press X. Y switches between wide and close views. Hold Left or Right to drift in close view. |
| Surface | B returns to the bank with the pencil note intact. A surfaces, then listens at the log. Pressing both chooses B. |
| Read an old visit | Select shows the newest inked line. Press again for each older page. A returns to observing the pond. |

Try the reed path to the log, take a note and rest. Come back along the
clover path. The floating leaves and clover patch change with the turn of
the season. Listening at the log brings back how you reached it on the
previous visit. Walking away without keeping your new note leaves the older
journal intact. The four most recent visits survive power-off. Spring and
autumn alternate by saved visit, independently of the date.

| First walk above the reeds | Return below the clover |
| --- | --- |
| ![A small turtle rests on the upper path where reeds meet the green spring water](screens/turtle-spring.png) | ![A blue kingfisher waits on the willow branch as the turtle returns along the autumn shore](screens/turtle-autumn.png) |

Listen at 4.3 seconds for the reed call rising from 500 to 750 Hz. Near
8.4 seconds the clover route answers in the opposite order. A route change
at the junction can choose your next walk. The journal still records the
bank you actually crossed. [Stereo controller replay](audio/turtle-walk.wav)

## Beneath the willow

A school of four minnows shelters under the fallen tree. Look close and
drift right to follow the fish into a shaft of light. The controls stay
fixed on screen as the water moves behind them. You can spend as long as
you like underwater. The turtle keeps its place on the bank and nothing
is entered in the journal until you decide to keep a visit.

| Under the log | Close view, drifting right |
| --- | --- |
| ![Four minnows beneath twisted willow roots in a shaft of green light](screens/turtle-dive.png) | ![The magnified school of fish and trailing roots with controls at the foot of the picture](screens/turtle-dive-close.png) |

The dive uses a 32 by 28 map built from 193 original chunky tiles. As the
turtle walks, the cartridge unpacks 64 ROM bytes per frame into a 16 KiB
tile buffer at $7E:2000-$7E:5FFF. The pond's shortest walk to the dive
site gives it time to finish. Upon diving, the PPU reads the map from the
low VRAM bytes and the pixels from the high bytes. Y changes both matrix
scale coefficients from $0100 to $00C0, enlarging the view by four thirds.
The lettering uses ordinary sprites and stays the same size.
[Mode 7 tilemap](https://snes.nesdev.org/wiki/Tilemaps) |
[Mode 7 transform](https://snes.nesdev.org/wiki/Mode_7_transform) |
[Cartridge dive and return](../examples/turtle/dive.inc)

The game labels this an authored view with the model off. The normal image
makes its next observation after restoring Mode 1. In a separate diagnostic
cartridge, two attempted arithmetic calls during dives stop before the
first multiplier write. Requesting a thought with A on the second visit
surfaces first, then the same guarded routine multiplies 7 by 3 and reads
21 from the PPU. That diagnostic checks register ownership. A trained
narrator and a controller replay during real inference remain open.
[Shared-latch rules](optimization.md) |
[Source artwork and transform checks](../tools/5a22lm-cli/src/turtle_dive.rs)

## Cartridge

The game follows the wandering, optional observations and battery journal
of the NES sibling. This cartridge has original native-size pond and turtle
art, two joined shorelines, a scrolling layer of water beneath the reeds
and lilies, and a two-pitch SPC700 call that falls or rises with the route.
The 65816 handles the direction pad and the journal. The SPC700 plays
through the console DSP while walking continues. Observations and callbacks
are authored. The live narrator and its cancellation remain open. [NES sibling](https://github.com/pueo-labs/ricohlm/tree/main/examples/turtle)
| [Super TURTLE issue](https://github.com/pueo-labs/tokens4snes/issues/12)

```sh
"$CLI" build --target turtle --out build/turtle.sfc
"$CLI" rom-check build/turtle.sfc --turtle
"$CLI" console-bench --suite turtle --core "$CORE" \
  --capture build/turtle-spring.png --return-capture build/turtle-autumn.png \
  --dive-capture build/turtle-dive.png --close-capture build/turtle-dive-close.png \
  --wav build/turtle-walk.wav
```

The stock LoROM has 32 KiB of ROM and 2 KiB of battery SRAM. The first 32
SRAM bytes hold two alternating slots. Each records its version, visit
number, and four location-and-route facts with inverse bytes. The cartridge
invalidates the destination, fills it and writes its commit byte last.
Opening the journal and booting the cartridge are read-only.
[Game source](../examples/turtle/turtle.s) |
[Journal writer and reader](../examples/turtle/journal.inc) |
[Artwork](../tools/5a22lm-cli/src/turtle_art.rs)


## Replay evidence

The 32 KiB ROM has SHA-256
`7ebb969a32e68f852fede1ff1e999c2aa0c61e4b155cb4b3e28843e24117d031`.
A 555-frame controller replay walks the two trails, changes a route choice
at the log, crosses out a note, sleeps and reads the previous visit. The
checks compare the source artwork to the rendered banks, the walking and
resting turtle, and the kingfisher at the remembered return. The water
moves between still frames while the shore stays in place. Six stereo
windows check the distinct calls and quiet periods.

The dive replay also attempts entry from the wrong bank, during a step and
during an audible call. It checks all 40,960 pixels above the control panel
against the source at normal scale and at maximum rightward drift in close
view. It reads the journal on the frame immediately after the B exit, walks
on the frame immediately after the A exit, checks the restored call in
stereo and verifies that diving alone changes no battery byte.

The sprite check caught Mesen-S displaying only the first 8 by 8 pixels of
the turtle. The cartridge now sets both OAM address registers explicitly and
writes the high-table size flags as a pair during VBlank. Both emulators
draw the full 16 by 16 sprite. [SNESdev PPU memory access](https://snes.nesdev.org/wiki/Reading_and_writing_PPU_memory)

The journal bench records the actual destination and byte for every store in
an instrumented cartridge. It confirms the final SRAM matches the normal
cartridge, then boots the normal cartridge with each intermediate battery
image. The 39 cut points cover an empty journal, its second slot and
replacement of an older slot. Separate cases scroll back, discard a note,
fall back from a corrupted record, and select day zero after day 255.
[Stereo, framebuffer and journal checks](../tools/5a22lm-cli/src/turtle.rs)
