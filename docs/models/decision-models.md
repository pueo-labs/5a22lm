# Learned decision models and model integration patterns for games on a stock SNES

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Research report, December 2026. Scope: Tokens4SNES, stock LoROM cartridges, 65816 on the console, Rust on the host. Read-only study: nothing in the repository was edited. The prototypes were dependency-free Rust scratch code and are not published.

Evidence labels follow the project's convention. [measured] means run here or recorded in the repository with a receipt. [derived] means arithmetic on measured or sourced numbers. [estimate] means a planning figure. [hypothesis] means a claim this report proposes to test. Nothing in this report is a console timing or a real-hardware result. The prototype results are the author's own and have not been reviewed by CI or an independent reviewer.

## 0. Summary

1. The project already ships four distinct decision-model shapes: a 32-byte exhaustive lookup table (The Vanishing Act), an 84-byte additive perceptron (A Good Measure), a closed-set classifier head over a 260K-parameter transformer (Station Shift, 6 rows x 64 int8 weights), and two-slot constrained template filling (Notice Board rumor, Ferry Chest curator, Comet Dispatch sign-off). Every one of them sits behind game code that owns legality, canon and side effects. That boundary is the most important pattern here, and the literature agrees with it (LLM-Modulo [94], SayCan [69], invalid-action masking [78]).
2. On the evidence so far, none of the learned decision models has beaten a strong authored rule. The Good Measure perceptron tied the contour rule (6/6 vs 6/6; one-sided 95% lower bound 0.61 for either). The station model chose the correct action on 13/80 held-out requests against 80/80 for the authored router (Wilson 95% interval 0.10 to 0.26). The rumor and the curator produced the same two words for both evidence sources. The Comet sign-off is the only consumer where a changed fact changed a model word. None of these models has had a player-facing comparison.
3. A prototype exact model of the Vanishing Act decision loop, rebuilt from `examples/vanishing_act/stage.s` and `tools/tokens4snes-cli/src/stage.rs`, reproduces all twelve documented outcomes. It shows three things. (a) The "learned" table is 14 hand labels over a 16-key feature space plus nearest-neighbour fill-in. The fill-in affects only 4 of 32 cells, all in the final act. (b) The learned volunteer differs from the attentive one in 10 of 32 cells, and every one of those cells has the "repeated side" bit set. (c) The on-screen rule ("cue one side, swap the other"), followed once per act, wins every act with zero catches against both the learned and the attentive volunteer. A single bell on the opposite side beats all three volunteers. A player who follows the instructions will therefore probably never reach a cell where the policies differ. Unless the playset changes, the planned blind comparison compares two identical experiences.
4. Small playtests cannot measure preference as currently specified. With six players, even 6/6 preferring one arm gives a power of only 0.18 against a true 75% preference. At least 23 paired players are needed for 80% power at 75%, and 37 at 70% [measured, exact binomial, Section 5.0].
5. On-console agent loops (plan, act through legal tool calls, critique, revise, inside a fixed budget) are feasible if the budget is counted in model work units rather than frames. The two emulators already disagree by one field on when a station proposal appears (14943 vs 14944). A frame-based stop rule would therefore break byte-exact parity of the whole loop. Section 6.2 gives a full treatment, and H8 is the equal-compute agentic versus single-pass experiment.
6. Recommended first steps, all cheap and host-only. Add an abstract-MDP exploit and disagreement analyzer for every table policy. Add counterfactual-sensitivity receipts for every constrained-template consumer. Add a 3 KiB bag-of-token linear baseline for Station Shift. Then redesign the Vanishing Act blind kit so that the policies actually disagree in play, and only after that recruit 24 players.

## 1. Inventory: decision models already on the cartridge

| Consumer | Decision | Visible inputs | Model family | Console bytes / cost | Training signal | Baseline | Evidence status |
| --- | --- | --- | --- | --- | --- | --- | --- |
| The Vanishing Act volunteer | gaze left or right after a cue | 5 bits: cue side, previous gaze, bell, repeated side, final act | nearest-example classifier on 14 labeled feature keys, compiled to a 32-byte ROM table | 32 B, one indexed load | author labels | attentive (always follow), distracted (follow bell only) | 12 directed outcomes on two emulators; blind kit built; no player data |
| A Good Measure cadence | rest, G2 or A2 at one slot | pickup interval, two pickup notes, earlier bass, request | multiclass perceptron, 14 one-hot features x 3 classes x i16 | 84 B, 6 x 3 adds | 12 written motifs, 6 held out | contour rule, authored score | 6/6 held-out agreement, tied with contour rule; byte-identical WAVs |
| Station Shift / Action Desk | SEE, SAY, HOLD, PLAY, WANT or abstain | typed draft tokens, inventory mask, order revision | stories260K forward pass, then full 512-row or indexed 6-row head, legality mask | 512 KiB FastROM; indexed head 384 MACs vs 32,768 | none (zero-shot checkpoint) | authored router reading structured intent | host held-out: 13/80 correct actions vs 80/80; two-order native replay: 1/2 proposals correct |
| Notice Board rumor | speaker {I, WE}, verb {SAW, HAD} | evidence bits select a prompt | stories260K, two constrained slots, game-owned suffix | 512 KiB FastROM, about 95 to 105 s wait | none | authored posting text | both sources gave WE HAD; logits differ |
| Ferry Chest curator | {I, we} then {saw, named} | inspected pair | same | 512 KiB FastROM | none | authored curator note | both pairs gave WE SAW |
| Comet Dispatch sign-off | {WE HAD, WE SAW} | flight outcome | same | 512 KiB FastROM, after flight | none | authored line | 3 rescues gave HAD, 3 misses gave SAW |
| Saves as token IDs | n/a (memory) | filed IDs, model identity hash | n/a | 49 to 85 byte records | n/a | n/a | torn-write and cold-boot replays on two emulators |

Sources: `docs/model-lab.md` (The Vanishing Act), `docs/good-measure.md`, `tools/tokens4snes-cli/src/measure_policy.rs`, `docs/verification.md` (Station action desk, Held-out station orders, Indexed station classifier, Playable Station Shift), `docs/kit-guide.md`, `docs/ferry-chest.md`, `docs/model-game-design.md`, issues #26, #27 and #55.

Two features of this inventory shape everything that follows.

- **The input spaces are tiny and enumerable** for every consumer except the typed Station draft. The volunteer has 32 states. The cadence slot has a few hundred feature combinations. The rumor, curator and sign-off have between 2 and 8 evidence states. For an enumerable input space a live model adds no decision information over a table compiled from that model on the host. It can only add latency, so live inference has to justify itself through inputs that cannot be enumerated: typed text, long histories, or creative open-ended output.
- **Game code owns truth.** The model proposes, and the game validates, commits or refuses. This is not a limitation to engineer away. It is what makes byte-exact verification possible, and it is the same separation that the most reliable LLM-agent results depend on [69, 94].

### 1.1 Cost envelope [derived]

- Matrix work on the stock console is about 179.2 (FastROM) to 220.5 (SlowROM) master clocks per int8 MAC with the PPU multiplier (`docs/math.md` section 4, reported figures). One NTSC field is about 1364 x 262 = 357,368 master clocks. So if the CPU did nothing else, one field holds at most about 1,990 MACs (FastROM) [derived]. A realistic share is a fraction of that.
- A 16-16-4 int8 MLP is 320 MACs, about a sixth of a field at that ceiling. A 64-wide closed-set head row is 64 MACs. A full stories260K token at position 50 is about 2.6 to 4.8 s [estimate, math.md].
- A ROM lookup table with up to 15 input bits fits one 32 KiB LoROM bank and costs a few dozen cycles.

This is a four-order-of-magnitude ladder: table, then linear, then tiny MLP, then transformer. The research question at every rung is whether climbing it buys decisions that players can see.

## 2. Prototype findings

### 2.1 The Vanishing Act as an exact MDP [measured, prototype]

The prototype copies the 14 labels and the feature encoding from `stage.rs`. It reproduces the 65816 transition logic in `stage.s`: a cue writes `GAZE = policy[side | gaze<<1 | bell<<2 | repeat<<3 | final<<4]` and sets `HISTORY`; a swap needs a prior cue and the prop table (`ACT & 1`) and succeeds when `WING != GAZE`; a reveal advances the act and resets `HISTORY` to 2. The model matches all twelve outcomes in the "Comparing the volunteers" table of `docs/model-lab.md`, which is the validation check for the abstraction.

```
feature keys labeled: 14/16
  unlabeled key 1001 -> nearest 0001 follow=true; tied neighbours [(1,true),(8,true),(13,false)]
  unlabeled key 1011 -> nearest 0011 follow=true; tied neighbours [(3,true),(10,true),(15,true)]
learned    table 01010101101001010101010110100011
attentive  table 01010101010101010101010101010101
distracted table 00110101001101010011010100110101
cells differing learned vs attentive: 10/32   (cells 8,9,10,11,24,25,26,27,29,30)
learned: reachable cue cells 32/32; follow-the-cue 22/32; shortest clean show 9 presses
  [Silk, Silk, Swap, Silk, Right, Swap, Silk, Left, Swap]
open-loop, cue opposite side once (silk): learned 0 catches, attentive 0, distracted fails
open-loop, cue opposite side once (bell): 0 catches for all three volunteers
```

What follows from this:

- **The learned policy is, in substance, an authored policy.** Of the 16 feature keys, 14 are hand-labeled. The two unlabeled keys (9 and 11) are reachable only in the final act (cells 16, 19, 20 and 23). Nearest-neighbour fill-in resolves key 9 through a three-way tie, broken by list order, that agrees with the 2-to-1 majority; key 11's neighbours are unanimous. Calling the result "learned" is accurate about the procedure but overstates the generalization involved. This matches what the interpretable-ML literature recommends for high-stakes or fully enumerable cases [25]: when every input can be labeled, label it and treat the table as the model.
- **The behavioural difference is one idea: habituation to a repeated side.** All 10 differing cells have the repeat bit set. This is a real, nameable trait, and it echoes the misdirection literature, in which a repeated cue loses its pull on attention and social cues outweigh physical ones [65, 66, 67]. It is a good design target, but it is a single trait.
- **The on-screen rule is a dominant open-loop strategy.** "Cue one side, swap the other", done once, never enters a repeat cell, and against the learned volunteer it never gets caught. The bell on the opposite side beats every volunteer. Players who follow the tutorial will see identical behaviour from the learned and attentive cartridges. Any preference they report will then come from noise, order effects or demand characteristics, not from the policy.
- **The learned volunteer has an unintuitive shortest path.** Cueing the prop side twice and swapping without moving (9 presses) beats the learned volunteer. Whether players can discover and explain that path is exactly the legibility question the blind study should ask, but the current playset never invites it.

### 2.2 Small-sample arithmetic for playtests [measured, exact binomial]

| Paired players n | Critical count (one-sided alpha 0.05) | Power if true preference 0.65 / 0.75 / 0.85 |
| ---: | ---: | --- |
| 6 | 6 | 0.08 / 0.18 / 0.38 |
| 12 | 10 | 0.15 / 0.39 / 0.74 |
| 16 | 12 | 0.29 / 0.63 / 0.92 |
| 24 | 17 | 0.36 / 0.77 / 0.98 |
| 30 | 20 | 0.51 / 0.89 / 1.00 |
| 40 | 26 | 0.57 / 0.95 / 1.00 |

Smallest n for 80% power (one-sided 0.05): 69 at a true preference of 0.65, 37 at 0.70, 23 at 0.75, 18 at 0.80 and 13 at 0.85. For zero-failure claims the exact 95% upper bound after N clean runs is 1 - 0.05^(1/N). That is 0.39 after 6 runs, 0.095 after 30 and 0.0099 after 300. The rule of three, 3/N, is a good approximation [112]. The one-sided lower bound for 6/6 successes is 0.61, so the Good Measure tie says little. An exact McNemar test with 10 discordant pairs needs 9 of them to favour the new policy.

## 3. Literature survey and what transfers

### 3.1 Tiny policies

**Lookup tables, nearest neighbours, decision lists and trees.** Nearest-neighbour classification has error asymptotically at most twice the Bayes rate [3]. That guarantee is about large samples and says nothing about 14 labels. Decision lists [1] and trees [2] are the classic readable policy forms. Rudin [25] argues that where an interpretable model performs as well, it should be preferred to explaining a black box. On a console this argument gets stronger, because the interpretable form is also the cheapest and the easiest to verify exhaustively. **Transfers:** compile any policy whose inputs total 15 bits or fewer into a full table and verify all 2^b entries on the 65816 against Rust (pattern P2). Use trees or decision lists only when b is too large to enumerate, or when designers need to edit rules by hand.

**Linear and tabular policies.** Tabular Q-learning [6, 7] is exact for small MDPs. Simple random search over static linear policies is competitive on continuous-control benchmarks [9], and linear or RBF policies are often enough [10]. TD-Gammon showed that a small learned evaluator can reach expert play when the state encoding is good [8]. The perceptron [4] and its large-margin voted variant [5] are integer-friendly. **Transfers:** A Good Measure's 84-byte additive table is the right shape. Integer weights over one-hot features cost one 16-bit add per active feature per class, ties resolve deterministically, and the policy is directly readable. The weak point is the data, not the model: 12 training motifs cannot separate a perceptron from a three-line contour rule.

**Imitation learning.** Behaviour cloning compounds errors over the horizon because the learner visits states the expert never labeled. DAgger fixes this by querying the expert on states the learner visits, which gives no-regret guarantees [11]. GAIL matches occupancy measures adversarially [12]. **Transfers:** here the expert is usually an authored rule or a designer, and both are cheap to query. When the state space can be enumerated, DAgger collapses to "label everything". When it cannot (continuous flight in Comet Dispatch, long histories), DAgger with an authored oracle is the correct way to fit a compact student. Player traces are another expert source. Cloning players produces human-like rather than optimal behaviour, which is often what a believable opponent needs [102].

**Inverse RL.** IRL recovers a reward that explains demonstrations [13]. Apprenticeship learning matches feature expectations [14], and maximum-entropy IRL resolves ambiguity [15]. **Transfers, with care:** the most promising use is inferring a player's or designer's preference weights from keep and cull choices (Good Measure) or from accept and correct choices (Station Shift), as a linear reward over a handful of features. With tens of choices the reward is weakly identified, so report the posterior spread and do not claim a recovered "taste".

**Distillation.** Knowledge distillation trains a small model on a large model's soft outputs [16]. Policy distillation compresses deep RL agents into much smaller networks [17]. VIPER extracts verifiable decision-tree policies from a neural teacher, using DAgger weighted by Q-value gaps [18]. PIRL [19] and LEAPS [20] search for programmatic policies. Soft decision trees [21] and differentiable trees [22] give gradient-trained tree forms. Surveys of interpretable and explainable RL [23, 24] map the space. Distilling step by step shows that LLM rationales can train much smaller task models [32], and Code as Policies has an LLM emit programs instead of actions [33]. **Transfers:** the stock transformer and the host-only Qwen2 reference (`docs/qwen-study.md`) can serve as teachers. The student can be a table, a decision list or a linear scorer that ships in a 32 KiB authored cartridge. Distillation from a teacher that is itself wrong 84% of the time on the target task (Station) just transfers the error, so check the teacher's task accuracy first. Code-as-policy has a natural console reading: the teacher writes an authored rule table, offline, that a designer reviews.

**Quantized tiny networks.** Integer-only inference with per-tensor scales [26] matches the project's int8 path. Binarized networks [27] trade accuracy for adds. Bonsai [28] and ProtoNN [29] fit trees and prototype classifiers into about 2 KB of RAM on microcontrollers, which is the closest published regime to this one. MCUNet [30] co-designs architecture and memory, and MLPerf Tiny [31] defines benchmark rules the project already cites. **Transfers:** ProtoNN is a principled generalization of what the Vanishing Act does by hand (nearest prototypes in a learned low-dimensional projection). Bonsai shows that shallow sparse trees with a learned projection reach useful accuracy at a few KB. Both fit in a field's worth of 65816 time.

### 3.2 Game AI design research

**Believable agents.** The Oz project defined believability as the illusion of life, not optimality, and emphasised emotion and personality [34, 35]. Facade organised content into dramatic beats that a drama manager sequenced along a tension arc [36]. Search-based and optimization-based drama management choose interventions by maximising an author-specified evaluation function [37, 38]. Narrative planning balances plot coherence with character intentionality [39]. Riedl and Bulitko survey interactive narrative as an intelligent-systems problem [40]. **Transfers:** the volunteer, the curator and the rumor are character beats, not optimisers, so the measure that matters is whether the player reads intent. Facade's division (authored beats, a manager that chooses among them) is the same as the project's (authored lines and actions, a model that chooses among them). The model belongs in the manager's slot, not the author's.

**Player modeling and experience management.** Player modeling covers model-based and model-free approaches, from behaviour to experience [46, 47]. Self-organising maps found play-style clusters in Tomb Raider telemetry [48]. PaSSAGE learned a player's style weights online and chose encounters to fit them [41]. Experience management can be framed as changing the player's MDP [42], and a unified view exists [43]. **Transfers:** a five-number style vector in SRAM, updated by counting, is console-sized (P14). Thue and Bulitko's MDP framing [42] is exactly the abstraction behind the prototype, so experience-management interventions can be checked with the same exhaustive tooling.

**Dynamic difficulty adjustment.** Hunicke's Hamlet adjusted supply in Half-Life [49]. Andrade et al. used RL agents that select actions to match the player's level [50]. Missura and Gartner predicted the right difficulty from early play [51]. A review covers the field [52]. Chen argues for player-chosen difficulty to protect flow [53]. Left 4 Dead's AI Director modulates pacing from an estimate of survivor intensity [54]. **Transfers:** DDA invites the fairness question "did the game cheat?". Keep adaptation visible, as in the Vanishing Act's tell before the swap, and bounded. Prefer pacing (L4D) to hidden stat changes.

**Baselines: utility AI, behaviour trees and GOAP.** Utility scoring with response curves [56], behaviour trees [57] and goal-oriented action planning with a three-state FSM in F.E.A.R. [55] are the industry baselines. **Transfers:** any learned policy should be compared against a utility-curve or behaviour-tree baseline written by the designer in an afternoon, not only against deliberately weak controls (the distracted volunteer). Issue #55 already makes this point.

**"Feels intelligent" versus "is optimal".** Games are a testbed for human-level AI [58], but believability tests depend on judge and viewpoint [59, 60, 61]. In the 2K BotPrize, judges rated bots and humans for humanness [60]. The ELIZA effect [62] shows that people attribute understanding readily, so perceived intelligence is easy to inflate and has to be controlled for (H7). Expressive range analysis [63] characterises a generator's output space without people, which is useful before a playtest. The Continuator learned a player's musical style with variable-order Markov models and answered in kind [64], a direct precedent for Good Measure's call and response.

**Stage magic.** Spectators' gaze and their awareness come apart. Magicians steer attention with social cues more than with physical ones, and repeated cues lose effect [65, 66, 67]. **Transfers:** this supplies principled volunteer traits beyond repeat-habituation: social versus physical cue strength (bell versus silk), and a suspicion state that accumulates over the show.

### 3.3 LLMs as game agents with constrained actions

**Scoring candidate actions by likelihood.** Multiple choice by likelihood goes back to GPT-3 [68]. Surface-form competition explains why the highest-probability string is not always the best answer and motivates PMI scoring [79]. Contextual calibration removes majority, recency and common-token bias using a content-free input [80]. Symbol-binding prompts outperform cloze scoring for capable models [81]. Most relevant to issue #27: first-token probabilities often disagree with the model's own text answer [82]. GLAM scores each action string's likelihood as a policy and fine-tunes with online RL [92]. **Transfers and project evidence:** the project measured exactly this. The raw first token agreed with the phrase winner on 98/200 held-out cases (Wilson 0.42 to 0.56). Calibrated routing reached 198/200 agreement only by sending 196 cases to the phrase scorer. Agreement is not usefulness: the phrase winner was the correct action on 13/80. Calibration [80] and PMI [79] are cheap to test on the host. Both need one extra forward pass on a content-free prompt, which can be cached as a ROM prefix.

**Affordance grounding (SayCan).** SayCan multiplies the LM's estimate of a skill's usefulness by a learned value of the skill's success in the current state [69]. Zero-shot planners map free text onto admissible actions [70]. Pre-trained LMs help initialise interactive policies [71]. **Transfers:** in this project "can" is the game's legality mask and order revision, which is exact, not learned. That is stronger than SayCan's, because the game knows. The weak term is "say".

**Constrained decoding.** PICARD rejects inadmissible tokens during decoding by incremental parsing [74]. Outlines compiles regular expressions and grammars into vocabulary masks [75]. Grammar-constrained decoding handles input-dependent grammars [76], and LMQL adds query-level constraints [77]. In RL, invalid-action masking beats penalties and scales better [78]. **Transfers:** with 512 vocabulary items, a closed set of single-token actions is a static mask. The indexed classifier (Station) is the extreme case: it computes only the allowed rows (384 MACs instead of 32,768) and matches the full head followed by the mask bit for bit on two emulators. Constrained decoding guarantees well-formed output, not useful output.

**Tool use and agent loops.** ReAct interleaves reasoning with actions [72], and Toolformer learns API calls [73]. Text-game environments (Jericho [86], TextWorld [87]) expose valid-action handicaps. CALM generates candidate actions with a language model [88], and LIGHT grounds dialogue and actions [89]. Generative agents add memory, reflection and planning, evaluated by human believability rankings [90]. Voyager stores verified skills as code [91]. Section 6.2 covers plan-and-execute, reflection and verification loops in depth.

**Failure modes.** Unaided LLM plans are frequently invalid [93]. LLM-Modulo argues for generate-then-test with sound external verifiers [94]. Hallucination is pervasive [95]. Large models are partly calibrated about their own correctness, and calibration improves with scale [83], so a 260K model should not be assumed calibrated. Selective classification gives risk-coverage control [84], and conformal prediction gives distribution-free coverage with small calibration sets [85]. Specification gaming is the norm, not the exception [131, 132, 133]. **Project evidence:** the closed classifier could abstain but proposed an action on all 200 cases, although 120 required no action. Game checks rejected all 50 stale model proposals. The failure here is not hallucinated actions, which the mask prevents. It is confident unhelpful legal actions, which only calibrated abstention or a better model fixes.

**Scale.** TinyStories [96] and llama2.c [97] are the origin of stories260K. A model trained on children's stories has no prior over station orders, so "zero-shot" decision quality is the wrong expectation. Either distil task knowledge in (H2 arms) or use the model only for what it can do (short narrative choices).

### 3.4 Opponent and partner modeling under partial observability

POMDPs formalise acting on beliefs [98]. Albrecht and Stone survey the methods for modeling other agents: policy reconstruction, type-based reasoning, plan recognition and recursive reasoning [99]. Bayesian opponent modeling over a prior of strategies works in small poker [100]. Machine theory of mind meta-learns predictions of other agents from a few observations [101]. Agents trained in self-play coordinate poorly with humans, and a behaviour-cloned human model helps [102]. Other-play improves zero-shot coordination [103].

**What transfers at 8 to 64 bytes:**

- **Type-based reasoning** is the cheapest form: a handful of authored player types with a posterior held as small counts. It is PaSSAGE in miniature [41].
- **Frequency or n-gram predictors** over the player's last k binary choices need 2^k pairs of saturating counters, for example 8 bytes for k = 2. They predict habitual players well above chance, and a visible "the volunteer is onto you" tell turns the prediction into play (Last Boat Regatta, Lantern Sweep in issue #55).
- **Level-k reasoning** (predict the player's prediction of the agent) is a single extra table lookup when the game is this small. It gives bluffing for free: the agent can choose to be predictable once and then break pattern.
- **The Vanishing Act volunteer** is a reactive policy over public cues, not a predictor of the player. A predictive volunteer would read the player's swap history ("they always swap after one bell") and pre-empt it. That is H5.

### 3.5 Evaluation methodology

**Preference elicitation.** Ranks and pairwise preferences are more reliable than ratings for subjective experience [105]. Bradley-Terry models pairwise outcomes [104]. Validated instruments exist for player experience (PXI [106], PENS [107]) and for perceived intelligence (Godspeed [108]). **Use** forced-choice pairwise preference as the primary outcome, with Godspeed perceived intelligence and PXI subscales as secondary outcomes.

**Small-sample statistics.** Use exact tests: the sign test or exact McNemar for paired binary outcomes [109], Clopper-Pearson [110] or Wilson-type intervals [111] for proportions, and the rule of three for zero events [112]. Sequential tests [113] allow stopping early. G*Power [114], effect-size practice [115] and sample-size justification [116] support the planning. Preregister hypotheses, thresholds and analysis [117]. Formative usability testing finds most problems with about five users [118], but that result is for finding problems, not for estimating preference. Do not borrow it for A/B decisions. Online-experiment practice warns about novelty effects and sample-ratio mismatch [119]. Game analytics covers telemetry design [120].

**Counterfactual and offline policy evaluation.** The replay method gives unbiased offline evaluation of a bandit policy from uniformly randomised logs [121]. Doubly robust estimators combine a reward model with importance weights [122]. Data-efficient off-policy evaluation extends this to sequential decisions [123]. Offline RL lists the pitfalls [124]. **Transfers:** a research build can randomise one decision in eight with the visible LFSR and log (state, action, propensity, outcome) in SRAM at 2 to 4 bytes per decision. Deterministic shipped policies have propensities 0 and 1 and cannot be evaluated off-policy, so randomisation has to be designed in (H6).

**Automated exploit search.** Procedural personas use MCTS to play as different player types [125]. Deep-RL agents find unintended routes in game testing [126], and evolutionary deep RL finds bugs in combat games [127]. Go-Explore archives states and returns to them through emulator restore [128], and the Arcade Learning Environment set the emulator-as-benchmark precedent [129]. Murphy's learnfun and playfun learned objectives from NES RAM and famously paused Tetris forever rather than lose [130]. Digital evolution [131], specification-gaming catalogues [132] and the concrete-problems agenda [133] document how optimisers find exploits, and box surfing in hide-and-seek shows the same in physics [134]. **Transfers:** the SNES is deterministic and both emulators are pinned, which makes Go-Explore with savestates natural. For the small decision loops, the exact abstract MDP (Section 2.1) is better still: it is exhaustive, it runs in milliseconds, and it can be checked against emulator traces.

## 4. Research questions

- **RQ1. Representation.** For a decision with b visible input bits, at what b does a compiled exhaustive table stop being preferable to a parametric model on the 65816, counting ROM bytes, cycles, verification cost and designer readability? How should unlabeled cells be filled: nearest example, majority, authored default or abstain?
- **RQ2. Policy source.** Among author labels, imitation of player traces (BC or DAgger with an authored oracle), and distillation from a language model (stories260K or a host-only Qwen2 teacher), which source gives decisions that players read as intentional and fair, at equal ROM and time budgets?
- **RQ3. Legibility of history sensitivity.** Does a volunteer whose behaviour depends on cue history increase perceived intelligence without increasing catches that players cannot explain? Can players discover and verbalise the rule?
- **RQ4. Closed-action semantics.** For closed action sets, how do first-token, full-phrase, PMI, contextually calibrated and indexed-head scoring compare on useful-action accuracy, abstention quality and cost? Is the bottleneck the scoring semantics or the checkpoint's knowledge?
- **RQ5. Evidence sensitivity.** Do constrained template outputs (rumor, curator, sign-off) change with the evidence? Can readers recover the evidence from the line?
- **RQ6. Calibrated abstention.** Can a margin threshold set by conformal calibration on small held-out sets bound the rate of committed unhelpful proposals, and at what coverage?
- **RQ7. Exploit surface.** Does a learned policy add or remove dominant strategies? Does automated search, abstract or emulator-level, predict where human players converge?
- **RQ8. Timing and framing.** How do waiting time and "thinking" presentation change perceived intelligence for identical output? What is the right split between build-time compilation, between-scene inference and live inference?
- **RQ9. Persistent adaptation.** Can a per-player model held in a few SRAM bytes (counts, type posterior) improve engagement across sessions without feeling unfair? How should it be versioned and reset?
- **RQ10. Agentic loops.** At equal compute, does an on-console plan, act, critique and revise loop with legal tool calls and an external verifier beat single-pass generation? Does it keep byte-exact parity and a live controller?
- **RQ11. Method.** What is the minimal blind protocol that gives decision-grade evidence with 18 to 40 players, and how should automated agents be combined with human playtests so that people are spent only where policies really differ?

## 5. Hypotheses and falsifiable experiments

Common rules for every experiment. Freeze the ROMs, model hashes, fixtures and analysis script, and record their SHA-256 values before any data are seen [117]. Use exact tests. Report all arms, including null results. The author of a policy does not run its playtest or score its open-text responses. Emulator results are labeled as emulator results. Budgets for model work are counted in forward positions or MACs, never in frames.

### 5.0 Sample-size anchors

For paired forced choice: n = 24 and success at 17 or more favourable responses (one-sided exact p <= 0.032), with power 0.77 at a true preference of 0.75. For n = 18 the threshold is 13. For six-order Latin squares with three arms, 24 = 4 per order.

### H1. A history-sensitive volunteer is read as more intelligent than a reactive one, but only once the play invites disagreement

- **Claim [hypothesis].** If the playset forces players into repeat-cue states, players will prefer the learned volunteer over the attentive one as "seemed to be thinking", without more unexplained catches. The preference will vanish against a shuffled control with the same follow rate if, and only if, the effect is just unpredictability.
- **Arms (same ROM except the 32-byte table).** L = learned. A = attentive. S = shuffled, a table with the same number of follow cells (22/32) but placed at random among the reachable cells with a fixed seed. This control separates "history-sensitive" from "erratic". D = distracted, a negative control kept outside the primary comparison.
- **Design fix before testing.** Change the tutorial so that act 1 requires a repeated cue. For example, a stagehand prompt asks the player to "warm up the crowd" with two cues before swapping, or the prop table and cue side coincide in act 1. Then rerun the prototype until at least 30% of the cue events on the scripted tutorial route fall in cells where L and A differ. Report that fraction as a manipulation check.
- **Protocol.** 24 players, within-subject, four play L, A and S in each of the six orders. Neutral labels, fresh saves, no coaching, facilitator blind to the answer key (the existing `--playset` mechanism). After each show, the player predicts the gaze before each swap aloud (a recorded legibility probe). After all three shows: forced-choice pairwise "which volunteer seemed to think about what you did", Godspeed perceived-intelligence subscale [108], explained-catch rate (catches the player could explain, coded by a second person blind to the arm), and "want another show".
- **Primary metric and threshold.** L preferred over A by 17 or more of 24.
- **Secondary.** L preferred over S by 17 or more of 24. Explained catches with L at least as high as with A minus 10 points. Gaze-prediction accuracy with L at least 0.6, lower Wilson bound above 0.5 after act 2.
- **Falsified if** L versus A is below 17/24, or L beats A but not S (which would mean erraticism, not intelligence), or the manipulation check fails, in which case the study is invalid rather than negative.
- **Compute.** Host prototype under a second per table. 30 to 45 minutes per player. No inference.

### H2. For closed actions from typed input, the transformer head does not beat a 3 KiB bag-of-token linear model

- **Claim [hypothesis, stated as the null the transformer must overturn].** On paraphrased station orders, a linear scorer over token-ID counts (512 x 6 int8 = 3 KiB) fitted on the existing training split matches or beats the stock or student indexed head on correct actions. The transformer earns its 30-second wait only if it beats this baseline by 10 points or more.
- **Arms.** (1) Authored keyword router reading the typed text, not structured intent. (2) Bag-of-token linear model, perceptron or logistic, fitted in Rust. (3) Stock indexed head. (4) Stock with contextual calibration [80]. (5) Stock with PMI scoring [79]. (6) Student fine-tuned on station orders (`student-train --scenes`). (7) Hybrid: the transformer abstains below a conformal threshold and the authored router answers.
- **Fixture.** 120 paraphrased orders written by someone who has not seen the router or the training rows. Ten orders x 12 phrasings, within the 24-ID prompt limit, crossed with the existing four board states, plus 30 no-action cases. Freeze the fixture with a digest.
- **Primary metric.** Correct final outcome on the 150 cases, including correct abstention.
- **Threshold.** Arm 3, 4, 5 or 6 beats arm 2 by 10 points or more, with exact McNemar one-sided p < 0.05. Otherwise conclude that the transformer is not the right closed-action selector at this size.
- **Secondary.** Wrong committed actions per 100. Abstention coverage. Forward positions per decision. For arm 7, risk at a conformal coverage target of 90% [85].
- **Compute.** Host integer reference at about 0.006 to 0.014 s per decision (measured, Ryzen 7 7840U): seconds in total. Student training, 100 updates: about 12 s [measured, similar shard]. Console confirmation only on the winning arm: about 1,900 fields per decision on two emulators.

### H3. Constrained two-slot outputs are nearly insensitive to evidence on the stock checkpoint, and fixing that is measurable before any playtest

- **Claim [hypothesis].** Across minimal evidence pairs, the stock model's two-word choice flips in 25% of pairs or fewer (the observed rate is 0/1 for the rumor, 0/1 for the curator and 1/1 for the sign-off). A table distilled from a teacher, or a student, can raise the correct flip rate to 75% or more while keeping the words grammatical.
- **Design.** Expand each consumer to 16 minimal pairs that differ in one fact, holding prompt length and surface form fixed (the method in `docs/model-game-design.md`). Compute decisions exhaustively on the host integer reference. Report the flip rate, the mutual information between evidence and decision, and the margin distributions.
- **Human half (after the automated half passes).** 20 readers each see one line and pick which evidence produced it, from two options. Success: 15 or more of 20 correct (exact one-sided p = 0.021).
- **Falsified if** the stock flip rate is above 25% (the problem is smaller than claimed), or no arm reaches 75%.
- **Compute.** Host, minutes. No console time until a winner exists.

### H4. Exhaustive abstract search predicts where players converge, and emulator novelty search finds the same exploits

- **Claim [hypothesis].** For each table policy, strategies that the abstract MDP marks as dominant open-loop (Section 2.1) are adopted by at least half of the blind players by the final act. Emulator-level Go-Explore [128] with savestates, given 10^6 emulated frames, rediscovers every dominant strategy that the abstract search lists.
- **Design.** Build an `exploit` analyzer that lists dominant and near-dominant open-loop scripts and the cells each policy reaches. Code the H1 videos (or input logs) for strategy, with a coder blind to the arm. Run cell-novelty search on both emulators.
- **Thresholds.** Convergence share 0.5 or more (Wilson lower bound reported). Emulator recall of dominant strategies 100%. Any emulator-found exploit missing from the abstract model is a falsifier for the abstraction and must be explained.
- **Compute.** Abstract search in milliseconds. Emulator search wall time to be measured, not claimed.

### H5. An 8-byte n-gram player model predicts habitual players above chance and raises replay intent

- **Claim [hypothesis].** A predictive volunteer (or regatta rival) holding saturating counts over the player's last two swap sides reaches 60% or more next-side prediction accuracy after 10 decisions. Against a static volunteer, it raises "want another show" in paired comparison.
- **Offline half first.** Estimate accuracy on the H1 input logs collected under static policies. This is a valid estimate of prediction accuracy, but not of the behaviour change once players react to being predicted (see threats).
- **Online half.** 24 players, paired, with an adaptive arm that has a visible "they're onto you" tell. Primary: 17 or more of 24 prefer adaptive for replay. Fairness probe: "did the volunteer cheat?" with yes on fewer than 25% of players.
- **Falsified if** offline accuracy has a Wilson lower bound at or below 0.5, or the online threshold is not met, or the fairness probe fails.
- **Compute.** Negligible on host and console (8 bytes WRAM; optional SRAM for cross-show memory).

### H6. Doubly robust estimates from randomised logs predict on-policy outcomes for a new table

- **Claim [hypothesis].** With one cue in eight randomised in a research build (visible LFSR seed), DR estimates [122] of the catch rate per cue under a candidate table fall within the 95% interval of a later on-policy test.
- **Logging.** Two bytes per decision (cell index, action and propensity bit, outcome) in an 8 KiB SRAM ring holds about 4,000 decisions. 24 players x 3 shows x about 10 cues gives about 720 decisions.
- **Thresholds.** DR interval width 0.15 or less. On-policy estimate inside the interval. If the IPS weights (about 16 for off-policy actions) make the interval too wide, report that as a negative result for OPE at this scale.
- **Compute.** Negligible.

### H7. Waiting and "thinking" presentation inflate perceived intelligence for identical text

- **Claim [hypothesis].** Identical lines shown after a visible thinking wait are rated higher on Godspeed perceived intelligence than the same lines shown at once, by 0.3 SD or more. If so, every model-versus-authored comparison must equalise waits and presentation.
- **Design.** 2 x 2 within-subject (wait versus instant, "model is thinking" label versus none), eight lines from the rumor, curator and sign-off, Latin square, 34 participants (paired t, d_z = 0.5, two-sided 0.05, power 0.8 [114]).
- **Falsified if** the 95% interval of the wait effect excludes 0.3 SD on the upper side. In that case comparisons may present the arms as they naturally are.
- **Compute.** Uses existing captures. No new console runs.

### H8. At equal compute, an on-console agentic loop beats single-pass generation on held-out text-to-graphics tasks

- **Claim [hypothesis].** For caption-to-picture tasks (the Picture Letters domain), a plan, act, critique and revise loop with legal tool calls and an external verifier beats single-pass generation at a quality budget of 96 forward positions (about 5 minutes [estimate]). It does no worse at a fast budget of 4 positions (about 10 to 20 s [estimate]).
- **Arms at identical budgets B in forward positions.** (S) Single pass: greedy slot filling that spends B on one longer decode. (N) Best-of-n with the same critic and n = B / slot length [140, 142]. (R) Random-n with the same critic, a control that isolates the critic's contribution from the model's. (P) Full loop: plan slots, act through masked tool calls, critique, revise with beam width 2 [135, 137, 138, 143]. (T) Authored template control.
- **Verifier separation.** The loop's critic is the cheap in-loop scorer (a 64-byte classifier row and deterministic constraint checks). The evaluation verifier is a separate held-out checker with authored ground truth per caption. Using the critic as the judge would reward Goodhart failures.
- **Primary metric.** Held-out verifier pass rate on 60 or more frozen captions. P beats S by 15 points or more at B = 96 (exact McNemar one-sided p < 0.05). At B = 4, P is no more than 5 points below S.
- **Secondary.** P versus N (does planning and revision add anything over sampling with a critic? Snell et al. [145] find that the answer depends on difficulty). Anytime curve of quality against positions. Blind pairwise human preference of final pictures, P versus S, 17 or more of 24. Byte-exact parity receipts on two emulators.
- **Falsified if** P does not beat S at B = 96, or P does not beat N (then ship best-of-n, which is simpler), or parity fails, or controller latency exceeds the declared limit during the loop.
- **Compute.** Host integer reference for all arms and captions in minutes. Console runs only for receipts on a subset (two emulators, 5 captions x 2 budgets).

## 6. Integration pattern catalog

### 6.1 Single-decision patterns

| ID | Pattern | Mechanism | Budget | Use when | Avoid when | In repo |
| --- | --- | --- | --- | --- | --- | --- |
| P1 | Authored control, same cartridge | Build flag swaps only the policy bytes; identical I/O, art, timing | 0 extra | Always. Every learned policy needs one | Never | Vanishing Act volunteers; Station `--station-policy` |
| P2 | Compiled decision table | Host model compiled to a ROM table indexed by packed visible bits; exhaustive 65816 vs Rust check over all 2^b entries | 2^b bytes, tens of cycles | b <= 15; enumerable inputs | Continuous or long-history inputs | Vanishing Act 32 B |
| P3 | Sparse additive scorer | One-hot features, integer weights per class, argmax with fixed tie order | features x classes x 2 B; one add per active feature | b too large for a table, additive effects | Strong interactions | Good Measure 84 B |
| P4 | Decision list or shallow tree | Extracted from a host teacher (VIPER [18]) or written by a designer | about 4 B per node | Designers must read and edit the rules | Many smooth interactions | none |
| P5 | Frame-budget tiny MLP | int8 PPU-multiplier MLP of up to a few hundred MACs, run between fields while Mode 7 is idle | at most about 2,000 MACs per field ceiling [derived] | Continuous inputs and nonlinear response | Any time a table or linear model ties | none |
| P6 | Closed-set indexed head | Compute only the allowed rows plus abstain, mask by legality, deterministic tie order | 64 MACs per row after the forward pass | Typed or narrative input with a closed action set | Enumerable inputs (use P12) | Station Shift |
| P7 | First-token shortcut with phrase fallback | Accept the first token above a calibrated margin, otherwise score the full phrases | 1 position, or L x k | Coverage is measured and shortcut errors are low | Instruction-tuned behaviour [82]; low coverage | Action Desk diagnostics |
| P8 | Model chooses, game asserts | The model fills 1 or 2 slots from allowlists; the game appends the evidence suffix | 1 to 2 positions | Short in-character lines | When evidence sensitivity is unmeasured (H3) | rumor, curator, sign-off |
| P9 | Propose, validate, commit with revisions | Every proposal carries a scene, order or epoch stamp; stale proposals are refused | a few bytes | Every model output that can affect state | Never optional | Station order revision, kit job epoch |
| P10 | Player-confirmed proposal | Model proposes, player files; the proposal is shown separately from the selection | UI only | Agency matters more than automation | Twitch decisions | Station Shift |
| P11 | Interruptible background job | Row-boundary cancel polling, VBlank input latch, authored fallback available at once | 0 | Any wait longer than a beat | n/a | terminal, radio, kit |
| P12 | Build-time distillation to a table | Run the model on every enumerable input on the host, ship a table in the 32 KiB authored edition; the live edition stays as a comparison | 2^b bytes | Enumerable evidence (rumor, curator, sign-off) | Typed or open input | none |
| P13 | Saves as token IDs plus identity | Versioned dual-slot records of IDs plus model and tokenizer hash; redisplay by decoding; never persist KV | 49 to 85 B | Any persistent model output | Opaque state | Cape Orion log, Ferry Chest live file |
| P14 | Online counting player model | Saturating counts or a type posterior in WRAM, optionally SRAM; visible tell; explicit reset | 8 to 64 B | Opponents, partners, pacing | Hidden difficulty changes | none (H5) |
| P15 | Tell before commit | Freeze and display the decision before the player risks anything | display only | Predictive opponents | n/a | Vanishing Act gaze |
| P16 | Randomised logging build | One decision in k randomised from the visible LFSR; log state, action, propensity, outcome | 2 B per decision | Research builds for OPE | Shipping builds | none (H6) |
| P17 | Abstract MDP twin | Rust model of the decision loop, checked against emulator traces, searched exhaustively | host only | Every table policy and small loop | Large continuous games (use emulator search) | prototype only |
| P18 | Blind playset kit | Neutral labels, Latin-square orders, sealed reveal, fresh saves | host only | Any player comparison | n/a | `--playset` |

Choosing among them. If the inputs are enumerable, use P2 or P12 and keep live inference for what cannot be enumerated. If the action set is closed but the input is typed, use P6 with P9 and P10, and measure P7 before trusting it. If the output is a line of character text, use P8 and measure evidence sensitivity first. Wrap everything in P1, P9 and P11. Evaluate with P17 before P18.

### 6.2 On-console agent loops

The owner's direction treats model features as agentic pipelines rather than single answers: plan, act through legal tool calls, critique with a small scorer, revise, all as an anytime loop inside a fixed budget, with an animated character acting out each step during the wait. This section treats that rigorously.

**Literature.** Plan-and-solve prompting separates planning from execution [135]. Inner Monologue feeds environment feedback back into planning [136]. ReAct interleaves reasoning and acting [72]. Reflexion stores verbal feedback between trials [137]. Self-Refine iterates self-feedback and refinement [138], but without external feedback LLMs often fail to improve their reasoning by self-correction [139]. Generate-then-verify with trained verifiers [140], process supervision [141] and self-consistency voting [142] turn extra samples into accuracy. Tree of Thoughts [143] and LATS [144] search over intermediate steps, and the latter uses MCTS. UCT [146] and the MCTS survey [147] are the classical foundation. Test-time compute can beat parameter scaling, but the best strategy depends on problem difficulty [145]. The anytime-algorithm literature supplies the control theory: time-dependent planning [148], anytime algorithms in intelligent systems [149], monitoring and stopping under performance profiles [150], decision-theoretic tradeoffs under bounded resources [151], and anytime search with bounded suboptimality (ARA*) [152].

**Architecture (P19, the anytime agent loop).**

1. **Planner.** Fills a small typed plan (for example subject, lighting, composition) as single-token slots under a static mask, scored by the indexed head (P6). Cost: one forward position per slot after the prompt prefix, which is restored from ROM where possible.
2. **Tool schema.** Every tool is an enum ID with typed byte arguments, executed by game code: place a tile group, set a palette bank, move a sprite, choose a phrase. Legality is a mask computed by game code from the current state (bounds, VRAM budget, revision stamp), so the model can never call an illegal tool [74, 78]. Tool results are deterministic and observed as a small fixed-size record (the existing 6-token observation rule).
3. **Critic or verifier.** Two levels. The in-loop critic is cheap: deterministic constraint checks (required subject present, palette contrast, VRAM fits) plus a 64-byte classifier row scoring caption compatibility. The evaluation verifier is separate and held out (H8). The critic must be external to the generator, because intrinsic self-correction is unreliable [139]. LLM-Modulo makes the same argument [94].
4. **Budgeted search.** The options, in order of cost: best-of-n with the critic [140, 142]; beam search over plan slots with width w; MCTS over tool sequences with UCT [146], where rollouts use the critic and not the transformer. Expansion order and tie-breaking are deterministic, and sampling uses the visible 16-bit LFSR.
5. **Incumbent and anytime display.** Keep the best verified candidate so far, and render it as soon as it exists. Every later iteration may only replace it with a strictly better critic score (strict inequality, with a fixed tie rule). Quality is therefore monotone, and any stop yields a valid picture [148, 149].
6. **Stopping rules,** checked at iteration boundaries in this order: player accept (A) or cancel (B); every hard constraint passes and the critic margin exceeds its threshold; no improvement in the last m iterations; budget exhausted. A cancel keeps the last committed incumbent. Monitoring follows Hansen and Zilberstein [150]: estimate the expected improvement per iteration from a host-measured performance profile and stop once it falls below a fixed value.

**Budgets [estimate].** At 2.6 to 4.8 s per position, the "fast" tier of about 10 s is 2 to 4 positions. That covers a restored prefix plus one or two slot decisions, so the fast tier should be the plan with the template rendering, plus at most one critic pass. The "quality" tier of about 5 minutes is 60 to 110 positions: roughly a 4-slot plan with beam width 2, plus 8 to 12 revise iterations. Critic checks that do not use the transformer are effectively free. The tiers must be declared in positions so that they are hardware-independent. The seconds are only the estimate's translation.

**Keeping the controller and display live.** Reuse the existing contract. NMI acknowledges VBlank, reads the auto-joypad result, latches A and B edges, and performs at most the queued VRAM, CGRAM and OAM writes. Matrix kernels poll the cancel flag at row boundaries. Nothing touches `$211B`, `$211C` or Mode 7 registers while the multiplier is busy. The main loop publishes a one-byte step state (PLAN, ACT, CRITIQUE, REVISE, DONE) and the iteration counter. NMI reads the byte and advances the character's sprite animation: sketching for PLAN, placing for ACT, squinting with a nod or head shake for CRITIQUE, erasing for REVISE. Animation frames come from ROM by OAM DMA. The animation is a pure function of (step state, frame counter), so it never feeds back into the loop's decisions. The incumbent picture is uploaded only during VBlank, bounded per field, as the radio rows are today. The Cape Orion lighthouse is the precedent: the wait is itself a small game the player can abandon on any beat.

**Byte-exact parity of the whole loop.**

- The loop's outcome must depend only on (ROM, model hash, prompt IDs, LFSR seed, budget in positions, player decision events indexed by iteration). It must never depend on frame numbers. Today's station replay already shows the two emulators disagreeing by one field (14943 vs 14944) on when a proposal appears, so a frame-based stop or timeout would make the cores diverge.
- Player events are recorded as "accept at iteration i" or "cancel at iteration i, row r". The host reference replays the same events at the same logical points.
- Per-iteration receipt: a CRC-16/CCITT over (iteration, step, tool ID and arguments, candidate token IDs, critic score, incumbent ID), chained like the per-token CRCs, plus T1 and T2 parity for every forward position, as the station receipts already do.
- The Rust host runs the identical loop on `IntTransformer`, with an identical critic in integer arithmetic. The emulator harness compares the chained CRC, the final incumbent bytes (tilemap and palette) and the KV at the end. A planted bug (critic off by one, wrong tie order) must fail the check.
- Animation and display are excluded from the receipt but checked separately by framebuffer captures at fixed iterations.

**Failure modes to test.** A critic that the generator can game, where the held-out verifier must disagree to detect it. Revision cycles (A to B to A), prevented by strict improvement and a visited-set hash. Stale tool calls after a scene change, refused by P9. Monotone quality that is invisible to players, which the human half of H8 measures.

## 7. Ranked roadmap

Ranked by the value of the decision it unblocks divided by cost, with dependencies.

| Rank | Item | Hypotheses | Effort [estimate] | Gate to the next step |
| ---: | --- | --- | --- | --- |
| 1 | `exploit` analyzer (P17): abstract MDP twin for stage and measure policies, dominant open-loop strategies, per-cell disagreement, cross-checked against emulator traces | H1, H4 | 2 to 4 days | Twin reproduces all published outcomes |
| 2 | Counterfactual-sensitivity receipts for rumor, curator and sign-off, with 16 minimal pairs each | H3 | 2 to 3 days | Flip rate published; decide whether a template consumer is worth its wait |
| 3 | Station baselines: bag-of-token linear model, calibrated and PMI scoring, independently authored paraphrase fixture | H2 | 1 to 2 weeks | Transformer beats linear by 10 points or more, or authored and linear routing is kept |
| 4 | Compile-to-table tooling with exhaustive 65816 vs Rust equivalence (P2, P12) | RQ1 | 1 week | Every enumerable consumer has a 32 KiB table edition |
| 5 | Vanishing Act redesign: repeat-cue tutorial, shuffled control S, manipulation check of 30% or more disagreement cells | H1 | 1 week | Manipulation check passes in the twin |
| 6 | Anytime agent loop prototype for text-to-graphics, host first, then console receipts on two emulators | H8, RQ10 | 3 to 5 weeks | Host P beats S at equal positions; parity receipts pass |
| 7 | Blind study 1 (H1 plus H7 framing on captured lines), 24 to 34 players | H1, H7 | 2 to 3 weeks of sessions | Preregistered thresholds |
| 8 | Conformal abstention for closed heads | RQ6 | 1 week | Risk at 90% coverage published |
| 9 | Adaptive opponent (P14) as a fourth volunteer or a Regatta prototype | H5 | 2 to 3 weeks | Offline Wilson lower bound above 0.5 |
| 10 | Randomised logging research builds and DR estimates | H6 | 1 to 2 weeks | Interval width 0.15 or less |
| 11 | Emulator novelty search with savestates | H4 | 2 weeks | Recall of twin-listed exploits |
| 12 | Student distillation for station semantics | H2 arm 6 | as needed | Only if 3 shows the knowledge gap is the bottleneck |

## 8. Threats to validity

**Internal validity.**
- The same person authored the labels, the rules, the held-out targets and the evaluation. The Good Measure targets, the station router and the volunteer labels all come from one source of intent. Separate fixture authors from policy authors, as H2 requires.
- Memorization presented as learning: the volunteer table is 14 labels, so "learned beats authored" would be "one author beats another".
- Order and practice effects in within-subject designs. Mitigate with Latin squares and analysis of order as a factor.
- Demand characteristics: asking "which seemed smarter" invites guessing. Use neutral forced choice, plus behavioural measures (gaze prediction, replay choice).
- Tutorial-induced convergence: if the instructions dictate play, policy differences cannot show. That is what Section 2.1 found.
- Prototype fidelity: the abstract twin was written by the author of this report and has not been reviewed. It matches 12 published outcomes, but the remaining transitions are unverified against the ROM. Rank 1 of the roadmap fixes this by cross-checking traces.

**Construct validity.**
- Agreement with written targets is not musical quality. Correct station action is not a helpful game. Catch count is not difficulty. Perceived intelligence is not fun.
- Critic score is not quality (H8). Keep the held-out verifier separate.
- "Learned" versus "authored" is a false dichotomy when labels are authored. Name the source of every policy.

**Statistical conclusion validity.**
- n = 6 cannot support preference claims (Section 2.2). 6/6 ceilings are uninformative.
- Multiple comparisons across arms and secondary metrics: preregister one primary metric per hypothesis and apply Holm correction to secondaries.
- Ties in deterministic policies give zero variance. Report exact distributions, not t-tests.

**External validity.**
- Emulator results are not hardware results. Field counts differ by core. CRT versus LCD can change how readable the gaze tell is.
- Playtesters drawn from the developer's circle are more expert and more forgiving. English-only text limits the Japanese routes.
- Novelty effects in short sessions [119]: replay intent measured after one session overstates long-run engagement.
- Findings from stories260K need not transfer to a purpose-trained student or to the Qwen2 host model.

**Reproducibility.**
- Weights are not committed. Every receipt must carry model and tokenizer digests. The pinned-checkpoint tests return immediately without weights, so CI cannot certify model-dependent claims. Mark such claims as local evidence.
- Playtest data contain personal information. Store responses without identity, keep them out of the repository unless anonymised, and send no telemetry.

## 9. Bibliography

All links were checked on 2026-12-11. arXiv IDs were verified against titles through the arXiv API, and DOIs through Crossref, DataCite or doi.org handles. Two publisher pages (AI Magazine) block automated fetches, but their DOI handles resolve.

### Tiny policies, imitation, distillation, quantization
1. R. L. Rivest. Learning decision lists. Machine Learning, 1987. https://doi.org/10.1007/BF00058680
2. J. R. Quinlan. Induction of decision trees. Machine Learning, 1986. https://doi.org/10.1007/BF00116251
3. T. Cover, P. Hart. Nearest neighbor pattern classification. IEEE Trans. Information Theory, 1967. https://doi.org/10.1109/TIT.1967.1053964
4. F. Rosenblatt. The perceptron. Psychological Review, 1958. https://doi.org/10.1037/h0042519
5. Y. Freund, R. Schapire. Large margin classification using the perceptron algorithm. Machine Learning, 1999. https://doi.org/10.1023/A:1007662407062
6. C. Watkins, P. Dayan. Q-learning. Machine Learning, 1992. https://doi.org/10.1007/BF00992698
7. R. Sutton, A. Barto. Reinforcement Learning: An Introduction, 2nd ed., 2018. http://incompleteideas.net/book/the-book-2nd.html
8. G. Tesauro. Temporal difference learning and TD-Gammon. CACM, 1995. https://doi.org/10.1145/203330.203343
9. H. Mania, A. Guy, B. Recht. Simple random search provides a competitive approach to reinforcement learning. 2018. https://arxiv.org/abs/1803.07055
10. A. Rajeswaran et al. Towards generalization and simplicity in continuous control. 2017. https://arxiv.org/abs/1703.02660
11. S. Ross, G. Gordon, J. A. Bagnell. A reduction of imitation learning and structured prediction to no-regret online learning (DAgger). AISTATS, 2011. https://proceedings.mlr.press/v15/ross11a.html
12. J. Ho, S. Ermon. Generative adversarial imitation learning. 2016. https://arxiv.org/abs/1606.03476
13. A. Ng, S. Russell. Algorithms for inverse reinforcement learning. ICML, 2000. https://ai.stanford.edu/~ang/papers/icml00-irl.pdf
14. P. Abbeel, A. Ng. Apprenticeship learning via inverse reinforcement learning. ICML, 2004. https://doi.org/10.1145/1015330.1015430
15. B. Ziebart et al. Maximum entropy inverse reinforcement learning. AAAI, 2008. https://cdn.aaai.org/AAAI/2008/AAAI08-227.pdf
16. G. Hinton, O. Vinyals, J. Dean. Distilling the knowledge in a neural network. 2015. https://arxiv.org/abs/1503.02531
17. A. Rusu et al. Policy distillation. 2016. https://arxiv.org/abs/1511.06295
18. O. Bastani, Y. Pu, A. Solar-Lezama. Verifiable reinforcement learning via policy extraction (VIPER). 2018. https://arxiv.org/abs/1805.08328
19. A. Verma et al. Programmatically interpretable reinforcement learning. 2018. https://arxiv.org/abs/1804.02477
20. D. Trivedi et al. Learning to synthesize programs as interpretable and generalizable policies. 2021. https://arxiv.org/abs/2108.13643
21. N. Frosst, G. Hinton. Distilling a neural network into a soft decision tree. 2017. https://arxiv.org/abs/1711.09784
22. A. Silva et al. Optimization methods for interpretable differentiable decision trees in RL. 2020. https://arxiv.org/abs/1903.09338
23. C. Glanois et al. A survey on interpretable reinforcement learning. 2021. https://arxiv.org/abs/2112.13112
24. S. Milani et al. A survey of explainable reinforcement learning. 2022. https://arxiv.org/abs/2202.08434
25. C. Rudin. Stop explaining black box machine learning models for high stakes decisions. Nature Machine Intelligence, 2019. https://doi.org/10.1038/s42256-019-0048-x
26. B. Jacob et al. Quantization and training of neural networks for efficient integer-arithmetic-only inference. 2018. https://arxiv.org/abs/1712.05877
27. I. Hubara et al. Binarized neural networks. 2016. https://arxiv.org/abs/1602.02830
28. A. Kumar, S. Goyal, M. Varma. Resource-efficient machine learning in 2 KB RAM for the Internet of Things (Bonsai). ICML, 2017. https://proceedings.mlr.press/v70/kumar17a.html
29. C. Gupta et al. ProtoNN: compressed and accurate kNN for resource-scarce devices. ICML, 2017. https://proceedings.mlr.press/v70/gupta17a.html
30. J. Lin et al. MCUNet: tiny deep learning on IoT devices. 2020. https://arxiv.org/abs/2007.10319
31. C. Banbury et al. MLPerf Tiny benchmark. 2021. https://arxiv.org/abs/2106.07597
32. C.-Y. Hsieh et al. Distilling step-by-step. 2023. https://arxiv.org/abs/2305.02301
33. J. Liang et al. Code as policies. 2023. https://arxiv.org/abs/2209.07753

### Game AI design
34. J. Bates. The role of emotion in believable agents. CACM, 1994. https://doi.org/10.1145/176789.176803
35. A. B. Loyall. Believable agents. PhD thesis, CMU-CS-97-123, 1997. https://www.cs.cmu.edu/afs/cs/project/oz/web/papers/CMU-CS-97-123.pdf
36. M. Mateas, A. Stern. Structuring content in the Facade interactive drama architecture. AIIDE, 2005. https://doi.org/10.1609/aiide.v1i1.18722
37. M. Nelson, M. Mateas. Search-based drama management in the interactive fiction Anchorhead. AIIDE, 2005. https://doi.org/10.1609/aiide.v1i1.18723
38. M. Nelson et al. Declarative optimization-based drama management in interactive fiction. IEEE CG&A, 2006. https://doi.org/10.1109/MCG.2006.55
39. M. Riedl, R. M. Young. Narrative planning: balancing plot and character. JAIR, 2010. https://doi.org/10.1613/jair.2989
40. M. Riedl, V. Bulitko. Interactive narrative: an intelligent systems approach. AI Magazine, 2013. https://doi.org/10.1609/aimag.v34i1.2449
41. D. Thue et al. Interactive storytelling: a player modelling approach (PaSSAGE). AIIDE, 2007. https://doi.org/10.1609/aiide.v3i1.18780
42. D. Thue, V. Bulitko. Procedural game adaptation: framing experience management as changing an MDP. AIIDE, 2012. https://doi.org/10.1609/aiide.v8i2.12535
43. D. Thue, V. Bulitko. Toward a unified understanding of experience management. AIIDE, 2018. https://doi.org/10.1609/aiide.v14i1.13029
44. B. Kybartas, R. Bidarra. A survey on story generation techniques for authoring computational narratives. IEEE TCIAIG, 2017. https://doi.org/10.1109/TCIAIG.2016.2546063
45. J. Ryan, M. Mateas, N. Wardrip-Fruin. Open design challenges for interactive emergent narrative. ICIDS, 2015. https://doi.org/10.1007/978-3-319-27036-4_2
46. G. Yannakakis, J. Togelius. Artificial Intelligence and Games. Springer, 2018. https://gameaibook.org/
47. G. Yannakakis et al. Player modeling. Dagstuhl Follow-Ups 6, 2013. https://doi.org/10.4230/DFU.Vol6.12191.45
48. A. Drachen, A. Canossa, G. Yannakakis. Player modeling using self-organization in Tomb Raider: Underworld. CIG, 2009. https://doi.org/10.1109/CIG.2009.5286500
49. R. Hunicke. The case for dynamic difficulty adjustment in games. ACE, 2005. https://doi.org/10.1145/1178477.1178573
50. G. Andrade et al. Automatic computer game balancing: a reinforcement learning approach. AAMAS, 2005. https://doi.org/10.1145/1082473.1082648
51. O. Missura, T. Gartner. Player modeling for intelligent difficulty adjustment. Discovery Science, 2009. https://doi.org/10.1007/978-3-642-04747-3_17
52. M. Zohaib. Dynamic difficulty adjustment (DDA) in computer games: a review. Advances in HCI, 2018. https://doi.org/10.1155/2018/5681652
53. J. Chen. Flow in games (and everything else). CACM, 2007. https://doi.org/10.1145/1232743.1232769
54. M. Booth. The AI systems of Left 4 Dead. Valve, 2009. https://steamcdn-a.akamaihd.net/apps/valve/2009/ai_systems_of_l4d_mike_booth.pdf
55. J. Orkin. Three states and a plan: the AI of F.E.A.R. GDC, 2006. https://www.gdcvault.com/play/1013282/Three-States-and-a-Plan
56. D. Graham. An introduction to utility theory. Game AI Pro, 2013. http://www.gameaipro.com/GameAIPro/GameAIPro_Chapter09_An_Introduction_to_Utility_Theory.pdf
57. M. Colledanchise, P. Ogren. Behavior trees in robotics and AI. 2018. https://arxiv.org/abs/1709.00084
58. J. Laird, M. van Lent. Human-level AI's killer application: interactive computer games. AI Magazine, 2001. https://doi.org/10.1609/aimag.v22i2.1558
59. D. Livingstone. Turing's test and believable AI in games. Computers in Entertainment, 2006. https://doi.org/10.1145/1111293.1111303
60. P. Hingston. A Turing test for computer game bots. IEEE TCIAIG, 2009. https://doi.org/10.1109/TCIAIG.2009.2032534
61. J. Togelius et al. Assessing believability. In Believable Bots, 2013. https://doi.org/10.1007/978-3-642-32323-2_9
62. J. Weizenbaum. ELIZA. CACM, 1966. https://doi.org/10.1145/365153.365168
63. G. Smith, J. Whitehead. Analyzing the expressive range of a level generator. PCGames, 2010. https://doi.org/10.1145/1814256.1814260
64. F. Pachet. The Continuator: musical interaction with style. J. New Music Research, 2003. https://doi.org/10.1076/jnmr.32.3.333.16861
65. G. Kuhn, M. Land. There's more to magic than meets the eye. Current Biology, 2006. https://doi.org/10.1016/j.cub.2006.10.012
66. G. Kuhn et al. Misdirection in magic: implications for the relationship between eye gaze and attention. Visual Cognition, 2008. https://doi.org/10.1080/13506280701479750
67. S. Macknik et al. Attention and awareness in stage magic. Nature Reviews Neuroscience, 2008. https://doi.org/10.1038/nrn2473

### LLMs as game agents, constrained actions
68. T. Brown et al. Language models are few-shot learners. 2020. https://arxiv.org/abs/2005.14165
69. M. Ahn et al. Do as I can, not as I say (SayCan). 2022. https://arxiv.org/abs/2204.01691
70. W. Huang et al. Language models as zero-shot planners. 2022. https://arxiv.org/abs/2201.07207
71. S. Li et al. Pre-trained language models for interactive decision-making. 2022. https://arxiv.org/abs/2202.01771
72. S. Yao et al. ReAct: synergizing reasoning and acting in language models. 2023. https://arxiv.org/abs/2210.03629
73. T. Schick et al. Toolformer. 2023. https://arxiv.org/abs/2302.04761
74. T. Scholak et al. PICARD: parsing incrementally for constrained auto-regressive decoding. EMNLP, 2021. https://aclanthology.org/2021.emnlp-main.779/
75. B. Willard, R. Louf. Efficient guided generation for large language models. 2023. https://arxiv.org/abs/2307.09702
76. S. Geng et al. Grammar-constrained decoding for structured NLP tasks without finetuning. 2023. https://arxiv.org/abs/2305.13971
77. L. Beurer-Kellner et al. Prompting is programming (LMQL). 2023. https://arxiv.org/abs/2212.06094
78. S. Huang, S. Ontanon. A closer look at invalid action masking in policy gradient algorithms. 2022. https://arxiv.org/abs/2006.14171
79. A. Holtzman et al. Surface form competition. 2021. https://arxiv.org/abs/2104.08315
80. Z. Zhao et al. Calibrate before use. 2021. https://arxiv.org/abs/2102.09690
81. J. Robinson, D. Wingate. Leveraging large language models for multiple choice question answering. 2023. https://arxiv.org/abs/2210.12353
82. X. Wang et al. "My answer is C": first-token probabilities do not match text answers in instruction-tuned language models. 2024. https://arxiv.org/abs/2402.14499
83. S. Kadavath et al. Language models (mostly) know what they know. 2022. https://arxiv.org/abs/2207.05221
84. Y. Geifman, R. El-Yaniv. Selective classification for deep neural networks. 2017. https://arxiv.org/abs/1705.08500
85. A. Angelopoulos, S. Bates. A gentle introduction to conformal prediction. 2021. https://arxiv.org/abs/2107.07511
86. M. Hausknecht et al. Interactive fiction games: a colossal adventure (Jericho). 2020. https://arxiv.org/abs/1909.05398
87. M.-A. Cote et al. TextWorld. 2018. https://arxiv.org/abs/1806.11532
88. S. Yao et al. Keep CALM and explore. 2020. https://arxiv.org/abs/2010.02903
89. J. Urbanek et al. Learning to speak and act in a fantasy text adventure game (LIGHT). 2019. https://arxiv.org/abs/1903.03094
90. J. S. Park et al. Generative agents. 2023. https://arxiv.org/abs/2304.03442
91. G. Wang et al. Voyager. 2023. https://arxiv.org/abs/2305.16291
92. T. Carta et al. Grounding large language models in interactive environments with online RL (GLAM). 2023. https://arxiv.org/abs/2302.02662
93. K. Valmeekam et al. On the planning abilities of large language models. 2023. https://arxiv.org/abs/2305.15771
94. S. Kambhampati et al. LLMs can't plan, but can help planning in LLM-Modulo frameworks. 2024. https://arxiv.org/abs/2402.01817
95. Z. Ji et al. Survey of hallucination in natural language generation. ACM Computing Surveys, 2023. https://doi.org/10.1145/3571730
96. R. Eldan, Y. Li. TinyStories. 2023. https://arxiv.org/abs/2305.07759
97. A. Karpathy. llama2.c. https://github.com/karpathy/llama2.c

### Opponent and partner modeling
98. L. Kaelbling, M. Littman, A. Cassandra. Planning and acting in partially observable stochastic domains. AIJ, 1998. https://doi.org/10.1016/S0004-3702(98)00023-X
99. S. Albrecht, P. Stone. Autonomous agents modelling other agents. AIJ, 2018. https://doi.org/10.1016/j.artint.2018.01.002
100. F. Southey et al. Bayes' bluff: opponent modelling in poker. 2005. https://arxiv.org/abs/1207.1411
101. N. Rabinowitz et al. Machine theory of mind. 2018. https://arxiv.org/abs/1802.07740
102. M. Carroll et al. On the utility of learning about humans for human-AI coordination. 2019. https://arxiv.org/abs/1910.05789
103. H. Hu et al. "Other-play" for zero-shot coordination. 2020. https://arxiv.org/abs/2003.02979

### Evaluation
104. R. Bradley, M. Terry. Rank analysis of incomplete block designs. Biometrika, 1952. https://doi.org/10.2307/2334029
105. G. Yannakakis, H. Martinez. Ratings are overrated! Frontiers in ICT, 2015. https://doi.org/10.3389/fict.2015.00013
106. V. Abeele et al. Development and validation of the player experience inventory. IJHCS, 2020. https://doi.org/10.1016/j.ijhcs.2019.102370
107. R. Ryan, C. Rigby, A. Przybylski. The motivational pull of video games. Motivation and Emotion, 2006. https://doi.org/10.1007/s11031-006-9051-8
108. C. Bartneck et al. Measurement instruments for anthropomorphism, animacy, likeability, perceived intelligence and perceived safety (Godspeed). IJSR, 2009. https://doi.org/10.1007/s12369-008-0001-3
109. Q. McNemar. Note on the sampling error of the difference between correlated proportions. Psychometrika, 1947. https://doi.org/10.1007/BF02295996
110. C. Clopper, E. Pearson. The use of confidence or fiducial limits illustrated in the case of the binomial. Biometrika, 1934. https://doi.org/10.1093/biomet/26.4.404
111. A. Agresti, B. Coull. Approximate is better than "exact" for interval estimation of binomial proportions. American Statistician, 1998. https://doi.org/10.1080/00031305.1998.10480550
112. J. Hanley, A. Lippman-Hand. If nothing goes wrong, is everything all right? JAMA, 1983. https://doi.org/10.1001/jama.1983.03330370053031
113. A. Wald. Sequential tests of statistical hypotheses. Annals of Math. Statistics, 1945. https://doi.org/10.1214/aoms/1177731118
114. F. Faul et al. G*Power 3. Behavior Research Methods, 2007. https://doi.org/10.3758/BF03193146
115. D. Lakens. Calculating and reporting effect sizes. Frontiers in Psychology, 2013. https://doi.org/10.3389/fpsyg.2013.00863
116. D. Lakens. Sample size justification. Collabra, 2022. https://doi.org/10.1525/collabra.33267
117. B. Nosek et al. The preregistration revolution. PNAS, 2018. https://doi.org/10.1073/pnas.1708274114
118. J. Nielsen, T. Landauer. A mathematical model of the finding of usability problems. INTERCHI, 1993. https://doi.org/10.1145/169059.169166
119. R. Kohavi, D. Tang, Y. Xu. Trustworthy Online Controlled Experiments. Cambridge, 2020. https://doi.org/10.1017/9781108653985
120. M. Seif El-Nasr, A. Drachen, A. Canossa (eds). Game Analytics. Springer, 2013. https://doi.org/10.1007/978-1-4471-4769-5
121. L. Li et al. Unbiased offline evaluation of contextual-bandit-based news article recommendation algorithms. WSDM, 2011. https://arxiv.org/abs/1003.5956
122. M. Dudik, J. Langford, L. Li. Doubly robust policy evaluation and learning. ICML, 2011. https://arxiv.org/abs/1103.4601
123. P. Thomas, E. Brunskill. Data-efficient off-policy policy evaluation for reinforcement learning. ICML, 2016. https://arxiv.org/abs/1604.00923
124. S. Levine et al. Offline reinforcement learning: tutorial, review, and perspectives. 2020. https://arxiv.org/abs/2005.01643
125. C. Holmgard et al. Automated playtesting with procedural personas through MCTS with evolved heuristics. IEEE ToG, 2018. https://doi.org/10.1109/TG.2018.2808198
126. J. Bergdahl et al. Augmenting automated game testing with deep reinforcement learning. CoG, 2020. https://doi.org/10.1109/CoG47356.2020.9231552
127. Y. Zheng et al. Wuji: automatic online combat game testing using evolutionary deep RL. ASE, 2019. https://doi.org/10.1109/ASE.2019.00077
128. A. Ecoffet et al. Go-Explore: a new approach for hard-exploration problems. 2019. https://arxiv.org/abs/1901.10995
129. M. Bellemare et al. The Arcade Learning Environment. 2013. https://arxiv.org/abs/1207.4708
130. T. Murphy VII. The first level of Super Mario Bros. is easy with lexicographic orderings and time travel (learnfun and playfun). 2013. http://tom7.org/mario/
131. J. Lehman et al. The surprising creativity of digital evolution. 2020. https://arxiv.org/abs/1803.03453
132. V. Krakovna et al. Specification gaming: the flip side of AI ingenuity. DeepMind, 2020. https://deepmind.google/discover/blog/specification-gaming-the-flip-side-of-ai-ingenuity/
133. D. Amodei et al. Concrete problems in AI safety. 2016. https://arxiv.org/abs/1606.06565
134. B. Baker et al. Emergent tool use from multi-agent autocurricula. 2020. https://arxiv.org/abs/1909.07528

### Agent loops, verification and anytime planning
135. L. Wang et al. Plan-and-solve prompting. 2023. https://arxiv.org/abs/2305.04091
136. W. Huang et al. Inner monologue: embodied reasoning through planning with language models. 2022. https://arxiv.org/abs/2207.05608
137. N. Shinn et al. Reflexion: language agents with verbal reinforcement learning. 2023. https://arxiv.org/abs/2303.11366
138. A. Madaan et al. Self-Refine: iterative refinement with self-feedback. 2023. https://arxiv.org/abs/2303.17651
139. J. Huang et al. Large language models cannot self-correct reasoning yet. 2024. https://arxiv.org/abs/2310.01798
140. K. Cobbe et al. Training verifiers to solve math word problems. 2021. https://arxiv.org/abs/2110.14168
141. H. Lightman et al. Let's verify step by step. 2023. https://arxiv.org/abs/2305.20050
142. X. Wang et al. Self-consistency improves chain of thought reasoning. 2023. https://arxiv.org/abs/2203.11171
143. S. Yao et al. Tree of thoughts. 2023. https://arxiv.org/abs/2305.10601
144. A. Zhou et al. Language agent tree search (LATS). 2024. https://arxiv.org/abs/2310.04406
145. C. Snell et al. Scaling LLM test-time compute optimally can be more effective than scaling model parameters. 2024. https://arxiv.org/abs/2408.03314
146. L. Kocsis, C. Szepesvari. Bandit based Monte-Carlo planning (UCT). ECML, 2006. https://doi.org/10.1007/11871842_29
147. C. Browne et al. A survey of Monte Carlo tree search methods. IEEE TCIAIG, 2012. https://doi.org/10.1109/TCIAIG.2012.2186810
148. T. Dean, M. Boddy. An analysis of time-dependent planning. AAAI, 1988. https://cdn.aaai.org/AAAI/1988/AAAI88-009.pdf
149. S. Zilberstein. Using anytime algorithms in intelligent systems. AI Magazine, 1996. https://doi.org/10.1609/aimag.v17i3.1232
150. E. Hansen, S. Zilberstein. Monitoring and control of anytime algorithms: a dynamic programming approach. AIJ, 2001. https://doi.org/10.1016/S0004-3702(00)00068-0
151. E. Horvitz, S. Zilberstein. Computational tradeoffs under bounded resources. AIJ, 2001. https://doi.org/10.1016/S0004-3702(01)00051-0
152. M. Likhachev, G. Gordon, S. Thrun. ARA*: anytime A* with provable bounds on sub-optimality. NeurIPS, 2003. https://proceedings.neurips.cc/paper/2003/hash/ee8fe9093fbbb687bef15a38facc44d2-Abstract.html

## Appendix A. Reproducing the prototype

```sh
cd decproto   # the unpublished scratch crate
cargo run --release -- stage   # Vanishing Act MDP twin
cargo run --release -- power   # exact small-sample tables
```

The source is a single `src/main.rs` with no dependencies. It is scratch research code. Moving it into `tools/tokens4snes-cli` (roadmap rank 1) would need tests, a trace cross-check against the emulator and independent review.
