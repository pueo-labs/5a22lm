# Text to console graphics on a stock Super Nintendo

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Research report, Tokens4SNES picture track.
Status: research and experimental design only. No repository file was edited. Every seconds figure
below is an [estimate] from the repository cost model unless it is marked [measured]; none carries
a parity tier yet, so none may be quoted in docs, commits or PRs (AGENTS.md "Parity before speed").

Prototype numbers in this report come from a std-only Rust scratch crate (`proto/src/main.rs`, not published)
(power analysis, compute budgets, CIEDE2000 and OKLab ramp checks, compositional split construction).

---

## 0. Executive summary

1. **Problem statement.** "Text to console graphics" maps a caption to the native data that the
   S-PPU draws: a scene state (background, light, objects with variant, colour variant, position,
   size, flip, layer, effects), resolved into tile indices from a project-owned tile bank, CGRAM
   palettes, BG tilemaps, OAM entries, HDMA tables and colour-math settings. Because every output
   symbol indexes a table that the build already validated, the picture is valid by construction.
   The open problem is not pixel synthesis. It is (a) parsing free text into a correct, compositional
   plan, (b) arranging that plan readably under hard PPU budgets, and (c) doing so inside 10 seconds
   (fast) or 5 minutes (quality) of 65816 time while the wait itself is enjoyable.

2. **Recommended architecture: an anytime agent, not a single forward pass.** A small planner turns
   the caption into a checklist of atomic propositions (DSG style: entities, attributes, relations,
   global light and setting). Legal, checked tool calls (set background, place object, move,
   recolour, add reflection, refine tiles) edit a scene state that is always renderable. A critic
   scores the state against the checklist plus readability and layout terms, and the loop revises the
   worst issue until the budget ends. The screen always shows the best valid state so far. This reuses
   the repository's existing legal-action discipline (`agent::run` with budget and step cap, Station
   Shift's "model proposes, game validates" rule, issue #14) and maps one to one onto the
   self-correcting generation literature (SLD, Idea2Img, Self-Refine, Write-Execute-Assess).

3. **Budgets (owner retarget).** Fast mode is about 600 NTSC frames, about 2.14e8 master clocks;
   quality mode is about 18,000 frames, about 6.43e9 master clocks. After a worst-case wait-show NMI
   cost of about 7.6 percent of each frame, fast mode buys roughly 0.2M to 1.1M int8 PPU-multiplier
   MACs, or roughly 3M to 10M ternary lookup-adds if the unmeasured 20 clock kernel holds. Quality mode
   buys 30 times that. Sections 4.3 to 4.6 turn these into model sizes and pass counts: in fast mode a planner
   of about 50k MACs plus roughly 35 to 250 learned-critic evaluations (int8; about 70 at the
   planning figure) or well over a thousand (ternary), with thousands of cheap symbolic critic
   checks either way; in quality mode
   beam search over edits, a palette search and 8 to 12 masked tile-refinement passes over object
   regions.

4. **Wait show.** A painter sprite at an easel acts out each agent step (thinking with checklist
   icons in a thought bubble, sketching the sky, placing the boat, fixing the light), driven entirely
   from NMI by OAM DMA, CGRAM palette cycling and CGRAM/window/mosaic HDMA. The NMI never writes the
   shared latch ranges `$210D-$2114` or `$211B-$2120`, never uses the 5A22 multiplier or divider, and
   owns its own DMA channels. Section 4.8 budgets OBJ, VRAM and CGRAM for the character, specifies how
   partial passes appear, and grounds the design in the perceived-wait literature (Maister; Myers;
   Harrison et al.; Buell and Norton's labor illusion; Zakay and Block's attentional gate).

5. **Evidence from the prior studies and this report's prototype.**
   - Picture Letters never beat caption-feature retrieval on unseen subjects (0.344 vs 0.353 moth,
     0.403 vs 0.543 bell). A cell classifier cannot express subjects it never saw; a scene-code
     planner over an art bank can, provided the subject is in the bank.
   - The art prototype's fixed-colour subtract for night merges 5 of 48 adjacent ramp steps to pure
     black (hull, trunk, wood, wood2, dark: outline and shadow both become BGR555 0,0,0). Day and dusk
     keep every step at least 8.23 and 5.85 CIEDE2000 apart. Night lighting must use light-aware ramps
     or a floor, not a blind subtract (hypothesis H6).
   - At the scale of a few thousand synthetic scenes, a random 80/20 split already puts an unseen
     compound into 219 of 1200 test scenes (18 percent). Random splits are not an in-distribution
     control at this data size; every result must be reported per compositional stratum.
   - A human 2AFC study needs about 169 independent judgments to detect a 60 percent win rate at
     alpha 0.05 with 80 percent power (exact binomial), about 290 after Bonferroni over 8 contrasts,
     and roughly three times as many raw judgments once rater clustering is counted.

6. **Seven falsifiable hypotheses** (section 5) with advance thresholds, baselines (retrieval,
   grammar-only parser, current Picture Letters model, best-of-K without revision, a larger single-pass
   model at matched clocks), compositional held-out splits and power calculations, plus a ranked
   roadmap (section 7) that ships the fast mode first and grows it into the quality mode without a
   second code path.

---

## 1. Context: what the repository already knows

### 1.1 Shipped Picture Letters (docs/model-lab.md, docs/math.md "Native picture decoder")

- Input: up to 64 UTF-8 bytes, hashed with `((3 * previous) XOR current) AND 63` into 64 buckets plus
  an intercept. Output: 384 sign-tested bits (two palette-index bits for each of 16 x 12 cells), from
  signed int8 perceptron rows that deduplicate to 16 distinct rows (1024 weight bytes plus 384 row
  indices). Each cell is enlarged to 16 x 16 pixels. A 64-byte row chooses one of two four-colour
  palettes. Authored conventions handle six lighting suffixes and an interior " and " (two panels).
- Evidence: perfect parity on two emulators; the learned decoder never beat cosine retrieval on the
  six withheld prompts; ordered features fixed the "diamond over bars" vs "bars over diamond"
  collapse that any bag of byte pairs must suffer (a Winoground-type failure of the encoder itself).
- `picture-codebook`: a 64-pattern native tile dictionary reconstructs a held-out room poorly (22659
  of 32768 pixels, 66 of 512 exact tiles); separating shape from palette banks raises this to 26230
  pixels and 96 tiles. Lesson: shape and palette must be predicted as separate factors.

### 1.2 The picture design study (an unpublished local prototype report and compare sheets)

- Fast mock: the same 192 cells through a corner autotile table (256 shape keys, 76 distinct tiles,
  2432 ROM bytes), a 16-colour BG1 ramp, an HDMA backdrop gradient and a BG3 drop shadow by colour-math
  subtraction. Quality mock: the same object over a composed scene (sky gradient, far and near BG2
  layers, reflection, sun or moon sprites). The compare sheets show the ceiling of this route: the
  object silhouettes are only as good as the 16 x 12 cell grid, so polish (bevels, shadows, gradients)
  cannot rescue a whale that reads as a teapot.

### 1.3 The art prototype (an unpublished local prototype)

- A 94-line `.shp` shape DSL (materials as four-step hue-shifted ramps; `poly`, `rect`, `ellipse`,
  `line`, `dot`; joins and erasures) renders six authored objects at several sizes into 4bpp tiles,
  with per-object 15-colour sub-palettes, BG2 grounds, HDMA skies and a simulated fixed-colour
  subtract for dusk and night. Every scene passes its own budget validator, using 8 to 35 unique 8 x 8
  tiles (256 to 1120 VRAM bytes) for the object layer.
- The contact sheet is the strongest evidence in the repository that the *art bank route* meets the
  look rule: these frames read as 1992 to 1994 SNES art, while the Quick, Draw! sketches beside them
  do not, filled or not. The decision recorded in the local wave plan (not published) follows: art is generated
  programmatically from the project's own DSL; external datasets are used only for coverage checks.

### 1.4 The wave plan (picture section) and its gaps

The plan specifies: Mode 1 with BG1 objects (4bpp, per-object sub-palette), BG2 backgrounds, BG3
text, OBJ sun, moon and stars, an HDMA CGRAM gradient, colour-math lighting and no scroll HDMA during
inference (decision D3). It proposed a sub-second fast head (hashed bag to 48 dimensions to scene-code
heads, about 21k MACs) and a 16 to 30 second MaskGIT refiner. The owner has since (a) retargeted both
budgets to about 10 s and about 5 min, (b) asked for an agentic plan-act-critique loop instead of a
single pass, and (c) required an entertaining wait. This report redesigns around all three.

### 1.5 Platform facts used throughout

- Master clock 21,477,273 Hz; NTSC frame 1364 x 262 = 357,368 master clocks; 600 frames is
  2.144e8 clocks, 18,000 frames is 6.433e9 clocks.
- Measured and reported MAC cost: 179.2 (tuned, FastROM) to 333.8 (textbook, SlowROM) master clocks
  per MAC on the PPU signed multiplier `$211B/$211C` read at `$2134-$2135` (docs/math.md section 4,
  research.md section 3). The model-study note in the wave plan records that the docs' speed table
  was 3 to 5 times optimistic against a measured stock forward pass, with about half the time spent
  outside the MAC loop. This report therefore carries a "gap" multiplier of 1, 2 and 3.
- The ternary lookup-add kernel (27-entry tables per three inputs, about 20 clocks per weight) is an
  [estimate] that has not been benchmarked.
- Decision D3: during inference main-thread code owns `$210D-$2114` and `$211B-$2120`; Mode 7 is
  not used; any write into the shared old latch between the two `$211B` writes corrupts the multiply.
- The S-PPU cannot read back its composited output. VRAM, CGRAM and OAM are readable, but no frame
  buffer exists. Any "framebuffer critic" on the console must re-derive an approximate image from the
  tables it wrote. This matters for the critic (section 4.2).

---

## 2. Research questions specific to console-native generation

General text-to-image research asks how to synthesise pixels. Here the PPU synthesises the pixels and
the model chooses symbols. That moves the hard questions:

- **RQ1 Representation.** Which output factorisation (scene code over an art bank; tile indices over
  a codebook; a program in the shape DSL; a hybrid) gives the best faithfulness and look per byte of
  ROM and per clock, given that every symbol must index a validated table? Where does each factor
  live (BG1, BG2, BG3, OBJ, CGRAM, HDMA, colour math)?
- **RQ2 Compositional language grounding at tiny scale.** Can a hashed n-gram encoder with a few tens
  of kilobytes of weights bind attributes to the right entity, respect order ("boat left of house" vs
  "house left of boat"), count, and transfer to unseen (object, attribute, light, relation)
  combinations, when every word it knows was synthesised from a project grammar?
- **RQ3 Validity under hard budgets.** How should the system enforce PPU constraints (8 BG
  sub-palettes of 16 colours with one sub-palette per 8 x 8 tile; 128 OAM entries, 32 sprites and 34
  sprite tiles per scanline; VRAM and DMA bandwidth; title-safe area; no scroll or Mode 7 writes during
  inference) so the result is valid by construction rather than repaired, and what does constraint
  masking cost in quality?
- **RQ4 Anytime improvement.** With a fixed clock budget, is it better to spend it on a larger
  single-pass model, on sampling K candidates and reranking, or on an iterative plan-act-critique
  loop? What is the shape of quality versus budget between 1 s, 10 s, 60 s and 5 min?
- **RQ5 Critics without a frame buffer.** What can a critic measure from scene state and from a
  cheap table-derived coarse image, and how well does it agree with humans and with an independent
  host judge? How do we prevent the loop from optimising the critic instead of the picture?
- **RQ6 Palette science under colour math.** How should ramps be built in a perceptual space so that
  outline, shadow, mid and light stay distinct after BGR555 quantisation and after dusk and night
  colour math, while staying inside the period look (field, ink, highlight; no neon)?
- **RQ7 The wait as part of the product.** Does a legible, animated depiction of each agent step
  reduce perceived wait and raise satisfaction relative to a progress bar at the same real duration,
  without stealing compute or touching forbidden registers?
- **RQ8 Evaluation.** Which metrics are valid for 256 x 224, 15-bit, tile-quantised art with many
  acceptable interpretations per caption? How do scene-level checks (validity, checklist faithfulness,
  binding, layout) relate to frame-level ones (readability, contrast, seams, human preference)?

---

## 3. Literature survey and what transfers

Each subsection states the core idea, then **Transfer** (what to take) and **Does not transfer**
(what to leave). Citations are numbered in the bibliography (section 9).

### 3.1 Scene and layout generation from text

- **Abstract scenes** (Zitnick and Parikh [1]; Zitnick, Parikh and Vanderwende [2]). Clip-art scenes
  of a fixed library (children, animals, objects with pose and expression) were authored by crowd
  workers from sentences, and a model learned to place library items. This is the closest prior art
  in spirit: the output is symbolic (item ID, position, depth, flip), the renderer is fixed, and
  semantic content can be studied separately from pixels. **Transfer:** the whole framing; the
  measurement of which visual features (occurrence, relative position, depth, flip) carry meaning;
  the use of a closed clip-art vocabulary to isolate semantics. **Does not transfer:** their
  crowd-authored data scale (10,020 scenes); our corpus must be synthesised from a grammar.
- **Text2Scene** (Tan, Feng and Ordonez [3]). A sequence-to-sequence model emits, step by step,
  "what object, where, with what attributes" onto a canvas, attending to the caption and to the
  current canvas; it handles abstract scenes, cartoon scenes and composite images without GANs.
  **Transfer:** the step-wise object emission conditioned on the current canvas is exactly our
  agent's "place" action; its evaluation of object, attribute and relation recall on abstract scenes
  is the template for our checklist metrics. **Does not transfer:** convolutional recurrent canvas
  encoders, far beyond the 65816 budget.
- **WordsEye** (Coyne and Sproat [4]) and **spatial knowledge for text to 3D** (Chang, Savva and
  Manning [5]). Rule-driven parse to scene, and learned spatial priors for implicit placement ("a
  table" implies on the floor). **Transfer:** a grammar-only parser is a mandatory baseline;
  implicit support relations (boats on water, birds in sky, houses on ground) are priors we encode
  in the art bank as anchor metadata.
- **LayoutGAN** [6], **LayoutVAE** [7], **LayoutTransformer** [8], **BLT** [9], **LayoutDM**
  (discrete diffusion [10]; continuous transformer diffusion [11]). Layout as a set of (class, box)
  elements, generated adversarially, variationally, autoregressively, by masked bidirectional
  refinement, or by diffusion. BLT and discrete LayoutDM matter most: both predict *discrete*
  quantised boxes with masked iterative refinement and support conditional completion ("these
  elements fixed, fill the rest"), which is how our quality mode edits a scene the fast mode built.
  **Transfer:** quantised box tokens (x in 16 columns, y in 8 rows, size in 4 classes is enough at
  256 x 224); masked refinement with confidence-based re-masking; conditional completion as an
  interaction primitive. **Does not transfer:** model sizes (millions of parameters).
- **Scene graph to image** (Johnson, Gupta and Fei-Fei [12]). Graph convolution over (subject,
  predicate, object) triples produces a layout, then pixels. **Transfer:** the intermediate scene
  graph is the right interface between language and layout; our checklist is a scene graph plus
  global attributes. **Does not transfer:** the pixel generator, which the PPU replaces.
- **LLM layout planners as teachers.** LayoutGPT [13] prompts a large model with CSS-like layouts to
  plan numerically and spatially faithful boxes; LLM-grounded diffusion (LMD) [14] uses a large model
  to emit boxes and captions that a layout-conditioned generator follows; RPG [15] recaptions,
  plans regions and generates. **Transfer:** a large host-side planner can label synthetic and real
  captions with plans to distil into the cartridge parser (knowledge distillation [16]).
  **Constraint:** AGENTS.md forbids paid service calls without explicit approval, so the teacher must
  be a local open-weight model or an owner-approved run, and its outputs must be checked against the
  grammar before use.

### 3.2 Program synthesis and inverse procedural modelling for graphics

- **CSGNet** [17], **Shape programs** (Tian et al. [18]), **ShapeAssembly** [19], **Learning to infer
  graphics programs from hand drawings** (Ellis et al. [20]), **DreamCoder** [21]. Images are
  explained by short programs in a domain-specific language; neural proposals are checked by
  executing the program. **Transfer:** our `.shp` DSL is such a language and our scene state is a
  program over it. Executing a candidate (rendering tables) and scoring it is cheap on the host and
  cheap enough on the console at the scene level. DreamCoder's library learning suggests a host-side
  tool that discovers reusable sub-shapes (window, wave, fin) to shrink the art bank.
- **Inverse procedural modelling**: Metropolis procedural modelling (Talton et al. [22]),
  neurally-guided procedural models (Ritchie et al. [23]), inverse procedural modelling of trees
  (Stava et al. [24]), example-based synthesis of 3D object arrangements (Fisher et al. [25]).
  **Transfer:** treat layout as inference in a probabilistic grammar whose likelihood combines
  constraint satisfaction and learned priors; MCMC or SMC proposals guided by a small network is the
  quality-mode search. **Does not transfer:** long MCMC chains (thousands of steps per sample) beyond
  the quality budget except at the scene-code level.
- **Write, Execute, Assess** (Ellis et al. [26]). A policy writes program lines, a REPL executes
  them, a value function assesses partial programs, and sequential Monte Carlo searches. This is the
  closest algorithmic template for our agent loop: policy = action proposer, REPL = renderer, value =
  critic, SMC/beam = quality-mode search.
- **SPIRAL** [27] and **Learning to Paint** [28]. Agents that paint with a real renderer stroke by
  stroke, rewarded by a discriminator or by reconstruction. **Transfer:** confirms that "an agent
  using a fixed renderer as a tool" is a well-founded generative model, and supplies the painter
  metaphor for the wait show. **Does not transfer:** reinforcement learning at that scale.

### 3.3 Discrete and tile-based generation

- **VQ-VAE** [29] and **VQGAN** [30]. Images become grids of codebook indices. Our 8 x 8 4bpp tiles,
  with H and V flips and sub-palette selection, are a hand-specified VQ codebook whose decoder is the
  PPU. **Transfer:** the codebook learning objective (commitment, usage balancing) for fitting a
  256-tile shared codebook to the rendered art bank on the host, the factorisation of shape and
  palette already measured in `picture-codebook`. **Does not transfer:** learned convolutional
  decoders; the decoder is fixed.
- **PixelRNN/PixelCNN** [31, 32]. Autoregressive per-position generation. On tiles this means
  896 sequential decisions per screen; too slow and error-accumulating for our budgets but useful as
  a host density model to score tile-transition plausibility (seam likelihood).
- **MaskGIT** [33], **Token-Critic** [34], **Muse** [35], **D3PM** [36], **VQ-Diffusion** [37].
  Masked or discrete-diffusion generation predicts all tokens in parallel and commits the most
  confident ones over a small number of steps (MaskGIT reports its best quality at roughly 8 to 12
  iterations, with a cosine masking schedule). Token-Critic adds a separate critic that chooses what
  to re-mask. **Transfer:** the quality-mode tile refiner; the explicit step count is a natural
  progress unit for the wait show; Token-Critic is the tile-level analogue of our scene-level critic.
  **Does not transfer:** full bidirectional attention over 896 positions (section 4.5 shows a full
  256-way head over 896 tiles costs about 24.8M MACs per step).
- **PCGML survey** (Summerville et al. [38]), **VGLC** [39], **Super Mario as a String** [40],
  **Markov models for maps** (Snodgrass and Ontanon [41]), **MarioGAN** [42], **TOAD-GAN** [43],
  **PCGRL** [44], **expressive range analysis** (Smith and Whitehead [45]), **ASP for PCG** (Smith and
  Mateas [46]). Tile-based game content is generated from small corpora with Markov chains, LSTMs,
  GANs searched by evolution, and RL editing agents. PCGRL is directly relevant: an agent edits a tile
  map one legal change at a time under a reward, which is our action loop at the tile level.
  Expressive range analysis plots generated content over two descriptive metrics to show coverage
  and bias. **Transfer:** Markov tile models as cheap seam scorers; latent-space search under hard
  playability constraints (MarioGAN) as a pattern for "learned prior plus checked constraint"; ASP
  for exact budget satisfaction on the host (to prove the action legality tables complete); expressive
  range plots for diversity. **Does not transfer:** GAN training on our tiny data.
- **WaveFunctionCollapse** (Gumin [47]; Karth and Smith [48, 49]; Merrell [50]). Local adjacency
  constraints learned from an example, solved by entropy-ordered constraint propagation with
  backtracking. Karth and Smith show WFC is constraint solving and add discriminative learning of
  which adjacencies to forbid [51]. **Transfer:** a WFC-style adjacency table over the tile bank
  provides (a) a legality mask for tile refinement (only tiles whose edges match neighbours), (b) a
  zero-MAC seam repair action for fast mode. **Does not transfer:** unbounded backtracking; on the
  console, propagation must be bounded per frame.
- **Constrained decoding.** Grid beam search [52], PICARD [53], grammar-constrained decoding [54],
  Outlines-style finite-state guidance [55], semantic loss [56], constrained conditional models
  [57, 58]. Outputs are masked at each step to the set of continuations that keep a grammar or
  constraint satisfiable. **Transfer:** every head on the cartridge applies a legality mask before
  argmax (object classes allowed on this background; positions inside the safe area and within
  scanline limits; colour variants that fit the remaining CGRAM). Semantic loss lets host training
  push probability mass onto legal outputs so masking removes less. This is how "valid by
  construction" is enforced, and it costs only a table lookup per logit.
- **Pixel-grid constraints on diffusion.** PAPify [59] projects intermediate diffusion predictions
  onto a fixed grid and palette during denoising and reports state-of-the-art pixel-art results.
  **Transfer:** confirms "project to the legal set at every step" as the design principle; a local
  host-side constrained diffusion model could serve as an optional teacher for tile codebook targets.

### 3.4 Agentic and iterative generation under compute budgets

- **Plan and act.** ReAct [60] interleaves reasoning and tool calls; Plan-and-Solve [61] plans
  first then executes; VisProg [62] and ViperGPT [63] compose vision modules into executable programs
  from a language model. **Transfer:** the caption becomes a program of legal tool calls executed by
  a trusted interpreter; the model never touches hardware directly. This is the same authority split
  issue #14 requires ("the interpreter, not a prompt, enforces allowed tools and limits").
- **Critique and revise.** Self-Refine [64], Reflexion [65], Self-Debugging [66], Idea2Img [67],
  self-correcting LLM-controlled diffusion (SLD) [68], GenArtist [69]. SLD is the closest image
  analogue: plan objects with a language model, detect what the generator produced, compute the
  difference, then apply add, delete, reposition and attribute edit operations. Self-Refine reports
  most of its gain in the first few iterations. **Transfer:** our critic computes the difference
  between checklist and scene state exactly (no detector needed, because the scene state is known),
  so the SLD loop is cheaper and more reliable on the console than in its original setting.
- **Generate then verify; scaling inference compute.** Training verifiers [70], process supervision
  [71], AlphaCode's sample-filter-cluster [72], Large Language Monkeys [73] (coverage rises roughly
  log-linearly with samples when a verifier is exact), compute-optimal test-time scaling [74]
  (adaptive allocation by difficulty beats uniform best-of-N), inference-time search for diffusion
  [75]. **Transfer:** for checklist items the critic is an exact verifier, so best-of-K and repair
  behave like the code-generation case; for aesthetic terms the critic is learned and imperfect, so
  reward hacking must be measured (H4). Easy captions should stop early and give the budget back
  (anytime stop rule).
- **Search.** Tree of Thoughts [76] and MCTS [77] over partial solutions; beam search is the
  simplest instance. **Transfer:** quality mode keeps a small beam of scene states and expands the
  best few by their worst issue; MCTS is reserved for later because its rollouts multiply critic
  calls.
- **Anytime algorithms** (Zilberstein [78]). An anytime algorithm returns a valid answer whenever
  interrupted, with quality non-decreasing in time, and its value is characterised by a performance
  profile. **Transfer:** the formal contract for both modes: always a valid picture on screen,
  monotone best-so-far, a measured performance profile (H3), and interruptibility (B cancels, A
  accepts early).

### 3.5 Compositional generalisation and evaluation

- **Benchmarks.** T2I-CompBench [79] (attribute binding, spatial and non-spatial relations, complex
  compositions), GenEval [80] (object-focused: single and two objects, counting, colours, position,
  attribute binding, checked by a detector), TIFA [81] (question-answer faithfulness), DSG [82]
  (Davidsonian scene graph: atomic, unique, dependency-aware questions so that "is the boat red" is
  not asked when no boat exists), Winoground [83] (same words, different order, different picture),
  relational understanding tests [84]. **Transfer:** DSG is the right *structure* for our checklist,
  and because we own the scene state we can answer DSG questions symbolically and exactly, instead of
  through a VQA model. Winoground pairs become a hard metric (both members right). GenEval's
  categories become strata of our test set.
- **Binding failures.** Structured diffusion guidance [85], Attend-and-Excite [86] and SynGen [87]
  document catastrophic neglect (an entity missing) and attribute leakage (the red of one noun
  colouring another). Our first measured analogue is Picture Letters' bag-of-byte-pairs collapse on
  reversed captions. **Transfer:** explicit binding counters (missing entity, wrong-entity attribute,
  swapped relation) per caption.
- **Compositional splits.** SCAN [88], COGS [89], CFQ's maximum compound divergence (MCD) [90],
  CLEVR [91]. MCD keeps atom distributions similar and makes compound distributions maximally
  different. **Transfer:** build held-out splits by compound, measure atom and compound divergence
  (prototype in section 4.10), and generate captions and scenes from a CLEVR-style grammar with
  program-level ground truth.
- **Image metrics.** SSIM [92], LPIPS [93], DreamSim [94], CIEDE2000 [95, 96], Vendi diversity
  [97]. **Transfer:** CIEDE2000 for palette and readability work (it is defined on colour pairs and
  is meaningful on flat pixel-art colours); SSIM on luminance only as a secondary reference metric
  when a single oracle target exists; LPIPS and DreamSim only on nearest-neighbour upscaled frames and
  only as secondary, because both are trained on natural photographs; Vendi on scene-code embeddings
  for diversity.
- **Human preference.** Thurstone [98], Bradley-Terry [99], Perez-Ortiz and Mantiuk's pairwise
  scaling guide [100], Mantiuk et al.'s comparison of subjective methods (pairwise comparison is the
  most accurate and least biased of the four methods compared) [101], ITU-R BT.500 viewing conditions
  [102], Pick-a-Pic [103] and Chatbot Arena [104] (Bradley-Terry over crowdsourced pairwise votes),
  equivalence tests [105], false discovery rate control [106]. **Transfer:** 2AFC with Bradley-Terry
  scaling, a pre-registered analysis, cluster-aware power (section 5.0).

### 3.6 Pixel art craft and palette science

- **Perceptual colour spaces.** OKLab and OKLCH (Ottosson [107]) give near-uniform lightness and hue
  with simple arithmetic; CIEDE2000 [95] gives a standard difference. **Transfer:** build every ramp
  in OKLCH (lightness steps fixed, hue shifted toward a cool shadow and a warm light, chroma peaking
  at the mid tone, the craft rule the art prototype already encodes in HSV), then quantise to BGR555
  and verify adjacent-step CIEDE2000 above a floor in every lighting state. Section 4.9 shows why the
  verification must include colour math.
- **Quantisation and dithering.** Median cut (Heckbert [108]); ordered and error-diffusion halftoning
  (Ulichney [109]). **Transfer:** the host art pipeline quantises to sub-palettes; ordered (Bayer)
  dithering is the period-correct choice for gradients because it is tile-stable and compresses under
  flip deduplication, while error diffusion creates unique tiles and noise. Skies avoid dithering
  entirely through HDMA gradients.
- **Pixel art research.** Pixelated image abstraction (Gerstner et al. [110]), depixelising
  (Kopf and Lischinski [111]), GAN sprite generation (Coutinho and Chaimowicz [112]), constrained
  diffusion pixel art [59]. Practitioner sources (Saint11 [113], Slynyrd [114]) codify readability at
  small sizes: silhouette first, limited ramps, clusters over single pixels, outlines selectively
  lightened, value contrast between subject and ground. **Transfer:** these become measurable
  readability terms: silhouette area and compactness at each size, subject-ground lightness contrast,
  orphan-pixel count, and outline continuity, all computed on the host for the art bank and,
  coarsely, by the console critic per placement.

### 3.7 Tiny conditional models

- **Hashed n-gram encoders.** Feature hashing [116] and fastText [115] show that a bag of hashed
  word and character n-grams with a linear or shallow head is a strong text classifier at tiny
  cost. **Transfer:** the planner's encoder. Word unigrams and bigrams plus character trigrams hashed
  into 1024 buckets of 32 to 64 dimensions; ordered position tags (the repo's XOR-32 trick
  generalised to "which clause, which side of a relation word") fix bag-order blindness.
- **Small quantised MLPs.** Quantised networks [117], ternary weight networks [118], BitNet b1.58
  [119]. **Transfer:** int8 for the first ship (matches the existing PPU kernel); ternary as the
  speed lever once its lookup-add kernel is measured.
- **Structured prediction with constraints** [56, 57, 58] and **data synthesis from grammars**
  (CLEVR [91]), **curriculum** (Bengio et al. [120]), **text augmentation** (EDA [121]).
  **Transfer:** the training corpus is generated: sample a scene program from the grammar, render it,
  realise one to several captions with synonym, word-order and template variation, and train
  slot heads under masks. Curriculum: single object, then attributes, then two objects with a
  relation, then three.

---

## 4. System design: an anytime painting agent on the 65816

### 4.1 Output space: the scene state is the program

```
SceneState (about 64 bytes, fixed layout, stored in WRAM, saved to SRAM as a postcard)
  global   : setting (16), light (day, dawn, dusk, night), weather/effect flags, seed
  entities : up to 6 slots of
             class (48 to 64), shape variant (2), colour variant (4 to 8), size (16, 32, 48 px),
             x (8 px columns, 32), y (8 px rows, 28), flip H, layer (BG1 or OBJ), depth order,
             effects (reflection, shadow), sub-palette slot
  tiles    : optional override list from the tile refiner (position, tile id, flip, sub-palette)
Render(SceneState) -> BG1/BG2/BG3 tilemaps, VRAM tile uploads, CGRAM sub-palettes,
                      OAM, HDMA gradient table, colour-math registers
```

Render is a deterministic, table-driven function written once in 65816 assembly and once in Rust
(the host reference), compared frame by frame in both emulators as every other cartridge in the
repository is. Every field is an index into a build-validated table, so any SceneState that passes
the legality predicate renders validly. Saving a picture saves the SceneState (about 64 bytes) instead
of 258 bytes of cells: an 8 KiB battery SRAM holds over 100 postcards.

### 4.2 The loop: planner, legal tools, critic, revise

```
caption --(planner)--> checklist P = {entity(e1, boat), colour(e1, red), entity(e2, house),
                                      left_of(e1, e2), light(dusk), setting(sea)}
S := initial_construct(P)                       # greedy legal placements, always valid
show(S); best := S
loop until work budget spent or (all P satisfied and critic gain < epsilon) or player presses A/B:
    issues := critic_symbolic(S, P)             # exact checklist diff plus layout and readability penalties
    i := worst(issues)
    cands := legal_actions_targeting(i, S)      # at most 8, each argument checked
    for c in cands: score_symbolic(apply(c, S))  # cheap
    top := best 1 to 2 by symbolic score
    for c in top: score_learned(apply(c, S), caption_embedding)  # expensive part
    if best candidate improves the total score: S := apply(c*, S); wait-show acts out c*
    else: mark i as stuck, move to the next issue
    if score(S) > score(best): best := S; show(best)
```

**Mapping onto what the repository already has.**

| Existing piece | Role here |
| --- | --- |
| `agent::run(prefix, card, proposals, budget, cap)` in `tools/tokens4snes-cli/src/agent.rs`: refuses a prefix plus card over budget, stops at a step cap, records a trace whose rounds must agree | host reference of the painting loop: prefix = caption features, card = checklist, proposals = legal tool calls, budget = work units, cap = iteration cap; `require_same` becomes the cross-core determinism check |
| The same rule on the 65816 (`bench_agent.s`), checked by `all` against `agent::run` | the cartridge loop is verified the same way: native trace equals host trace, step for step |
| Station Shift: the model scores a closed set of legal actions; game code validates and commits; the player can overrule; stale proposals are rejected by game-state checks (verification.md, held-out station orders: all 50 stale model proposals rejected) | the proposer scores only legal tool calls; the interpreter re-validates each call against the current SceneState before applying it; the player can accept, cancel or browse alternatives |
| Issue #14 (Super Agent Studio): the interpreter, not a prompt, enforces allowed tools, time, token and context limits; log stop reasons; compare with a strong authored route; use the simpler path if it does as well | the same authority split and the same "simpler path wins" decision rule in H1 and H2 |

- **Planner.** A hashed n-gram encoder (word unigrams and bigrams, character trigrams, position tags
  for clause and relation side) into 1024 buckets of 48 int8 dimensions, a 48-96-96 MLP, and masked
  heads: global (setting 16, light 4, effect 8) and per entity slot (class 48 plus empty, colour
  variant 8, size 4, count 4, relation to a previous slot 8). The checklist is read directly off the
  heads. Alternatives for each slot (second-best class or relation) are kept as cheap plan variants.
  The on-cart `stories260K` model is not a fast-mode planner: a measured stock forward pass costs
  about 7.2 s per token at position 1 (wave plan model study), so a six-token plan would consume the
  whole fast budget, and its KV cache competes for WRAM. It remains an optional quality-mode
  paraphrase normaliser to test in H1's ablation, not a dependency.
- **Tools (actions).** `set_setting(s)`, `set_light(l)`, `place(slot, class, variant, colour, size,
  x, y, flip)`, `move(slot, dx, dy)`, `resize(slot, size)`, `recolour(slot, variant)`,
  `reorder(slot, depth)`, `add_effect(slot, reflection|shadow)`, `remove(slot)`,
  `repair_seams(region)` (zero-MAC WFC adjacency repair), `refine_tiles(region, steps)` (quality
  mode). Each argument is validated by an integer predicate before it can be proposed: inside the
  title-safe area; at most 4 BG1 sub-palettes in use (or a sharing rule); OBJ entries within the 32
  sprites and 34 tiles per scanline limits; VRAM tile budget; reflection only over water; class
  allowed in this setting. This is exactly the repository's agent contract: `agent::run(prefix, card,
  proposals, budget, cap)` refuses over-budget contexts and caps steps, and Station Shift shows the
  model proposing among legal actions while game code validates and commits. Illegal proposals are
  not repaired; they are never generated, because every head is masked.
- **Critic.** Two parts. (1) A symbolic critic over the scene state: each checklist proposition is
  true or false by definition (presence, count, colour variant, size order, left/right/above/below/on
  with fixed geometric margins, light and setting), plus penalties for overlap of salient regions,
  occlusion of a named entity, leaving the safe area, ground contact, and readability (an ROM table of
  OKLab lightness contrast between each material mid tone and each setting's ground and sky under
  each light). Cost about 10k master clocks per state, so thousands of evaluations fit even in fast
  mode. (2) A learned critic: the caption half of its first layer is computed once (96 x 64); each
  state adds a 64-dimensional scene feature built by summing per-entity embedding rows, then 64 x 64
  plus 64 x 1 MACs, about 4.2k MACs per evaluated state. It is trained on the host to predict pairwise
  human or teacher preferences between valid scenes for the same caption (Bradley-Terry loss).
- **No frame buffer.** Where a pixel-level term is wanted (for example "the boat is hard to see at
  night"), the critic rebuilds a coarse 32 x 28 image from per-tile mean OKLab values (one ROM byte
  triple per tile and sub-palette, 896 lookups), never from the PPU.
- **Determinism.** The stop rule must be a work-unit budget (iterations and MACs calibrated to
  frames), not a frame count, so that the final picture is identical on Snes9x, Mesen-S and hardware
  whatever the NMI timing. A frame-count cap remains only as a safety net and is logged when it fires.

### 4.3 Budgets turned into MACs

Usable clocks subtract a worst-case wait-show NMI cost of 27,000 master clocks per frame (7.6
percent; section 4.8). [estimate], no parity tier.

| Mode | Kernel | Gap x1 | Gap x2 | Gap x3 |
| --- | --- | ---: | ---: | ---: |
| Fast, 600 frames | PPU multiplier, 179.2 clk/MAC (tuned, FastROM) | 1.11M MAC | 0.55M | 0.37M |
| Fast, 600 frames | PPU multiplier, 333.8 clk/MAC (textbook, SlowROM) | 0.59M | 0.30M | 0.20M |
| Fast, 600 frames | ternary lookup-add, about 20 clk/weight [unmeasured] | 9.9M | 5.0M | 3.3M |
| Quality, 18,000 frames | PPU multiplier, 179.2 | 33.2M | 16.6M | 11.1M |
| Quality, 18,000 frames | PPU multiplier, 333.8 | 17.8M | 8.9M | 5.9M |
| Quality, 18,000 frames | ternary lookup-add, about 20 [unmeasured] | 297M | 149M | 99M |

The planning figures used below are the pessimistic-but-plausible column, tuned kernel with a x3 gap:
**0.37M int8 MACs in fast mode and 11M in quality mode**, with the ternary column as the upside
once its kernel is measured.

### 4.4 Fast mode (about 10 s): what the budget buys

| Component | Size | Cost | When |
| --- | --- | ---: | --- |
| Encoder bag | 1024 x 48 int8, about 85 features per 64-byte caption | about 4k adds | 0.0 to 0.1 s |
| Planner MLP | 48-96-96 | about 14k MAC | |
| Global heads (setting, light, effects) | 28 logits | about 2.7k MAC | sky and ground preview by about 0.5 s |
| Entity heads, 4 slots | 4 x 73 logits | about 28k MAC | each object appears as its slot decodes, about 1 to 2.5 s |
| Placement search | 128 positions x 4 sizes per entity, table scoring, legality masks | no MACs, about 50k clk per entity | |
| Seam repair | WFC adjacency on contact rows | no MACs | |
| Critic loop | symbolic on every candidate, learned on the top 1 to 2 | about 4.2k MAC per learned evaluation | 2.5 to 10 s |
| Total MACs | about 50k planner plus 70 learned evaluations | about 0.35M | |

At the planning figure the loop affords about 70 learned evaluations (roughly 30 to 70 accepted
edits); at the ternary figure it affords several hundred, at which point the symbolic critic, not
compute, is the bottleneck. A larger planner is the alternative use of the same clocks; H2 tests
which wins.

### 4.5 Quality mode (about 5 min): what the budget buys

Quality mode is the fast mode followed by more of the same anytime loop and two extra tools. There is
no second pipeline: the fast result at about 10 s is the quality mode's first preview.

| Phase | Work | Cost at the planning figure |
| --- | --- | --- |
| 0 to 10 s | fast mode exactly | 0.35M MAC |
| 10 to 60 s | beam of 4 scene states over edits, plan variants from second-best heads, palette variant search per object (symbolic) | about 2M MAC, about 480 learned evaluations |
| 60 s to 5 min | `refine_tiles`: masked tile refinement over object regions and seams; 3 x 3 tile context of 8-dimensional tile embeddings plus 24 conditioning features, 96-32 hidden, 32-way shortlist per position drawn from the object's part library and the shared 256-tile codebook | 192 positions x 4.1k MAC = 0.79M MAC per full step; 8 to 12 steps = 6.3M to 9.4M MAC; with incremental recomputation of only positions whose neighbourhood changed, the later steps cost about a third |
| any time | larger "judge" critic for the final beam only (verifier pattern) | under 0.5M MAC |

Costs that do **not** fit in int8 quality mode: a full-screen 896-position refiner with a 256-way
head costs 24.8M MAC per step (217 s at 179.2 clk/MAC, gap x1). The ternary kernel would make a
full-screen refiner with a 32-way shortlist practical (3.67M per step, about 27 to 80 steps in
budget). Full-screen refinement is therefore gated on measuring the ternary kernel.

### 4.6 Expected quality per budget step (predictions to be falsified by H3)

Two literature regularities set the expected shape. Best-of-K selection with an informative
critic gains like the expected maximum of K draws: the prototype's Monte Carlo gives 0.56, 1.03,
1.43, 1.77, 2.07, 2.36 and 2.59 standard deviations for K = 2, 4, 8, 16, 32, 64, 128. Going from 8 to
64 candidates buys only 0.93 more, versus 1.43 for the first 8. Iterative refinement (Self-Refine)
and masked decoding (MaskGIT) both concentrate their gains in the first few iterations. Exact
verifiers (our checklist) sustain log-linear coverage gains with more samples (Large Language
Monkeys); learned critics plateau and then get exploited.

| Budget step | Added capability | Predicted checklist all-correct, compositional test split | Predicted 2AFC versus the previous step |
| --- | --- | --- | --- |
| B0, about 0.5 s | single pass, greedy placement | baseline, guess 0.45 to 0.60 | n/a |
| B1, about 2.5 s | plus legality and exact checklist repair of missing entities and relations | B0 plus 0.10 to 0.20 | 0.65 to 0.75 |
| B2, about 10 s (fast) | plus learned-critic revise loop, plan variants | B1 plus 0.03 to 0.08 | 0.55 to 0.65 |
| B3, about 60 s | plus beam 4 and palette search | B2 plus 0.01 to 0.03 | 0.52 to 0.60 (mostly readability) |
| B4, about 5 min (quality) | plus tile refinement on objects and seams | about B3 (no checklist change expected) | 0.55 to 0.65 on look only |

These are guesses written down in advance so H3 can refute them. If B4 does not beat B3 on look by at
least 0.55 with the pre-registered sample size, quality mode should be shortened to the point where
the measured curve flattens.

### 4.7 ROM, WRAM, VRAM, CGRAM and OAM implications

**ROM (LoROM).** [estimate]

| Item | Bytes |
| --- | ---: |
| Code (render, agent loop, critic, kernels, NMI, UI) | 24 to 40 KiB |
| Object art bank: 48 classes x 3 sizes (4 + 16 + 36 tiles) x 2 variants x 32 B, minus about 35 percent flip and blank deduplication | about 112 KiB |
| Backgrounds: 16 settings x about 96 unique 4bpp tiles | about 48 KiB |
| Shared refinement codebook, 256 tiles | 8 KiB |
| Painter character, about 24 animation frames x 24 tiles, streamed | about 18 KiB |
| BG3 font (2bpp), ramps (64 materials x 4 steps x 4 lights x 2 B), contrast and adjacency tables | about 8 KiB |
| Planner int8 (embedding 48 KiB, MLP 14 KiB, heads 30 KiB) | about 92 KiB |
| Learned critic, judge critic, tile refiner (embeddings, MLP, shortlists) | about 45 KiB |
| **Total** | **about 360 to 375 KiB** |

This fits a 512 KiB LoROM with about 140 KiB to spare. Growing to 64 classes and four sizes, or
adding a second art style, crosses into 1 MiB (8 Mbit), a common board size for 1992 to 1994 games
and inside the period hardware rule. Ternary packing shrinks the models from about 137 KiB to about
35 KiB.

**WRAM (128 KiB).** Scene states: current, best and a beam of 4 (6 x 64 B); checklist (16
propositions x 4 B); activations (under 1 KiB); caption features (under 256 B); tilemap shadows for
BG1, BG2 and BG3 (3 x 2 KiB); OAM shadow (544 B); two HDMA tables, double buffered (about 1.5 KiB);
refiner state for 896 positions (token, confidence, mask: about 2.7 KiB); coarse 32 x 28 OKLab image
for the critic (about 2.7 KiB); ternary lookup tables if used (8 KiB, which must not collide with the
direct page and stack in the low 8 KiB mirror). Total under 32 KiB. The `stories260K` KV cache
(five layers, 256 positions) is far larger; the painter and a live language model should not be
resident at once, which is another reason the planner is a small dedicated model.

**VRAM (64 KiB) in Mode 1.**

| Region | Bytes |
| --- | ---: |
| BG1 object tiles, 4bpp, up to 384 tiles (up to 6 objects at 48 px) | 12 KiB |
| Shared refinement codebook, resident | 8 KiB |
| BG2 background tiles, 4bpp, up to 288 | 9 KiB |
| BG3 text and checklist glyphs, 2bpp, 256 tiles | 4 KiB |
| OBJ: painter (two frame slots, double buffered), bubble, icons, sun, moon, stars, one promoted moving object | 12 KiB |
| Tilemaps BG1, BG2, BG3 (32 x 32 each) | 6 KiB |
| **Total** | **51 KiB of 64** |

Per-VBlank DMA stays under about 4 KiB: OAM 544 B, at most 1 KiB of tilemap rows, at most 1 KiB of
painter frame tiles or 1.1 KiB of a newly placed 48 px object, palette writes. A new object
therefore appears within one or two frames of being placed.

**CGRAM (256 colours).** BG sub-palettes 0 and 1: backdrop (colour 0, rewritten per line by HDMA for
the sky) and BG3 text, which in Mode 1 reads entries 0 to 31. BG 2 and 3: background setting. BG 4
to 7: one per BG1 object, so at most four distinct-palette objects on BG1; further objects must
share a palette or go to OBJ. OBJ 0 and 1: painter. OBJ 2: sun, moon, stars. OBJ 3: bubble, icons,
sparkles. OBJ 4 to 7: objects promoted to sprites during a move, and spare. The CGRAM allocation is
itself a legality predicate for `place` and `recolour`.

**OAM (128 entries).** Painter 6 to 10 entries; bubble and icons up to 10; sun or moon 1 to 4; stars
up to 16; one moving object up to 6 (a 48 px object as one 32 x 32 plus five 16 x 16). Worst scanline:
about 12 sprite tiles, well under the 34-tile limit.

### 4.8 The wait show: a painter who acts out every step

**Why the wait matters, from the literature.** Nielsen's response-time limits (after Miller [122,
123]) put 10 s at the edge of keeping attention on a task; beyond it, people need percent-done
feedback. Myers found that percent-done indicators were strongly preferred [124]. Harrison et al.
showed that the dynamics of a progress bar change perceived duration [125] and that visual
augmentation of the bar (backwards-moving ribbing) made identical waits feel shorter [126]. Maister's
propositions [127] state that occupied time feels shorter than unoccupied time, uncertain and
unexplained waits feel longer, and that waits feel longer when the outcome's value is unclear. Buell
and Norton's labor illusion [128] showed that people valued a service more, and tolerated a longer
wait, when the interface showed the work being done (operational transparency). Zakay and Block's
attentional-gate model [129] and the Block, Hancock and Zakay meta-analysis [130] report that
prospective duration judgments shorten as attention is drawn away from time by a concurrent task.
Hohenstein et al. compared loading-screen designs for perceived performance [131] and are a template
for H7's protocol. Games have long filled loads with play: Namco's patent on a playable game during
loading [132] (now expired) is the canonical example.

Design consequences: (1) show the actual work, step by step, in the picture itself (labor illusion,
explained wait); (2) give an honest progress unit (checklist items satisfied out of planned; refinement
pass k of n), never a fake bar; (3) put something good on screen early (sky by about 0.5 s, first
object by about 1 to 2.5 s) so the wait is spent watching improvement rather than nothing; (4) vary
the character's idle behaviour so a 5-minute wait is not one loop; (5) offer optional light play in
quality mode that costs no inference time.

**What the player sees, per agent step.**

| Agent step | Painter action (OBJ) | Picture change | Hardware path (all NMI or HDMA, all safe) |
| --- | --- | --- | --- |
| Parsing | taps chin; thought bubble fills with 16 px icons of the planned entities, a light icon and a setting icon | none | OAM; icons are the 16 px size from the art bank |
| `set_setting`, `set_light` | sweeps a wide brush across the top | sky gradient tweens in, ground fades from paper colour | HDMA table pointer swap (DMA registers `$43x2-$43x4`), CGRAM writes in VBlank, `COLDATA $2132` |
| `place` | walks along the bottom margin to below the target, reaches up | object first as a pencil underdrawing (same tiles, a graphite-and-paper sub-palette), then colours in over 16 frames, optionally with mosaic 15 to 0 limited to the object's scanlines | VRAM tile DMA, CGRAM fade, HDMA on `MOSAIC $2106` |
| `move`, `resize` | steps back, squints, drags | the object is promoted to sprites and glides pixel by pixel, then is baked back into BG1 at the 8 px grid | OAM, OBJ tile DMA, BG1 tilemap rows |
| `recolour`, light fixes | adjusts a lamp; palette swatches cycle | sub-palette crossfade | CGRAM in VBlank; `CGWSEL $2130`, `CGADSUB $2131`, `COLDATA $2132` |
| `refine_tiles` (quality) | dabs with a fine brush; the brush hops between committed regions | uncommitted tiles shimmer (palette cycling on one sub-palette); each pass commits a batch; status reads PASS 4 OF 10 | CGRAM cycling 32 B per frame, BG1 tilemap rows |
| Checklist satisfied | ticks appear beside icons in the bubble | none | OAM |
| Done | bows; sparkles | final picture; the window frame opens | OAM, window registers `$2126-$2129` via HDMA or VBlank |

A BG3 status line names each step in plain words (SKETCHING THE SKY, ADDING THE BOAT, FIXING THE
LIGHT, CHECKING BOAT LEFT OF HOUSE) inside the safe area. The SPC700 plays brush and paper sounds and
a quiet tune at no cost to the S-CPU beyond APU port writes (`$2140-$2143`).

**Controls.** A accepts the current best at any time (anytime contract); B cancels and keeps the
best so far; Y restarts with a new seed; X saves the postcard (the SceneState); in quality mode L and R
browse the beam's alternatives, and the D-pad moves the painter or catches paint drops in an optional
toy that runs entirely in NMI and has no effect on the picture. Cancel latency is one loop iteration
(under about 0.1 s at the planning figure), checked between iterations from a flag the NMI sets.

**Register discipline (decision D3).**

- The NMI and every HDMA channel never write `$210D-$2114` or `$211B-$2120`. Consequently no
  scrolling, parallax or Mode 7 effects run during inference; all motion is OAM, CGRAM, mosaic,
  window and colour-math. HDMA destinations are restricted to `$2121/$2122` (CGRAM), `$2106`
  (mosaic), `$2126-$2129` (windows) and `$2130-$2132` (colour math).
- The NMI never uses the 5A22 multiplier and divider (`$4202-$4206`, results `$4214-$4217`), because
  their results cannot be saved and restored around an interrupt.
- The NMI owns dedicated DMA channels distinct from the HDMA channels and from any main-thread
  general DMA.
- CGRAM is written only in VBlank or by HDMA during HBlank (at most a few bytes per line).
- Verification: the emulator harness records every PPU register write with its source (NMI, HDMA,
  main) and asserts zero writes to the forbidden ranges inside inference windows, on both cores.

**NMI cost.** Worst case per frame: OAM DMA 544 B (about 4.4k clocks), 1 KiB tilemap rows (about
8.2k), 32 B CGRAM (about 0.3k), animation logic (about 3k), one HDMA channel writing three bytes per
line (about 11k over 224 lines): about 27k master clocks, 7.6 percent of a frame. Typical frames are
nearer 10k (3 percent). Section 4.3 already deducts the worst case.

**Character budget.** Painter about 32 x 40 px: 2 OBJ entries at 32 x 32 plus 2 at 16 x 16 per frame;
about 24 animation frames (think 3, sketch 4, walk 4, reach 3, step back 2, lamp 3, bow 3, idle
variants 2) at about 20 tiles each, streamed from ROM into two double-buffered OBJ slots (about 1.3
KiB of OBJ VRAM resident, about 0.6 KiB DMA per animation frame change, at most every fourth frame).
Two OBJ sub-palettes (skin and clothes; easel and brush). Bubble and icons: up to 10 entries, one
OBJ sub-palette. The painter stays in the bottom margin band during generation and walks off or
stays when the picture is done (player choice).

**Partial passes are always valid pictures.** Each displayed state is a SceneState that passed the
legality predicate. The underdrawing palette and the shimmer are colour treatments of valid tiles,
not invalid states. A screenshot taken at any frame is a picture the cartridge could have finished
with.

### 4.9 Palette finding from the art prototype ramps

The prototype re-implemented the art prototype's ramp builder (HSV with hue drift toward a cool
shadow and a warm light) for its 16 materials, quantised to BGR555, applied the prototype's fixed
colour subtract for each light, and measured adjacent steps with CIEDE2000 (validated against
Sharma's test pair 1: 2.0425) and OKLab lightness.

| Light | Adjacent steps | Identical colours | CIEDE2000 under 3 | Minimum CIEDE2000 | Median |
| --- | ---: | ---: | ---: | ---: | ---: |
| Day | 48 | 0 | 0 | 8.23 (cream) | 18.83 |
| Dusk (subtract 1, 5, 9) | 48 | 0 | 0 | 5.85 (cream) | 17.66 |
| Night (subtract 11, 9, 3) | 48 | 5 | 5 | 0.00 (hull) | 16.27 |

At night the outline and shadow steps of hull, trunk, wood, wood2 and dark all clamp to (0, 0, 0):
the object loses its shading and its outline merges with its shadow. Mid tones move on average 27.3
CIEDE2000 from day to night. A blind subtractive colour-math pass is therefore not a safe lighting
model for dark materials. Remedies to test in H6: per-light ramps authored in OKLCH and stored in
ROM (2 KiB), a lightness floor before subtraction, or a half-subtract plus fixed-colour blend.

### 4.10 Split finding

On a synthetic scene-code space (8 settings, 4 lights, 24 objects, 4 colour variants, 4 relations,
one or two objects: 1,191,936 codes before position, size and flip), 6000 sampled scenes, a random
80/20 split gave atom divergence 0.001 and compound divergence 0.078 (Keysers et al.'s Chernoff
measure, alpha 0.5 and 0.1), with 182 of 901 test compound types and 219 of 1200 test scenes
containing a compound never seen in training. A split that holds out a fixed family of (object,
colour) and (object, light) compounds made every test scene novel (2808 of 2808) with atom divergence
still 0.004. The global divergence numbers barely separate the two splits (0.078 vs 0.084) because
the test scenes also contain many familiar compounds; per-scene novelty is the more informative
statistic at this scale, and results must be stratified by it.

---

## 5. Hypotheses and falsifiable experiments

### 5.0 Shared protocol

- **Caption sets.** Generated from a project grammar (CLEVR-style programs [91]) with synonym,
  template and word-order variation, plus a real-caption set collected from volunteers who never see
  the grammar (the only guard against grammar overfitting; see section 8). Grammar captions carry
  program ground truth; real captions are annotated with checklists by two annotators (Cohen's kappa
  reported; disagreements adjudicated).
- **Splits (all fixed and hashed before any model is trained).** S-iid (random, stratified by
  novelty); S-comp-attr (held-out object-colour and object-size compounds); S-comp-light (held-out
  object-light and setting-light compounds); S-comp-rel (held-out subject-relation-object triples,
  every atom seen); S-order (Winoground pairs: same words, swapped roles; both members must be right);
  S-count (more entities than any training caption, to measure length generalisation); S-para
  (held-out templates and synonyms for seen scenes); S-real (volunteer captions); S-oov (objects absent
  from the art bank; the right behaviour is graceful abstention: a "nearest class" plus a status line,
  never a crash). Atom and compound divergence and per-scene novelty are reported for every split
  (section 4.10). Exposed captions from Picture Letters are kept as regressions only.
- **Primary automatic metric.** DSG-symbolic all-correct rate: the fraction of captions whose every
  checklist proposition holds in the final SceneState, with DSG dependency semantics (an attribute
  question about a missing entity counts as failed, not skipped). Secondary: proposition-level
  accuracy; binding-error counts; validity (must be 100 percent; any failure is a bug, not a score).
- **Automatic sample size.** For paired comparisons of all-correct rates with an expected discordant
  fraction of about 0.2 and a 0.05 absolute difference, McNemar needs about (1.96 + 0.84)^2 x 0.2 /
  0.05^2, about 630 captions; use **650 captions per split**, paired across arms, 95 percent paired
  bootstrap intervals over captions (10,000 resamples), Benjamini-Hochberg over all secondary metrics.
- **Human 2AFC sample size** (prototype, exact one-sided binomial against 0.5, 80 percent power):

  | True win rate | n at alpha 0.05 | n at alpha 0.05/8 |
  | ---: | ---: | ---: |
  | 0.55 | 654 | 1144 |
  | 0.60 | 169 | 290 |
  | 0.65 | 76 | 130 |
  | 0.70 | 42 | 73 |
  | 0.75 | 28 | 46 |

  These n are independent judgments. Raters are clustered: with m judgments per rater and an
  intraclass correlation icc, the design effect is 1 + (m - 1) x icc (1.95 for m = 20, icc = 0.05; 2.95
  for m = 40, icc = 0.05; 4.90 for m = 40, icc = 0.10). **Plan:** two primary human contrasts (H2 and
  H3, alpha 0.025 each, minimum detectable win rate 0.60), each needing about 215 independent
  judgments; with m = 30 and an assumed icc of 0.05 (deff 2.45) that is about 530 raw judgments per
  contrast, about 1060 in total, for example 36 raters x 30 trials. A 6-rater pilot estimates icc
  first; if it exceeds 0.10 the rater count rises, not the trials per rater. Every judgment uses a
  different caption where possible, so caption is also modelled as a random effect. Analysis: mixed
  logistic regression with rater and caption random intercepts (primary), Bradley-Terry scaling across
  all systems (descriptive) [99, 100]. Attention checks: one identical pair and one wrong-caption pair
  per 15 trials; raters failing two are excluded by a rule fixed in advance. Presentation: native
  256 x 224 frames at an integer 3x nearest-neighbour scale on one calibrated display (ITU-R BT.500
  conditions as guidance [102]), left/right randomised, systems blinded. Recruitment of paid raters
  is a spend and needs the owner's approval; volunteers are the default.
- **Clocks are measured, not assumed.** Every arm's budget is enforced in work units and checked in
  emulator master clocks; arms are "matched" when their emulator clock totals differ by under 5
  percent. Speed results carry their parity tier.

### H1. A slot-factorised planner trained on grammar-synthesised data generalises compositionally where retrieval and the cell decoder cannot

- **Claim.** The masked slot-head planner (section 4.2) reaches DSG all-correct at least 0.80 on
  S-comp-attr and S-comp-light and at least 0.70 on S-comp-rel and S-order, while caption-feature
  retrieval of the nearest training scene stays below 0.50 on the same splits.
- **Baselines.** (a) Retrieval: cosine over the same hashed features, returns the nearest training
  SceneState. (b) Grammar-only parser: hand-written keyword and pattern rules over the same vocabulary
  (WordsEye-style), no learning. (c) Current Picture Letters model, scored by mapping its cells to the
  nearest scene (reported for continuity; it cannot express unseen subjects). (d) Ablations: no
  position tags (bag only); no masks; no curriculum; no augmentation.
- **Decision thresholds (fixed now).** Adopt the learned planner if it beats retrieval by at least
  0.20 absolute on S-comp-rel and S-order and beats the grammar-only parser by at least 0.05 on S-para
  and S-real (95 percent bootstrap lower bound above zero). If the grammar-only parser is within 0.02
  of the learned planner on S-real, ship the parser and reallocate the learned capacity to the critic
  (issue #14's rule: a simpler path that does as well wins).
- **Falsified if** the learned planner is below 0.60 all-correct on S-comp-rel, or below retrieval on
  any compositional split.
- **Compute.** Host: corpus of 200k scenes x 3 captions synthesised in seconds; planner about 0.15M
  parameters trains in minutes on CPU (Rust trainer); 5 seeds per arm. Emulator: 650 captions x 9 splits
  x 2 cores at fast-mode settings, about 1 to 5 hours of CPU in parallel batches.

### H2. At matched clocks, the agentic plan-critique-revise loop beats single-pass generation and best-of-K selection

- **Claim.** With the fast budget (600 frames) and identical planner, art bank and renderer, the
  agentic loop (A4) improves DSG all-correct over the strongest non-agentic arm by at least 0.05 on
  S-comp-rel plus S-order plus S-count, and is preferred in human 2AFC for faithfulness.
- **Arms (all at matched emulator clocks).** A1 single pass, greedy placement, then idle (shows the
  value of the remaining budget). A2 single pass with a planner widened until planner plus placement
  fill the budget (about 96 to 256 hidden units). A3 best-of-K: K plan variants from the head
  distribution, each placed greedily, the critic chooses, no revision. A4 agentic loop with symbolic
  and learned critic. A5 agentic loop with the symbolic critic only. A6 (quality-mode only) beam 4.
- **Metric.** Primary: DSG all-correct on S-comp-rel, S-order and S-count pooled (650 captions each).
  Secondary: proposition accuracy, binding errors, readability score, time to first satisfied
  checklist, human 2AFC faithfulness (A4 versus the better of A2 and A3, 215 independent judgments as
  in 5.0).
- **Decision thresholds.** Adopt the agentic loop if A4 minus max(A2, A3) is at least 0.05 with a
  95 percent bootstrap lower bound above 0 and the human win rate is at least 0.60 (one-sided test
  at alpha 0.025 significant). If A3 is within 0.01 of A4, ship best-of-K (simpler, no revision
  machinery). If A5 equals A4 within 0.01, drop the learned critic from fast mode.
- **Falsified if** A4 is not better than A3 on the primary metric, or worse on any validity or
  readability metric.
- **Compute.** Host Rust reference with the clock cost model: milliseconds per caption, full sweeps
  over K and iteration caps in minutes. Emulator confirmation: 650 captions x 6 arms x 2 cores x 10 s
  emulated; at an assumed 20x to 100x real-time headless speed, about 1 to 4 CPU hours.

### H3. Quality grows monotonically and with diminishing returns over the budget ladder, and the 5-minute mode earns its time

- **Claim.** The anytime performance profile is non-decreasing at B0 to B4 (section 4.6) on every
  split, gains concentrate before about 10 to 60 s, and quality mode (B4) is preferred over fast mode
  (B2) on look.
- **Metric.** DSG all-correct and readability at B0, B1, B2, B3, B4 on the same 650 captions (the
  same run, snapshotted, so the comparison is exactly paired); human 2AFC B4 versus B2 on look.
- **Baselines.** The ladder itself; B0 is the single-pass baseline; a time-matched quality run with
  refinement disabled isolates the tile refiner.
- **Decision thresholds.** Monotonicity: no step may lose more than 0.005 on any primary metric
  (best-so-far guarantees this for the critic's score; the test checks it holds for the metric too).
  Keep the 5-minute mode only if the B4 versus B2 human win rate is at least 0.60 (alpha 0.025). If it
  is between 0.50 and 0.60, shorten quality mode to the shortest step whose win rate over B2 is not
  significantly lower than B4's (equivalence margin 0.05, TOST [105]).
- **Falsified if** any predicted range in section 4.6 is missed by more than its width, in which case
  the table is replaced by the measured profile.
- **Compute.** Quality-mode emulation: 650 captions x 300 s emulated x 2 cores, about 3 to 16 CPU
  hours at 20x to 100x real time; parallel to under 2 hours on 8 cores.

### H4. A small learned critic agrees with people well enough to steer, and the loop does not learn to fool it

- **Claim.** On held-out captions, the learned critic's pairwise choices agree with human 2AFC
  majority at least 70 percent (Kendall tau at least 0.4 against Bradley-Terry scores), and optimising
  against it does not reduce an independent judge's score.
- **Protocol.** Train the critic on host-generated preference pairs (synthetic perturbations of
  correct scenes: swapped attributes, moved relations, overlaps, low contrast, and teacher labels if
  an approved or local teacher exists). Hold out a second critic with a different seed and feature
  hashing as the independent judge, plus the human study. Goodhart check: for B2 and B3, compare the
  steered critic's gain with the held-out judge's gain; a ratio above 2 flags exploitation.
- **Baselines.** Symbolic critic only; random choice among valid candidates.
- **Decision thresholds.** Keep the learned critic if agreement at least 0.70 and the held-out judge
  improves by at least half as much as the steered critic. Otherwise restrict the learned critic to
  tie-breaking among symbolically equal states.
- **Falsified if** agreement is below 0.60 or the held-out judge's score falls as steering increases.
- **Compute.** Critic training minutes on CPU; 1,000 human-labelled pairs reused from the H2 and H3
  studies (no extra recruitment).

### H5. Masked tile refinement over a shared codebook improves the look of contacts and seams without hurting faithfulness

- **Claim.** In quality mode, 8 to 12 masked refinement passes over object regions and seams reduce
  a seam-mismatch metric by at least 50 percent and win human 2AFC on look against the same scene
  without refinement, with no loss in DSG all-correct.
- **Metrics.** Seam mismatch: count of 8 x 8 tile edges whose border pixels disagree with the
  host-rendered continuous composite (the art bank rendered at full resolution with true occlusion,
  shadows and reflection) by more than CIEDE2000 10. Reference metrics against that composite:
  mean CIEDE2000 per pixel, SSIM on OKLab lightness (secondary, caveated), DreamSim on 4x
  nearest-neighbour upscales (secondary). Human 2AFC on look.
- **Baselines.** No refinement; WFC adjacency repair only (zero MACs); refinement with the full
  256-way head on the host (upper bound, not affordable on cart).
- **Decision thresholds.** Ship the refiner if seam mismatch falls at least 50 percent, the human
  win rate is at least 0.58 at the planned n (pooled into the H3 study), and DSG all-correct changes
  by less than 0.005. If WFC repair alone reaches 80 percent of the refiner's seam gain, ship WFC repair
  in fast mode and drop the refiner.
- **Falsified if** refinement does not beat WFC repair on seam mismatch.
- **Compute.** Host training of a 3 x 3 context MLP on refinement targets from about 50k rendered
  scenes: under an hour on CPU. Emulator: inside the H3 runs.

### H6. Light-aware OKLCH ramps keep every ramp step distinct in every light and improve night readability

- **Claim.** Ramps authored in OKLCH per light (or with a lightness floor before colour math) give
  zero merged steps and a minimum adjacent CIEDE2000 of at least 5 in every light, and win human 2AFC
  on "which picture shows the object more clearly" at night and dusk against the prototype's blind
  subtract (current result: 5 of 48 night steps merge to black).
- **Metrics.** Automatic: merged steps, minimum and median adjacent CIEDE2000, subject-ground OKLab
  lightness contrast per object at each light. Human: 2AFC clarity at night and dusk, 100 pairs.
- **Decision thresholds.** Adopt if zero merges, minimum CIEDE2000 at least 5, and human clarity win
  at least 0.65 (detectable with about 76 independent judgments at alpha 0.05; pool into the main
  session). Reject any ramp set that fails the look rule review (field, ink, highlight; no neon).
- **Falsified if** the authored ramps merge any step or lose the clarity 2AFC.
- **Compute.** Seconds on the host; no emulator time beyond a palette replay.

### H7. A painter who acts out each step makes the same wait feel shorter and more worthwhile than a progress bar

- **Claim.** At identical real durations (10 s and 5 min), the animated step-by-step painter with
  early previews reduces retrospective duration estimates by at least 15 percent and raises
  satisfaction relative to a percent-done bar over a blank canvas; the optional toy adds little or
  nothing further.
- **Arms (within subject, counterbalanced Latin square).** W1 percent-done bar, blank canvas until
  the end. W2 progressive picture plus honest checklist progress, no character. W3 W2 plus the painter
  acting out steps. W4 W3 plus the optional toy (quality-length waits only).
- **Metrics.** Retrospective verbal duration estimate (ratio to true duration, log-scaled);
  satisfaction (7-point); "would you wait for quality mode again" (binary); cancel rate; and a
  2AFC "which wait would you rather sit through" between W1 and W3.
- **Sample size.** Within-subject, a 15 percent difference in log duration ratio with a typical
  within-subject SD of about 0.35 (assumed; the pilot replaces it) needs about 39 participants at
  alpha 0.05 and 80 percent power for the paired t test; 48 participants (divisible by 4 for
  counterbalancing).
- **Decision thresholds.** Ship W3 if its duration ratio is at least 15 percent below W1 and its
  satisfaction is not lower (TOST margin 0.5 points). Ship W4's toy only if it beats W3 by at least 10
  percent on duration ratio. Every arm must pass the register-write audit (zero forbidden writes) and
  cost at most 8 percent of frame time.
- **Falsified if** W3 is not faster-feeling than W1.
- **Compute.** Negligible; the study needs one emulator build per arm and a human session.

Optional H8 (only if H1 shows paraphrase failures): the on-cart language model as a paraphrase
normaliser in quality mode improves S-real and S-para by at least 0.05 at a cost under 60 s. Its
measured 7.2 s per token makes it a quality-mode-only option.

---

## 6. Evaluation suite design

The suite has three layers, each runnable on the host reference and confirmed on both emulators. A
proposed command shape, following the existing `picture-study` and `console-bench --suite picture`
pattern, is `picture-eval --split <name> --mode fast|quality --arm <name> --core <core>`; it writes a
TSV per caption and a summary, never images into the repository.

### 6.1 Scene-level metrics (read from the final and intermediate SceneState in WRAM)

| Metric | Definition | Use |
| --- | --- | --- |
| Validity | Every PPU-table invariant: tiles referenced are uploaded; at most one sub-palette per BG 8 x 8 tile; CGRAM allocation; OAM count and per-scanline sprite and tile limits (simulated per line); safe area; HDMA table well-formed | must be 100 percent; failure is a bug |
| DSG all-correct | All checklist propositions true, dependency-aware | primary |
| Proposition accuracy | Per entity, attribute, relation, count, global | secondary, per category |
| Binding errors | Missing entity; attribute on the wrong entity; relation reversed; extra entity | diagnostics (T2I-CompBench, Attend-and-Excite failure modes) |
| Winoground pair score | Both members of a swapped pair correct | S-order |
| Invariance | Light-only and setting-only edits keep every entity's class, position and size; paraphrases give the same checklist | consistency |
| Layout quality | Salient-region overlap, ground contact, safe-area margin, size plausibility (class size priors), distance to the training layout distribution (host density model) | secondary |
| Diversity | Vendi score [97] over SceneState embeddings for repeated seeds; expressive range plots (Smith and Whitehead [45]) over entity count and screen coverage | sampling modes only |
| Anytime profile | Each metric at B0 to B4 snapshots; time to first valid picture, to first satisfied checklist, to final | H3 |
| Cost | Emulator master clocks per phase, NMI share, forbidden-register write count (must be 0) | every run |

### 6.2 Frame-level metrics (emulator frame capture, 256 x 224 BGR555)

| Metric | Definition | Caveat |
| --- | --- | --- |
| Parity | Emulator frame equals the Rust renderer's frame bit for bit, on Snes9x and Mesen-S | the repository's standard |
| Readability | Per entity, OKLab lightness contrast and CIEDE2000 between its silhouette pixels and a ring of surrounding pixels; minimum ramp-step CIEDE2000 under the active light | primary look metric; pixel-art appropriate |
| Recognisability | Accuracy of a host classifier trained on art-bank renders, applied to each entity's crop at native resolution; humans confirm on a sample | a proxy, never a final claim |
| Seam mismatch | Tile edges disagreeing with the host continuous composite by more than CIEDE2000 10 | H5 |
| Reference fidelity (oracle scenes only) | Mean CIEDE2000 per pixel; SSIM on OKLab L; DreamSim and LPIPS on 4x nearest-neighbour upscales | secondary; many valid pictures exist for one caption, so these only compare refinements of the same scene |
| Host judge (optional, local only) | TIFA or DSG questions answered by a local VQA model on 4x upscales | independent of the cartridge critic; no paid service without approval |
| Human 2AFC | Faithfulness ("which matches the caption") and look ("which looks better") | primary for H2, H3; section 5.0 |

### 6.3 Gating and reporting

- Every result row carries: ROM SHA-256, art bank hash, split hash, arm, seed, core, parity status.
- Pre-registration: hypotheses, thresholds, splits and analysis scripts are committed (as a doc in the
  repository, by the maintainer, when the work starts) before the first test-split run. Test splits
  are evaluated once per frozen model; development uses separate dev splits built the same way.
- Seeds: 5 training seeds per arm; report mean and range, never the best seed.
- The author of a change does not certify it: CI runs validity, parity and the forbidden-register
  audit on every PR; human studies are run and analysed by someone other than the model's author
  where possible.

---

## 7. Ranked experiment roadmap (fast and quality merged)

Ranking criterion: information gained per unit of effort, respecting dependencies. Each item names
its gate.

1. **Eval harness first.** SceneState schema, Rust renderer reference, validity checker, symbolic
   checklist scorer, caption grammar and split builder with divergence and novelty reports. Gate:
   validity 100 percent on 10k random legal states; splits hashed. (Everything else depends on it.)
2. **Art bank v1 from `.shp`.** 16 to 24 classes x 3 sizes x 2 variants, 8 settings, per-light
   OKLCH ramps (H6 on the host, minutes), rights manifest, budget validator. Gate: H6 automatic
   thresholds; look-rule review by the maintainer.
3. **Baselines on the host.** Retrieval, grammar-only parser, Picture Letters mapping. Gate: numbers
   on all splits, so later gains have a floor.
4. **Fast planner on the host (H1).** Gate: H1 thresholds.
5. **Agent loop on the host with the clock cost model (H2 host half).** Symbolic critic, legal tool
   set, best-of-K and agentic arms. Gate: H2 host thresholds; if best-of-K ties, simplify here.
6. **Fast mode on the cartridge.** Renderer, planner, loop, NMI wait show (painter v1), register
   audit, emulator parity, timing capture. Gate: parity on both cores; zero forbidden writes; first
   preview within about 2.5 s and final within 600 frames in emulator clocks [measured, emulator].
7. **Pilot human session (6 raters).** Estimates icc and effect sizes for H2, H3, H7. Gate: revised
   sample sizes.
8. **Learned critic (H4).** Gate: H4 thresholds; else tie-break only.
9. **Quality mode stage 1: beam and palette search (B3).** Same code path, larger budget. Gate: H3
   monotonicity on the host.
10. **Tile codebook and refiner (H5) on the host, then the cartridge.** Gate: H5 thresholds; WFC
    repair may replace it.
11. **Main human study (H2, H3, H5 look, H6 clarity) and the wait study (H7).** Gate: decisions per
    the pre-registered thresholds.
12. **Ternary kernel measurement** (shared with the model track). If measured near 20 clocks per
    weight, re-run the budget table and consider full-screen refinement and a larger planner.
13. **Blind hardware session** with the recorded setup, per AGENTS.md (no hardware claim without it).

Items 1 to 6 deliver a shippable fast mode with an honest evaluation; quality mode grows from it
without a second code path.

---

## 8. Threats to validity

- **Construct validity: the checklist is ours.** The planner, the symbolic critic and the primary
  metric all derive from one grammar. A system can score perfectly while misunderstanding people.
  Mitigations: S-real (volunteer captions, independently annotated), human 2AFC, an independent host
  judge, and reporting the gap between S-iid and S-real.
- **Optimising the metric.** The loop maximises the critic; if the evaluation metric equals the
  critic, gains are circular. The learned critic is never the evaluation metric; H4 measures
  exploitation against a held-out judge and humans.
- **Synthetic-to-real shift.** Grammar captions are clean and short; people write "a tiny red sailboat
  bobbing near a cottage as the sun goes down". Mitigations: augmentation, S-para, S-real, S-oov
  abstention behaviour.
- **Art bank as a ceiling and a confound.** Faithfulness is bounded by which classes exist; look is
  bounded by the DSL art. Comparisons between arms are fair (same bank), but absolute claims are about
  this bank. Changing the bank between experiments invalidates comparisons, so the bank is hashed into
  every result.
- **Multiple valid pictures.** Reference metrics (SSIM, LPIPS, per-ink recall as in Picture Letters)
  penalise valid alternatives. They are used only to compare refinements of the same scene.
- **Metric validity for pixel art.** SSIM, LPIPS and DreamSim were designed or trained on natural
  images; at 256 x 224 with flat 15-bit colour they can mislead. CIEDE2000 and OKLab contrast are
  defined on colour pairs and are better suited; human judgments remain primary.
- **Timing validity.** The cost model was 3 to 5 times optimistic against a measured stock forward
  pass; the ternary kernel is unmeasured; emulator cycle counts may differ from hardware; NMI load
  varies with animation. Mitigations: the gap columns, emulator-measured budgets, work-unit stop rules
  for determinism, and no speed claim without a parity tier and status.
- **Rater effects.** Retro-game fans may prefer period look regardless of faithfulness; display and
  scaling change perception; position bias (left/right); fatigue over 30 trials; novelty effects in the
  wait study (a painter is delightful the first time). Mitigations: randomisation, blinding, mixed
  models, attention checks, recording rater familiarity as a covariate, a repeated-exposure session in
  H7.
- **Small-sample and forking paths.** Many splits and metrics invite selective reporting. Mitigations:
  pre-registration, fixed thresholds, Benjamini-Hochberg on secondaries, reporting every seed.
- **Leakage between splits.** Paraphrases of a test scene in training, or the same scene under a new
  light, can leak. The split builder rejects caption near-duplicates (as `picture-study` already does
  for case changes) and checks compound sets, not only strings.
- **Author certification.** The model's author designing the critic, the metric and the human study
  is a conflict. CI and an independent reviewer judge; the human study is run blind by someone else
  where possible.
- **Hardware-only effects.** Real CRT or HDMI scalers change colour and sharpness; real carts may
  differ in timing. Look claims at hardware require the recorded hardware session.

---

## 9. Bibliography

Links were checked on 2026-12-11: arXiv identifiers and titles through the arXiv API, DOIs through
Crossref (titles matched), other pages by HTTP status. Some publisher pages (ACM, Wiley, SAGE, MIT
Press) refuse automated clients but resolve normally in a browser through the DOI.

Scene and layout generation
1. C. L. Zitnick, D. Parikh. Bringing Semantics Into Focus Using Visual Abstraction. CVPR 2013. https://openaccess.thecvf.com/content_cvpr_2013/html/Zitnick_Bringing_Semantics_into_2013_CVPR_paper.html
2. C. L. Zitnick, D. Parikh, L. Vanderwende. Learning the Visual Interpretation of Sentences. ICCV 2013. https://openaccess.thecvf.com/content_iccv_2013/html/Zitnick_Learning_the_Visual_2013_ICCV_paper.html
3. F. Tan, S. Feng, V. Ordonez. Text2Scene: Generating Compositional Scenes from Textual Descriptions. CVPR 2019. https://arxiv.org/abs/1809.01110
4. B. Coyne, R. Sproat. WordsEye: An Automatic Text-to-Scene Conversion System. SIGGRAPH 2001. https://doi.org/10.1145/383259.383316
5. A. X. Chang, M. Savva, C. D. Manning. Learning Spatial Knowledge for Text to 3D Scene Generation. EMNLP 2014. https://aclanthology.org/D14-1217/
6. J. Li et al. LayoutGAN: Generating Graphic Layouts with Wireframe Discriminators. ICLR 2019. https://arxiv.org/abs/1901.06767
7. A. A. Jyothi et al. LayoutVAE: Stochastic Scene Layout Generation From a Label Set. ICCV 2019. https://arxiv.org/abs/1907.10719
8. K. Gupta et al. LayoutTransformer: Layout Generation and Completion with Self-attention. ICCV 2021. https://arxiv.org/abs/2006.14615
9. X. Kong et al. BLT: Bidirectional Layout Transformer for Controllable Layout Generation. ECCV 2022. https://arxiv.org/abs/2112.05112
10. N. Inoue et al. LayoutDM: Discrete Diffusion Model for Controllable Layout Generation. CVPR 2023. https://arxiv.org/abs/2303.08137
11. S. Chai, L. Zhuang, F. Yan. LayoutDM: Transformer-based Diffusion Model for Layout Generation. CVPR 2023. https://arxiv.org/abs/2305.02567
12. J. Johnson, A. Gupta, L. Fei-Fei. Image Generation from Scene Graphs. CVPR 2018. https://arxiv.org/abs/1804.01622
13. W. Feng et al. LayoutGPT: Compositional Visual Planning and Generation with Large Language Models. NeurIPS 2023. https://arxiv.org/abs/2305.15393
14. L. Lian et al. LLM-grounded Diffusion. TMLR 2024. https://arxiv.org/abs/2305.13655
15. L. Yang et al. Mastering Text-to-Image Diffusion: Recaptioning, Planning, and Generating with Multimodal LLMs (RPG). ICML 2024. https://arxiv.org/abs/2401.11708
16. G. Hinton, O. Vinyals, J. Dean. Distilling the Knowledge in a Neural Network. 2015. https://arxiv.org/abs/1503.02531

Program synthesis and inverse procedural modelling
17. G. Sharma et al. CSGNet: Neural Shape Parser for Constructive Solid Geometry. CVPR 2018. https://arxiv.org/abs/1712.08290
18. Y. Tian et al. Learning to Infer and Execute 3D Shape Programs. ICLR 2019. https://arxiv.org/abs/1901.02875
19. R. K. Jones et al. ShapeAssembly: Learning to Generate Programs for 3D Shape Structure Synthesis. SIGGRAPH Asia 2020. https://arxiv.org/abs/2009.08026
20. K. Ellis et al. Learning to Infer Graphics Programs from Hand-Drawn Images. NeurIPS 2018. https://arxiv.org/abs/1707.09627
21. K. Ellis et al. DreamCoder. PLDI 2021. https://arxiv.org/abs/2006.08381
22. J. O. Talton et al. Metropolis Procedural Modeling. ACM TOG 2011. https://doi.org/10.1145/1944846.1944851
23. D. Ritchie et al. Neurally-Guided Procedural Models. NeurIPS 2016. https://arxiv.org/abs/1603.06143
24. O. Stava et al. Inverse Procedural Modelling of Trees. Computer Graphics Forum 2014. https://doi.org/10.1111/cgf.12282
25. M. Fisher et al. Example-based Synthesis of 3D Object Arrangements. SIGGRAPH Asia 2012. https://doi.org/10.1145/2366145.2366154
26. K. Ellis et al. Write, Execute, Assess: Program Synthesis with a REPL. NeurIPS 2019. https://arxiv.org/abs/1906.04604
27. Y. Ganin et al. Synthesizing Programs for Images using Reinforced Adversarial Learning (SPIRAL). ICML 2018. https://arxiv.org/abs/1804.01118
28. Z. Huang, W. Heng, S. Zhou. Learning to Paint With Model-based Deep Reinforcement Learning. ICCV 2019. https://arxiv.org/abs/1903.04411

Discrete and tile-based generation, PCG, constraints
29. A. van den Oord, O. Vinyals, K. Kavukcuoglu. Neural Discrete Representation Learning (VQ-VAE). NeurIPS 2017. https://arxiv.org/abs/1711.00937
30. P. Esser, R. Rombach, B. Ommer. Taming Transformers for High-Resolution Image Synthesis (VQGAN). CVPR 2021. https://arxiv.org/abs/2012.09841
31. A. van den Oord, N. Kalchbrenner, K. Kavukcuoglu. Pixel Recurrent Neural Networks. ICML 2016. https://arxiv.org/abs/1601.06759
32. A. van den Oord et al. Conditional Image Generation with PixelCNN Decoders. NeurIPS 2016. https://arxiv.org/abs/1606.05328
33. H. Chang et al. MaskGIT: Masked Generative Image Transformer. CVPR 2022. https://arxiv.org/abs/2202.04200
34. J. Lezama et al. Improved Masked Image Generation with Token-Critic. ECCV 2022. https://arxiv.org/abs/2209.04439
35. H. Chang et al. Muse: Text-To-Image Generation via Masked Generative Transformers. ICML 2023. https://arxiv.org/abs/2301.00704
36. J. Austin et al. Structured Denoising Diffusion Models in Discrete State-Spaces (D3PM). NeurIPS 2021. https://arxiv.org/abs/2107.03006
37. S. Gu et al. Vector Quantized Diffusion Model for Text-to-Image Synthesis. CVPR 2022. https://arxiv.org/abs/2111.14822
38. A. Summerville et al. Procedural Content Generation via Machine Learning (PCGML). IEEE ToG 2018. https://arxiv.org/abs/1702.00539
39. A. Summerville et al. The VGLC: The Video Game Level Corpus. PCG Workshop 2016. https://arxiv.org/abs/1606.07487
40. A. Summerville, M. Mateas. Super Mario as a String: Platformer Level Generation Via LSTMs. DiGRA/FDG 2016. https://arxiv.org/abs/1603.00930
41. S. Snodgrass, S. Ontanon. Learning to Generate Video Game Maps Using Markov Models. IEEE TCIAIG 2017. https://doi.org/10.1109/TCIAIG.2016.2623560
42. V. Volz et al. Evolving Mario Levels in the Latent Space of a Deep Convolutional GAN (MarioGAN). GECCO 2018. https://arxiv.org/abs/1805.00728
43. M. Awiszus, F. Schubert, B. Rosenhahn. TOAD-GAN: Coherent Style Level Generation from a Single Example. AIIDE 2020. https://arxiv.org/abs/2008.01531
44. A. Khalifa et al. PCGRL: Procedural Content Generation via Reinforcement Learning. AIIDE 2020. https://arxiv.org/abs/2001.09212
45. G. Smith, J. Whitehead. Analyzing the Expressive Range of a Level Generator. PCG Workshop 2010. https://doi.org/10.1145/1814256.1814260
46. A. M. Smith, M. Mateas. Answer Set Programming for Procedural Content Generation: A Design Space Approach. IEEE TCIAIG 2011. https://doi.org/10.1109/TCIAIG.2011.2158545
47. M. Gumin. WaveFunctionCollapse (software and description). 2016. https://github.com/mxgmn/WaveFunctionCollapse
48. I. Karth, A. M. Smith. WaveFunctionCollapse is Constraint Solving in the Wild. FDG 2017. https://doi.org/10.1145/3102071.3110566
49. I. Karth, A. M. Smith. WaveFunctionCollapse: Content Generation via Constraint Solving and Machine Learning. IEEE ToG 2022. https://doi.org/10.1109/TG.2021.3076368
50. P. Merrell. Example-Based Model Synthesis. I3D 2007. https://doi.org/10.1145/1230100.1230119
51. I. Karth, A. M. Smith. Addressing the Fundamental Tension of PCGML with Discriminative Learning. 2018. https://arxiv.org/abs/1809.04432
52. C. Hokamp, Q. Liu. Lexically Constrained Decoding for Sequence Generation Using Grid Beam Search. ACL 2017. https://arxiv.org/abs/1704.07138
53. T. Scholak, N. Schucher, D. Bahdanau. PICARD: Parsing Incrementally for Constrained Auto-Regressive Decoding. EMNLP 2021. https://arxiv.org/abs/2109.05093
54. S. Geng et al. Grammar-Constrained Decoding for Structured NLP Tasks without Finetuning. EMNLP 2023. https://arxiv.org/abs/2305.13971
55. B. T. Willard, R. Louf. Efficient Guided Generation for Large Language Models. 2023. https://arxiv.org/abs/2307.09702
56. J. Xu et al. A Semantic Loss Function for Deep Learning with Symbolic Knowledge. ICML 2018. https://arxiv.org/abs/1711.11157
57. D. Roth, W. Yih. A Linear Programming Formulation for Global Inference in Natural Language Tasks. CoNLL 2004. https://aclanthology.org/W04-2401/
58. M.-W. Chang, L. Ratinov, D. Roth. Structured Learning with Constrained Conditional Models. Machine Learning 2012. https://doi.org/10.1007/s10994-012-5296-5
59. Image Diffusion Models Are Training-Free Pixel Art Generators If Constrained (PAPify). 2026. https://arxiv.org/abs/2611.40102

Agentic and iterative generation, search, anytime
60. S. Yao et al. ReAct: Synergizing Reasoning and Acting in Language Models. ICLR 2023. https://arxiv.org/abs/2210.03629
61. L. Wang et al. Plan-and-Solve Prompting. ACL 2023. https://arxiv.org/abs/2305.04091
62. T. Gupta, A. Kembhavi. Visual Programming: Compositional Visual Reasoning without Training (VisProg). CVPR 2023. https://arxiv.org/abs/2211.11559
63. D. Suris, S. Menon, C. Vondrick. ViperGPT: Visual Inference via Python Execution for Reasoning. ICCV 2023. https://arxiv.org/abs/2303.08128
64. A. Madaan et al. Self-Refine: Iterative Refinement with Self-Feedback. NeurIPS 2023. https://arxiv.org/abs/2303.17651
65. N. Shinn et al. Reflexion: Language Agents with Verbal Reinforcement Learning. NeurIPS 2023. https://arxiv.org/abs/2303.11366
66. X. Chen et al. Teaching Large Language Models to Self-Debug. ICLR 2024. https://arxiv.org/abs/2304.05128
67. Z. Yang et al. Idea2Img: Iterative Self-Refinement with GPT-4V(ision) for Automatic Image Design and Generation. ECCV 2024. https://arxiv.org/abs/2310.08541
68. T.-H. Wu et al. Self-correcting LLM-controlled Diffusion Models (SLD). CVPR 2024. https://arxiv.org/abs/2311.16090
69. Z. Wang et al. GenArtist: Multimodal LLM as an Agent for Unified Image Generation and Editing. NeurIPS 2024. https://arxiv.org/abs/2407.05600
70. K. Cobbe et al. Training Verifiers to Solve Math Word Problems. 2021. https://arxiv.org/abs/2110.14168
71. H. Lightman et al. Let's Verify Step by Step. ICLR 2024. https://arxiv.org/abs/2305.20050
72. Y. Li et al. Competition-Level Code Generation with AlphaCode. Science 2022. https://arxiv.org/abs/2203.07814
73. B. Brown et al. Large Language Monkeys: Scaling Inference Compute with Repeated Sampling. 2024. https://arxiv.org/abs/2407.21787
74. C. Snell et al. Scaling LLM Test-Time Compute Optimally can be More Effective than Scaling Model Parameters. ICLR 2025. https://arxiv.org/abs/2408.03314
75. N. Ma et al. Inference-Time Scaling for Diffusion Models beyond Scaling Denoising Steps. 2025. https://arxiv.org/abs/2501.09732
76. S. Yao et al. Tree of Thoughts: Deliberate Problem Solving with Large Language Models. NeurIPS 2023. https://arxiv.org/abs/2305.10601
77. C. B. Browne et al. A Survey of Monte Carlo Tree Search Methods. IEEE TCIAIG 2012. https://doi.org/10.1109/TCIAIG.2012.2186810
78. S. Zilberstein. Using Anytime Algorithms in Intelligent Systems. AI Magazine 1996. https://ojs.aaai.org/aimagazine/index.php/aimagazine/article/view/1232

Compositional generalisation and evaluation
79. K. Huang et al. T2I-CompBench (and T2I-CompBench++). NeurIPS 2023. https://arxiv.org/abs/2307.06350
80. D. Ghosh, H. Hajishirzi, L. Schmidt. GenEval: An Object-Focused Framework for Evaluating Text-to-Image Alignment. NeurIPS 2023. https://arxiv.org/abs/2310.11513
81. Y. Hu et al. TIFA: Accurate and Interpretable Text-to-Image Faithfulness Evaluation with Question Answering. ICCV 2023. https://arxiv.org/abs/2303.11897
82. J. Cho et al. Davidsonian Scene Graph: Improving Reliability in Fine-grained Evaluation for Text-to-Image Generation. ICLR 2024. https://arxiv.org/abs/2310.18235
83. T. Thrush et al. Winoground: Probing Vision and Language Models for Visio-Linguistic Compositionality. CVPR 2022. https://arxiv.org/abs/2204.03162
84. C. Conwell, T. Ullman. Testing Relational Understanding in Text-Guided Image Generation. 2022. https://arxiv.org/abs/2208.00005
85. W. Feng et al. Training-Free Structured Diffusion Guidance for Compositional Text-to-Image Synthesis. ICLR 2023. https://arxiv.org/abs/2212.05032
86. H. Chefer et al. Attend-and-Excite. SIGGRAPH 2023. https://arxiv.org/abs/2301.13826
87. R. Rassin et al. Linguistic Binding in Diffusion Models (SynGen). NeurIPS 2023. https://arxiv.org/abs/2306.08877
88. B. Lake, M. Baroni. Generalization without Systematicity (SCAN). ICML 2018. https://arxiv.org/abs/1711.00350
89. N. Kim, T. Linzen. COGS: A Compositional Generalization Challenge Based on Semantic Interpretation. EMNLP 2020. https://arxiv.org/abs/2010.05465
90. D. Keysers et al. Measuring Compositional Generalization: A Comprehensive Method on Realistic Data (CFQ, MCD). ICLR 2020. https://arxiv.org/abs/1912.09713
91. J. Johnson et al. CLEVR: A Diagnostic Dataset for Compositional Language and Elementary Visual Reasoning. CVPR 2017. https://arxiv.org/abs/1612.06890
92. Z. Wang et al. Image Quality Assessment: From Error Visibility to Structural Similarity (SSIM). IEEE TIP 2004. https://doi.org/10.1109/TIP.2003.819861
93. R. Zhang et al. The Unreasonable Effectiveness of Deep Features as a Perceptual Metric (LPIPS). CVPR 2018. https://arxiv.org/abs/1801.03924
94. S. Fu et al. DreamSim: Learning New Dimensions of Human Visual Similarity using Synthetic Data. NeurIPS 2023. https://arxiv.org/abs/2306.09344
95. G. Sharma, W. Wu, E. N. Dalal. The CIEDE2000 Color-Difference Formula: Implementation Notes, Supplementary Test Data, and Mathematical Observations. Color Research and Application 2005. https://doi.org/10.1002/col.20070
96. G. Sharma. CIEDE2000 implementation and test data page. https://hajim.rochester.edu/ece/sites/gsharma/ciede2000/
97. D. Friedman, A. B. Dieng. The Vendi Score: A Diversity Evaluation Metric for Machine Learning. TMLR 2023. https://arxiv.org/abs/2210.02410
98. L. L. Thurstone. A Law of Comparative Judgment. Psychological Review 1927. https://doi.org/10.1037/h0070288
99. R. A. Bradley, M. E. Terry. Rank Analysis of Incomplete Block Designs: I. The Method of Paired Comparisons. Biometrika 1952. https://doi.org/10.2307/2334029
100. M. Perez-Ortiz, R. K. Mantiuk. A Practical Guide and Software for Analysing Pairwise Comparison Experiments. 2017. https://arxiv.org/abs/1712.03686
101. R. K. Mantiuk, A. Tomaszewska, R. Mantiuk. Comparison of Four Subjective Methods for Image Quality Assessment. Computer Graphics Forum 2012. https://doi.org/10.1111/j.1467-8659.2012.03188.x
102. ITU-R Recommendation BT.500: Methodologies for the subjective assessment of the quality of television images. https://www.itu.int/rec/R-REC-BT.500
103. Y. Kirstain et al. Pick-a-Pic: An Open Dataset of User Preferences for Text-to-Image Generation. NeurIPS 2023. https://arxiv.org/abs/2305.01569
104. W.-L. Chiang et al. Chatbot Arena: An Open Platform for Evaluating LLMs by Human Preference. ICML 2024. https://arxiv.org/abs/2403.04132
105. D. Lakens. Equivalence Tests: A Practical Primer for t Tests, Correlations, and Meta-Analyses. Social Psychological and Personality Science 2017. https://doi.org/10.1177/1948550617697177
106. Y. Benjamini, Y. Hochberg. Controlling the False Discovery Rate. JRSS B 1995. https://doi.org/10.1111/j.2517-6161.1995.tb02031.x

Pixel art and palette science
107. B. Ottosson. A perceptual color space for image processing (OKLab). 2020. https://bottosson.github.io/posts/oklab/
108. P. Heckbert. Color Image Quantization for Frame Buffer Display. SIGGRAPH 1982. https://doi.org/10.1145/965145.801294
109. R. Ulichney. Digital Halftoning. MIT Press 1987. https://mitpress.mit.edu/9780262210096/digital-halftoning/
110. T. Gerstner et al. Pixelated Image Abstraction. NPAR 2012. https://gfx.cs.princeton.edu/pubs/Gerstner_2012_PIA/
111. J. Kopf, D. Lischinski. Depixelizing Pixel Art. SIGGRAPH 2011. https://johanneskopf.de/publications/pixelart/
112. F. Coutinho, L. Chaimowicz. Generating Pixel Art Character Sprites using GANs. SBGames 2022. https://arxiv.org/abs/2208.06413
113. P. Medeiros (Saint11). Pixel art tutorials. https://saint11.art/blog/pixel-art-tutorials/
114. Slynyrd. Pixelblog catalogue. https://www.slynyrd.com/pixelblog-catalogue

Tiny models and data
115. A. Joulin et al. Bag of Tricks for Efficient Text Classification (fastText). EACL 2017. https://arxiv.org/abs/1607.01759
116. K. Weinberger et al. Feature Hashing for Large Scale Multitask Learning. ICML 2009. https://arxiv.org/abs/0902.2206
117. I. Hubara et al. Quantized Neural Networks. JMLR 2018. https://arxiv.org/abs/1609.07061
118. F. Li, B. Zhang, B. Liu. Ternary Weight Networks. 2016. https://arxiv.org/abs/1605.04711
119. S. Ma et al. The Era of 1-bit LLMs: All Large Language Models are in 1.58 Bits. 2024. https://arxiv.org/abs/2402.17764
120. Y. Bengio et al. Curriculum Learning. ICML 2009. https://doi.org/10.1145/1553374.1553380
121. J. Wei, K. Zou. EDA: Easy Data Augmentation Techniques for Boosting Performance on Text Classification Tasks. EMNLP 2019. https://arxiv.org/abs/1901.11196

Waiting, progress feedback and engagement
122. J. Nielsen. Response Times: The 3 Important Limits. Nielsen Norman Group (from Usability Engineering, 1993). https://www.nngroup.com/articles/response-times-3-important-limits/
123. R. B. Miller. Response Time in Man-Computer Conversational Transactions. AFIPS 1968. https://doi.org/10.1145/1476589.1476628
124. B. A. Myers. The Importance of Percent-Done Progress Indicators for Computer-Human Interfaces. CHI 1985. https://doi.org/10.1145/317456.317459
125. C. Harrison et al. Rethinking the Progress Bar. UIST 2007. https://doi.org/10.1145/1294211.1294231
126. C. Harrison, Z. Yeo, S. E. Hudson. Faster Progress Bars: Manipulating Perceived Duration with Visual Augmentations. CHI 2010. https://doi.org/10.1145/1753326.1753556
127. D. H. Maister. The Psychology of Waiting Lines. 1985. https://davidmaister.com/articles/the-psychology-of-waiting-lines/
128. R. W. Buell, M. I. Norton. The Labor Illusion: How Operational Transparency Increases Perceived Value. Management Science 2011. https://doi.org/10.1287/mnsc.1110.1376
129. D. Zakay, R. A. Block. Temporal Cognition. Current Directions in Psychological Science 1997. https://doi.org/10.1111/1467-8721.ep11512604
130. R. A. Block, P. A. Hancock, D. Zakay. How Cognitive Load Affects Duration Judgments: A Meta-Analytic Review. Acta Psychologica 2010. https://doi.org/10.1016/j.actpsy.2010.03.006
131. J. Hohenstein et al. Shorter Wait Times: The Effects of Various Loading Screens on Perceived Performance. CHI EA 2016. https://doi.org/10.1145/2851581.2892308
132. Namco. US Patent 5,718,632: Recording medium, method of loading games program code means, and games machine (playable game during loading). 1998. https://patents.google.com/patent/US5718632A/en

Platform references
133. SNESdev Wiki: Tilemaps. https://snes.nesdev.org/wiki/Tilemaps
134. SNESdev Wiki: Palettes. https://snes.nesdev.org/wiki/Palettes
135. SNESdev Wiki: Sprites. https://snes.nesdev.org/wiki/Sprites
136. SNESdev Wiki: Color math. https://snes.nesdev.org/wiki/Color_math
137. SNESdev Wiki: HDMA. https://snes.nesdev.org/wiki/HDMA
138. M. Korth. Fullsnes. https://problemkaputt.de/fullsnes.htm
