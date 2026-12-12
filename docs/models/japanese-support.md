# First-class Japanese on a stock SNES: data, teachers, fonts, tokenizer and speech

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Scope: research for issues #80 (Japanese text model), #77 (speech front end, JSUT timing refit) and the locale axis of #68. Nothing here is a project claim and no speed is stated. This is engineering diligence, not legal advice; the owner reviews the #49 rights manifest before any release.

Status tags: [verified] license read today on the linked page; [secondary] read from a third-party page or search summary, recheck before use; [repo] from this repository; [derived] arithmetic shown; [memory] background knowledge not rechecked today; [proposal] untested design.

Owner rules applied: data priority is project-made, then CC0 or public domain, then permissive (CC BY, BSD, MIT, Apache-2.0). No non-commercial data anywhere. No share-alike or copyleft material in the ROM. Teachers are Apache-2.0 or MIT open weights; no Llama or Gemma lineage, no paid APIs.

## 0. Where the repository stands [repo]

- `tools/tokens4snes-cli/src/night_ja.rs` holds the authored Japanese Super Midnight Signal script (about 60 lines) and an original 8x8 BG3 katakana font: 49 base glyphs drawn in five columns, 25 voiced or semi-voiced glyphs that keep their own tile with the mark drawn in the two spare right columns, plus 30 Latin and space tiles. No hiragana, no kanji. Text is written with spaces between phrases (wakachigaki), as in early Famicom and SNES kana games.
- Model output is English only. The live Japanese title labels the English relay as such ("エイゴAI"). This matches #68's rule that a translated UI does not prove localized generation.
- `voice_timing.rs` and `voice_duration.rs` fit a 128-byte phone by phrase-edge duration table in 64 Hz SPC700 ticks from JSUT BASIC5000 labels (docs/voice-and-portrait.md, docs/math.md). Held-out MAE 18.743 ms (phone plus phrase edge) against 23.850 ms for a constant. The listening cartridge plays あさ, さま, まま.
- JSUT audio is research, non-commercial or personal use only; text CC BY-SA 4.0 (speech.md T10). The table in ROM is therefore derived from non-commercial data and must be refit (section 5.2).
- speech.md 5.3 and H8 already propose mora timing (long vowel, N, Q slots), high-vowel devoicing, and 2 to 3 F0 levels per mora with a downstep, tested on 40 minimal-pair words with 20 native listeners.

## 1. Japanese text corpora and lexicons

| Source | License (as read) | Checked | Use here | ROM? |
| --- | --- | --- | --- | --- |
| Aozora Bunko, copyright-expired works, https://www.aozora.gr.jp/guide/kijyunn.html | Expired-copyright files may be copied, redistributed and adapted "有償・無償であるかを問わず" (paid or free), no permission needed. Keeping the 入力者 and 校正者 credits is requested ("希望します"), not required. | verified 2026-12-11 | Pretraining text; children's tales by authors who died by 1967 (for example 新美南吉, 宮沢賢治, 小川未明, 鈴木三重吉 [memory, check each author page]) | Yes for public-domain works, with a courtesy credit |
| Aozora Bunko, works still in copyright | Per-work terms, some CC; Japan moved to life plus 70 years on 2018-12-30, so no new author enters the public domain until 2038 [secondary: https://current.ndl.go.jp/car/37316] | secondary | Exclude. Filter by the author's and translator's death year (1967 or earlier) and the 著作権存続 flag in the index CSV | No |
| Japanese Wikipedia, https://ja.wikipedia.org/wiki/Wikipedia:ウィキペディアを二次利用する | CC BY-SA (and GFDL where not marked otherwise) | verified | Teacher grounding and host-side fact checks only | No |
| JMdict, EDICT, KANJIDIC, https://www.edrdg.org/edrdg/licence.html | CC BY-SA 4.0; KANJIDIC has extra conditions for some contributed fields | verified | Host checks only (reading and gloss lookups, coverage tests) | No |
| UniDic (cwj, csj), https://clrd.ninjal.ac.jp/unidic/en/ | Triple GPL 2.0 / LGPL 2.1 / BSD New; choose BSD | verified | Morphology, readings and accent type (aType) for host data preparation; the only permissive accent source found | Derived tables possible under BSD with the notice in credits |
| mecab-ipadic, https://github.com/taku910/mecab/blob/master/mecab-ipadic/COPYING | BSD-like NAIST/ICOT terms; notice and NO WARRANTY text must accompany copies | verified | Fallback segmenter dictionary on host | Avoid; UniDic BSD is cleaner |
| mecab-naist-jdic (Open JTalk), https://github.com/r9y9/open_jtalk/blob/1.11/src/mecab-naist-jdic/COPYING | BSD-style (NAIST 2009, UniDic Consortium 2011-2017); binary redistribution reproduces the notice | verified | Host reference for reading and accent; Open JTalk itself is Modified BSD (https://open-jtalk.sourceforge.net/) | Notice needed if any table derives from it |
| SudachiDict, https://github.com/WorksApplications/SudachiDict | Apache-2.0; includes UniDic and part of NEologd | verified | Host segmenter for data filtering and evals (Sudachi in Rust: sudachi.rs) | Avoid in ROM; not needed |
| Tatoeba, https://tatoeba.org/en/terms_of_use | Sentences CC BY 2.0 FR by default; audio under various licenses; some sentences CC0 per sentence | verified | Short everyday sentences for paraphrase seeds and evals, with attribution | Only CC BY or CC0 sentences, credited |
| Common Voice Japanese sentence prompts | CC0 (same release as the audio below) | secondary | Simple read sentences, CC0 | Yes |
| ITA corpus text, https://github.com/mmorise/ita-corpus | Unlicense, "パブリックドメインです"; 424 phoneme-balanced sentences covering rare morae | verified | Prompt text and a timing eval set (no project recording; see the decisions below) | Yes |
| SimpleStories-JA, https://huggingface.co/datasets/SimpleStories/SimpleStories-JA | MIT on the card; generated by gpt-4o-mini-2024-07-18; 2.09M train stories | verified (card) | Closest Japanese TinyStories analogue. Same provenance flag as TinyStories in model-design-spec.md: OpenAI output terms bind the generator's user. Use as a comparison and warm-up corpus only | No |
| Japanese TinyStories translations | None found on the Hub today (searched "tinystories" Hub API and web) | searched | n/a | n/a |

Also read but not adopted: izumi-lab llm-japanese-dataset (mixed per-component licenses, too costly to clear).

## 2. Japanese speech data and accent sources

| Source | License (as read) | Checked | Use here |
| --- | --- | --- | --- |
| Common Voice Scripted Speech Japanese (23.0 to 25.0), https://datacollective.mozillafoundation.org/datasets/cmn2hm68r01n4mm071qux43yu | CC0-1.0. 25.0: 584,432 clips, 7,813 speakers. Mozilla Data Collective adds "do not re-host" and "do not identify speakers" conditions. Since October 2025 only on Data Collective (the HF mirror is empty) | secondary (datasheet via search) and verified HF move notice | Many-speaker duration statistics, second-speaker transfer test. Store locally, record SHA-256, never re-host |
| Kokoro Speech Dataset, https://github.com/kaiidams/Kokoro-Speech-Dataset | Public domain (LibriVox readings of Aozora texts); one speaker, 14 novels, about 58.7 h | verified | Primary clean single-speaker duration and F0 source for the refit |
| CSS10 Japanese, https://github.com/Kyubyong/css10 | Repo Apache-2.0; Japanese audio is a LibriVox reading of 明暗 (LibriVox is public domain); Kaggle card license not readable today | secondary | Second public-domain speaker if the Kaggle card confirms |
| ReazonSpeech, https://huggingface.co/datasets/reazon-research/reazonspeech | CDLA-Sharing-1.0 plus a gate: use "SOLELY FOR THE PURPOSE OF JAPANESE COPYRIGHT ACT ARTICLE 30-4" (TV broadcast audio) | verified | Do not use. Purpose-limited and broadcast-derived |
| JVS, https://sites.google.com/site/shinnosuketakamichi/research-topics/jvs_corpus | Audio academic, non-commercial or personal; commercial by contacting the authors (paid options); no redistribution | verified | Do not use |
| JSSS, https://sites.google.com/site/shinnosuketakamichi/research-topics/jsss_corpus | Audio non-commercial; text mixes non-commercial, CC BY-ND, CC BY-SA | verified | Do not use |
| JSUT | Audio non-commercial; text CC BY-SA 4.0 (speech.md) | repo | Retire from the pipeline (section 5.2) |
| Kanjium accents.txt, https://github.com/mifunetoshiro/kanjium | CC BY-SA 4.0 overall; most data derived from EDRDG; 124,137 accent entries; source of the accent marks not stated | verified | Do not use for ROM; provenance of accent marks unclear |
| OJAD, https://www.gavo.t.u-tokyo.ac.jp/ojad/eng/pages/home | No data license on the page | verified (absent) | Do not use; reference only for a human checker |
| UniDic aType field | BSD option (above); unidic-py docs note accent fields such as aConType and aModType are sparse [secondary: https://github.com/polm/unidic-py]; aType coverage must be measured in the downloaded lex.csv | secondary | Permissive accent nucleus source for the word list our models emit |
| Montreal Forced Aligner Japanese model 3.0.0, https://mfa-models.readthedocs.io/en/latest/acoustic/Japanese/Japanese%20MFA%20acoustic%20model%20v3_0_0.html | Model CC BY 4.0, but trained on Common Voice, GlobalPhone, MS SLT, JVS and TEDxJP | verified | Avoid the pretrained model (JVS is non-commercial). Train our own aligner on Kokoro plus CV with MFA (tool MIT [memory]) or a project Rust Viterbi aligner |
| Julius segmentation-kit, https://github.com/julius-speech/segmentation-kit | Toolkit MIT; acoustic model terms not stated on the page | verified (partial) | Do not rely on its model |

Superseded proposal (not planned): a project-owned recording, in which one or two consenting native speakers read the 424 ITA sentences plus the authored game lines and a minimal-pair list, released by signed agreement as CC0 or project-owned. This is the cleanest source of timing and accent for the exact voice the cartridge imitates, and the only one with authored pitch-accent labels we control. Paying a speaker is spend and needs owner approval; a volunteer from the playtest circle needs none.

**Decided (Dec 2026): no owner-made Japanese recordings.** Japanese speech uses permitted sources only: the Kokoro Speech Dataset (public domain) as the main voice, Common Voice JA (CC0) for coverage, and the ITA corpus (Unlicense) for prompt text. Every step below that mentioned a project recording now uses these sources instead.

## 3. Teachers for Japanese synthetic data

| Model | License (as read) | Checked | Notes |
| --- | --- | --- | --- |
| Qwen3.5 small, e.g. https://huggingface.co/Qwen/Qwen3.5-2B | Apache-2.0; Feb 2026; "201 languages and dialects" (Japanese not named on the card) | verified (2B card) | Check each checkpoint's LICENSE; probe Japanese quality before use |
| Qwen3 Swallow 8B / 30B-A3B / 32B, https://swallow-llm.github.io/qwen3-swallow.en | Weights Apache-2.0; Japanese continued pretraining and SFT. Training data includes GPT-OSS-generated Japanese and English synthetic sets and Nemotron post-training data; the team says it rebuilt data to support the license | verified (project page) | Best Japanese Apache option at 8B. Record the GPT-OSS synthetic lineage (GPT-OSS is Apache-2.0 [memory]) |
| GPT-OSS Swallow 20B, https://huggingface.co/tokyotech-llm/GPT-OSS-Swallow-20B-RL-v0.1 | Apache-2.0 per press and project [secondary] | secondary | Heavier; optional |
| Gemma2-Llama Swallow, Llama 3.x Swallow | Gemma and Llama terms pass through | n/a | Do not use |
| LLM-jp-4.1 8B thinking SFT, https://huggingface.co/llm-jp/llm-jp-4.1-8b-thinking-sft | Apache-2.0; card does not describe SFT data provenance | verified | Strong Japanese, national-project lineage; record "post-training data provenance not stated" |
| Sarashina2.2 3B instruct v0.1, https://huggingface.co/sbintuitions/sarashina2.2-3b-instruct-v0.1 | MIT; "limited safety training"; post-training data not described | verified | Small, laptop-adjacent; good for paraphrase volume |
| Olmo 3 7B / 32B | Apache-2.0 (model-design-spec.md) | repo | English-centric; Japanese quality unmeasured. Keep for English |

Teacher use rules [proposal]: teachers only paraphrase or expand project-authored Japanese line families and state cards; every output goes through owned checkers (kana-only charset, mora count, grammar templates, fact match against the state card) before it enters training. A native-speaker spot check is not part of the plan; adding one would be a separate, optional owner decision. Record teacher revision, prompt, seed and cutoff in the model card.

## 4. Console design

### 4.1 Fonts and glyph budgets [derived]

Storage per glyph in ROM at 1 bit per pixel: 8x8 = 8 B, 12x12 = 18 B, 16x16 = 32 B. In VRAM at 2 bpp (BG3 in Mode 1): 8x8 = 16 B, 16x16 = 64 B.

| Set | Glyphs | ROM at 8x8 | ROM at 16x16 |
| --- | ---: | ---: | ---: |
| Katakana with marked forms (current) | 74 | 592 B | 2.3 KiB |
| Plus hiragana, small kana, ー, 。、「」！？ | about 190 | 1.5 KiB | 5.9 KiB |
| Plus 80 first-grade kyoiku kanji | about 270 | 2.1 KiB | 8.4 KiB |
| Plus all 1,026 kyoiku kanji | about 1,220 | 9.5 KiB | 38 KiB |
| Plus all 2,136 joyo kanji | about 2,330 | 18 KiB | 73 KiB |

- ROM is not the constraint for a few hundred kanji; legibility and VRAM residency are. 8x8 kanji are legible only for simple shapes and look cramped; most kanji want 12x12 or 16x16. Even the Misaki 8x8 font, which covers JIS levels 1 and 2 under a permissive license ("Unlimited permission is granted to use, copy, and distribute them, with or without modification", verified https://littlelimit.net/font.htm), is a readability compromise. The project rule is original art, so Misaki is a reference for stroke economy, not an asset.
- VRAM: a 16 KiB BG3 character area at 2 bpp holds 1,024 8x8 tiles or 256 16x16 glyphs, more than any single screen needs. A 28 by 6 cell window of 16x16 glyphs is 168 glyphs, 10.5 KiB at 2 bpp. So the standard approach [memory, general practice of the era] is a ROM font plus per-window upload: decode the glyphs a text box needs into a WRAM staging buffer and DMA them during VBlank, or render a variable-width line into tiles. The repo's console-graphics note budgets under about 4 KiB of DMA per VBlank for a busy scene [repo], so a 16x16 2 bpp glyph (64 B) streams at well over 30 glyphs per frame, faster than a typewriter reveal.
- Commercial SNES games, in general terms [memory]: kana-heavy text with spaces in early and action titles; RPGs and adventures carried a few hundred to roughly a thousand kanji at 12x12 or 16x16, uploaded on demand, often 1 bpp in ROM with a 2-color text palette. Exact counts per title were not verified today and are not needed for the design.
- Dakuten and handakuten: three options. (a) Separate precomposed tiles with marks drawn in spare columns (current repo approach, simplest, costs 25 katakana plus 25 hiragana tiles at 8x8). (b) Marks on the row above, as early 8x8 Famicom games did, doubling line height. (c) At 16x16 the marks fit inside the cell, so precompose. Keep (a) at 8x8 and (c) at 16x16. The tokenizer should never split a voiced kana from its mark: normalize to precomposed NFC before tokenizing.
- Vertical text: Mode 1 tilemaps can be written column-major, so 縦書き is possible for title cards or a letter scene. Small kana, ー and punctuation need rotated or repositioned glyph variants. Not worth doing for generated text; an authored showcase only.
- Line breaking: kinsoku rules (no 。、」ー or small kana at line start) are a short table in the layout routine; see UAX #14 as #68 already notes.

### 4.2 Tokenizer at 384 to 512 pieces [proposal]

Three options for model output:

1. Kana only, with spaces between bunsetsu (wakachigaki). Base alphabet about 170 (hiragana, katakana, small kana, ー, punctuation, space, digits), then BPE merges to fill 384 or 512. Pros: every token is pronounceable deterministically, so the speech front end needs no reading dictionary; fonts stay small; matches period games and the existing kana screens. Cons: about 1.5 to 2 times more characters than mixed script, so longer sequences per thought and more inference steps; some homophone ambiguity for readers.
2. Kana plus a small kanji set (for example 60 to 120 common nouns and verb stems such as 人 日 月 山 水 火 光 海 夜 声). Each kanji costs a vocabulary slot, a glyph, and a reading entry; readings are context-dependent (日 is ひ, にち or か), which pulls a reading model onto the cartridge.
3. Mora-based units. Japanese has about 110 morae counting youon (きゃ) and special morae (っ ん ー). Use morae as the base alphabet instead of characters, then BPE over morae. Each token is then a whole number of timing slots, which the duration table and pitch accent use directly.

Recommendation: option 3 as the base (mora units rendered as kana, so the display path is option 1), BPE to 384 or 512 over a kana-normalized corpus, katakana kept as a separate script only for loanwords and names. Keep kanji for authored text only, where the author supplies reading and accent marks. Train the BPE on the project's own Japanese line families plus public-domain Aozora children's text converted to kana with UniDic readings on the host. Measure: average tokens per authored line, mora coverage, and unknown-piece rate on held-out authored text.

A 512 vocabulary keeps the existing addressing (`64 * id` in a 32 KiB embedding bank) [repo], so a Japanese model can reuse the same kernels and the same 512-logit scan.

### 4.3 Speech front end interaction [proposal]

- Kana or mora tokens map to phones by table lookup: no letter-to-sound trees, unlike English (#77). Special morae: ん (place assimilation before the next consonant), っ (timed closure of the next consonant), ー and vowel doubling (long vowel), devoicing of i and u between voiceless consonants.
- Timing: extend the current 64-slot by phrase-edge table to a mora-aware table: phone class by (normal, long vowel, N, Q) by (phrase-internal, phrase-final). That fits the same 128 B shape if phone IDs are grouped, or 256 B with room to spare.
- Pitch accent: Tokyo accent is one nucleus position per word (0 for heiban). Store a 4-bit nucleus per lexicon entry for the words our models actually emit, hashed as in the English plan, sourced from UniDic aType (BSD) and checked against Kokoro and Common Voice JA alignments. The 65816 turns nucleus plus mora count into H/L per mora with a phrase-initial rise and downstep; the SPC700 gets 2 or 3 pitch levels per mora. Unknown words default to heiban, the most frequent pattern [memory]; measure how often that is wrong on our own output.
- Because tokens can span word boundaries after BPE, buffer to a space or particle boundary before lookup, the same as the English plan in docs/voice-and-portrait.md.

## 5. Recommendations

### 5.1 Data plan for #80

1. Owned core: author Japanese line families for Super Midnight Signal and the other kana screens directly in Japanese (not translated from English), with state cards. This is the in-domain register and the ship-bar baseline.
2. Public domain text: Aozora Bunko children's stories by authors who died by 1967, filtered with the index CSV copyright flag, converted to modern kana with UniDic (BSD) on the host. Credit Aozora and the volunteers as a courtesy.
3. CC0 and CC BY: Common Voice Japanese prompts (CC0), Tatoeba CC0 or CC BY sentences (with attribution).
4. Teacher expansion: Qwen3 Swallow 8B or LLM-jp-4.1 8B (Apache-2.0), Sarashina2.2 3B (MIT) for volume, paraphrasing only owned seeds, filtered by owned checkers.
5. Host-only, never in ROM: Japanese Wikipedia (CC BY-SA) and JMdict (CC BY-SA) for fact grounding and coverage checks. A retrieval bank in ROM must be authored, not lifted.
6. Comparison only: SimpleStories-JA (MIT, gpt-4o-mini output) as a public baseline and BPB fixture, not a training source for shipped models.
7. Excluded: JSUT, JVS, JSSS, ReazonSpeech, Kanjium, OJAD, Llama and Gemma lineage including Swallow on those bases, paid APIs.
Every source goes in the #49 manifest with URL, snapshot date, SHA-256, license and attribution text.

### 5.2 Timing-table refit for #77

1. Write the kana-to-phone converter as owned Rust (deterministic, covers youon, N, Q, long vowels, devoicing flag).
2. Audio: Kokoro (public domain, single speaker) as the primary fit; Common Voice Japanese (CC0) as the many-speaker transfer test. No project recording is planned (decided Dec 2026).
3. Alignment: train an aligner from scratch on Kokoro plus Common Voice (MFA training mode, or a Rust Viterbi aligner over the owned phone set). Do not use the pretrained MFA Japanese model (JVS in its training data) or JSUT labels.
4. Same protocol as today: hold out every fifth utterance, training medians rounded to 64 Hz ticks, back-off to phone median then global median. Report held-out MAE on Kokoro and on Common Voice. The current JSUT numbers (18.743 ms) stay in the docs only as history; they are not comparable across corpora.
5. Replace the JSUT links and the `--labels` input in voice-duration with the new pipeline, regenerate the two listening ROMs, replay on both cores, and update docs/voice-and-portrait.md and docs/math.md in the same PR (math rule).

### 5.3 Tokenizer and font plan

- Phase 1: add original 8x8 hiragana (about 80 tiles plus marked forms) next to the katakana; normalize all text to precomposed NFC; host validator for charset, wrap and kinsoku.
- Phase 2: original 16x16 kana for story screens, with a per-window glyph upload from a 1 bpp ROM font.
- Phase 3: an authored-only kanji set (start with the 80 first-grade kyoiku kanji, original drawings at 16x16), with readings and accent marks stored beside the authored line.
- Model tokenizer: mora-based BPE, 384 and 512 variants trained and compared on held-out authored text.

### 5.4 Evals

- Automatic (dev split during the #71 loop): bits per mora on held-out authored text; charset and mora-sequence legality (no line-initial small kana, no っ before a vowel or pause); grammar template match; fact match against state cards; distinct-n and repetition rate.
- Optional, only if the owner later decides to add native-speaker review (a separate decision, not part of the current plan). Native-speaker text review (sealed, run once): at least 5 native raters, 200 items per system, blind and randomized, comparing the model against the authored baseline. Rate naturalness and fit to scene on 1 to 5, plus a forced choice. Report inter-rater agreement (Krippendorff alpha) and bootstrap confidence intervals. Ship bar from #80: not worse than authored on fit, and no regression in Japanese replays.
- Speech: the automatic timing checks above are the plan. speech.md H8 as written (20 native listeners, 40 minimal-pair-rich words including accent pairs like はし HL vs LH and length pairs), plus a mora-count transcription task, is optional on the same terms as the text review,, is optional on the same terms as the text review, and MUSHRA-style comparison of old (JSUT) and new tables if the old ROM is kept only for that internal test. Raters and listeners should be recruited outside the developer circle where possible (decision-models.md notes that circle is forgiving).

### 5.5 Risks

- Teacher provenance: Swallow, LLM-jp and Sarashina cards do not fully describe post-training data; Qwen3 Swallow includes GPT-OSS synthetic data. Record it; Apache-2.0 and MIT place no restriction on our outputs, but the lineage should be visible in model cards.
- Common Voice terms on Data Collective add no-re-hosting and no-speaker-identification conditions; download requires an account. Keep data local.
- Kokoro is one LibriVox narrator reading literary prose; its timing may not match the short, bright game register. Validate on Common Voice JA held-out speakers.
- Aozora copyright status is per work and per translator; the 2018 extension means status cannot be assumed from age of text alone. Old orthography (旧字旧仮名) needs normalizing or filtering.
- UniDic aType coverage and correctness for game vocabulary is unmeasured; a heiban default may misplace accent often enough to hurt H8 accent pairs.
- Kana-only output is longer per idea, so more tokens and more inference time per line; no speed is claimed until measured on both cores with a parity tier.
- Teams often reach for 8x8 kanji to save effort; readability tests should gate any kanji in generated text.
- #68: Japanese generation, Japanese speech and the Japanese console profile are three separate claims; keep their receipts separate.

## 6. Owner decisions (decided Dec 2026)

- [x] **Drop JSUT entirely**, including host-only comparison runs. Refit the Japanese timing table from permitted sources (section 5.2). Reason: JSUT audio is non-commercial, so anything fitted to it cannot ship.
- [x] **No owner-made Japanese recordings.** Japanese speech uses permitted sources only: Kokoro Speech Dataset (public domain) as the main voice, Common Voice JA (CC0) for coverage, and the ITA corpus (Unlicense) for prompt text. Reason: the plan must work without a recording the owner cannot make well. Native-speaker review, if ever wanted, is a separate optional decision.
- [x] **Generated Japanese text is kana only**; kanji stay in authored text, where the author supplies readings. Reason: every generated token is pronounceable without a reading dictionary, and the font budget stays small.
- [x] **SimpleStories-JA is a comparison only, never training data.** Reason: it is gpt-4o-mini output, the same provenance flag as TinyStories.
