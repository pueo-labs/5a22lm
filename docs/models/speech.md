# Text to speech on a stock SNES: a research report

> **Status.** Research report from December 2026, kept here so model work can start from a fresh clone. It was written against revision `75ec796`, before the rename to Tokens4SNES landed, and nothing in it has been built, reviewed by CI or checked by an independent reviewer. Prototypes it mentions were scratch code outside the repository and are not published. **Speed figures:** every custom-model speed or latency figure in this report is an estimate with no parity tier. Stock figures quote repository receipts on the FastROM host bus model or an emulator, never real hardware. Where this report disagrees with the [start-here page](README.md) or a later owner decision, the start-here page wins.

Scope: English and Japanese text to speech for Tokens4SNES on a stock cartridge. The 65816 owns text, pronunciation and prosody. The SPC700 and S-DSP own sound. Research note only. Nothing here is a project claim. Every number below is either cited, derived with its arithmetic shown, or measured by the scratch prototype described in section 9, and says which.

Status tags used below: [cited] a published source; [repo] the repository's own docs, code or measurements; [derived] arithmetic from cited or repo facts; [proto] measured by this report's host prototype (a Rust model of the S-DSP, not an emulator and not hardware); [proposal] untested design.

---

## 0. Executive summary

1. **The S-DSP can make speech from parameters, not only from recordings.** Four hardware features carry most of the load. (a) A looped one-period BRR wave whose pitch register sets F0. (b) The SRCN register is reread at every loop point, so a voice can change waveform at a pitch-period boundary without a key-on [cited: Snes9x SPC_DSP V1/V2 at the CI revision]. (c) The noise generator outputs at the full 32 kHz rate, bypassing the BRR sample rate. (d) With EDL = 0 the echo unit becomes a one-sample feedback loop: an 8-tap FIR plus a scalar feedback, costing 4 bytes of ARAM [derived from the same source].
2. **The echo unit is a good fricative shaper and a poor vowel filter.** I fitted the 8 int8 FIR taps and EFB to cascade-formant vowel envelopes. They reached 6.9 to 12.3 dB RMS envelope error from 150 to 6000 Hz, against 18 to 27 dB for a flat filter. The /s/-like high-pass target fitted to 0.1 dB [proto]. The cause is structural. At 32 kHz every feedback coefficient is bounded by about 1, but a sharp resonance below 1 kHz needs a first coefficient near 2.
3. **The recommended architecture is "formant-wave" synthesis (option A).** Store one pitch period per phone target as a 36-byte looped BRR wave rendered offline by a cascade formant synthesizer. Crossfade two voices across transitions. Use the noise voice for frication, shaped by dry signal plus a static echo FIR. Stream phone events, not samples. The prototype is 3 voices and 493 bytes of BRR plus directory for 12 phone targets. It scored 7.98 dB log-spectral distance (LSD) from 150 to 3800 Hz against an unconstrained float reference. Sine-wave speech scored 16.13 dB and the echo-filter design 15.32 dB, with a 1.07 dB time-shift control and a 24.72 dB pulse-train control [proto]. A full English inventory is projected at roughly 2 to 4 KiB of ARAM [derived]. Compare the 33,760 bytes the repo estimates for a modest recorded diphone set [repo].
4. **Front end: lexicon plus a letter-to-sound tree, not eSpeak.** The stories260K output vocabulary is small and child-register. A frequency-ranked lexicon derived from CMUdict, which allows redistribution with notice, should cover most emitted words. A small decision-tree letter-to-sound model handles the rest. eSpeak NG is GPL-3.0 and MBROLA is AGPL-3.0, so neither can be copied into the Apache-2.0 cartridge. Use them only as references.
5. **Neural vocoders do not fit, but a tiny parameter model does.** The 65816 reaches about 1.2 x 10^5 int8 MACs per second at the best reported kernel speed [derived from repo math.md]. LPCNet needs about 3 GFLOPS [cited], which is 4 to 5 orders of magnitude too much. A per-phone prosody or target model of a few thousand MACs fits easily.
6. **Intelligibility is the outcome that matters, and only listeners can measure it.** The report pre-registers 7 hypotheses with MRT, DRT, SUS word accuracy and MUSHRA-style ratings. Listener counts come from power calculations. Thresholds are set in advance. Objective proxies serve only as engineering regressions.

A Rust prototype renders the same two phrases, "loud noise" and "see you soon", in four ways: the reference plus options A, C and D. WAV paths and hashes are in section 9.

---

## 1. Current state in the repository [repo]

- `docs/voice-and-portrait.md` is the design record. Voice Workshop (`src/bench_voice_text.s`, `src/audio/voice_init.spcasm` + `voice_text.spcasm`, `tools/tokens4snes-cli/src/voice_text.rs`) does three things. The 65816 matches whole-word dictionary entries (SOUP, SOME), applies a small original spelling rule set (OO, M, A, U, P, S) and queues at most 20 events. The SPC700 starts one sound per mailbox event and releases it on its own 64 Hz timer.
- Units: the voiced units are three 64-sample, 8 kHz looped waves built from integer sine harmonics (`voice_units.rs`), at 36 BRR bytes each. S loops 256 samples of high-passed LFSR noise. P is 160 silent samples, a 192-sample decaying burst and 16 silent samples. That makes 459 BRR bytes and 752 ARAM bytes in total.
- The DSP setup (`voice_init.spcasm`) is: FLG = $20 (echo writes disabled), direct GAIN $60, pitch $0400 (8 kHz source rate at 32 kHz output), DIR = $03, and no echo or noise registers in use. Noise for S is a BRR loop, not the DSP noise generator.
- Japanese timing (`voice_timing.rs`, `voice_timing.spcasm`): a 128-byte phone x phrase-edge duration table fitted to JSUT BASIC5000 labels. Phone-only timing cut held-out MAE to 19.987 ms and phone plus phrase edge to 18.743 ms, against 23.850 ms for a constant. Both emulators replay it.
- Recorded control: LibriSpeech utterances BRR-encoded with filter 0 measure about 20 dB SNR at 8 to 16 kHz. A 3.5 s clip costs 15,786 bytes at 8 kHz.
- Rights: issue #49 requires an exact-candidate manifest for any audio or sample asset and its training inputs: source, revision, hash, license, obligations and attribution. AGENTS.md forbids third-party 65816 code and copied routines in the ROM. Tooling stays Rust in `tools/`.
- Open, by the repo's own account: blinded transcription, general English pronunciation, stress, coarticulation, learned English prosody, concurrent speech during live inference, and physical hardware.

---

## 2. Research questions for console-native speech

- **RQ1 (representation).** Which signal representation gives the most intelligible speech per byte of ARAM and per SPC700 cycle on the stock S-DSP? Candidates are recorded units, one-period formant waves, sine-wave formants, echo-filtered sources and FM formants.
- **RQ2 (hardware as synthesizer).** Which S-DSP mechanisms can act as synthesis primitives rather than sample playback, and how faithfully do the two emulators and the console agree on them? The mechanisms are SRCN switching at loop points, PMON, the noise clock, echo FIR and feedback with EDL = 0, and GAIN modes.
- **RQ3 (front end).** How small can an English text-to-phone front end on the 65816 be while staying accurate on the words stories260K actually emits? What share of errors comes from the lexicon versus the fallback?
- **RQ4 (prosody).** Do learned integer duration and F0 models beat hand rules perceptually, not only in milliseconds of error, and do they transfer across voices and corpora?
- **RQ5 (concurrency).** Can speech run during transformer inference without changing tokens or starving the audio queue, and at what 65816 cost?
- **RQ6 (Japanese).** Given kana from authored text, what mora timing, devoicing and pitch-accent treatment is needed for native listeners to identify words?
- **RQ7 (evaluation).** What listener protocol yields reproducible, unbiased intelligibility numbers for a homebrew project with a small listener pool and an exact replay requirement?

---

## 3. What the S-DSP can do for speech

Facts below come from the Snes9x DSP source at the revision CI pins (blargg's SPC_DSP), fullsnes and SNESdev. I read the source directly. Behaviour on a physical console must still be measured.

### 3.1 Primitives and their speech uses

| Mechanism | Hardware fact | Speech use | Cost |
|---|---|---|---|
| BRR loop | 9 bytes per 16 samples; 4-bit nibbles, shift 0..12, filters 0..3 | One glottal period of a vowel (64 samples at 8 kHz = 36 bytes) | ARAM |
| Pitch register | 14 bits; position advances by `pitch` in 1/4096 sample per 32 kHz output sample; $1000 = 1.0 | F0 contour: pitch = F0 / F0_ref x base. Also shifts every formant by the same ratio | 1 to 2 writes per change |
| SRCN reread at loop | The V1/V2 clocks read the directory entry for the *current* SRCN; when the voice is not keying on, they use the loop address | Change the waveform at the next period boundary without a key-on, giving pitch-synchronous morphing | 1 write |
| KON | 5-sample delay, restarts at the start address | Onsets, stop bursts | 2 writes (KON, plus KOFF elsewhere) |
| GAIN direct | env = value x 16 (0..2032); linear and exponential ramp modes also exist | Amplitude contour, crossfade between two voices | 1 write per step |
| PMON | Voice n's pitch += ((out_{n-1} >> 5) x pitch) >> 10, using voice n-1 output after its envelope and before its volume; voice 0 cannot be modulated | Chowning-style FM formants (carrier at the nearest harmonic, modulator at F0) or vibrato. Each carrier needs its own preceding modulator voice | voices |
| Noise | 15-bit LFSR clocked from the global counter table (rate index 31 = every sample, i.e. 32 kHz; 28 = every 4 samples); one noise source shared by all NON voices | Frication and aspiration with energy up to 16 kHz, independent of the 8 kHz BRR rate | 1 write per rate change |
| Echo, EDL = 0 | Buffer is 4 bytes (one stereo sample). Each sample reads the previous write, runs the 8-tap FIR over the last 8 reads (taps 0..6 wrap to 16 bits, then tap 7 is added and clamped), outputs FIR x EVOL, and writes send + FIR x EFB | One 8th-order recursive filter shared by all EON voices; see 3.2 | 4 bytes ARAM; up to 9 writes per coefficient set |
| Echo, EDL > 0 | Delay of EDL x 512 samples (16 ms steps), 2 KiB per step | Reverb or room only, not formants | 2 KiB per step |
| Gaussian interpolation | 4-tap, 512-entry table; low-pass relative to the source rate; can wrap at full-scale negative plateaus (the repo already guards this) | Smooths 8 kHz loops; attenuates the top octave of each source | none |
| Ports $2140-$2143 | 4 bytes each way, polled | Phone-event or frame stream from the 65816 | 65816 and SPC700 cycles |

### 3.2 The echo unit as a filter, derived

Let w[n] be the 16-bit echo buffer content written at sample n, x[n] the echo send (the sum of EON voice outputs after volume), c_k the int8 FIR taps and e = EFB/128. With EDL = 0 the read at sample n returns w[n-1]. FIR tap k multiplies the read from 7-k samples earlier. Ignoring the halving and doubling that cancel, and the wrap and clamp:

    w[n] = x[n] + e * sum_{k=0..7} (c_k/128) * w[n-8+k]
    y[n] = (EVOL/128) * sum_{k=0..7} (c_k/128) * w[n-8+k]
    H(z) = EVOL/128 * F(z) / (1 - e F(z)),  F(z) = sum_{k=0..7} (c_k/128) z^-(8-k)

This is an 8th-order pole-zero filter at 32 kHz. Each denominator coefficient e x c_k / 128 lies in [-1, 1). A two-pole resonance at 700 Hz with 80 Hz bandwidth at fs = 32 kHz needs a1 = 2 r cos(theta), about 1.97. One such pole pair is therefore out of reach, and three formants need a first coefficient near 6 [derived]. The fit results in section 9.3 confirm this. Vowels stay 7 to 12 dB RMS away from target. The fricative target (high-pass plus a broad 5.5 kHz peak) fits to 0.1 dB.

The design consequence: use the echo unit with EFB = 0 as a static FIR on the noise voice, mixed with the dry noise so the sum forms a pre-emphasis high-pass (the prototype uses taps 6 and 7 = -24, -90). Do not use it as a vocal tract. It is one global filter, so it also conflicts with any music reverb while speech plays (section 7, T7).

### 3.3 Budgets [derived]

- **SPC700.** About 1.024 MHz effective instruction rate [cited: SNESdev, fullsnes], i.e. 1,024 cycles per millisecond. A DSP write from a parameter stream costs about 16 cycles: `mov $f2,#reg` 5, `mov a,!abs+x` 5, `mov $f3,a` 4 and an index update 2. The prototype's 1 ms driver averaged 1.90 writes per tick for option A, 3.05 for C and 0.82 for D [proto]. That is about 30 to 50 cycles per ms, or 3 to 5 percent of the SPC700, before interpolation. With 10 ms frames and per-tick linear interpolation of 6 parameters at about 12 cycles each, the cost stays under 15 percent.
- **ARAM (64 KiB, shared).** Program 0.5 to 1 KiB; directory 4 bytes per unit; formant-wave units 36 bytes each (64 samples at 8 kHz) or 72 bytes (128 samples at 16 kHz, for F0_ref = 125 Hz). A 45-phone English inventory with two allophone variants, plus stop bursts, comes to about 90 x 36 + 20 x 150 = 6.2 KiB in the generous case and 2 to 4 KiB in the lean case. Add the echo buffer (4 bytes) and an event queue of 16 x 6 = 96 bytes. That leaves room for a music driver and its samples, unlike recorded diphones (33,760 bytes by the repo's illustrative count [repo]).
- **Stream.** Phone events of about 6 bytes (unit, duration, F0 start and end, amplitude, flags) at about 12 phones per second come to about 72 bytes per second. Even per-millisecond register streaming would be 8 to 13 KB per second [proto counts]. The port handshake rate must be measured in this repo before any claim. Both figures are far below the polled port limit on any reasonable loop, but that limit is unmeasured.
- **65816.** The repo's best reported int8 MAC cost is 179.2 master clocks [repo math.md], about 21.48 MHz / 179.2 = 1.2 x 10^5 MACs per second. At 12 phones per second, a per-phone model gets about 10^4 MACs per phone if it has the whole CPU. Realistically it gets a few percent of the CPU while the transformer runs.

---

## 4. Literature survey and what transfers

### 4.1 Formant synthesis

- **Klatt (1980)**, the cascade/parallel formant synthesizer: second-order digital resonators in cascade for voiced sounds and in parallel for frication, with about 39 control parameters updated every 5 ms. *Transfers:* the resonator math the host tools use to render units and targets. Its parameter set is a vocabulary for phone targets, and its 5 ms frame is a reasonable SPC700 tick. *Does not transfer:* per-sample resonators on the SPC700. A 2-pole resonator at 8 kHz needs 2 multiplies per sample per formant. The SPC700's `MUL YA` (8x8, 9 cycles) leaves under 128 cycles per sample in total, and the result would still need packing into BRR.
- **Klatt and Klatt (1990)** on voice quality: source parameters (open quotient, spectral tilt, aspiration) shape perceived voice. *Transfers:* the one-period waves can bake in a chosen source. Choose an original, non-imitative voice quality.
- **KlattGrid (Weenink 2009, Praat).** Klatt as time-tiers of parameter points, which is a clean intermediate format. *Transfers:* the 65816 should emit time-tier events, not frames, and the SPC700 should interpolate. Praat is GPL, so use it to inspect and verify, not as code.
- **Holmes, Mattingly and Shearme (1964).** Synthesis by rule using phone target values, transition durations and boundary weights. *Transfers:* the interpolation scheme for the SPC700 driver: target plus transition, with consonant loci.
- **Klatt (1987)** reviews English TTS history: rules, MITalk and DECtalk. **Allen, Hunnicutt and Klatt (1987)** describe MITalk. **Hallahan (1995)** describes DECtalk software: a Klatt-style synthesizer behind a large rule-based front end of about 160,000 lines of C. *Transfers:* a front end needs text normalization, a lexicon, letter-to-sound rules, stress and phrasing, in that order. The DECtalk scale also shows why this project must narrow the domain to the model's own vocabulary.

### 4.2 LPC speech chips and allophone chips

- **Atal and Hanauer (1971); Markel and Gray (1976).** Linear prediction drives an all-pole filter from a pulse or noise excitation. A 10th-order filter at 8 kHz with 40 to 50 frames per second is standard.
- **TI TMS5100/5200/5220 (Speak and Spell, TI-99/4A speech module).** LPC-10 lattice filters with quantized reflection coefficients at 8 kHz and about 1,200 bit/s encoded frames. The best open technical description is the MAME `tms5220.cpp` source. The Talkie library shows the same frame format replayed in software. *Transfers:* (a) frame-coded speech at about 150 bytes per second is the right order of magnitude for ROM-stored fixed phrases; (b) reflection-coefficient quantization tables are a model for small integer parameter codebooks. *Does not transfer:* the S-DSP has no lattice filter. The echo unit is too coarse at 32 kHz (section 3.2). A software LPC filter on the SPC700 at 8 kHz with order 10 needs 10 multiply-accumulates per sample, about 80,000 per second, at several SPC700 cycles each. That exceeds 1.024 MHz once BRR packing is included [derived]. An order-4 to order-6 software filter writing BRR into a ring buffer is a stretch experiment, not a plan.
- **General Instrument SP0256-AL2 (Intellivoice, Odyssey2 voice module and others).** 64 allophones stored as LPC frames, concatenated by a host program. MAME's `sp0256.cpp` documents it. *Transfers:* an allophone inventory of 59 sounds plus 5 pauses was enough for recognizable English in the 1980s. This supports a phone-level inventory (option A) rather than diphones as the first step.
- **Votrax SC-01.** A phoneme-addressed analog formant synthesizer: 64 phonemes and 4 inflection levels. Its internals were reconstructed from the die in MAME `votrax.cpp`. *Transfers:* phone-code input with a few pitch levels is enough for a game "robot radio" register. Its known weak intelligibility is a warning about coarticulation-free concatenation (see 6.1).

### 4.3 Software synthesizers on 8-bit computers

- **SAM, Software Automatic Mouth (Don't Ask Software, 1982).** Software synthesis on the 6502. The reverse-engineered port (s-macke/SAM) shows the method. Phoneme tables give three formant frequencies and amplitudes. The renderer sums three table-lookup sinusoids per sample and restarts them every glottal period, which yields pitch-synchronous formant bursts. *Transfers:* the principle that formant frequency and F0 can be decoupled by restarting formant oscillators each period. On the S-DSP the equivalent is the one-period wave (option A) or FM carriers (option E). *Rights:* the port states it is reverse-engineered without a license. Use it as a description of technique only, and never copy its tables or code (AGENTS.md, #49).

### 4.4 Concatenative and waveform methods

- **Diphones, Festival (Black, Taylor and Caley).** A diphone runs from the middle of one phone to the middle of the next, so transitions are recorded and not modelled. **MBROLA (Dutoit et al. 1996).** A diphone database resynthesized for smooth pitch modification, with a common phone-plus-prosody input format. Code is AGPL-3.0; voices carry separate, often non-commercial, licenses. *Transfers:* the input format (phone, duration, F0 points) is a good contract between the 65816 and the SPC700. *Does not transfer:* about 1,600 English diphones do not fit in ARAM. At 40 ms and 8 kHz each, they total about 290 KB [derived]. Streaming from ROM via the ports is possible in principle but unmeasured here.
- **Unit selection (Hunt and Black 1996).** Choose units from a large database by target and join costs. Not in ARAM. Its cost formulation could still choose the few hundred transitions most worth storing if a recorded track is pursued (the repo already suggests "spend extra ROM on joins that listeners actually confuse").
- **PSOLA (Moulines and Charpentier 1990).** Pitch-synchronous overlap-add changes F0 and duration without moving formants much. *Transfers:* the one-period wave is the degenerate case, one stored period per target replayed at a new rate. PSOLA's lesson is to store periods at the reference pitch and keep the pitch range modest. On the S-DSP, true PSOLA (re-spacing grains without resampling) is not available. Resampling shifts formants by the pitch ratio. A ratio within +/-15 percent is plausible (H7). Two reference F0 sets (low and high) double ARAM for a wider range.
- **Sinusoidal modelling (McAulay and Quatieri 1986).** Speech as a sum of sinusoids with tracked frequency, amplitude and phase. **Sine-wave speech (Remez et al. 1981).** Three time-varying sinusoids following the formant centres. Listeners told it is speech can transcribe it, though it sounds unnatural. *Transfers:* option C maps directly onto the hardware. Three looped sine BRRs (a 32-sample sine is 18 bytes) with formant frequency in the pitch register and amplitude in GAIN. It is the cheapest possible design: 4 voices and 35 bytes of BRR plus directory [proto]. Its unnatural timbre suits a radio or robot character, but it carries no F0, so there is no intonation.
- **FOF (Rodet 1984)** and **FM formants (Chowning 1973; later work on the singing voice).** Formant wave functions or FM carriers at the harmonic nearest each formant, modulated at F0. *Transfers:* PMON is linear FM whose deviation scales with carrier pitch, which is what FM formant synthesis needs. It costs two voices per formant, because each carrier needs its own preceding modulator. That is 6 voices for 3 formants. It is an interesting music-voice crossover and not the primary path.

### 4.5 Historical game speech (technique only)

Consoles and computers of the 8 and 16 bit era used four techniques. (1) Short recorded PCM clips: SNES BRR one-shots, and Mega Drive sample playback through the FM chip's DAC channel. (2) Add-on LPC or allophone chips: Intellivoice and the Odyssey2 voice module used the SP0256; the TI-99/4A speech module used the TMS5200. (3) Software formant synthesis: SAM on the C64 and Atari 8-bit. (4) Stylized "babble" from a few syllable samples instead of words. *Transfers:* recorded clips set the quality ceiling and the ARAM cost the repo has already measured. Allophone chips set the floor for "readable" English from about 60 units. No surveyed console technique generated free text on the stock sound hardware of a 16-bit console. That gap is this project's niche. I did not find a sourced survey of SNES titles' speech methods, and the report makes no claim about specific commercial games.

---

## 5. Front end: text to phones to prosody

### 5.1 English grapheme to phoneme

- **Rule systems.** The NRL rules (Elovitz et al. 1976) are about 400 context-sensitive letter-to-sound rules and, per the original evaluation, get roughly 90 percent of phonemes right on running text, with word accuracy much lower. eSpeak NG uses per-language rule files plus an exceptions dictionary. It is GPL-3.0, so its rule files cannot enter the Apache-2.0 ROM or its generated tables. NETtalk (Sejnowski and Rosenberg 1987) showed that a small network learns letter-to-sound from aligned data.
- **Learned compact models.** Black, Lenzo and Pagel (1998) built letter-to-sound decision trees from aligned dictionaries: one CART per letter over a +/-3 letter window. These are small, integer-friendly and directly executable on the 65816 as byte-coded trees. Joint-sequence models (Bisani and Ney 2008; Phonetisaurus, Novak et al. 2016) and seq2seq models (Yao and Zweig 2015) are more accurate on held-out words but too large for the 65816 at their published sizes.
- **Dictionary.** CMUdict (about 134k entries, ARPAbet with stress) carries a BSD-style license. Its terms permit redistribution in source or binary form with the copyright notice and disclaimer retained [cited, LICENSE fetched]. A derived lexicon subset in ROM is a binary redistribution, so the notice must ship with the release and go in the #49 manifest.
- **Recommended design [proposal].** (1) Normalize text on the 65816: numbers, abbreviations and punctuation to phrase breaks. Stories260K mostly emits plain words. (2) Look up a frequency-ranked lexicon built from the model's own output distribution, generated on the host from many seeds and joined with CMUdict. Store it as a compact trie or a hashed table with 4-bit phone codes and stress marks. (3) Fall back to letter-to-sound trees for out-of-vocabulary words. (4) Record which path produced each word, as the repo doc already requires. Measure coverage on held-out model outputs before sizing anything (H5).
- **Stress.** Lexical stress comes from CMUdict for in-lexicon words. The fallback can predict stress per vowel with the same tree machinery (Black et al. 1998 handle stress as part of the phone label). Sentence accent: content words accented, function words not. This simple rule is standard in rule-based TTS (Klatt 1987).

### 5.2 Prosody: duration and F0

- **Duration.** Klatt's (1976, 1979) multiplicative rules use inherent duration times context factors (phrase-final lengthening, stress, voicing of the following consonant), with a minimum duration. Riley (1992) used CART for durations. Van Santen (1994) used sums of products. The repo's Japanese 128-byte table is a context-backed median table, the simplest learned form. *Recommendation:* an integer regression tree with at most 64 leaves over (phone class, stress, next-phone voicing, position in word and phrase, phrase-final). Store it as byte code; it runs once per phone. Train it on CMU ARCTIC (permissive license, 1,132 phonetically balanced utterances per speaker [cited]) and test it on a second ARCTIC speaker to measure transfer.
- **F0.** A declination line plus accent bumps on stressed content syllables (the hat pattern), with a terminal fall or rise. The prototype uses 128 to 96 Hz declination and +14 Hz Gaussian accents. Fujisaki and Hirose (1984) give the superposition model for Japanese: phrase plus accent commands, which suits 2 to 4 events per phrase on the 65816.

### 5.3 Japanese

- Kana to phone is nearly deterministic once text is in kana. The repo's Japanese routes are authored, so kana is available. Kanji reading needs a morphological dictionary (OpenJTalk with MeCab and UniDic or NAIST-jdic; check each license separately). That is out of scope for the cartridge, so keep authored kana.
- **Mora timing.** Port, Dalby and O'Dell (1987) found evidence for mora-based timing compensation in Japanese. Long vowels, the moraic nasal N and geminate Q each take a mora slot. The existing 64 Hz tick table should extend to those three classes, with Q realized as a timed closure.
- **Vowel devoicing.** High vowels between voiceless consonants are often devoiced in Tokyo Japanese (for example "desu"). In option A this means switching to the noise voice with the vowel's formant locus.
- **Pitch accent.** Tokyo accent is a per-word H/L mora pattern with a downstep. The authored text can carry accent marks. Then 2 to 3 F0 levels per mora suffice.

---

## 6. Tiny neural and parametric approaches: fit or not

- **WaveNet, WaveRNN, LPCNet.** These generate per sample. LPCNet reports about 3 GFLOPS [cited]. At 1.2 x 10^5 MAC/s the 65816 is short by about 2.5 x 10^4 even if one MAC counts as one FLOP [derived]. The SPC700 is slower still. Rejected.
- **FastSpeech and FastSpeech 2 style.** Non-autoregressive phone-to-frame models with explicit duration, pitch and energy predictors. *Transfers:* the factorization (a duration predictor, then a pitch and energy predictor, then a decoder), not the network. On the cartridge the "decoder" is the S-DSP formant-wave inventory, and the predictors are integer trees or a tiny MLP per phone.
- **VITS and Piper.** End-to-end and far too big. Useful only as host-side teachers to generate training targets (durations and F0), and only with a voice and license recorded per #49.
- **DDSP (Engel et al. 2020).** Differentiable DSP: train networks to drive a known synthesizer. *Transfers strongly.* Write a differentiable host model of the S-DSP-constrained synthesizer: one-period waves, pitch ratio, crossfade, noise and the static FIR. Fit the phone-target table (formants, source shape, amplitudes) to recordings of an original consenting voice by gradient descent. Quantize, then verify in both emulators. The prototype's DSP model (section 9) is the forward pass.
- **A tiny model on the 65816 that streams parameters [proposal].** Per phone: inputs are about 16 features (phone ID embedding, neighbours, stress, position). Outputs are duration, F0 start and end, an amplitude scale and a variant index. A 16-32-6 int8 MLP is 704 MACs per phone, about 6 ms of 65816 time at the best reported rate, and about 0.7 percent of CPU at 12 phones per second [derived]. It must be compared against the integer tree at equal bytes (H4).

---

## 7. Hypotheses and pre-registered experiments

General rules for all listener studies:
- Native listeners of the target language, naive to synthetic speech, aged 18 or over, with no reported hearing loss. Use informed consent. Collect no personal data beyond age band and language background.
- Playback through one documented closed-back headphone model at a fixed, calibrated level (65 dB SPL for speech-shaped noise at the same RMS, measured with a meter whose model is recorded).
- Stimuli are captured from the exact ROM in both emulators. The headline condition is Snes9x capture; Mesen-S is a robustness check. Record ROM SHA256, core revision and WAV SHA256 for every stimulus.
- Randomize presentation order. Counterbalance with a Latin square. Each listener hears each sentence once, never under two systems (synthetic-speech learning effects are large: Greenspan et al. 1988; Pisoni et al. 1985).
- The author of the system does not run or score sessions. Score blind with a script against the reveal file, as the repo's audition kit already does.
- Analyse binary outcomes with a mixed-effects logistic regression (random intercepts for listener and item) and ratings with a linear mixed model. Choose and archive the analysis script before data collection.
- Power: compare two proportions near 0.75 vs 0.85 (10 points) with alpha 0.05 two-sided and power 0.8. That needs about 250 independent trials per condition: (1.96 + 0.84)^2 x (0.1875 + 0.1275) / 0.01 = 247 [derived]. Inflate by a design effect of about 2 for listener and item clustering, giving about 500 trials per condition. With 24 listeners x 25 items per condition = 600 trials, this is met. For paired ratings with SD 15 and a 10-point difference: n = ((1.96 + 0.84) x 15 / 10)^2 = 17.6, so 20 listeners [derived]. Run a pilot with 6 listeners to check variances, then recompute; the pilot data are not pooled.

### H1. Formant-wave synthesis is intelligible enough to be speech
- **Claim.** Option A reaches MRT accuracy of at least 75 percent and is non-inferior to the unconstrained float reference driven by the same parameters, with a margin of 10 points.
- **Metric.** Modified Rhyme Test (House et al. 1965): 50 six-alternative items per form, scored separately for initial and final consonants.
- **Baselines.** (a) The float cascade reference (the upper bound from the same parameters). (b) An original recorded human reading of the same words (ceiling). (c) The current 5-unit workshop cannot say MRT words, so it is not a baseline.
- **Listeners.** 24, two MRT forms per system, Latin square.
- **Thresholds (fixed now).** A >= 75 percent overall. The lower 95 percent bound of (A - reference) must be above -10 points.
- **Budget.** <= 4 KiB ARAM for units plus directory, <= 3 voices, <= 15 percent SPC700 time, 65816 front end <= 2 ms per phone.
- **Falsified if** A < 75 percent or non-inferiority fails. The fallback is then a recorded allophone inventory at equal ARAM (H3).

### H2. The echo unit is a fricative shaper, not a vocal tract
- **Claim, part 1 (objective, emulator).** With EDL = 0, the captured output of an echo-filtered impulse or noise in Snes9x and Mesen-S matches the host model in section 3.2 within 1 dB from 100 Hz to 12 kHz, for 5 coefficient sets including a feedback set.
- **Claim, part 2 (objective).** No stable int8 set reaches below 6 dB RMS envelope error on any of the 12 vowel and sonorant targets. The prototype predicts 6.9 to 12.3 dB.
- **Claim, part 3 (perceptual).** On the DRT sibilation and compactness dimensions (Voiers 1977), noise shaped by dry plus echo FIR beats raw LFSR noise by at least 10 points.
- **Listeners.** 20, 96 DRT pairs restricted to fricative contrasts.
- **Falsified if** part 1 fails (the emulators disagree with the model or with each other), or any vowel fits below 6 dB (then revisit the echo filter for vowels), or part 3's gain is below 10 points (then use pre-filtered BRR noise loops as the repo does now).
- **Budget.** 4 bytes ARAM; 9 writes per coefficient change.

### H3. Parametric units beat recorded units per byte
- **Claim.** At an equal ARAM budget of 4 KiB, option A gives higher SUS word accuracy than recorded BRR allophones cut from an original consenting speaker (one stored token per phone, 8 kHz, about 60 ms each), by at least 10 points.
- **Metric.** Semantically Unpredictable Sentences (Benoit et al. 1996): 20 sentences per system per listener, typed transcription, word accuracy.
- **Listeners.** 24.
- **Falsified if** the difference is below 10 points or favours recordings. Then a recorded-unit track with a learned prosody overlay becomes the main line.
- **Note.** Recorded allophones at 60 ms x 8 kHz cost about 270 bytes each, so 4 KiB holds about 15 of them. That alone is a strong argument for A, but it must be tested, not assumed.

### H4. Learned prosody helps perceptually, not only in milliseconds
- **Claim.** An integer duration tree (<= 64 leaves, <= 512 bytes) trained on ARCTIC speaker A cuts held-out duration MAE on speaker B by at least 10 percent compared with Klatt-style rules re-implemented from the published description. Second, SUS word accuracy with tree durations is non-inferior to the rules (margin 3 points) while naturalness ratings improve by at least 8 points on a 0 to 100 MUSHRA-style scale (ITU-R BS.1534 procedure, hidden reference plus low anchor).
- **Listeners.** 20 for ratings, 24 for SUS.
- **Falsified if** the MAE gain is below 10 percent, or SUS falls by more than 3 points, or the ratings gain is below 8 points. Then keep rules, which are smaller and need no training rights.
- **Budget.** Tree <= 512 bytes ROM; <= 1 ms of 65816 time per phone.

### H5. A model-specific lexicon covers the cartridge's own speech
- **Claim.** A lexicon of the N most frequent word types in 10^6 host-generated stories260K tokens (seeds disjoint from evaluation) plus letter-to-sound trees reaches word pronunciation accuracy of at least 97 percent, token-weighted, on held-out generated text. Lexicon plus trees must fit in <= 16 KiB of ROM. The comparison is the NRL rules re-implemented from the 1976 paper on the same text.
- **Metric.** Exact phone-string match against CMUdict for in-dictionary words. Two independent annotators label out-of-dictionary words, with agreement reported.
- **Falsified if** accuracy is below 97 percent within 16 KiB. Report the coverage-versus-bytes curve either way.
- **No listeners needed.** This is a pure text experiment and the cheapest decisive test in the report.

### H6. Speech runs during inference without changing tokens
- **Claim.** With the option A driver and a 16-event queue, a live Cape Orion replay produces token IDs and T1/T2 receipts identical with voice on and off. Across 100 scripted replays in each emulator there are 0 queue underflows inside a word. Added 65816 time is <= 3 percent per token.
- **Metric.** Token CRC, underflow counter, H/V-latch cycle accounting, and audio-correlated video frames for display skew (the repo's wave 3 acceptance).
- **Falsified if** any token differs (a correctness bug), or underflows exceed 0, or cost exceeds 3 percent.

### H7. Pitch-coupled formant shift is tolerable within +/-15 percent
- **Claim.** Vowel identification for 10 vowels in hVd frames is no more than 5 points lower when the single 125 Hz reference wave plays at F0 = 106 to 144 Hz than when waves are re-rendered at each F0. At +/-30 percent the loss is at least 10 points.
- **Listeners.** 20; 10 vowels x 5 F0 values x 2 conditions x 3 repetitions.
- **Falsified if** the +/-15 percent loss exceeds 5 points. Then store two F0 reference sets, which doubles unit ARAM. If the +/-30 percent loss is below 10 points, the F0 range can widen for free.
- **Preliminary [proto].** Replacing the F0 contour (about 96 to 142 Hz) with a flat 125 Hz left option A's LSD unchanged (7.99 vs 7.98 dB). Pitch-coupled shift is therefore not the dominant objective error. Perception may differ.

### H8 (optional). Japanese mora synthesis from authored kana
- **Claim.** Option A with the repo's duration table, extended to long vowels, N and Q, plus authored accent (2 F0 levels and a downstep), reaches at least 85 percent word identification for 40 minimal-pair-rich words. The pairs include accent pairs such as hashi with HL versus LH accent, and length pairs.
- **Listeners.** 20 native Japanese listeners.
- **Falsified if** below 85 percent, or if the accent-pair accuracy does not exceed chance (50 percent) at p < 0.05.

---

## 8. Recommended synthesis architecture

### 8.1 Primary: formant-wave voice (option A)

```
65816 (cartridge)                                SPC700 + S-DSP (audio RAM)
-----------------                                --------------------------
decoded text -> normalize -> lexicon / LTS tree  event queue (16 x 6 bytes)
  -> stress, phrase breaks                         unit, ticks, F0 start/end, amp, flags
  -> prosody tree (dur, F0 pts, variant)         1 ms timer tick:
  -> phone events -------- ports $2140-3 ----->    interpolate F0, amplitude
  <- acknowledged event / mouth pose ----------    voices 0/1: formant-wave crossfade,
                                                     SRCN switch at loop, pitch = F0 ratio
                                                   voice 2: NON noise, rate per class,
                                                     GAIN for frication / bursts
                                                   echo EDL=0, EFB=0, static FIR: noise
                                                     high-pass (dry + echo sum)
                                                   stop bursts: short BRR one-shots
```

- **Units.** For each phone target, the host renders a cascade formant vowel (or nasal or liquid) at F0_ref = 125 Hz and keeps the steady-state period. It encodes 64 samples at 8 kHz into 36 bytes of filter-0 BRR with the loop flag, applying the repo's existing Gaussian-wrap guard. Diphthongs and glides use two or three targets. Alternatively, fit units by DDSP to an original consenting voice (section 6) for a more natural timbre.
- **Transitions.** Crossfade between two voices, as in the prototype. Or, cheaper in voices, use one voice with SRCN stepping through 2 to 3 precomputed intermediate waves per frequent transition, switching at period boundaries. Crossfade sums two spectra rather than moving formants; this is the main known objective weakness of the prototype.
- **Consonants.** Fricatives use the noise voice with a per-class noise rate. Use the static echo FIR, or for /sh/ versus /s/ versus /f/ two or three short pre-filtered BRR noise loops (the repo's current S approach). Stops use closure silence, then a burst one-shot (about 150 bytes), then aspiration noise for voiceless stops and formant transitions from the place locus. Nasals and liquids are formant waves with wider bandwidths.
- **Interface.** A 6-byte phone event matches the repo's planned "unit, duration, pitch target and mouth pose" event, plus a flags byte. The SPC700 publishes the started event for mouth sync, as Voice Workshop does now.
- **Budgets.** 3 voices, which leaves 5 for music. 2 to 6 KiB ARAM. About 5 to 15 percent of SPC700 time. The 65816 cost is front end plus prosody per phone.

### 8.2 Options

| Option | Voices | ARAM | Naturalness ceiling | Risk | Role |
|---|---:|---:|---|---|---|
| A formant-wave | 3 | 2 to 6 KiB | Klatt-like, robotic but clear | crossfade blur; pitch-coupled shift | primary |
| B recorded diphones or allophones + learned prosody | 1 to 2 | 15 to 35+ KiB, or ROM streaming | highest (a real voice) | ARAM; consent and rights; pitch distortion | quality track, fixed lines |
| C sine-wave speech | 4 | about 50 bytes | low, no F0 | intelligibility only with priming | stylized radio, fallback |
| D echo-unit LPC | 2 | about 100 bytes | low (envelope error 7 to 12 dB) | one global filter; stability | rejected for vowels; kept for fricatives |
| E FM formants via PMON | 6 to 7 | about 100 bytes | bright, vocal-like | voice count; harmonic stepping | music-voice experiments |
| F software LPC or formant on SPC700 into a BRR ring | 1 | about 1 KiB | Klatt-like | cycle budget; BRR packing latency | stretch research |

### 8.3 What not to build

- A per-sample neural vocoder on either CPU.
- eSpeak NG or MBROLA data in the ROM (license), or SAM tables (no license).
- Any voice that imitates a real person, character or commercial product. Units must be synthesized from original parameters, or recorded from a consenting performer with a written release covering redistribution in ROM.

---

## 9. Prototype (host Rust, scratch only)

### 9.1 What it is

The prototype, an unpublished scratch crate (`proto/src/main.rs`), is a single dependency-free Rust crate. It contains:

- A mono S-DSP subset model following the Snes9x/blargg integer arithmetic: filter-0 BRR decode, 4-tap Gaussian interpolation, the 14-bit pitch counter, PMON formula, direct GAIN, int8 volume, LFSR noise with the hardware rate table, and echo FIR and feedback with EDL = 0. A 1 ms driver tick (32 samples) applies register writes and counts the ones that change. Not modelled: ADSR, the 32-clock pipeline beyond a fixed 5-sample KON delay, stereo, counter offsets and the analog output stage.
- A floating-point cascade formant reference at 32 kHz (Rosenberg source, 5 resonators, high-passed noise through a resonator), plus options A, C and D driven by the same 1 ms parameter track for "loud noise" and "see you soon", with formant targets from textbook adult male values.
- A per-target fit of the echo filter (int8 taps and EFB, coordinate descent with 80 random restarts, impulse-response stability check).
- An LSD metric: 1024-point Hann STFT, 8-bin spectral smoothing, RMS gain matching, and frames within 35 dB of the loudest. Two bracketing controls are included.
- The Gaussian table is read at build time from the pinned Snes9x source, downloaded to `ref/SPC_DSP.cpp` beside the prototype. It is hardware-derived data from an LGPL file. It is fine for a scratch model but must not be copied into the repository. Repository work should validate against the libretro cores the CI already builds.

Reproduce:

```sh
cd proto   # the unpublished scratch crate
CARGO_TARGET_DIR=../target cargo run --release -- ../out           # F0 contour
FLAT_F0=1 CARGO_TARGET_DIR=../target cargo run --release -- ../out-flat
```

### 9.2 Results [proto]

2.115 s, 2,115 ticks:

| Render | LSD 150-3800 Hz (dB) | LSD 3800-8000 Hz (dB) | Voices | BRR + dir bytes | Writes per 1 ms tick |
|---|---:|---:|---:|---:|---:|
| Control: reference shifted 3 ms | 1.07 | 1.71 | - | - | - |
| Control: 125 Hz pulse train | 24.72 | 55.50 | - | - | - |
| A formant-wave | **7.98** | 21.18 | 3 | 493 | 1.90 |
| C sine-wave speech | 16.13 | 29.30 | 4 | 27 + 8 | 3.05 |
| D echo-unit filter | 15.32 | 34.54 | 2 | 81 + 8 | 0.82 |

With flat F0 = 125 Hz, A scores 7.99 / 22.39, C 16.01 / 30.04 and D 14.27 / 32.60.

Interpretation:
- A's high-band LSD is expected, since an 8 kHz BRR source has no voiced energy above 4 kHz.
- C's poor LSD does not mean poor intelligibility. Remez et al. show sine-wave speech can be transcribed. This is exactly why LSD cannot replace listeners (section 10, T1).
- D shows the echo-filter limit in the signal, not only in the fit table below.

### 9.3 Echo-unit fit per target [proto]

RMS dB envelope error over 64 log-spaced points from 150 to 6000 Hz, after removing the best gain:

| Target | Flat FIR | Fitted | Taps FIR0..FIR7 | EFB |
|---|---:|---:|---|---:|
| L | 23.1 | 9.0 | 77, 3, 58, 127, -3, 127, -16, 67 | 36 |
| AW1 (/a/) | 21.7 | 10.6 | 43, 127, -72, 45, -73, -112, -66, -128 | -58 |
| AW2 | 24.3 | 11.0 | 34, 25, 64, 29, 103, 47, 12, 60 | 37 |
| N | 21.7 | 6.9 | 82, 15, 62, 127, 63, 43, 63, 28 | 33 |
| OY1 | 24.7 | 11.6 | -91, 41, -59, -1, 127, -6, 72, 102 | 79 |
| OY2 | 18.5 | 8.5 | 89, 12, 46, 127, 77, 23, 63, 43 | 27 |
| IY | 18.0 | 9.2 | 77, -42, 54, 87, -22, -10, 70, -45 | 85 |
| Y | 18.4 | 8.6 | 74, 51, 35, 127, 105, 58, 30, 79 | 29 |
| UW | 26.9 | 12.3 | -56, -33, -51, -75, -94, -87, 15, -99 | -33 |
| Dcl | 20.3 | 7.9 | -32, -29, -64, -48, -97, -57, -21, -55 | -38 |
| Fricative (high-pass + 5.5 kHz) | 8.5 | **0.1** | 8, 35, -128, -7, 71, -53, 126, -64 | -31 |

### 9.4 Output WAVs (32 kHz mono s16)

| File | SHA256 |
|---|---|
| `out/ref.wav` (prototype output, not published) | 359f3a2e16ce3e71c588b6b1453bb474c825f014cee4db4547969ea312339ffa |
| `out/a_wave.wav` (prototype output, not published) | 328bed4ee6529c79aa231efe38f626e1aee0e064ad8c4a887939c0b8d9780743 |
| `out/c_sine.wav` (prototype output, not published) | c9fcb98452a76b93e4697413633a85f7c4b6d6790e92827b1aed6be8c28222b8 |
| `out/d_echo.wav` (prototype output, not published) | 1ed51ef24bcf33f9858484608ecbe6c97ec5c2f26d212d7a78cc6324bd6819e6 |

Flat-F0 renders were written to `out-flat/` beside the prototype. None clipped. D peaks at 32,512 and needs lower gain before any emulator run. Nobody has listened to these files in a controlled way. They are engineering artifacts, not evidence of intelligibility.

---

## 10. Threats to validity

- **T1, self-referential objective metric.** LSD is computed against a float synthesizer driven by the same targets. It measures fidelity to intended formants, not intelligibility or naturalness, and it penalizes sine-wave speech that listeners can understand. STOI (Taal et al. 2011) needs a natural clean reference and PESQ (P.862) is for telephony codecs. Neither is valid for synthetic speech against a natural recording of different timing. Use objective scores only for regressions. An ASR word error rate (Whisper, run locally) is a useful proxy but is biased toward natural speech.
- **T2, simulator vs emulator vs console.** The prototype is a partial model: mono, no pipeline, simplified KON, no counter offsets. Snes9x and Mesen-S differ already: the repo observed a Gaussian-wrap pop in one core and not the other. Physical consoles add an analog output stage that varies by revision and changes the high band. Gate every claim on both cores, and gate hardware claims on a recorded setup (AGENTS.md).
- **T3, listener learning and order.** Intelligibility of synthetic speech rises with exposure (Greenspan et al. 1988). Mitigate with between-item counterbalancing, naive listeners and first-exposure analyses.
- **T4, closed-set ceilings.** MRT and DRT are closed-set and can hit ceilings, and they test consonants in isolation. Pair them with open-set SUS and sentences; the Harvard/IEEE sentences carry high context and inflate accuracy.
- **T5, MOS pitfalls.** Absolute MOS scales drift by session, listener pool and anchors. Kirkland et al. (2023) document inconsistent MOS practice in TTS. Prefer MUSHRA-style comparison with a hidden reference and a low anchor, report the full distributions, and never compare MOS across studies.
- **T6, author bias.** The repo forbids self-certification. Stimulus selection, scoring and analysis must be scripted and run by someone other than the system author.
- **T7, resource interaction.** The echo unit and noise generator are global. Speech that claims them silences music reverb or noise drums. The measurements must include the music driver resident, or the ARAM and voice budgets are optimistic.
- **T8, phrase and vocabulary selection.** Two hand-picked phrases prove nothing about free text. H5 and H1 to H3 use model-generated and standard test material chosen before results.
- **T9, data leakage.** Prosody trees trained on ARCTIC must be tested on a different speaker and on text disjoint by sentence. Lexicon coverage must be measured on generation seeds disjoint from those used to build it.
- **T10, rights.** JSUT audio is limited to research and non-commercial or personal use [cited]. It can inform host experiments, not cartridge assets. LibriSpeech (CC BY 4.0) and ARCTIC (permissive, with notice) are usable with attribution. CMUdict needs its notice. Every derived table needs a #49 manifest row.
- **T11, Gaussian table provenance.** The prototype uses a table from an LGPL source. A repository version must take behaviour from the emulators under test or from an independently documented derivation.

---

## 11. Ranked roadmap

Ranked by information gained per cost; each step has a stop rule.

1. **H5, lexicon coverage (host only, no audio).** Generate model text, build the coverage-versus-bytes curve and train letter-to-sound trees. One to two days. It decides the size of the whole front end. Stop rule: if 97 percent needs more than 16 KiB, narrow to a word list plus spelling fallback.
2. **H2 part 1, emulator truth for the primitives.** A diagnostic ROM tests echo with EDL = 0 and a known FIR/EFB, SRCN switching at loop points, noise rates, and PMON depth. Capture in Snes9x and Mesen-S and compare with the host model. Cheap and decisive for every DSP option.
3. **Option A English inventory and driver.** About 40 to 45 phone targets as one-period waves, an event queue, a two-voice crossfade, noise plus static FIR, and burst one-shots. Replay "loud noise" and the audition set in both cores, with captured-PCM regression against the host model. Extend Voice Workshop from 5 units to the full inventory.
4. **Listener protocol and pilot.** Pre-register H1, H3 and H7. Run a 6-listener pilot for variance, then the full 24. This is the first real intelligibility evidence.
5. **Prosody.** Rules first, then the ARCTIC duration tree and F0 hat pattern (H4). Measure transfer to a second speaker.
6. **Live radio (H6).** Run speech during inference with an identical token check, underflow counters and display skew.
7. **Quality track (option B, optional).** Record an original consenting performer with a written release. Use DDSP-style fitting of formant-wave units to that voice, then a small recorded-allophone set for comparison at equal ARAM.
8. **Japanese (H8).** Kana mora synthesis with long vowels, N, Q, devoicing and authored accent.

---

## 12. Bibliography

Links were checked on 2026-12-11 with an automated client. Publisher DOIs that returned 403 to the client (AIP/JASA, Science, APA, SAGE, AES) were confirmed to exist through the doi.org handle API and open in a browser.

Synthesis and signal models
- Klatt, D. H. (1980). Software for a cascade/parallel formant synthesizer. JASA 67(3), 971-995. https://doi.org/10.1121/1.383940
- Klatt, D. H., and Klatt, L. C. (1990). Analysis, synthesis, and perception of voice quality variations among female and male talkers. JASA 87(2), 820-857. https://doi.org/10.1121/1.398894
- Klatt, D. H. (1987). Review of text-to-speech conversion for English. JASA 82(3), 737-793. https://doi.org/10.1121/1.395275
- Klatt, D. H. (1976). Linguistic uses of segmental duration in English. JASA 59(5), 1208-1221. https://doi.org/10.1121/1.380986
- Weenink, D. (2009). The KlattGrid speech synthesizer. Interspeech. https://www.isca-archive.org/interspeech_2009/weenink09_interspeech.html ; Praat manual: https://www.fon.hum.uva.nl/praat/manual/KlattGrid.html
- Holmes, J. N., Mattingly, I. G., and Shearme, J. N. (1964). Speech synthesis by rule. Language and Speech 7(3), 127-143. https://doi.org/10.1177/002383096400700301
- Atal, B. S., and Hanauer, S. L. (1971). Speech analysis and synthesis by linear prediction of the speech wave. JASA 50(2B), 637-655. https://doi.org/10.1121/1.1912679
- Moulines, E., and Charpentier, F. (1990). Pitch-synchronous waveform processing techniques for text-to-speech synthesis using diphones. Speech Communication 9(5-6), 453-467. https://doi.org/10.1016/0167-6393(90)90021-Z
- McAulay, R., and Quatieri, T. (1986). Speech analysis/synthesis based on a sinusoidal representation. IEEE TASSP 34(4), 744-754. https://doi.org/10.1109/TASSP.1986.1164910
- Remez, R. E., Rubin, P. E., Pisoni, D. B., and Carrell, T. D. (1981). Speech perception without traditional speech cues. Science 212, 947-950. https://doi.org/10.1126/science.7233191
- Rodet, X. (1984). Time-domain formant-wave-function synthesis. Computer Music Journal 8(3), 9-14. https://doi.org/10.2307/3679809
- Chowning, J. (1973). The synthesis of complex audio spectra by means of frequency modulation. JAES 21(7), 526-534. https://www.aes.org/e-lib/browse.cfm?elib=1954
- Hunt, A., and Black, A. (1996). Unit selection in a concatenative speech synthesis system using a large speech database. ICASSP. https://doi.org/10.1109/ICASSP.1996.541110
- Dutoit, T., et al. (1996). The MBROLA project. ICSLP. https://www.isca-archive.org/icslp_1996/dutoit96_icslp.html ; code (AGPL-3.0): https://github.com/numediart/MBROLA
- Festival manual (Black, Taylor, Caley). https://www.cstr.ed.ac.uk/projects/festival/manual/
- Hallahan, W. I. (1995). DECtalk software: text-to-speech technology and implementation. Digital Technical Journal 7(4), 5-19. https://www.zx.net.nz/mirror/digital/DTJ/www.hpl.hp.com/hpjournal/dtj/vol7num4/vol7num4art1.pdf

Speech chips and historical software (technique only)
- MAME TMS5220 implementation and notes. https://github.com/mamedev/mame/blob/master/src/devices/sound/tms5220.cpp
- MAME Votrax SC-01 implementation (die analysis). https://github.com/mamedev/mame/blob/master/src/devices/sound/votrax.cpp
- MAME SP0256 implementation. https://github.com/mamedev/mame/blob/master/src/devices/sound/sp0256.cpp
- Talkie (TMS5220-format LPC replay in software). https://github.com/going-digital/Talkie
- SAM reverse-engineered port (no license; description only). https://github.com/s-macke/SAM

Front end and prosody
- Elovitz, H., Johnson, R., McHugh, A., and Shore, J. (1976). Letter-to-sound rules for automatic translation of English text to phonetics. IEEE TASSP 24(6), 446-459. https://doi.org/10.1109/TASSP.1976.1162873
- Sejnowski, T., and Rosenberg, C. (1987). Parallel networks that learn to pronounce English text. Complex Systems 1, 145-168. https://www.complex-systems.com/abstracts/v01_i01_a10/
- Black, A., Lenzo, K., and Pagel, V. (1998). Issues in building general letter to sound rules. SSW3. https://www.isca-archive.org/ssw_1998/black98_ssw.html
- Bisani, M., and Ney, H. (2008). Joint-sequence models for grapheme-to-phoneme conversion. Speech Communication 50(5), 434-451. https://doi.org/10.1016/j.specom.2008.01.002 ; Sequitur: https://github.com/sequitur-g2p/sequitur-g2p
- Novak, J., Minematsu, N., and Hirose, K. (2016). Phonetisaurus. Natural Language Engineering 22(6). https://doi.org/10.1017/S1351324915000315
- Yao, K., and Zweig, G. (2015). Sequence-to-sequence neural net models for grapheme-to-phoneme conversion. https://arxiv.org/abs/1506.00196
- eSpeak NG (GPL-3.0). https://github.com/espeak-ng/espeak-ng
- CMUdict and license. https://github.com/cmusphinx/cmudict
- van Santen, J. (1994). Assignment of segmental duration in text-to-speech synthesis. Computer Speech and Language 8(2), 95-128. https://doi.org/10.1006/csla.1994.1005
- Fujisaki, H., and Hirose, K. (1984). Analysis of voice fundamental frequency contours for declarative sentences of Japanese. J. Acoust. Soc. Jpn (E) 5(4), 233-242. https://doi.org/10.1250/ast.5.233
- Port, R., Dalby, J., and O'Dell, M. (1987). Evidence for mora timing in Japanese. JASA 81(5), 1574-1585. https://doi.org/10.1121/1.394510
- Open JTalk. https://open-jtalk.sourceforge.net/ ; UniDic: https://unidic.ninjal.ac.jp/

Neural and parametric
- Valin, J.-M., and Skoglund, J. (2019). LPCNet. https://arxiv.org/abs/1810.11846
- Kalchbrenner, N., et al. (2018). Efficient neural audio synthesis (WaveRNN). https://arxiv.org/abs/1802.08435
- Ren, Y., et al. (2019). FastSpeech. https://arxiv.org/abs/1905.09263 ; FastSpeech 2 (2020): https://arxiv.org/abs/2006.04558
- Kim, J., Kong, J., and Son, J. (2021). VITS. https://arxiv.org/abs/2106.06103 ; Piper: https://github.com/rhasspy/piper
- Engel, J., et al. (2020). DDSP: Differentiable digital signal processing. https://arxiv.org/abs/2001.04643

Evaluation
- House, A., Williams, C., Hecker, M., and Kryter, K. (1965). Articulation-testing methods: consonantal differentiation with a closed-response set (MRT). JASA 37(1), 158-166. https://doi.org/10.1121/1.1909295
- Voiers, W. D. (1977). Diagnostic evaluation of speech intelligibility. In M. Hawley (ed.), Speech Intelligibility and Speaker Recognition. Dowden, Hutchinson and Ross. (Book chapter; no stable link.)
- IEEE (1969). IEEE recommended practice for speech quality measurements (Harvard sentences). https://doi.org/10.1109/TAU.1969.1162058
- Benoit, C., Grice, M., and Hazan, V. (1996). The SUS test. Speech Communication 18(4), 381-392. https://doi.org/10.1016/0167-6393(96)00026-X
- Logan, J., Greene, B., and Pisoni, D. (1989). Segmental intelligibility of synthetic speech produced by rule. JASA 86(2), 566-581. https://doi.org/10.1121/1.398236
- Pisoni, D., Nusbaum, H., and Greene, B. (1985). Perception of synthetic speech generated by rule. Proc. IEEE 73(11), 1665-1676. https://doi.org/10.1109/PROC.1985.13346
- Greenspan, S., Nusbaum, H., and Pisoni, D. (1988). Perceptual learning of synthetic speech produced by rule. JEP:LMC 14(3), 421-433. https://doi.org/10.1037/0278-7393.14.3.421
- ITU-T P.800 (1996), MOS methods. https://www.itu.int/rec/T-REC-P.800-199608-I
- ITU-R BS.1534 (MUSHRA). https://www.itu.int/rec/R-REC-BS.1534
- ITU-T P.862 (PESQ). https://www.itu.int/rec/T-REC-P.862
- Taal, C., et al. (2011). An algorithm for intelligibility prediction of time-frequency weighted noisy speech (STOI). IEEE TASLP 19(7). https://doi.org/10.1109/TASL.2011.2114881
- Kirkland, A., et al. (2023). Stuck in the MOS pit: a critical analysis of MOS test methodology in TTS evaluation. SSW12. https://www.isca-archive.org/ssw_2023/kirkland23_ssw.html
- King, S. (2014). Measuring a decade of progress in text-to-speech. Loquens 1(1). https://doi.org/10.3989/loquens.2014.006
- Radford, A., et al. (2022). Whisper. https://arxiv.org/abs/2212.04356 ; code: https://github.com/openai/whisper

Data and rights
- Panayotov, V., et al. (2015). LibriSpeech. ICASSP. https://doi.org/10.1109/ICASSP.2015.7178964 ; CC BY 4.0: https://www.openslr.org/12
- Kominek, J., and Black, A. (2004). The CMU Arctic speech databases. SSW5. https://www.isca-archive.org/ssw_2004/kominek04_ssw.html ; data and permissive license: http://festvox.org/cmu_arctic/
- Sonobe, R., Takamichi, S., and Saruwatari, H. (2017). JSUT corpus. https://arxiv.org/abs/1711.00354 ; terms (text CC BY-SA 4.0; audio research and non-commercial or personal use only, no redistribution): https://sites.google.com/site/shinnosuketakamichi/publication/jsut ; labels used by the repo: https://github.com/sarulab-speech/jsut-label
- LJ Speech (public domain). https://keithito.com/LJ-Speech-Dataset/
- VCTK (CC BY 4.0). https://datashare.ed.ac.uk/handle/10283/3443

SNES hardware
- fullsnes (nocash). https://problemkaputt.de/fullsnes.htm
- SNESdev: S-DSP registers https://snes.nesdev.org/wiki/S-DSP_registers ; BRR samples https://snes.nesdev.org/wiki/BRR_samples ; SPC-700 instruction set https://snes.nesdev.org/wiki/SPC-700_instruction_set
- Snes9x SPC_DSP at the CI-pinned revision. https://github.com/snes9xgit/snes9x/blob/921f9f7b83660eb44ad263022a57a4a029057c37/apu/bapu/dsp/SPC_DSP.cpp
