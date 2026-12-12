# Afterimage Sessions

The River Room plays an original sixteen-bar house set on a stock 32 KiB LoROM. Press **A** to hear the kick return on bar nine. Press **B** to leave it out for two more bars. Listen for the bass changing its answer to the glass motif as the bridge lights come back. The desk names the chosen take, EARLY RETURN or LATE RETURN, beside the room title. **Start** replays the current take from the opening. Before a take is chosen, Start shows PRESS A OR B FIRST. **X** stops playback and returns to the take selector.

![The River Room at dusk, with the bar lamps and The Return on the listening desk](screens/afterimage-sessions.png)

[Listen to the break and kick-led return](audio/afterimage-return.wav). The excerpt comes from the cartridge's stereo output. Play the ROM to hear the opening, the last variation and the ending.

## Build and replay

```sh
cargo build --release --manifest-path tools/tokens4snes-cli/Cargo.toml
cli=tools/tokens4snes-cli/target/release/tokens4snes-cli
"$cli" build --target afterimage-sessions
"$cli" afterimage-check --core /usr/lib/libretro/snes9x_libretro.so
"$cli" afterimage-check --core /usr/lib/libretro/mesen-s_libretro.so
```

The 65816 uploads a 6,000-byte sound image at startup, reads the controller and draws the river room. The SPC700 owns the step clock, programs pitches and triggers the four resident kick, bass, hat and glass instruments shared with [Pulse Deck](pulse-deck.md). Both takes use the same pitches and attacks except for eight omitted kick hits. The display reads the actual trigger mask and step returned by the audio CPU. The original Mode 1 scene, score and synthesized BRR kit are built from repository sources. The board uses no battery or expansion chip.

The replay checks both full 256-step trigger logs, verifies the ending settles, and compares the stereo waveforms before, during and after the changed return. The transport check also stops a take, chooses the other one and restarts it from the controller. At each checkpoint it compares the chapter strip and the take name with the original lettering pixel for pixel, and it checks the hint after Start at the selector. Snes9x and Mesen-S both ran ROM SHA-256 `cd73be7da9435e04ab60e50095a184f783306fc81481a9c900f17f20135df84e`. Add `--capture build/room.png --wav build/return.wav` to record the listening desk and a 600-field stereo excerpt.

This edition is the authored musical control for the proposed producer. The next comparison needs a rules arranger and a model making bounded edits to the same score, with the same kit, motif and transition deadline. [Afterimage Sessions issue](https://github.com/pueo-labs/tokens4snes/issues/52) · [Native arranger research](native-agent-research.md)
