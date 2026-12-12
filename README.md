# Tokens4SNES

A reference for running machine-learning models on a stock Super Nintendo: language, text to graphics, decisions and speech, made to fit the console and integrated into its games. Every model executes on the stock Ricoh 5A22 CPU of a plain LoROM cartridge in 65816 assembly, with native SPC700 sound, and every host tool is Rust. Nothing is streamed and no chip is added.

The project's first priority is the reusable part: Rust tools that train and fit custom models, evals that measure them, a reference integer path that checks every native result, and documented patterns for wiring a model into gameplay. Original games come second, but they are not demos. Each one explores a pattern and aims to be worth playing.

**Tools, evals and approaches**

- **Model maker.** Rust tools bring existing open checkpoints to the console and make new models optimized for it: prepare data, train on a CPU, fit each model to the cartridge's ROM, work RAM and cycle budget, quantize it to the console's integer formats, pack it into the image and check every native result against the integer reference. Text, picture, decision and speech timing models all come out of the same toolchain. [Model maker issue](https://github.com/pueo-labs/tokens4snes/issues/39)
- **Custom models.** Start with the roster, recommended order and improvement loop in [Custom models: start here](docs/models/README.md).
- **Evals.** Held-out bits per byte, context and sampler sweeps, picture recall on withheld drawings, speech timing error, and game-level evaluations that compare a model with its authored control. [Model lab](docs/model-lab.md)
- **Verification.** A Rust integer reference, an auditor that runs on the 65816, a ROM preflight, and replays in two independent emulators that must agree byte for byte. [Verification](docs/verification.md)
- **Integration patterns.** Inference between frames while the controller, music and display stay live; legal-action scoring so a model can only propose moves the game allows; battery saves that store token IDs; authored fallbacks when a model is absent. [Architecture](docs/architecture.md)
- **Game kit, maker and playtest kit.** Start a new game from the 65816 kit and scaffold, and build every cartridge image with one command for a hardware playtest. [Playtest guide](docs/playtest.md)

**Models that run on the cartridge**

- **Text.** Both existing open models and language models trained in Rust for this console. The published TinyStories `stories260K` checkpoint, quantized to int8, runs all five layers with up to 256 positions of key-value cache in work RAM, and Snes9x and Mesen-S match the Rust integer reference token for token, cache byte for cache byte, on SlowROM and FastROM boards. Our own trained models already replay on both emulators. Models made for the console are expected to beat existing ones on its hardware and games and are the target default; the published checkpoint stays as the verified comparison until the evals show a win.
- **Text to graphics.** Picture Letters is our own image model. It turns a typed caption into a four-ink print on the console and keeps your postcards in battery memory. You can retrain it from your own captioned drawings.
- **Decisions.** A learned 32-byte policy plays the volunteer you must fool in The Vanishing Act. In Station Shift the text model scores five legal actions on the console and proposes one, and the player can overrule it.
- **Text to speech.** Voice Workshop turns a typed phrase into speech on the console from an original sound set, and a learned 128-byte model times Japanese speech on the SPC700. Pronouncing any English word is the next step.
- **Music.** In A Good Measure a guitarist writes whole songs from rules, from topic to lyrics, and sings them to the neighbors with karaoke words. Grooveboxes beside it run entirely on the SPC700.

**Games that explore the patterns.** A night-watch mystery, a museum case, a comedy club, an orbital dispatch desk, a pond walk, a harbor ferry, a stage magic act and more. The game owns the rules, the controls and the saves. The models supply voices, words, pictures and choices. Most story games also have an authored edition that plays with no model at all.

Start with **Super Midnight Signal**. You take the night watch at Cape Orion, investigate a transmission and decide what goes in the logbook. The lighthouse sweeps and the controller stays active while the console writes the radio reply. The live edition fits the model, its tokenizer and the game in a 512 KiB cartridge with 32 KiB of battery SRAM. A physical-console receipt is still pending.

| Cape Orion, English | Cape Orion, Japanese | Village Notice Board |
| --- | --- | --- |
| ![English watch log with a lighthouse and the clue about three pulses](docs/screens/cape-orion.png) | ![Japanese watch log with the same lighthouse, clue and two filing choices](docs/screens/cape-orion-ja.png) | ![Three notices above a copper kettle in Mira's village](docs/screens/notices.png) |

Native 256 by 224 frames captured after controller input in Mesen-S. [Capture recipes](docs/verification.md#playable-scene-captures) · [Japanese cartridge and capture](docs/verification.md#japanese-midnight-signal)

Compare dialogue, legal actions, inference, saves, controller behavior and audio in the [console bench and model lab](docs/model-lab.md). You can prepare a local TinyStories shard, train all five stock layers in Rust and run the resulting checkpoint through the same cartridge and game evaluations. [Train and verify your own stock-fit model](docs/model-lab.md#train-all-five-stock-layers-on-a-local-cpu)

**Picture Letters** is a second, experimental cartridge. Give it a short prompt and its own image model draws a four-ink print on the console. Try `a sailboat and a pine tree at dusk`, then reverse the two subjects to swap the panels. End a prompt with “at dawn” or “at dusk” to change the paper and inks while keeping the drawing in place. Press Start to edit the prompt, X to save a postcard and Y to browse the last three prints after a restart. [Build a picture cartridge](docs/model-lab.md#picture-letters) · [See an unseen roof and doorway drawn on the console](docs/model-lab.md#an-unseen-roof-and-door-on-one-print)

**The Vanishing Act** uses a 32-byte decision policy. Distract a volunteer, swap three stage props while their eyes are elsewhere and take a bow. The battery saves your best catch count for each volunteer. Try the same trick on an attentive or distracted volunteer to see which cues still work. [Build and play the stage rehearsal](docs/model-lab.md#the-vanishing-act)

| Picture Letters, "a little sailboat at dusk" | The Vanishing Act, curtain call |
| --- | --- |
| ![Four-ink blue sailboat with controls for editing, saving and opening the gallery](docs/screens/picture-letters.png) | ![Volunteer at center stage after three reveals, with Select Encore in the footer](docs/screens/vanishing-act.png) |

Both frames come from stock 32 KiB cartridges. CI replays them in Snes9x and compares the screenshots byte for byte. [Capture recipes and ROM hashes](docs/verification.md#playable-scene-captures)

The [speaking portrait research](docs/voice-and-portrait.md) measures recorded speech through the stock audio path and fits a 128-byte Japanese phoneme-duration model. Both emulators reproduced the learned timings. A separate 32 KiB cartridge plays two syllable orders from three shared sound units. Its original portrait moves its mouth when the audio processor starts each unit and closes it when you interrupt with B. In Voice Workshop you can type a short phrase such as SOUP MOO, hear its supported sounds, and interrupt playback. The field recorder keeps your text and animates its mouth. Broader pronunciation and listener scores remain open.

**Afterimage Sessions** plays a sixteen-bar house set overlooking a pixel-art river. Choose whether the kick comes back with the hook or waits two more bars. [Play the cartridge and hear the return](docs/afterimage-sessions.md)

## Build your first cartridge

From the repository root, use stable Rust with Cargo and the cc65 V2.19 assemblers `ca65` and `ld65` on your path. The authored night watch builds offline once the toolchain and Rust crate sources are available.

```sh
cargo build --release --manifest-path tools/tokens4snes-cli/Cargo.toml
cli=tools/tokens4snes-cli/target/release/tokens4snes-cli
"$cli" build --target midnight
"$cli" rom-check build/midnight.sfc --midnight-tape
```

Open `build/midnight.sfc` in a SNES emulator. **A** takes the watch. Choose the voice stamp or the service pulses with the D-pad, then press **A** to inspect it. **X** plays the archived message. File a correction or keep the original entry. **Select** at the title reads the last four filings. On a live cartridge, filing a completed radio reply also saves its token IDs. Open Past Nights after a reboot to read the line again. Add `--language ja` to build `build/midnight-ja.sfc`.

On a later night, press **X** before choosing a clue. The day watch calls back about what you filed. [Four possible callbacks](docs/verification.md#returning-the-day-watchs-call)

### Put the live receiver on the same cartridge

Place `stories260K.bin` and `tok512.bin` in `models/`. The builder verifies both inputs against their pinned SHA-256 digests. [Upstream model and tokenizer](https://huggingface.co/karpathy/tinyllamas/tree/main/stories260K)

```sh
"$cli" build --target midnight --model-on
"$cli" rom-check build/midnight-live.sfc --midnight-live
```

While the live receiver works, two gulls ride the wind beyond the lighthouse. Watch the beam sweep the headland or play along. Tap **Y** when the beam points low, high, low and high. The mark after LAMP on the hint row counts each flash. Four flashes light the lamp. A miss shows a cross and you can try again on the next low sweep. **B** still skips the reply and **A** still files your choice. [Lighthouse challenge replay](docs/verification.md#playing-the-lighthouse-sweep-during-inference)

The default live build is SlowROM. For a FastROM-capable board, add `--fastrom` and check `build/midnight-live-fast.sfc` with `--midnight-fast`. Japanese editions add `-ja` before `.sfc`. The menus, clues, endings and logbook use kana. The model generates English. Existing output files require an explicit `--force` to replace.

**Y** at the title switches between live reception and tape. **X** on the watch log requests the model. **B** skips reception, and **A** files the selected ending while the model works. The measured FastROM T1/T2 replay shows the first letters within 9.9 seconds of X, the first complete word within 40.1 seconds and the full eight-token line at 82.6 seconds of emulated NTSC time. [Streaming measurements](docs/verification.md#streaming-the-radio-line-during-play) · [Battery recovery tests](docs/verification.md#interrupting-the-logbook-writer)

For a different transmission, choose **Count the service pulses**, then press **X** at a different point in the sweep. The model samples each next token from its two highest scores. The voice-stamp route uses its highest score every time. The pulse route produced 11 different lines in a survey of all 128 tuning phases. [Outputs and replay](docs/verification.md#how-much-the-pulse-receiver-varies)

## Other playable builds

| Build command after setting `cli` above | What to try |
| --- | --- |
| `"$cli" build --target picture --prompt "a little sailboat"` | Print a postcard, edit its caption with Start and save it with X. Add `--turntable` to rotate your print on its mount. To train from your own captioned drawings, add `--prints <training.txt>`. [Picture maker and example](docs/model-lab.md#train-a-picture-cartridge-from-your-own-prints) |
| `"$cli" build --target turtle` | Follow the reeds or clover to the fallen willow, listen for a two-note call and keep a line in your four-visit journal. Dive beneath the willow for a closer look at the pond floor, then return in autumn to see what changed. Add `--model-on` with the pinned inputs to ask for a thought about the order of your visits and keep walking while the cartridge computes. [Pond controls and screenshots](docs/turtle.md) |
| `"$cli" build --target vanishing-act` | Raise a silk, ring a bell and watch the volunteer before swapping the prop. Try the same cue twice across the three volunteer cartridges in a blind rehearsal. [Controls and volunteer comparison](docs/model-lab.md#comparing-the-volunteers) |
| `"$cli" build --target intermission-club` | Work the matinee at Acorn Hall or the late show at Last Train Cabaret. Give the crowd time to react before landing a callback. Each room keeps its own set list. Add `--model-on` for a generated callback and play a filed tag again at a later show. [Controls and native captures](docs/intermission-club.md) |
| `"$cli" build --target pulse-deck` | Perform Night Ferry on a four-voice groovebox. Pin the bass, try a glass answer, then change from House to Break on the next downbeat. [Controls and replay](docs/pulse-deck.md) · [Hear the cartridge](docs/audio/pulse-deck.wav) · [Glass echo edition](docs/pulse-deck.md#glass-echo-on-the-ferry) |
| `"$cli" build --target good-measure` | Watch a guitarist write a song page by page, then play it for the neighbors in the backyard with the words on screen. Hand him a topic word or hum a lick and he runs with it. Add `--composition` for the earlier cadence cartridge with a learned bass answer. [Controls and screenshots](docs/good-measure.md) · [Listen to a chorus](docs/audio/measure-session.wav) |
| `"$cli" voice-duration --listen --fixture --out build/kana-fixture.sfc` | Hear the same three kana readings with two different timing policies. Use the labeled corpus to build the fitted edition. [Controls, build and timing results](docs/voice-and-portrait.md#japanese-timing-listening-cartridge) |
| `"$cli" build --target terminal` | Open `build/terminal.sfc`. Use the D-pad and A to type up to eight characters. Select inserts a space. Or browse FOG, OWL and KEY with L/R and copy a starter with Y. X cycles greedy and top-two temperatures HALF, ONE and TWO. B erases and Start generates. While the prompt is read, an arrow appears for each position. B returns to the draft during inference with a STOPPED note and preserves the decoding choice. Commas, periods and apostrophes print as themselves. After a turn, Y opens the cache inspector. Each layer has a position count and a fill gauge. B returns to the transcript. The default budget is eleven positions including the prompt. Builds with six to ten positions use a three-letter editor. Add `--count 256 --fastrom` for the full 87,040-byte WRAM cache or `--dry` for repetition-aware decoding. Requires the pinned inputs. [Decoding settings and sampled replies](docs/verification.md#playable-terminal-decoding-settings) · [Two-word editor and replay](docs/verification.md#eight-cell-terminal-editor) · [Inspector and capture](docs/verification.md#terminal-cache-inspector) |
| `"$cli" build --target comet-dispatch` | Open `build/comet-dispatch.sfc`. Route three comets on a Mode 7 orbital chart. Choose a lane and time the redirect as the comet reaches its gate. The authored shift includes a survey, missed passes and a retry. Add `--model-on` to tune the result-screen receiver. The stock model chose “WE HAD” on a perfect flight and “WE SAW” after a miss in the tested routes. [Controls and screenshot](docs/comet-dispatch.md) |
| `"$cli" build --target museum` | Open `build/ferry-chest.sfc`. Three exhibits arrived from the quay. Inspect their maker marks and tide cuts to find the one that belongs to the ferry shipment. Rotate each exhibit with the D-pad. Ask for an authored curator note or solve it yourself, then file the result in battery memory. Add `--model-on` with the pinned inputs for the live FastROM edition. Its curator scores two words on the console, attaches them to an inspected clue, and keeps the words in the case file after a restart. [Museum guide and screenshot](docs/ferry-chest.md) |
| `"$cli" build --target notice-board` | Open `build/notice-board.sfc`. Read the missing-kettle and evening-lamp clues with A and return the kettle to Mira. The authored game builds without weights. Add `--model-on`, read Mira and a clue, then press X to read a bounded rumor. [Live rumor and cartridge replay](docs/kit-guide.md#play-a-live-notice-board-rumor) · [Make your own scene](docs/game-maker.md) |
| `"$cli" ferry-post` | Open `build/ferry-post.sfc`. Take the mail bag, file the harbor correction and resume the voyage after power-off. The native radio continues its saved phrase. Choose the open pier to file the delivery. Add `--long-reply` to control the first radio piece in a sixteen-token continuation. Requires the pinned inputs. [Ferry Post controls and replay](docs/verification.md#ferry-post) |
| `"$cli" build --target action-desk` | Open `build/action-desk.sfc`. Type AS or AQ, press Start, and watch the model propose one of five legal actions. The editor refuses an order shorter than two letters. A accepts the proposal and produces a game-owned observation. X requests another turn after a nonfinal action. For a two-order shift, add `--station-policy indexed`; you can overrule the proposed action before filing it. Compare with `full` or `authored` on the same orders. Requires the pinned inputs. [Station Shift controls and results](docs/verification.md#playable-station-shift) [Action desk replays and waits](docs/verification.md#station-action-desk) |
| `"$cli" build --target voice-workshop` | Open `build/voice-workshop.sfc`. Start clears the editor, the D-pad selects letters, A writes, X speaks and B interrupts. [Pronunciation and controls](docs/voice-and-portrait.md#voice-workshop) · [Hear a cartridge-rendered phrase](docs/audio/workshop-moo-pap.wav) |
| `"$cli" build --target signal-voice` | Open `build/signal-voice.sfc`. A and X play two syllable orders and B interrupts. The portrait follows the audio processor. [Speaking portrait and recording recipe](docs/voice-and-portrait.md#two-orders-from-three-shared-sound-units) |
| `"$cli" build --target scene-composer` | Pick one of eight captions and watch the cartridge compose it with no language model. A keyword planner chooses a kit, subjects and time of day. The cartridge blocks out zones, fills the far and near layers with a seeded tile solver that backtracks a bounded amount, places and scatters, then a critic tries up to ten fixes. Wren, an original painter, presents it as a painting show while the solver works, a timer counts seconds and tenths, and the final panel shows TOTAL time and the score. [Replay on two emulators](docs/verification.md#scene-composer-on-the-cartridge) |
| `"$cli" build --target station-sound` | Open the sound diagnostic, press A and X for two pitches and B to mute. A native SPC700 program owns the sound. [Stereo checks](docs/verification.md#native-stereo-controller-diagnostic) |

### Scene Composer

The Scene Composer builds a picture on the console with no language model. Choose one of eight captions, such as A LIGHTHOUSE AT DUSK or A KETTLE AND LAMP ON A TABLE. A keyword planner picks the coast, pond or interior kit, the subjects and the time of day. The 65816 code then blocks out zones, fills the far and near background layers with a seeded metatile solver, places and scatters the subjects and lets a critic keep only the fixes that raise the score. The solver works out of sight while Wren, an original painter, presents the result as a painting show: a talk over a pencil sketch, a sky wash, broad strokes from back to front, each subject carried in, the critic's notes and a signature. The panel ends with the TOTAL time and score. `composer-check` replays every caption on Snes9x and Mesen-S and compares each step and the final PPU state with the Rust reference. The shows take 27 to 52 seconds of emulator time, with the painter moving the whole time. [Replay, timings and parity tier](docs/verification.md#scene-composer-on-the-cartridge)

## Playtest every cartridge on a console

`"$cli" playtest-kit` builds all 38 playable images into `build/playtest/`, runs the preflight and board checks on each, and writes a manifest with ROM speed, battery size and SHA-256. Without the pinned model it builds the 22 authored cartridges. The [hardware playtest guide](docs/playtest.md) has controls, a short script for each game and a feedback form.

## Verify or contribute

```sh
cargo test --manifest-path tools/tokens4snes-cli/Cargo.toml
"$cli" all
```

Public CI checks the cold title, seven model-free kernel cartridges and controller replay in both Snes9x and Mesen-S. The Snes9x job also runs a controller-to-text path with synthetic weights. Local checkpoint replays compare the real logits, tokens and cache against Rust. To repeat a Japanese game replay, run `"$cli" midnight-check --language ja --model-on --fastrom --core /path/to/libretro.so`. The verification guide includes commands for the tokenizer, kernels, full sequence, audio and game captures. [Verification guide](docs/verification.md) · [Current CI](https://github.com/pueo-labs/tokens4snes/actions/workflows/ci.yml)

| If you want to... | Start here |
| --- | --- |
| See what is playable, what is planned, and how each wave earns completion | [Roadmap](ROADMAP.md) · [Feature inventory](docs/feature-parity.md) · [Open issues](https://github.com/pueo-labs/tokens4snes/issues) |
| Design a game around an on-console model or a bounded agent | [Game design field guide](docs/model-game-design.md) · [Native agent research](docs/native-agent-research.md) · [65816 kit guide and live radio example](docs/kit-guide.md) · [Offline maker](docs/game-maker.md) |
| Train and compare stock-fit models on game tasks | [Model lab and held-out results](docs/model-lab.md) · [Station action evaluation](docs/verification.md#held-out-station-orders-on-the-host) |
| Understand the cartridge layout, integer arithmetic and timing | [Architecture](docs/architecture.md) · [Math and bounds](docs/math.md) · [Optimization rules](docs/optimization.md) · [Measured kernels](docs/65816-optimization.md) |
| Trace a design choice or compare related work | [Decisions](docs/decisions.md) · [Principles](PRINCIPLES.md) · [Hardware research](docs/research.md) · [Prior art](docs/prior-art.md) · [NES lineage review](docs/tokens4nes-review.md) |

Tokens4SNES shares the checkpoint, quantization rule and verification ladder of its NES sibling. The SNES runtime uses its own PPU multiplier kernels, WRAM layout, DMA display updates and native audio. The game code owns clues, controller decisions and saves. [NES sibling](https://github.com/pueo-labs/Tokens4NES) · [Comparison with other SNES model projects](docs/prior-art.md)

## License and independent homebrew

Project code is Apache-2.0. The checkpoint and tokenizer have their own upstream terms. Releases are source-only by default. Build ROMs locally from verified inputs. Tokens4SNES is independent homebrew and is not affiliated with, sponsored by, endorsed by or licensed by Nintendo. SNES and Super Famicom identify the compatibility targets. [License](LICENSE) · [Release review](https://github.com/pueo-labs/tokens4snes/issues/49)
