# The Ferry Chest

Three objects from the same quay are in the museum. One belongs to a ferry shipment whose cargo tag came loose. Match the maker's mark and the number of tide cuts to the entry in the ledger. A brass edge shows which case is selected.

![Three brass-edged cases containing a lantern, a bell and a key](screens/ferry-chest.png)

| Control | Action |
| --- | --- |
| Left or Right in the hall | Move between the three exhibits. Selection wraps. |
| A | Inspect the selected object and its enlarged maker's plate. |
| X while inspecting | Ask the curator to compare the selected object with another object already inspected. |
| Y | Submit the inspected object as the ferry lot. A rejected claim explains which detail disagrees with the ledger. |
| B | Return from inspection to the hall, or close an open case file. |
| Select in the hall or after solving | Read the last filed solution, inspected objects and authored curator note. This option appears after the first solve. |
| Start after solving | Begin a fresh investigation. The filed solution stays available. |

The cartridge is a 32 KiB stock LoROM with 2 KiB of battery SRAM. It runs all input, inspection, clue, claim and ending logic in 65816 assembly. The Mode 1 hall and inspection plates use original 4bpp art with a shared tile bank. The curator uses the story kit's begin, step and consume calls with a bounded authored response. Asking the curator is optional.

```sh
cli=tools/5a22lm-cli/target/release/5a22lm-cli
"$cli" build --target museum --out build/ferry-chest.sfc
"$cli" museum-check --core "$core" --capture build/ferry-hall.png
```

## Case and evidence

The museum follows the three-exhibit inspection and claim structure of the NES Museum of Missing Things. The ferry case, objects, clue plates, comparisons and cartridge code were written for the SNES version. [NES museum source](https://github.com/pueo-labs/ricohlm/blob/main/examples/museum/museum.inc)

<details>
<summary>Case solution</summary>

The ledger calls for a gull and two cuts. The tide lantern has the gull but only one cut. The gate bell has two cuts but carries a wave. The winch key satisfies both conditions. The curator can point out the shared gull or the shared cuts only after the player inspects both objects in that pair. The claim handler reads the exhibit facts directly.

</details>

Mesen-S and Snes9x passed the same stock ROM, SHA256 `215c9cc25a12ffd244c0cef7a16e65edc45064152f546219d538d75b256ba553`. The published opening frame comes from Snes9x. The replay checks the opening hall, all three close inspections and the native text for each clue. It tries all three claims, checks both mismatch explanations, wins with and without consulting the authored curator, returns to the hall after comparisons and starts a new case. It checks the actual upper 256 by 128 pixels against each expected art plate. Live model commentary, preservation of future generated token IDs and seed, turntable rendering and fresh-player solving sessions remain open in the Museum issue. [Museum production issue](https://github.com/pueo-labs/tokens4snes/issues/4)

## Reading the case file after a restart

Solving automatically files this case. The archive retains the inspected-object mask and the last authored note requested during that visit. It shows the label AUTHORED CURATOR NOTE before the text. A solve without a note records NO NOTE REQUESTED. Select opens the file after a cold boot, and B returns to the previous view. Opening or closing the file leaves the current investigation intact.

Two eight-byte records occupy the first 16 bytes of SRAM. Each contains a one-byte commit tag, format version, generation, evidence and note ID, followed by complemented copies of the three data bytes. An update invalidates the alternate record, writes the seven body bytes, then publishes the commit tag. Loading validates the tag, version, complements and evidence needed for each comparison before choosing the next generation modulo 256.

The emulator replay halts a diagnostic build after **each of the nine native SRAM byte stores**, first with an empty battery and then with two previously committed records. For all 18 cuts, the test checks the entire 2 KiB against the expected write prefix, cold-boots the ordinary cartridge with those bytes and reads its actual case-file screen when a file is present. It also checks both pre-write states, a damaged note byte, a well-formed note referring to an uninspected object, generation rollover, and Start reopening the investigation. Physical battery retention remains unmeasured.
