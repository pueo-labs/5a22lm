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

Each run rebuilds from the named assembly, plays the route with a controller and checks the rendered captions, room pixels and clue state. A deliberately invalid posting must leave the ending locked. The verifier also drives 31 mixed-controller checkpoints with seed 5A22, including all twelve buttons, held presses and conflicting actions. One continuous replay visits completed fields 16, 24 and every eighth field through 256. At each checkpoint it compares the three HUD rows and the authored clue and ending state. Snes9x and Mesen-S each matched their previous cold-boot replay at all 31 checkpoints, including the entire visible framebuffer and both game-state bytes. The mixed-controller route took 256 emulated fields in one boot, down from 4,216 fields across 31 boots. These counts measure verifier work on the same cartridge.

Twelve more controller routes exercise reading each of the three postings with zero clues, either clue alone and both clues. They check the resulting evidence bits, ending and three visible rows. The scaffold regression check plants reversed A+B priority and a return that requires only the lamp clue. Both altered cartridges must fail.

The receipt identifies the ROM, emulator core, buttons and frame numbers. Pass a local file path for the core. A bare filename selects the file in the working directory. Before replay the verifier reads up to 128 MiB from the selected file into a private snapshot. Each board route and the Mode 7 fixture load that same copy, and the receipt records its SHA256. Replacing the installed core during verification affects only a subsequent invocation. Open `arrival.png` for the initial room at frame 7, `notice.ppm` for the edited line at frame 48, `returned.png` for the payoff at frame 80 and `folded.png` for the board after pressing B at frame 100. The receipt lists each file digest. Folding dismisses the open posting and keeps the earned ending. The frame numbers describe this replay on an emulator. A player can read at their own pace.

A caption mismatch after a source edit gives the first differing pixel. Check the expected caption against the intended story beat. If assembly fails, check that both ca65 and ld65 are installed; a linker segment overflow means code and assets exceeded the bank map. Each receipt directory must be fresh. The maker writes the bundle in a private sibling directory, then publishes the complete directory in one rename. On Linux and macOS, an interruption before publication leaves the requested output name free for retry. On hosts that reserve the output name with an empty directory, choose a fresh name if that reservation survives an interruption. A process killed during staging can leave an `a22lm-maker-receipt-*` directory. Retries use a new staging directory and leave earlier files alone. An incomplete output from an older CLI can be preserved by choosing a fresh output name. For a second emulator, repeat the command with its core and a new receipt directory.

## Run your edited scene with the stock transformer

The scaffold includes the native rumor backend. The Rust CLI uses your project for both editions of the scene and a local runtime checkout for the packed transformer. From outside the checkout, name its path explicitly. Stage the checkpoint and tokenizer in its `models/` directory. A source-only trial can use `--fixture-model` in place of `--model-on`.

```sh
"$CLI" game-maker verify --project my-village --core "$CORE" \
  --repo-root /path/to/tokens4snes --model-on --out live-replay
```

Open `live-replay/notice-live.sfc` and `live-replay/rumor.png`. The bundle also contains the 32 KiB authored cartridge. The 512 KiB FastROM edition uses your edited postings and the same clue rules. Try changing the missing-kettle caption in both the assembly and the independent text expectations to `MIRA NEEDS HER COPPER KETTLE`. Cancelling a rumor with B and opening the posting again with A must show that new line. The verifier checks that exact recovery on the live image. It also checks the authored ending without inference, both model outputs against Rust, late cancellation after one word, and refusal of a false source. The receipt records the core, both cartridge hashes, the displayed rumor, the selected IDs and completion frames. The fixture uses synthetic weights and fixed diagnostic prompts. The stock edition uses the two original Mira prompts. Editing a caption changes the posting the player reads. With the example missing-kettle edit, both cores replayed FastROM `66ab550da1d25532b7e9002cc29e8a28c6a6be47d6be4e69e296d5c89875db54` and restored the edited caption after cancellation.

## Check the Mode 7 schedule

The maker also assembles a separate 32 KiB [register scheduling fixture](../test/notice/mode7.s) and boots it twice on the selected core. The first VBlank installs a Mode 7 identity matrix. At the next VBlank the fixture switches to Mode 1 and uses the shared multiplier for one signed kernel product, -7 times 9. With B released the two intervals record one owner each and the product is -63. Holding B requests a second map update between the operand writes and the result read. The second interval then records both owners and the changed coefficients yield zero. Verification checks the overlap and the arithmetic independently. The receipt gives the fixture ROM digest alongside the Notice Board replay.

A game that uses Mode 7 must record its own map and kernel intervals. The starter uses Mode 1 and the authored archive.

## Plan a SNES follow-on

Point the CLI at a named game directory in a staged Tokens4NES checkout. Each brief records a player interaction to keep, a scene to redraw for the SNES and a controller regression to run. The stock hardware budget covers WRAM, VBlank uploads, the Mode 7 multiplier latch and SPC700 audio. The command works offline without an assembler, core, model or provider account.

```sh
"$CLI" game-maker lineage --source ../Tokens4NES/examples/comet_dispatch --out comet-plan.md
```

The thirteen supported examples are Comet Dispatch, Intermission Club, Low Water, Museum, Notice Board, Nowhere AM, PI Harness, Prompt Painter, Pulse Deck, Second Shift, Signal Chat, Signal Voice and TURTLE. The older ricohlm checkout contains the same examples except Second Shift.

The planner reads each named gameplay include and the SXROM wrapper when present. Second Shift shares Pulse Deck's transport. Its plan fingerprints the local wrapper, producer, producer head and floor artwork. The list identifies the edition's local inputs. It does not fingerprint the whole sibling repository. The plan is a curated starting point. Review the listed interaction if you have edited the NES game. No assembler includes are evaluated and no ROM, save file or mapper code is imported. Each run publishes a fresh Markdown file. To preserve an earlier plan, change the output name.

For example, Second Shift's plan keeps the sixteen-bar take and its player-selected hook. The proposed redraw lights the dance floor on downbeats while the 65816 prepares an edit. The replay calls for a canceled edit, a complete rules take and captured audio to check the downbeats and final mute. The plan itself is design work. Cartridge and player verification come after implementation.

The [game design field guide](model-game-design.md) covers grounded lines, bounded creative suggestions and intermissions. The same workflow is available as an optional [repository-local maker skill](../skills/5a22lm-game-maker/SKILL.md).

For another backend, follow the [65816 kit guide](kit-guide.md) for prompt-bank addressing, fragment ownership and cancellation during a step.

## Play a generated cartridge from its screen

The host can play a generated Notice Board by reading the SNES framebuffer and pressing the same buttons a person uses. Supply the cartridge itself. The player's observation callback receives a completed field number and a framebuffer. It reads the selected posting, passage and ending in the game's own tile font. The driver delivers controller input on subsequent fields. It takes no project source, reference captions, WRAM observations, network calls or model services. Arcade Learning Environment likewise documents RGB observations and identifies a fixed action sequence as a confound in deterministic games. Here a changed starting scene and changed clue exercise that distinction on the native SNES game. [ALE observations and stochasticity](https://ale.farama.org/environments/#observation-space) · [Player source](../tools/5a22lm-cli/src/notice_player.rs)

```sh
"$CLI" game-maker play --rom my-receipt/notice.sfc --core "$core" --goal read-lamp
"$CLI" game-maker play --rom my-receipt/notice.sfc --core "$core" --goal return-kettle
"$CLI" game-maker play --rom live-receipt/notice-live.sfc --core "$core" --goal kettle-rumor
"$CLI" game-maker play --rom live-receipt/notice-live.sfc --core "$core" --goal lamp-rumor
"$CLI" game-maker play --rom live-receipt/notice-live.sfc --core "$core" --goal fold-rumor
"$CLI" game-maker self-test --core "$core"
```

Use the receipt directory from your own `verify` command. Each play starts with fresh context. The goal determines which public passages to keep. Reading the lamp retains just its lookup. Returning the kettle retains the two clue passages, then requires the visible ending. Asking for a rumor retains Mira's passage and the specified kettle or lamp clue, then presses X. Only an observed change after a read is accepted as evidence. The policy rejects an unknown glyph, a refused posting or a missing transition. Text received from the game is treated as a quotation. The receipt lists the observed passages, source numbers and actual button choices on a particular ROM and core digest.

On the cartridge the live backend separately checks whether the player met Mira and read the selected clue. Those evidence bits select the bounded stock prompt. The model chooses two words, and game code owns the suffix and the ending. The host player has only its current goal, quote-by-posting evidence and the latest visible response. Each quote is at most 28 glyphs. Screens seen while waiting are discarded and the repeated wait message is logged once. Neither the model nor the host player can award a clue. [Live stock prompt and cancellation contract](kit-guide.md#play-a-live-notice-board-rumor)

To add the same check to another game, identify the displayed evidence and a legal action the player can choose because of it. Decode only those HUD regions inside a policy that accepts a completed framebuffer. Return the next observation interval, issue a short controller pulse and require a later visible acknowledgement. Test a starting position that forces a different first action, a changed fact that must appear in the receipt, and a refusal that cannot count as completion. On this template the maker self-test starts at Mira, changes the lamp clue to `KETTLE FOUND BY THE WINDOW.`, and plants a non-existent lamp source. The return and lamp goals pick different first directions from the same screen. The earlier general game checks still use WRAM to validate implementation invariants independently of this player. [General screen feedback driver](../tools/5a22lm-cli/src/emu.rs) · [Maker regression scenarios](../tools/5a22lm-cli/src/maker.rs)

On the edited scaffold, the player's lamp evidence was `KETTLE FOUND BY THE WINDOW.`. The cartridge still uses its two built-in model prompts for the kettle and lamp source IDs. Editing this displayed fact alone therefore changes the player's evidence but leaves the tokenized prompt unchanged. In the synthetic cartridge the model selected WE SAW for the kettle and WE HAD for the lamp. The pinned model selected WE HAD for both. Only the speaker and verb are model outputs. The source-specific ending of each line is authored.

| Edited cartridge | Kettle rumor observed | Lamp rumor observed | Fold observed |
| --- | ---: | ---: | ---: |
| Synthetic 512 KiB FastROM, `1df218f5770e09c144448dd91b56e5899603fbfa4a6f96c4e33d4d5d537a7103` | Field 1,520 | Field 1,552 | Field 56 |
| Stock 512 KiB FastROM, `327049a6510c197f9dfdb276a27ba1b0b8bc1291a7ec832c42b1483966e7e0a5` | Field 6,384 | Field 5,744 | Field 56 |

The player issued X at field 40 and saw the waiting message at field 48. It checked every 32 fields while waiting for the model and every eight fields during navigation or cancellation. These are the first *sampled* fields with those screens. The separate native replay verifies exact token IDs, KV and logits. The authored-only player completed the two-clue return at field 48. [Notice Board model replay](kit-guide.md#play-a-live-notice-board-rumor)
