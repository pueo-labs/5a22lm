# The Ferry Chest

Three objects from the same quay are in the museum. One belongs to a ferry shipment whose cargo tag came loose. Match the maker's mark and the number of tide cuts to the entry in the ledger. A brass edge shows which case is selected.

![Three brass-edged cases containing a lantern, a bell and a key](screens/ferry-chest.png)

| Control | Action |
| --- | --- |
| Left or Right in the hall | Move between the three exhibits. Selection wraps. |
| A in the hall | Inspect the selected object and its enlarged maker's plate. |
| Left or Right while inspecting | Open the turntable. Step between five angles, or press A to center the exhibit. |
| B on the turntable | Return to the maker's plate. |
| X on either inspection view | Ask the curator to compare the selected object with another object already inspected. |
| Y | Submit the inspected object as the ferry lot. A rejected claim explains which detail disagrees with the ledger. |
| B | Return from inspection to the hall, or close an open case file. |
| Select in the hall or after solving | Read the last filed solution, inspected objects and authored curator note. This option appears after the first solve. |
| Start after solving | Begin a fresh investigation. The filed solution stays available. |

The cartridge is a 32 KiB stock LoROM with 2 KiB of battery SRAM. It runs all input, inspection, clue, claim and ending logic in 65816 assembly. The Mode 1 hall and inspection plates use original 4bpp art with a shared tile bank. The curator uses the story kit's begin, step and consume calls with a bounded authored response. Asking the curator is optional.

```sh
cli=tools/5a22lm-cli/target/release/5a22lm-cli
"$cli" build --target museum --out build/ferry-chest.sfc
"$cli" museum-check --core "$core" --capture build/ferry-hall.png --turn-capture build/ferry-turntable.png
```

## Case and evidence

The museum follows the three-exhibit inspection and claim structure of the NES Museum of Missing Things. The ferry case, objects, clue plates, comparisons and cartridge code were written for the SNES version. [NES museum source](https://github.com/pueo-labs/ricohlm/blob/main/examples/museum/museum.inc)

<details>
<summary>Case solution</summary>

The ledger calls for a gull and two cuts. The tide lantern has the gull but only one cut. The gate bell has two cuts but carries a wave. The winch key satisfies both conditions. The curator can point out the shared gull or the shared cuts only after the player inspects both objects in that pair. The claim handler reads the exhibit facts directly.

</details>

Mesen-S and Snes9x passed the same stock ROM, SHA256 `b45497b4cc8ba0969c7d85ad97f66466c42265b64b144f13f3265b1ddbfc8c22`. The published opening frame comes from Snes9x. The replay checks the opening hall, all three close inspections and the native text for each clue. It tries all three claims, checks both mismatch explanations, wins with and without consulting the authored curator, returns to the hall after comparisons and starts a new case. It checks the actual upper 256 by 128 pixels against each expected art plate. Live model commentary, preservation of future generated token IDs and seed, and fresh-player solving sessions remain open in the Museum issue. [Museum production issue](https://github.com/pueo-labs/tokens4snes/issues/4)

## Turning an exhibit

![The winch key turned one stop clockwise on its inspection plate](screens/ferry-turntable.png)

The upper viewport displays a flat exhibit plate at five angles from minus 45 to plus 45 degrees. The 65816 writes signed 8.8 coefficients to the PPU affine matrix. Each exhibit uses a 32 by 24 region of the Mode 7 tilemap. HDMA channel one selects Mode 1 below the upper 128 scanlines so the clue, exhibit name and controller legend remain upright. The Mode 1 HUD map and native font sit above the Mode 7 VRAM region. [Mode 7 matrix and pivot](https://snes.nesdev.org/wiki/Mode_7_transform) and [Mode 7 map layout](https://snes.nesdev.org/wiki/Tilemaps)

The controller replay visits all 15 object-angle combinations. For each view it compares actual framebuffer pixels inside transformed tiles to the expected specimen and backdrop, then reads the stationary caption rows. It also exercises both end stops, recentering and returning to the ordinary plate. The Snes9x PNG above has SHA256 `1c6cd9f2f7c1501fa47f4c095a51e9bcac977bf2a74218b687460272f66f3301` and shows the winch key one stop clockwise. Reproduce it with the `--turn-capture` option in the command above.

Pressing X on the turntable forces blank, disables the scanline switch and restores Mode 1 before the kit begins a curator job. A diagnostic runs the signed PPU product 9 times minus 7 at this handoff and checks for minus 63 and the expected authored comparison. A planted build skips the handoff. The ownership check then records a conflict and refuses both the multiply and the caption. The playable backend serves authored notes. Running a live model during this transition is still a separate test.

## Reading the case file after a restart

Solving automatically files this case. The archive retains the inspected-object mask and the last authored note requested during that visit. It shows the label AUTHORED CURATOR NOTE before the text. A solve without a note records NO NOTE REQUESTED. Select opens the file after a cold boot, and B returns to the previous view. Opening or closing the file leaves the current investigation intact.

Two eight-byte records occupy the first 16 bytes of SRAM. Each contains a one-byte commit tag, format version, generation, evidence and note ID, followed by complemented copies of the three data bytes. An update invalidates the alternate record, writes the seven body bytes, then publishes the commit tag. Loading validates the tag, version, complements and evidence needed for each comparison before choosing the next generation modulo 256.

The emulator replay halts a diagnostic build after **each of the nine native SRAM byte stores**, first with an empty battery and then with two previously committed records. For all 18 cuts, the test checks the entire 2 KiB against the expected write prefix, cold-boots the ordinary cartridge with those bytes and reads its actual case-file screen when a file is present. It also checks both pre-write states, a damaged note byte, a well-formed note referring to an uninspected object, generation rollover, and Start reopening the investigation. Physical battery retention remains unmeasured.
