# Super Pulse Deck: making it fun, and making the agent a real bandmate

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Research note, December 2026. Scope: issue #13 (Super PULSE DECK), the owner's listening review ("controls fun and immediately playable ... presets to start from ... UX playtest"), and the owner's sharpening: Pulse Deck must be fun AND genuinely agentic, a musical partner with intent, not a step sequencer with clips and a randomize button. Afterimage Sessions (#52) stays the autonomous arranger you listen to; Pulse Deck is the live jam you play in every bar.

Labels used below: [measured] comes from repository receipts; [estimate] is arithmetic on stated assumptions with no parity tier; [proposal] is design, not built. No speed number here is a claim about the cartridge.

## 0. Answer in brief

**Build the agentic maker first, then the live jam partner on the same tables.**

1. **Maker (first build).** The player picks a genre and types a song name. The cartridge composes the song as a visible agent pipeline: PLAN (mood, key, tempo, form), WRITE (motif, then each part), CRITIQUE (rule scores per part), REVISE (rewrite the worst part), then PLAY. The bandmate (working name "the Pilot", fitting Night Ferry) acts each stage out on stage, and you hear the song assemble part by part during the wait, so the wait is the show. Then the player plays it, changes anything, and saves the recipe. The slow model has a real job here because minutes are allowed: the stock model reads the typed name and picks the mood. A future custom model can also write the motif and plan the form. Section 6.
2. **Jam partner (layer two).** The same Pilot then jams on the song the player now owns. It runs a full agent loop every bar: it listens, forms a goal (answer you, build to a drop, bring back your hook, give you room), plans 1 to 8 bars ahead, acts only through the controls you have, shows its plan one bar ahead, judges the result by what you kept or undid, and adapts its taste across sessions through the save slot. Four behaviors: **Call and Response**, **Steer to the Drop**, **Bring Back Your Hook** and **Learns Your Taste**. All four run at table speed. The model only refines goal choice a phrase ahead, and only on a future custom core. Section 7.
3. **Feasibility rule (Section 4.3).** Anything the player hears in time is a frame-speed table. Seconds-scale generate-and-test runs in the background in rules code. The model is used only where tens of seconds to minutes are acceptable (maker) or where a whole phrase of lead time exists and a rules fallback is ready (custom-core jam). The stock model is dropped from the live jam.
4. **Avoid:** randomize buttons, stitching a library of premade riffs (the MTV Music Generator trap), free-text chat or critique, whole-song autonomy during play (Afterimage #52 territory), and any edit to pinned parts.

## 1. Where Pulse Deck is today (from the repository)

- Night Ferry: one authored eight-bar score, four BRR voices (kick, plucked bass, metal tick, glass), 120 BPM, 16 steps per bar, 128 steps per phrase, sequencer on the SPC700 driven by its own timer; the 65816 reads the pad and draws committed state in Mode 1; edits are whole-voicing requests through an epoch on the APU ports, applied at the next bar [measured, docs/pulse-deck.md].
- Controls: A queue answer, B original, X pin bass, Left/Right House or Break, Start restart. Six buttons unused (Y, L, R, Select, Up, Down).
- Audio RAM upload 6,000 bytes including 2,160 BRR bytes; echo edition uses a 4,096-byte buffer at $2000 [measured]. So roughly 54 KiB of the 64 KiB ARAM is unspent: room for 8 voices, more samples and pattern memory.
- No SRAM on the board; #82 proposes a shared save-slot format with songs at 200 to 800 bytes.
- The model director does not exist yet. The issue asks for musically bounded edits committed at boundaries, pinning exact, no beat gaps or stuck notes, raw token mutations only as a diagnostic, and a blind comparison against a composed or rules fill.
- docs/native-agent-research.md already defines the agent runtime shape this note maps onto: observe, assemble bounded context, propose a typed skill, validate and commit or abstain, update state, yield; native game code owns permissions and side effects.
- Model speed context (model-design-spec.md): stock stories260K live about 10.2 s per token at position 8 (0.098 tok/s) and 34.5 s at position 255 [derived from measured]; a future custom core is estimated at 0.6 to 1.6 tok/s [estimate, no parity]; real-time decisions must be table lookups within a fraction of a frame.

Musical clock arithmetic used throughout [estimate, from the 120 BPM score]: one step = 125 ms = 7.5 NTSC frames; one bar = 2 s = 120 frames; one eight-bar phrase = 16 s = 960 frames. One stock token is about five bars. One custom token is about one bar at 0.6 tok/s, about a third of a bar at 1.6 tok/s.

## 2. What makes music toys fun (survey and extracted principles)

Design patterns only. No assets, sounds, layouts or names are to be copied.

| Product | Pattern worth taking | Source |
| --- | --- | --- |
| Mario Paint composer (Nintendo R&D1 and Intelligent Systems, 1992) | Every note is a picture you place; 15 instrument icons; playback is one button; same cartridge and same console family as ours. Its influence runs to WarioWare D.I.Y. and Super Mario Maker. | Wikipedia "Mario Paint"; Vice/Motherboard "The resurrection of Mario Paint Composer" |
| Electroplankton (Toshio Iwai, Nintendo DS, 2005) | Ten tiny toys, each one verb; visuals and sound are the same object; an Audience mode where the toy plays itself. Iwai stresses tangibility, visual feedback and designing for play. | Wikipedia "Electroplankton"; Iwai interview excerpts (Nova 2006, nicolas-nova.squarespace.com) |
| Teenage Engineering Pocket Operators (PO-12 etc.) | 16 keys, punch-in effects held live (hold FX + key, release to clear), pattern chains, parameter locks written while playing. Constraint is the identity. | teenage.engineering/guides/po-12 |
| Korg DS-10 (Cavia and AQ Interactive, DS, 2008) and Korg Gadget (2014) | A console can be a real synth; a 16-step sequencer plus a touch Kaoss-style pad for live modulation. Gadget: many small single-purpose instruments, clips loop until the longest ends, scenes chain into a song. | Wikipedia "KORG DS-10"; Sound On Sound and MusicTech Gadget reviews; Synthtopia 2014 |
| Incredibox (So Far So Good, 2009 onward) | Every sound fits every other; you add and mute performers; secret combinations unlock animated bonuses; sharing is built in. | Wikipedia "Incredibox"; incredibox.com press page |
| Chrome Music Lab Song Maker (Google Creative Lab, Yotam Mann, Use All Five, 2018) | A pitch-by-time grid locked to a scale, two instruments, tempo, and a share link with no account. | experiments.withgoogle.com/song-maker; Google blog "Simple music-making for everyone" (1 Mar 2018) |
| Patatap (Jono Brandel and Lullatone, 2014) | Every key is a sound and an animation at once; palettes swap whole sound sets; zero setup. | Wikipedia "Patatap"; Creative Applications Network |
| Rhythm Heaven (Tsunku and Nintendo) | Simple design, easy controls; mistakes are funny rather than punished; rhythm is felt in the body; "looks easy, try it" is the hook. | Iwata Asks: Rhythm Heaven (DS) and Rhythm Heaven Fever; Nintendo World Report feature 43066 (Megamix) |
| Animal Crossing town tune | A 16-note melody the player writes, heard everywhere in their town; tiny authorship that persists is deeply owned. | Nookipedia "Tune" |
| MPC (Roger Linn and Akai, MPC60, 1988) | Swing (delay the second sixteenth of each eighth; 50 percent straight, 66 percent triplet), note repeat by pad pressure; feel matters more than features. | Attack Magazine interview "Roger Linn: swing, groove and the magic of the MPC's timing" |
| Elektron conditional trigs | FILL condition: alternative steps that sound only while the fill key is held; probability and cycle conditions make loops evolve without editing. | Elektron Cycles manual (Fill mode section); Elektronauts trig-condition threads |
| Novation Circuit | Scale mode across both synths with 16 scales and a root; changing scale is non-destructive and reversible; patterns chain; mixer mutes. | Novation Circuit user guide; Sound On Sound review |
| Ableton Learning Music (2017) and Learning Synths (2019) | Teach by touching a playing example, one concept per page, then a playground. | learningmusic.ableton.com; learningsynths.ableton.com; FACT and MusicRadar launch coverage |

Principles extracted, each with how it lands on Pulse Deck:

1. **Sound on the first press, and the loop is already playing.** Pulse Deck already boots into a playing groove; keep that and make every button audible within one step (125 ms), never "wait for the next bar" for the player's own notes.
2. **No wrong notes.** Scale lock every melodic input (Song Maker, Circuit). Live notes map to scale degrees, not semitones.
3. **Loops you build up and strip down.** Mutes and returns are the main instrument (Incredibox, Gadget scenes, Circuit mixer).
4. **Feedback in sight and sound at once.** Every trigger is a flash; a held effect is a visible state (Patatap, Electroplankton).
5. **Constraints as identity.** 16 steps, 8 voices, 4 performance moves. The SNES limits are a feature (Pocket Operators, Mario Paint).
6. **Performance controls you hold, not menus you visit.** Hold for fill, hold for repeat, release to return (PO punch-in, Elektron fill, MPC note repeat).
7. **Start from something good.** Presets that already sound finished, then you deface them (Gadget demos, Incredibox).
8. **Undo is free.** Every change is reversible at the next boundary (Pulse Deck already does this; Circuit scale changes are non-destructive).
9. **Small authorship that persists.** The town tune lesson: one 8 to 16 note hook the player wrote, kept in the battery and heard again.
10. **Funny, not punishing.** Rhythm Heaven's mistakes are entertaining. An off-beat press should still sound musical, quantized to the step.
11. **Secrets.** Incredibox bonuses: hidden combinations that unlock a stage reaction or an extra phrase.
12. **Save and share.** Song Maker's link; for us, a battery slot plus #82's PC reader and optional on-screen code.

### 2.1 Lessons from retro music software: what worked, what did not, why

| Title | What worked | What did not | Why, and the lesson for Pulse Deck | Sources |
| --- | --- | --- | --- | --- |
| Mario Paint composer (SNES, 1992) | Icons as notes, one-button playback, a fan scene that still makes songs; inspired WarioWare D.I.Y. and Super Mario Maker | Fan documentation lists C major only (no sharps or flats), quarter notes only, at most 3 notes per beat, 24 bars in 4/4, about two octaves; needed the SNES Mouse | The diatonic lock made it impossible to sound bad, which is why it worked for everyone; the hard ceiling is why fans moved to PC clones. **Lesson:** scale lock by default with an escape (scale and mode choice, accidentals in the step editor); design for the pad, not a peripheral | Wikipedia "Mario Paint"; TASVideos forum thread 12806 (fan-documented limits, not an official source) |
| Sound Fantasy (Toshio Iwai, SNES, unreleased) | Iwai's mouse-driven audiovisual toys, shown at Shoshinkai 1993 as Sound Factory | Delayed repeatedly and cancelled around 1994; builds found in 2015 | Public sources do not give the cancellation reason; do not claim one. What is documented: it depended on the mouse and was a set of open-ended toys with no goal. **Lesson:** keep a clear player goal in a toy (the maker's "make a song called X" and the jam's countdowns), and run on the standard pad | Wikipedia "Sound Fantasy"; Lost Media Wiki entry; project.satellaview.org article |
| Otocky (Famicom Disk System, 1987, Iwai, SEDIC and ASCII) | Music made by playing a shooter; described as an early game with reactive music as its central element | Japan-only, on a Japan-only add-on; obscure for decades | Making music as a by-product of play lowers fear. Reach was limited by platform. **Lesson:** the jam layer should feel like play (call and response, countdowns), not like a notation editor | Wikipedia "Otocky"; Hardcore Gaming 101 "Otocky" |
| Little Sound Dj (Game Boy, Johan Kotlinski, about 2000 to 2001) | A full tracker on a few buttons through a map of screens and button combinations; phrase, chain and song hierarchy; decades of real use | Steep start; a manual is effectively required | Kotlinski set out to see what a few buttons and a small screen could do. Its ceiling is very high and its floor is high too. **Lesson:** the step editor and phrase, chain and song hierarchy are the ceiling, behind the maker and jam floor. Use button combinations, not menus | Battle of the Bits Lyceum "LSDj"; Synthtopia "Making Music On A Game Boy With LSDj"; native-agent-research.md cites sndj for the same phrase and chain lesson |
| Nanoloop (Game Boy, Oliver Wittchow, from 1998) | A 16-step pattern as a 4x4 matrix with the playing step marked; per-step parameters; step skipping on later passes; strong live use | Abstract sound and visuals; terse controls | Showing the whole pattern as one object on screen makes editing while it plays feel safe. **Lesson:** keep the current 16-column grid; add per-step locks and "every 2nd or 4th pass" conditions as ceiling features | nanoloop.com 1.6.3 manual; Game Informer feature (2014) |
| Electroplankton (DS, 2005, Iwai) | Beautiful sound-is-picture toys; an Audience mode | No save of any kind; reviewers called it the main or only flaw (PocketGamer, Strange Horizons, GamesRadar). Wikipedia reports a deliberate choice to keep it from becoming a tool, plus the storage cost of voice data | Players make something they love and then lose it. **Lesson:** save the recipe of everything (#82), cheaply, from the first session | Wikipedia "Electroplankton"; PocketGamer, GamesRadar and Strange Horizons reviews |
| Korg DS-10 (DS, 2008, Cavia, AQ Interactive) | A credible synth with a real brand on a game console; 16-step sequencer and a touch Kaoss-style pad; used by real musicians | One review calls it a very limited synth aimed at entry-level users; synth parameters intimidate non-musicians | Credibility comes from real sound. Approachability needs presets and a reason to play. **Lesson:** keep the BRR kit good (the owner already likes it); hide synth parameters behind presets and moods | Wikipedia "KORG DS-10"; Giant Bomb user review; Korg press text via MusicRadar |
| MTV Music Generator / Music 2000 (PlayStation, 1999, Jester Interactive, Codemasters) | A large library of riffs and samples (1,500 riffs and 3,000 sounds advertised) let teens assemble tracks fast; a favourable GamePro review | A sequel review: "A diversion, not a usable tool" (Official U.S. PlayStation Magazine on MMG2) | Assembling premade riffs gives fast results with little ownership and little musical depth. **Lesson:** the maker must compose from the player's input (name, genre, later hums on the pad), not stitch a riff library. Stock phrases are only scaffolding | Wikipedia "Music 2000"; PSX Data Center SLUS-01006; Wikipedia "MTV Music Generator 2" |
| Rhythm Heaven (Tsunku and Nintendo) | Simple design and controls; funny failure; rhythm felt in the body | Fixed songs; no making | Timing feel and humour carry everything. **Lesson:** every Pilot move lands exactly on the beat; Pilot reactions to vetoes and misses are funny, never scolding | Iwata Asks (Rhythm Heaven DS; Rhythm Heaven Fever); Nintendo World Report feature 43066 |
| FamiTracker and chiptune culture | A free 2A03 tracker; open module files; community contests (Battle of the Bits) and albums; forks keep it alive (0CC, Dn-FamiTracker) | The original is no longer maintained; trackers are user-hostile to beginners; realbit versus fakebit arguments | Communities grow around a shareable file format and exact playback. **Lesson:** a documented song recipe (#82), a PC export with exact replay, and a "same name plus genre gives the same song" rule make songs shareable | Battle of the Bits Lyceum "FamiTracker"; University of Michigan 8-bit music guide "Chiptune community" |
| Demoscene | Constraint as art and pride; showing exactly what the machine can do; recognized as national living heritage (Finland 2020, Germany 2021) | Insider culture, hard to enter | People love watching hardware do something impressive in real time. **Lesson:** make the maker's pipeline visible and honest ("PLAN, WRITE, CRITIQUE, REVISE" running on the cartridge); state budgets with pride | Aalto University news (2020); EFGAMP note on the German inscription (2021); Wikipedia "Demoscene" |

Cross-cutting lessons:

- **Floor:** scale lock, instant sound, presets and a goal (Mario Paint, Otocky, Rhythm Heaven).
- **Ceiling:** phrase, chain and song hierarchy plus per-step locks behind button combinations (LSDj, Nanoloop).
- **Ownership:** compose from the player's input, never from a riff library (the MTV Music Generator lesson).
- **Keep:** save from day one (the Electroplankton lesson).
- **Show the machine:** a visible, honest pipeline (demoscene).

## 3. Theory

### Creativity support

- **Shneiderman, "Creativity Support Tools: Accelerating Discovery and Innovation", Communications of the ACM 50(12):20-32, 2007**, doi 10.1145/1323688.1323689, https://www.cs.umd.edu/~ben/papers/Shneiderman2007Creativity.pdf . Earlier workshop report proposed design principles including support for exploration, low threshold, high ceiling and wide walls, many alternatives, and history. Pulse Deck reading: undo and audition are core, not extras.
- **Resnick and Silverman, "Some Reflections on Designing Construction Kits for Kids", IDC 2005, pp. 117-122**, doi 10.1145/1109540.1109556. Low floor, high ceiling, and especially wide walls (many different kinds of things to make). Pulse Deck reading: low floor = hold R and press anything; wide walls = several presets and moods, not one genre; ceiling = step editing, chains and the agent's deeper moves.
- **Cherry and Latulipe, "Quantifying the Creativity Support of Digital Tools through the Creativity Support Index", ACM TOCHI 21(4), 2014**, doi 10.1145/2617588. Six factors: exploration, expressiveness, immersion, enjoyment, results worth effort, collaboration. Use it in the playtest (Section 7). The collaboration factor applies to the bandmate.

### Flow

- **Csikszentmihalyi, Flow: The Psychology of Optimal Experience, Harper and Row, 1990.** Conditions commonly summarized as clear goals, immediate feedback and a balance of challenge and skill (see the review at https://pmc.ncbi.nlm.nih.gov/articles/PMC5973526 , which also warns that studies often confuse conditions with the experience). Pulse Deck reading: the agent's visible goal ("drop in 4 bars") supplies the clear goal toys usually lack; the bar countdown is the immediate feedback; the agent's boldness (personality) is the challenge dial.

### Mixed initiative and co-creativity

- **Horvitz, "Principles of Mixed-Initiative User Interfaces", CHI 1999, pp. 159-166**, doi 10.1145/302979.303030, https://www.erichorvitz.com/chi99horvitz.pdf . Couple automation with direct manipulation; failure modes are poor goal guessing, bad timing, and too little user control to steer or refine. Pulse Deck reading: telegraph one bar ahead, accept or veto with one button, never act on pinned parts.
- **Yannakakis, Liapis and Alexopoulos, "Mixed-Initiative Co-Creativity", FDG 2014, pp. 1-8.** Human and computer both take initiative in creating content; tested with Sentient Sketchbook; argues such tools can foster human creativity rather than only automate. https://researchr.org/publication/YannakakisLA14 . Follow-up: Liapis, Yannakakis, Alexopoulos and Lopes, "Can Computers Foster Human Users' Creativity? Theory and Praxis of Mixed-Initiative Co-Creativity", Digital Culture and Education, 2016.
- **Rezwana and Maher, "Designing Creative AI Partners with COFI: A Framework for Modeling Interaction in Human-AI Co-Creative Systems", ACM TOCHI 2023 (arXiv 2204.07666, 2022)**, doi 10.1145/3519026. Coded 92 co-creative systems; communication from the AI to the human is the weakest and most important axis. Pulse Deck reading: the Pilot must show intent, not just act.

### Musical agents that jam

- **Biles, "GenJam: A Genetic Algorithm for Generating Jazz Solos", ICMC 1994.** Trades fours with a human: listens to the last four bars, maps them into its representation and answers with varied material rather than repeating. https://ojs.aaai.org/index.php/AIIDE/article/view/12642 (lessons from the project). The direct ancestor of Call and Response.
- **Pachet, "The Continuator: Musical Interaction With Style", Journal of New Music Research 32(3):333-341, 2003**, doi 10.1076/jnmr.32.3.333.16861 (ICMC 2002 version won best paper). Learns the player's style online with variable-order Markov models and continues the phrase when the player stops. This is table-speed on a 65816.
- **Hoffman and Weinberg, "Interactive Improvisation with a Robotic Marimba Player", Autonomous Robots 31, 2011** (and "Gesture-based Human-Robot Jazz Improvisation", ICRA 2010). Anticipatory action; visible embodiment and visual contact help synchronization when uncertainty is high. https://hrc2.github.io/assets/pdfs/papers/HoffmanWeinbergAuRo11.pdf . Pulse Deck reading: a visible bandmate sprite that gestures before it plays is functional, not decoration.
- **Scarlatos, Wu, Simon, Roberts, Cooijmans, Jaques, Tarakajian and Huang, "ReaLJam: Real-Time Human-AI Music Jamming with Reinforcement Learning-Tuned Transformers", CHI EA 2025**, arXiv 2502.21267. The agent shows its planned chords ahead of time (anticipation); experienced musicians found sessions enjoyable and musically interesting. The strongest recent support for "telegraph the plan".

### Human-AI music co-creation studies

- **Louie, Coenen, Huang, Terry and Cai, "Novice-AI Music Co-Creation via AI-Steering Tools for Deep Generative Models", CHI 2020**, doi 10.1145/3313831.3376739, https://youralien.github.io/files/cococo_chi2020_copy.pdf . Cococo on Coconet; voice lanes, example-based sliders, semantic sliders, multiple alternatives. With 21 novices, steering tools raised trust, control, comprehension, self-efficacy and ownership; generating too much at once made output hard to evaluate. Pulse Deck reading: the agent touches one lane at a time; small, legible moves.
- **Huang, Hawthorne, Roberts, Dinculescu, Wexler, Hong and Howcroft, "The Bach Doodle: Approachable Music Composition with Machine Learning at Scale", ISMIR 2019, pp. 793-800**, arXiv 1907.06637. The user writes a melody, the model harmonizes; over 50 million interactions; the model was cut to about 2 s per response to stay playful. Lesson: the human writes the hook, the model answers it, and latency is a design budget.
- **Roberts, Engel and colleagues, "Magenta Studio: Augmenting Creativity with Deep Learning in Ableton Live", MUME workshop 2019**, https://research.google/pubs/magenta-studio-augmenting-creativity-with-deep-learning-in-ableton-live/ (author lists differ between the Google page and Magenta's citation; check proceedings). Tools Continue, Generate, Interpolate, Groove, Drumify work on the user's clips. Lesson: verbs on the user's own material beat generation from nothing.
- **Suh, Youngblom, Terry and Cai, "AI as Social Glue: Uncovering the Roles of Deep Generative AI during Social Music Composition", CHI 2021**, doi 10.1145/3411764.3445219. AI helped pairs keep momentum and smooth disagreements. Pulse Deck reading: the bandmate can be the third player in two-controller play.
- **Krol, Llano and McCormack, "Supporting Creative Ownership through Deep Learning-Based Music Variation", NeurIPS 2025 Creative AI track**, arXiv 2509.25834. A variation tool that depends on the musician's own strong input promoted ownership of process and result over a four-week study.
- **Krol, Llano Rodriguez and Loor Paredes, "Exploring the Needs of Practising Musicians in Co-Creative AI Through Co-Design", CHI 2025**, arXiv 2502.09055. Musicians valued owning the creative process and resisted handing it over.
- **Fu, Newman, Going, Feng and Lee, "Exploring the Collaborative Co-Creation Process with AI: A Case Study in Novice Music Production", DIS 2025**, arXiv 2501.15276. AI sped ideation but novices struggled to select and validate outputs; a new collage-and-refine stage appeared.
- Context, not a design input: Lyria Team, "Live Music Models", NeurIPS 2025 Creative AI track, arXiv 2508.04651 (Magenta RealTime open weights, prompt-steerable live audio). It shows the field moving to continuous steering of a live stream, which is the interaction shape Pulse Deck can reach symbolically.

What users like and dislike about AI suggestions, synthesized:

| Like | Dislike |
| --- | --- |
| Variations of their own material (Magenta Studio, Krol 2025) | Generic output that ignores what they did |
| Small scoped edits on a lane they chose (Louie 2020) | Too much generated at once; cannot evaluate it (Louie 2020, Fu 2025) |
| Seeing what the AI is about to do (ReaLJam 2025, Hoffman and Weinberg 2011) | Surprise edits to parts they care about (Horvitz 1999 failure modes) |
| Steering by intent words or sliders, not parameters (Louie 2020) | Loss of ownership, "the machine wrote it" (Krol CHI 2025) |
| Momentum when stuck (Suh 2021) | Being made to choose among many near-identical options (Fu 2025) |

## 4. The bandmate: a full agent loop under SNES constraints

### 4.1 What makes this more than a beat interface

A randomize button has no memory, no goal and no timing. The Pilot has all three:

1. **It listens.** Every bar it summarizes what you played and changed, and it learns your phrases online (Continuator-style transition counts).
2. **It wants something.** At every phrase it holds one named goal: ANSWER, BUILD, DROP, DEVELOP, SPACE or LOCK IN. The goal is on screen.
3. **It plans ahead.** It commits to a 1 to 8 bar plan with a target bar, and the countdown is visible.
4. **It plays the same instrument by the same rules.** It can only use player verbs (mute, return, fill, transpose a part by a scale degree, echo throw, swap a part variant, play a phrase on its own voice). It cannot touch pinned parts, it cannot leave the scale, and it commits only at boundaries.
5. **It shows intent before acting.** One bar before any move, the target cells ghost on the grid and the Pilot sprite gestures. You can accept (Y), veto (B) or ignore (its policy decides).
6. **It judges itself.** It counts whether you kept the move, undid it, played along, or muted it, and runs hard rule checks before every commit.
7. **It changes because of you.** A taste table moves with each judgment; next session it remembers, because the table is saved with the song.
8. **It can be steered by intent, not parameters.** Hold Y and press a direction: build, calm down, answer me, surprise me.

### 4.2 Loop mapped to time budgets

| Stage | What happens | Where it runs | Budget [estimate] | Data |
| --- | --- | --- | --- | --- |
| Perceive (per step) | Read pad; quantize live notes to step and scale degree; log events; read committed step and trigger mask back from SPC | 65816 VBlank/NMI and SPC700 sequencer | well under 1 frame | 32-byte phrase buffer of the player's last 2 bars |
| Perceive (per bar) | Build a bar summary: density per part, which parts muted, player notes as degree and rhythm, edits, undos, steers | 65816 main loop at the bar boundary | a few thousand cycles, under 1 frame | 8-byte bar record; 8-bar ring = 64 bytes |
| Learn phrase | Update order-1 and order-2 scale-degree transition counts and a rhythm-onset table from the player's notes | 65816, bar boundary | under 1 frame | 7x7 + 49x7 byte tables, about 400 bytes WRAM |
| Choose goal | Rules policy: feature-to-goal score table plus taste weights plus steer input; the model may rerank (below) | 65816; table lookup | under 1 frame for rules | 6 goals x 16 feature bins table, about 100 bytes ROM |
| Plan | Expand goal into a typed plan: list of (bar offset, part, verb, arg), drawn from authored plan templates per goal with slots | 65816; template table | under 1 frame | 64 to 128 templates, 8 bytes each, under 1 KiB ROM |
| Validate | Hard checks: pinned parts untouched, scale legal, voice count, density cap, no same move three times running, deadline reachable | 65816 | under 1 frame | rule code |
| Telegraph | Ghost cells and sprite gesture one bar before commit; Y accept, B veto | 65816 PPU writes in VBlank | per frame | OAM and BG tiles |
| Act | Write the move to the APU mailbox (existing epoch protocol); SPC applies at the next bar | SPC700 | at the boundary | existing versioned port commands |
| Answer phrase | For ANSWER: generate the reply notes from the learned transition table plus one authored transform (echo, sequence up a third, invert contour, displace rhythm, truncate and resolve) | 65816, inside the last bar of the player's phrase | under 1 frame | transform table |
| Critique | Over the next 2 bars: kept, undone, vetoed, player played along (note count rose), player muted the Pilot's part | 65816, per bar | under 1 frame | 4 counters per move |
| Adapt | Update taste weights (goal x verb x part) with a simple count-based bandit; adjust boldness | 65816, per bar | under 1 frame | 32-byte taste table |
| Remember | Save taste table, the hook, and the move log in the song slot | SRAM, on save | outside play | about 64 to 160 bytes of the slot |

Background model work (the only slow part):

- **What it decides.** At each phrase (8 bars, 16 s) the model proposes the next phrase's goal and plan template id, and optionally which transform to use for the next answer. That is 2 to 4 constrained tokens chosen from a small typed allowlist, scored by first-token or grammar-constrained decoding (PICARD-style, already named in native-agent-research.md).
- **Deadline.** The proposal for phrase N+1 must be validated by bar 6 of phrase N so that the telegraph can show at bar 8. If it is late or fails validation, the rules plan for that phrase commits and the late proposal is dropped (never applied to a different phrase). The music never waits.
- **Custom-core budget [estimate].** Absorb one summary token every 2 bars (4 per phrase) plus 2 to 4 plan tokens per phrase: 6 to 8 tokens per 16 s, which needs 0.4 to 0.5 tok/s. That fits the 0.6 to 1.6 tok/s estimate only with a ROM prefix-state snapshot and a recurrent state carried across bars (no re-prefill). At the low end (0.6) the margin is thin; measure before promising.
- **Stock budget [derived from measured].** At about 10 s per token, stock stories260K can make one constrained choice per 5 bars at best, and any prefill longer than a couple of tokens misses the phrase deadline. Honest stock role: a mood or section pick once every 16 to 32 bars (for example scoring a small set of story words such as calm, storm, home, run mapped to goals), labeled as the stock lane. It is genuine model output but a weak musical director; it is a diagnostic comparison lane, not the reason the game is fun.
- **What the model needs to learn.** Host-side (Rust) training data: jam traces of bar summaries, the goal and template chosen, and whether the move was kept, from rules-agent self-play plus playtest logs. The model is a policy over typed moves, not a note generator. It earns its place only if it beats the rules policy in the blind comparison issue #13 already asks for.

Rule: the rules agent alone must already be a fun bandmate. The model is an upgrade to judgment, never a dependency for timing.

### 4.3 Feasibility on a stock SNES: what runs where, and what is dropped

Three speed classes [estimate unless marked]:

- **F (frame):** finishes inside one 16.7 ms frame or at a bar boundary, on the 65816 or SPC700. Anything the player hears in time must be F.
- **S (seconds, rules):** generate-and-test in rules code, spread across frames in the main loop while VBlank keeps the pad and display live. Rough cost: generating and scoring one 16-step candidate is about 16 steps x a few hundred cycles, about 5k to 10k cycles. 256 candidates (8 parts x 4 sections x 8 tries) is about 1.3M to 2.6M cycles, roughly 0.5 to 1.5 s of CPU. Measure it.
- **M (model):** language-model forward passes. Stock live is about 10 s per token at position 8 and 34.5 s at position 255 [derived from measured]. Custom is estimated at 0.6 to 1.6 tok/s [estimate, no parity].

| Behavior | Class | Budget it must meet | Feasible on stock? | Decision |
| --- | --- | --- | --- | --- |
| Live notes, previews, step toggles | F | under 1 step (125 ms) | yes | keep |
| Call and Response answer (learned transitions plus authored transform) | F | inside the last bar of the player's phrase | yes | keep, core |
| Fills on demand and Pilot-proposed fills | F | next bar | yes | keep |
| Tension curves: BUILD and DROP templates, countdown | F | plan at bar boundary, act next bar | yes | keep |
| Bring Back Your Hook (choose hook, transform, schedule) | F | next phrase | yes | keep |
| Critique counters (kept, undone, vetoed, played along) and taste update | F | per bar | yes | keep |
| Hard validation (pins, scale, density, repetition) | F | before every commit | yes | keep |
| Maker: write parts by generate-and-test, critique, revise | S | the maker wait (target under 2 minutes total) | yes [estimate] | keep |
| Maker: stock model reads the typed name and picks mood (and optionally tempo feel) | M, stock | 30 to 90 s inside the maker wait (3 to 6 name tokens of prefill plus one scored choice) | yes, as a wait-time job [estimate from about 10 s per token] | keep, the stock model's real job |
| Maker: custom model writes the motif (16 degree tokens) and plans the form (8 to 16 tokens) | M, custom | 15 to 60 s | not on stock; plausible on custom [estimate] | keep for the custom lane |
| Jam: model reranks the next phrase goal and plan (2 to 4 tokens per 16 s phrase plus summary tokens) | M, custom | committed by bar 6 of the current phrase, else the rules plan plays | stock: no (one token takes about 5 bars, and prefill misses the deadline) | **custom only; dropped for stock** |
| Jam: stock mood pick every 16 to 32 bars | M, stock | 32 to 64 s with a rules fallback | marginal; needs a prefix snapshot that is not built | **dropped from the default jam**; at most a labeled diagnostic lane |
| Raw per-token mutation of notes | M | per step | no musical value at these speeds | dropped (kept only as the #13 diagnostic) |
| Free-text critique or chat | M | tens of seconds per line | technically yes, but no player value mid-jam | dropped |
| Model-generated notes in real time | M | per step | no | dropped |

## 5. Candidate agent behaviors, scored

| Behavior | Player value | Latency path | Needs | Agency risk | Verdict |
| --- | --- | --- | --- | --- | --- |
| **Call and Response**: you play 1 to 2 bars on the lead, the Pilot answers in the next bar on its own voice | Highest. The instant "someone heard me" moment; GenJam and Continuator lineage | Frame tables inside the last bar | Transition counts, transform table; model optional for transform choice | Low: it plays on its own voice and never overwrites yours | **Build (core)** |
| **Steer to the Drop**: Pilot proposes a BUILD plan with a visible countdown (thin the kick, rising fill, echo throw) to a DROP bar; you accept, delay or cancel | High. Gives the jam a goal and a payoff; flow's clear goal | Rules template at the boundary; model picks goal and timing a phrase ahead | Plan templates; goal policy | Medium: it edits shared parts, so telegraph plus veto plus pin are required | **Build** |
| **Bring Back Your Hook**: Pilot keeps the best phrase you played (the one you kept or repeated), and in a later section reintroduces it varied (another degree, displaced, on the glass) | High for ownership; the town-tune effect; Krol 2025 | Background; executes as a normal ANSWER-style phrase | Hook slot (16 notes), variation transforms | Low: it reuses your material | **Build** |
| **Learns Your Taste**: critic plus adaptation; at most one suggestion per phrase, as a telegraphed move; acceptance shapes future moves; saved across sessions | High over time; makes the partner feel personal | Frame-speed counters; save on SRAM | Taste table, move log | Low if limited to one move per phrase | **Build** (it is the critique and adapt half of the loop) |
| Continue this pattern as optional lanes | Medium | Background | Generator | Medium; option overload (Fu 2025) | Fold into ANSWER, no separate lane browser |
| Fills on demand | Medium | Frame | Fill table | None | Keep as a player control (L+A), the Pilot may also propose one |
| Auto-arrange a song from your loops | Low for a live toy; overlaps #52 | Background | Arranger | High: takes the wheel | **Avoid** (Afterimage territory) |
| Genre or mood steering by text | Low on a pad | Background | Text input | Low | **Avoid**; use the Y+D-pad intent steer instead |
| Free-text critic ("your bass is weak") | Low, slow, preachy | Slow | Text generation | Medium | **Avoid**; the critic speaks in moves, not words |
| Randomize or raw token-per-note mutation | Novelty only | Fast | None | High, generic | **Avoid** as a feature; keep raw mutation as the #13 diagnostic lane |
| Whole-song generation during play, or lyrics | Off-concept mid-jam | Very slow | Large model | High | **Avoid** during the jam; song composition happens only on request in the maker (Section 6); lyrics belong to #83 |

## 6. First build: the agentic maker

### 6.1 Flow [proposal]

1. **Title.** The last saved song is playing; on first boot, Night Ferry. Menu: NEW SONG, MY SONGS, JAM.
2. **Pick a genre.** Six cards (the presets in 7.4: House, Dub, Waltz, Arcade, Lofi, Break). Each card previews a 2-bar sting when highlighted. D-pad and A.
3. **Type a name.** On-screen keyboard (reuse the Agent Studio and terminal keyboard and the pinned tok512 encoder), up to 16 characters. Suggestion chips for players who do not want to type (HARBOR, RAIN, COMET and others).
4. **Watch and hear it being made.** About 60 to 120 s on stock [target]. A stage scene with the Pilot at a desk and a pipeline strip across the top: PLAN > WRITE > CRITIQUE > REVISE > PLAY. Each stage lights as it runs.
5. **Play it.** The finished loop runs in the grid view. Every part, pattern and chain step is editable with the 7.2 controls; B undoes any change.
6. **Save.** Start, then SAVE, writes the recipe to a slot (#82). The same name, genre and model version give the same song, so a song can be shared just by telling someone its name and genre.

### 6.2 The pipeline, stage by stage

| Stage | What the agent decides | Who decides | Class | What the player sees and hears |
| --- | --- | --- | --- | --- |
| PLAN 1: read the name | Mood from a small allowlist (for example calm, bright, dark, wild, sad, brave) | Stock model: encode the name with tok512, prefill it behind a fixed prompt, score the allowlisted mood words as the next token. Fallback: a keyword table plus a name hash | M, stock (30 to 90 s) | The Pilot reads the name letter by letter in a speech bubble; mood icons flicker, then one sticks. The genre drum loop already plays, so there is never silence |
| PLAN 2: shape | Key and mode, tempo within the genre range, swing, form (for example INTRO A A B A DROP OUTRO), energy curve per section | Rules table indexed by genre and mood, seeded by the name hash; custom model may choose the form | F to S | A form strip of section blocks draws; the drum loop retunes to the chosen tempo |
| WRITE 1: motif | A 1 to 2 bar hook in scale degrees | Rules: per-genre and per-mood Markov tables, K candidates, best by critic score. Custom model: 16 degree tokens under a grammar | S (rules) or M (custom) | The Pilot hums it: the motif plays on the lead as it is chosen |
| WRITE 2: parts | Bass, chords or pad, drums and counter-line per section, derived from the motif and energy curve | Rules generate-and-test | S | Parts join one at a time, like a band soundcheck; each new row lights on the grid |
| CRITIQUE | Scores per part: scale legality, range, kick and bass clash, density against the energy curve, phrase-end resolution, section contrast, repetition against novelty | Rules critic | F per part | The Pilot listens with a hand to its ear; each part gets a lamp (good, okay, weak); the weakest blinks |
| REVISE | Rewrite the weakest one or two parts, keeping a candidate only if it raises the score; at most two rounds so the wait is bounded | Rules (custom model may propose) | S | The Pilot crosses out the blinking row; the part changes audibly; its lamp rises |
| PLAY | Commit the recipe to the shared tables and hand over control | Code | F | The full song plays from the intro; the hint line shows the edit and jam controls |

Why this is agentic and not just a generator: the cartridge holds an explicit plan, produces work against it, measures that work with an independent critic and revises what failed, all on screen. It is the observe, propose, validate, commit and update loop of docs/native-agent-research.md at song scale. The player can steer mid-pipeline: B during CRITIQUE or REVISE skips to PLAY with the current best, and Y on a row asks the Pilot to redo that part.

### 6.3 Honest role of the model in the maker

- Stock stories260K is a tiny story model. Turning a typed name into a mood is a language task it can do, and the maker wait absorbs 30 to 90 s. The output is genuine and useful: it changes key, mode, tempo and the motif tables. It is not a changed seed.
- On stock, the musical writing stays in rules code. Claiming the stock model composes would be false.
- A custom music-domain core (degree, rhythm and form tokens, trained on the host in Rust from rules-maker output plus playtest saves) is the lane where the model writes the motif and form. It becomes the default only after beating the rules maker in a blind listening test, as #13 already requires for the director.
- If the model fails or times out, the rules choice is used and the strip shows it (an R mark instead of M).

### 6.4 Shared tables: one engine for the maker and the jam

| Table | Maker use | Jam use |
| --- | --- | --- |
| Genre and mood rows (scale, tempo, swing, density targets) | PLAN | Pilot personality and density caps |
| Degree and rhythm Markov tables per genre | WRITE | Call and Response, updated online with the player's notes |
| Transform table (echo, sequence, invert, displace, resolve) | section variations | answers and Bring Back Your Hook |
| Critic rules and weights | CRITIQUE and REVISE | pre-commit validation and per-move scoring |
| Plan templates (BUILD, DROP, SPACE and others) | energy curve per section | Steer to the Drop |
| Taste table (goal x verb x part weights) | biases WRITE toward what this player kept before | Learns Your Taste |
| Song recipe (patterns, chain, hook, settings) | output | input; edits write back to it |

Building the maker first is the right order. It exercises every table the jam partner needs (generation, transforms, critic, templates, recipe, save). It gives the stock model a real job at a feasible speed. It answers the owner's "presets to start from" with songs the player named. And it gives the player something they own before the partner starts playing with it.

## 7. Second build: the live jam layer, plus shared controls and presentation

### 7.1 Voices and ARAM [proposal]

Eight voices: 1 kick, 2 snare or clap, 3 tick or hat, 4 bass, 5 chord or pad stab, 6 glass (shared lead texture), 7 player lead, 8 Pilot lead. Player lead pans slightly left, Pilot lead slightly right with a touch of echo, so you can always hear who played what. ARAM sketch [estimate]: driver and tables 4 to 6 KiB, echo buffer 4 to 8 KiB, BRR samples 24 to 32 KiB, pattern and mailbox 2 to 4 KiB, leaving headroom inside 64 KiB. Measure in the build as #13 already requires.

### 7.2 Control map on the 12-button pad [proposal]

Base layer (grid and partner):

| Input | Action |
| --- | --- |
| D-pad | Move the cursor over parts (rows) and steps (columns) |
| A | Toggle the step under the cursor; you hear it immediately as a preview, it loops from the next pass |
| B | Undo the last change, yours or the Pilot's, at the next boundary; while a Pilot move is telegraphed, B vetoes it |
| X | Pin or release the part under the cursor (the Pilot cannot touch pinned parts; lock icon) |
| Y | Accept the telegraphed Pilot move now |
| Y held + D-pad | Steer the Pilot: Up = build, Down = calm or space, Left = answer me, Right = surprise me. Its face and goal badge change at once; the plan changes at the next boundary |
| Select | Swap view: Grid (edit) and Stage (performance, larger Pilot and visuals) |
| Start | Menu: preset, Pilot personality, save and load, tempo, swing, scale |

Hold layers:

| Input | Action |
| --- | --- |
| R held | **Jam layer.** The eight buttons Up, Right, Down, Left, B, A, Y, X play scale degrees 1 to 8 of the player lead, quantized to the step (MPC-style feel, swing applied). Releasing R for one beat ends your phrase; the Pilot answers in the next bar |
| L held | **Performance layer** (release returns everything, PO punch-in style): L+A fill (Elektron fill condition), L+B mute or return the part under the cursor, L+X echo throw on the last hit, L+Y stutter or note repeat, L+Left/Right groove variant, L+Up/Down filter or register shift |
| L+R | Drop now (skip the countdown; the Pilot reacts) |

Timing rules: the player's own notes and previews sound within one step; structural edits (mutes, variants, Pilot moves) commit at the bar; Start-menu changes commit at the phrase. These are already the semantics of the current mailbox.

### 7.3 The first 30 seconds, and the first 3 minutes [proposal]

The first 30 seconds happen on the song already playing at the title, so there is sound and a partner before any menu. NEW SONG (the maker) is offered at about 30 s, once the player has felt the instrument.

1. 0 s: Power on. Night Ferry is already playing. The Pilot sprite sits at the stage edge nodding on the beat. One line at the bottom: HOLD R AND PRESS ANYTHING.
2. 2 to 6 s: The player holds R and presses buttons. Every press makes an in-scale note, lit on the lead row. Nothing can sound wrong.
3. About 8 s: The player lets go. At the next bar the Pilot answers with a varied echo of what they just played, on the right side, its sprite playing. The goal badge reads ANSWER. First agent moment within about 10 s [target].
4. About 14 s: The Pilot points at the kick row. Kick cells ghost and a four-lamp countdown appears: BUILD 4. Hint line: Y YES  B NO.
5. About 22 s: Countdown runs out; the kick returns with a fill and the stage lights flare: the first drop, about 25 to 30 s in [target].
6. About 30 s: the hint line offers START: MAKE YOUR OWN SONG.
7. 30 s to about 3 min: genre card, name, then the 60 to 120 s pipeline show (Section 6), then the player's own song is playing and the Pilot is back on stage, ready to jam on it.
8. Afterward the hint line rotates once each through L (perform), X (pin), Y+D-pad (steer) and Start (save), then disappears.

### 7.4 Presets [proposal]

Six starting scenes (original material), each a kit, scale, tempo, swing, two or three part variants and a starting Pilot personality: Night Ferry (house, minor), Harbor Dub (slow, echo on the stab), Lantern Waltz (3/4 feel within 16 steps, major pentatonic), Rain Arcade (chip-like square BRR, fast), Station Lofi (swing 60 percent, dorian), Comet Break (broken kick, phrygian). Three Pilot personalities, each a parameter row in the policy table: Steady (one move per phrase, mostly LOCK IN and ANSWER), Chatty (answers every phrase, frequent hooks), Wild (bigger builds, more surprises). Wide walls without new mechanics.

### 7.5 Visuals that react [proposal, period SNES look]

- Field, ink and highlight from the 15-bit palette as the repository requires; no neon.
- Each trigger flashes its cell; the kick scales a stage lamp sprite for 3 frames.
- The Pilot sprite has distinct poses: listening (head tilt while you play), answering (playing), pointing (telegraph), thumbs up when you accept, shrug when you veto, leaning back during SPACE.
- Telegraph: ghost cells in the highlight colour one bar ahead; a countdown of bar lamps.
- BUILD: an HDMA colour gradient on the backdrop climbs a few steps per bar; DROP: one-frame flash and a brief mosaic burst (MOSAIC register), then settle.
- Echo throws draw a fading copy of the cell one row right.
- Secrets (Incredibox-style): rare combinations (for example all parts pinned and a perfect answer echo) trigger a stage reaction or an extra Pilot riff.

### 7.6 Save slots with #82 [proposal, sizes are estimates]

Save the recipe:

| Field | Bytes |
| --- | ---: |
| Header (magic, version, generator and model ids, type, length) and CRC-16 from #82 | 16 |
| Settings: preset, scale, root, tempo, swing, personality | 8 |
| Maker inputs: name (16 characters), genre, mood chosen and whether model or rules chose it, form | 24 |
| 8 patterns: 4 drum parts x 2-byte masks + 4 melodic parts x 8 bytes (16 nibble degrees) | 320 |
| Pattern chain (16 entries) | 16 |
| The player's hook (16 notes plus rhythm) | 16 |
| Pilot taste table | 32 |
| Pilot move log (last 64 moves, 2 bytes each) for exact replay of the jam | 128 |
| Total | about 560 |

That sits inside #82's 200 to 800 byte song estimate, about 55 songs per 32 KiB. Loading a song restores the Pilot's memory of you with it; a "new Pilot" option clears only the taste table. Model-chosen moves are stored as their committed move ids (and the model version in the header), so a song replays exactly even if the model changes.

## 8. Playtest plan, 10 people [proposal]

Participants: 3 non-musicians (including at least one child with a guardian), 4 casual players who have touched a music app, 3 producers or instrument players. Emulator with a real pad, headphones, normal speed.

Protocol (about 45 minutes each):

1. No manual. Five minutes free play from power-on, with think-aloud.
2. Maker: make two songs with genre and name of the player's choice. Half the participants see the pipeline show and half see a plain progress bar for the same wait (counterbalanced on the second song). Where the model lane exists, compare model and rules mood picks blind: "does this song fit its name?"
3. Two 8-minute blocks, counterbalanced: Pilot ON (rules policy) and Pilot OFF (same instrument, no partner). Where the model lane exists, a third blind block: rules Pilot versus model Pilot, labeled A and B only, as issue #13 requires.
4. "Make something you want to keep" for up to 10 minutes; then told "you can stop now" and timed for voluntary continuation.
5. Questionnaire and a 5-minute interview; then a blind listening round where each participant rates two other participants' saved songs.

What to measure:

| Measure | How |
| --- | --- |
| Time to first sound | Power-on to first player-caused note (log) |
| Time to first loop | First player edit that is heard on the next pass |
| Time to first own song | NEW SONG pressed to PLAY reached; plus abandonment or skip (B) during the wait, pipeline show against plain bar |
| Name fit | "Does this song fit its name?" 1 to 5, and blind model against rules mood pick where available |
| Edits after the maker | How many parts the player changed before saving; ownership slider before and after editing |
| Time to first Pilot answer and first accepted Pilot move | Log |
| Session length and voluntary continuation | Log after the "you can stop" cue |
| Accept, veto, undo and ignore rates for Pilot moves, by behavior | Log |
| Steer use (Y+D-pad) | Log |
| What players save | Slot contents: how many parts edited, hook present, share of moves made by the Pilot |
| Perceived ownership | "Who made this song?" slider 0 to 100 percent me; plus ownership items adapted from Louie et al. 2020 |
| Partner feel | Likert: "It felt like jamming with someone", "It understood what I was doing", "It took over" |
| Creativity support | CSI (Cherry and Latulipe 2014), including the collaboration factor |
| Safety, must be zero | Beat gaps, stuck notes, stale edits, changes to pinned parts, late model moves applied (issue #13 list) |
| Confusion points | Think-aloud codes: where they got stuck, what they tried that did nothing |

Reporting: with n = 10 report counts, medians and ranges, and quotes; no significance claims. Success targets for the next iteration [proposal]: median time to first sound under 5 s, first Pilot answer under 20 s, at least 7 of 10 prefer Pilot ON, median ownership at or above 60 percent me with the Pilot ON, veto rate under a third, zero safety events.

## 9. Recommendation

Order of work:

1. **Shared engine and eight voices.** Extend the SPC program to eight voices with separate player and Pilot leads, pattern memory and the chain, still committing on bar boundaries through the existing epoch mailbox. Build the shared tables from 6.4 and the song recipe, and #82 save slots.
2. **Maker, rules only.** Genre, name, then the visible PLAN, WRITE, CRITIQUE, REVISE, PLAY pipeline with the Pilot acting it out, then edit and save. It must be good with no model; that is the authored baseline.
3. **Maker, stock model.** Add the name-to-mood pick on stock stories260K inside the wait, with rules fallback and the M or R mark. This is the stock model's honest, feasible job: 30 to 90 s of wait time [estimate].
4. **Jam layer on the same tables.** The four behaviors, all frame speed: Call and Response first (it is the fun), then Steer to the Drop, Bring Back Your Hook, and Learns Your Taste. Add the hold layers (R jam, L perform) and Y intent steering.
5. **Custom-core lanes later.** The motif and form writer in the maker, and the per-phrase goal reranker in the jam (deadline at bar 6, rules fallback). Each must win a blind comparison against rules before it becomes the default. The stock model is not used in the live jam.
6. **Keep Afterimage Sessions distinct.** It is the autonomous arranger you listen to. Pulse Deck composes only when asked (the maker), then hands the song to the player and jams on it; it never takes over during play.

What makes this more than a beat interface: a named, visible goal; plans you can see one bar ahead; moves made only with your controls and respecting your pins; a critic you can watch; memory of your taste and your hook; and a maker that writes from your input (name, genre, kept phrases), never from a riff library.

## Sources

- Shneiderman 2007, CACM 50(12): https://www.cs.umd.edu/~ben/papers/Shneiderman2007Creativity.pdf
- Resnick and Silverman 2005, IDC: https://www-prod.media.mit.edu/publications/some-reflections-on-designing-construction-kits-for-kids-2/
- Cherry and Latulipe 2014, TOCHI 21(4): https://mkremins.github.io/refs/CSI.pdf
- Csikszentmihalyi 1990 and flow conditions review: https://pmc.ncbi.nlm.nih.gov/articles/PMC5973526
- Horvitz 1999, CHI: https://www.erichorvitz.com/chi99horvitz.pdf
- Yannakakis, Liapis, Alexopoulos 2014, FDG: https://researchr.org/publication/YannakakisLA14
- Rezwana and Maher, COFI: https://arxiv.org/abs/2204.07666
- Biles, GenJam: https://ojs.aaai.org/index.php/AIIDE/article/view/12642
- Pachet 2003, Continuator: https://www.francoispachet.fr/?p=4360
- Hoffman and Weinberg 2011: https://hrc2.github.io/assets/pdfs/papers/HoffmanWeinbergAuRo11.pdf
- Scarlatos et al. 2025, ReaLJam: https://arxiv.org/abs/2502.21267
- Louie et al. 2020, Cococo: https://youralien.github.io/files/cococo_chi2020_copy.pdf
- Huang et al. 2019, Bach Doodle: https://arxiv.org/abs/1907.06637
- Magenta Studio 2019: https://research.google/pubs/magenta-studio-augmenting-creativity-with-deep-learning-in-ableton-live/
- Suh et al. 2021, AI as Social Glue: https://researchr.org/publication/SuhYTC21
- Krol, Llano, McCormack 2025: https://arxiv.org/abs/2509.25834
- Krol, Llano Rodriguez, Loor Paredes 2025: https://arxiv.org/abs/2502.09055
- Fu et al. 2025, DIS: https://arxiv.org/abs/2501.15276
- Lyria Team 2025, Live Music Models: https://arxiv.org/abs/2508.04651
- Mario Paint: https://en.wikipedia.org/wiki/Mario_Paint
- Electroplankton: https://en.wikipedia.org/wiki/Electroplankton ; Iwai interview excerpts: https://nicolas-nova.squarespace.com/pasta-and-vinegar/2006/07/04/excerpts-of-toshio-iwais-interview
- PO-12 guide: https://teenage.engineering/guides/po-12
- KORG DS-10: https://en.wikipedia.org/wiki/KORG_DS-10 ; Korg Gadget review: https://musictech.com/2014/04/korg-gadget-review/
- Incredibox: https://en.wikipedia.org/wiki/Incredibox
- Song Maker: https://experiments.withgoogle.com/song-maker ; https://blog.google/outreach-initiatives/education/simple-music-making-everyone
- Patatap: https://en.wikipedia.org/wiki/Patatap
- Rhythm Heaven, Iwata Asks: https://iwataasks.nintendo.com/interviews/wii/rhythmheavenfever/0/0 ; https://www.nintendoworldreport.com/feature/43066
- Animal Crossing tune: https://www.nookipedia.com/wiki/Tune
- Roger Linn on swing and note repeat: https://www.attackmagazine.com/features/interview/roger-linn-swing-groove-magic-mpc-timing/
- Elektron fill mode (Cycles manual): https://manualslib.com/manual/1790470/Elektron-Cycles.html?page=32
- Novation Circuit review: https://www.soundonsound.com/reviews/novation-circuit
- Ableton Learning Synths: https://musicradar.com/news/abletons-free-learning-synths-website-could-be-the-easiest-way-to-learn-the-basics-of-sound-design
- Sound Fantasy: https://en.wikipedia.org/wiki/Sound_Fantasy ; https://lostmediawiki.com/Sound_Fantasy_(Cancelled_1993_SNES_Game) ; https://project.satellaview.org/snes/article/soundfantasy/
- Otocky: https://en.wikipedia.org/wiki/Otocky ; https://www.hardcoregaming101.net/otocky-2/
- LSDj: https://battleofthebits.com/lyceum/View/LSDj ; https://synthtopia.com/?p=70755
- Nanoloop: https://nanoloop.com/one/nanoloop16.html ; https://gameinformer.com/b/features/archive/2014/10/26/nanoloop-the-amazing-game-boy-music-creation-cartridge.aspx
- Electroplankton reviews on the missing save: https://www.pocketgamer.com/electroplankton/review/ ; https://gamesradar.com/electroplankton-review ; https://strangehorizons.com/wordpress/non-fiction/reviews/electroplankton-for-nintendo-ds/
- Mario Paint composer limits (fan documentation): https://tasvideos.org/Forum/Topics/12806
- Music 2000 / MTV Music Generator: https://en.wikipedia.org/wiki/Music_2000 ; https://psxdatacenter.com/games/U/M/SLUS-01006.html ; https://en.wikipedia.org/wiki/MTV_Music_Generator_2
- FamiTracker and chiptune community: https://battleofthebits.com/lyceum/View/FamiTracker ; https://sites.lsa.umich.edu/8bitmusic/chiptune-community/
- Demoscene heritage: https://aalto.fi/en/news/the-demoscene-accepted-to-the-national-inventory-of-living-heritage ; https://efgamp.eu/2021/03/19/demoscene-accepted-as-unesco-cultural-heritage-in-germany/
- Repository: docs/pulse-deck.md, docs/native-agent-research.md, docs/afterimage-sessions.md, model-design-spec.md, issues #13, #52, #82.

Verification caveats: Sound Fantasy's cancellation reason and Otocky's exact note mechanics were not found in sources and are not claimed; Mario Paint limits come from fan documentation; the Magenta Studio author list differs between sources; GenJam's 1994 paper was cited through later summaries; Iwai's "no failure" framing was not found verbatim and is not claimed; all cartridge budgets above are estimates without a parity tier.
