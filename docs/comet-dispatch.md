# Super Comet Dispatch

You have three contacts to bring home on the night watch. The cold blue comet
turns amber as it enters the brackets. Move the lit beacon onto its lane and
press A before it leaves the far bracket. Each lamp above the chart records
one successful redirect. An early press or a wrong lane gives you another
chance on the same approach. A missed contact leaves that lamp dark and the
next contact still flies.

![A gold beacon watches the first comet enter the north gate below a ringed moon](screens/comet-dispatch.png)

| When | Controls |
| --- | --- |
| Before launch | Hold Y to magnify the orbital chart. Release to restore the full chart. A launches. |
| In flight | Up or Down moves the beacon one lane per press. A redirects. Steering and firing can share a frame. |
| After the third contact | Read the number saved. A clears the old log and launches another shift. |

## The cartridge

The 32 KiB stock SlowROM uses the 65816 for the entire shift. This edition
needs no checkpoint, battery or enhancement chip. The NES game contributed
its three lanes, three-frame movement and eight-column capture window.
The SNES chart has original chunky Mode 7 tiles, a banded moon and radio
station skyline. Holding Y before launch changes the map's affine scale. In
flight the chart stays at one-to-one scale so the brackets keep their
positions. Contacts and beacons are background tiles. Updating them uses no
objects or sprite slivers. The 65816 sends gate and redirect events to the
SPC700, which plays a low or high cue. Each tone lasts six game frames
unless the next cue replaces it sooner.
[Cartridge source](../examples/comet_dispatch/dispatch.s) |
[Chart art and controller replay](../tools/5a22lm-cli/src/comet.rs) |
[NES routing reference](https://github.com/pueo-labs/Tokens4NES/blob/117d738/examples/comet_dispatch/comet_dispatch.inc) |
[Mode 7 tilemap layout](https://snes.nesdev.org/wiki/Tilemaps)

## Build and replay

Use the repository CLI and the path to a staged SNES libretro core.

```sh
"$CLI" build --target comet-dispatch --out build/comet-dispatch.sfc
"$CLI" console-bench --suite comet --core "$CORE" --capture build/comet-approach.png
```

Both Snes9x 1.63 and Mesen-S played the same image, SHA-256
`2882273444d714ade3d358cf73c30d24138657a8786117d899cd7bf86604c617`.
The suite boots a fresh cartridge for each controller route. Nine routes
check the magnified chart, first approach, early input, wrong lane, sustained
traffic, three saves, three misses, recovery after a miss and a fresh shift.
In the busiest input test, 180 alternating single-frame Up and Down edges
arrived over 180 consecutive flight frames. The perfect run took 138 active
frames after launch. Its three A edges and two Down edges set the three
lamps. Both cores reproduced the two-save recovery and all-miss reports.

The suite checks the result lines against the native glyphs. It compares
the complete survey image at frame 16 and approach image at frame 64 in
five-bit RGB channels. The committed PNG is the actual Snes9x approach
frame. The two cores expand native colors to eight-bit channels slightly
differently. Stereo PCM checks on each core detect the three high redirect
cues at about 750 Hz, with silence before the first and after the last.

The result screen currently reports the authored flight outcome. Issue #5
still calls for a model-generated sign-off grounded in a specific flight,
a measured Mode 1 background-inference comparison, two simultaneous
contacts with recoveries, and a player comparison of model and authored
sign-offs. These emulator receipts cover the single-contact, three-wave
cartridge. [Flight roadmap](https://github.com/pueo-labs/tokens4snes/issues/5)
