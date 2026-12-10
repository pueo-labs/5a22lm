# Tokens4SNES

An open-weight transformer (`stories260K`, int8, no training) running on a stock SNES cartridge in 100% 65816 assembly, verified token by token against a host integer reference. See [README.md](README.md) and [ROADMAP.md](ROADMAP.md). **Status: Wave 2 logical tables and Wave 3 kernels in progress.** Blank LoROM, Rust CLI, canonical-v1 tables, the integer-versus-float gate, and the first 65816 kernels are in the tree. A local projection probe runs layer-zero Wq and W2 from the pinned checkpoint. The first-position diagnostic executes all five layers and the classifier from BOS. The sequence diagnostic supports up to 256 positions with a persistent cartridge KV cache and optional host-encoded prompt IDs. A 512-logit sampler scan matches the integer reference, and its kept top-k list is at most 8. A short-row textbook rescale matches the integer reference and does not choose the packed-ROM multiply form. The cartridge tokenizer diagnostic matches the pinned 512-piece vocabulary. The keyboard integration diagnostic tokenizes controller-composed letters and feeds the IDs directly into all five layers. A VBlank DMA publishes the generated continuation. The player-paced editor supports D-pad movement, A to type, B to erase and Start to submit. A 256-position FastROM sequence has passed independent emulator verification. The authored English Midnight Signal control reaches both endings. The remaining game and agent work follows the roadmap.

## Layout and seams
- Product: `src/` and `examples/` (ca65 65816 assembly only) and `cfg/` (ld65 linker configs). `examples/` arrives with the kit.
- Tooling, never linked into the ROM: `tools/5a22lm-cli/` (Rust host CLI) and `tools/audit/auditor.s` (65816 auditor source). `test/emu/` arrives with the emulator job.
- Sources of truth: `README.md`, `ROADMAP.md`, `docs/math.md`, `docs/research.md`, `docs/verification.md`. Source, tests and linker configs outrank prose.
- All maintained host utility code and tests use Rust. The repository is 65816 on cart and Rust on host, with no Python or other in-repo host fallback. This does not change the 65816 cartridge rule.
- Start every component from its `ricohlm` counterpart, then use the SNES hardware as fully as possible ([docs/feature-parity.md](docs/feature-parity.md)).

<!-- agent-baseline v1. Shared across repositories. Edit the canonical copy, not this block. -->
## Working agreements

### Start tidy, stop tidy
Work here may come from several agent tools, and sessions can end partway through a task.
- **Check first.** Before new work, run `git fetch --prune`, then check `git worktree list`, local and remote branches, and open PRs. Finish, merge or park leftover work instead of starting a parallel attempt. Squash merges hide merged work from ancestry, so check PR state, not only `git branch --merged`.
- **Checkpoint and hand off.** Commit and push at meaningful checkpoints. Before stopping, leave a short handoff note in the PR or commit message saying what is done and what is next.
- **Keep the tree clean.** Fixtures, scratch scripts, logs and generated output go only in the designated test or temp locations or this repository's gitignored agent scratch directory. Remove scratch artifacts before finishing.
- **Leave no orphans.** Merge promptly, delete merged branches, and close finished PRs and issues. Remove a worktree or branch only once its work is merged or pushed, never with `--force`. Run `git worktree prune` for entries whose directories are gone.
- **Goal state.** One `main` with CI passing. Never leave `main` red or work stranded on a side branch.
- **Ask when unclear.** If it is unclear whether leftover work should be finished, kept or removed, stop and ask instead of guessing.

### Evidence over assertion
- Done means the repository's own checks pass on the exact revision and the evidence matches the claim: a test, a smoke run, a measurement. Say which commands ran and what they showed.
- The author of a change never certifies its own work. Tests you wrote or changed are judged by CI or an independent reviewer, not by your summary.
- Never weaken, skip or delete a check, test or lint rule to get green. Fix the root cause, or stop and report.

### Stay current
- Use the latest stable release of dependencies, toolchains, actions and base images. Pins and lockfiles exist for reproducibility and are bumped by automation; they are never a reason to stay on an old version.
- Never downgrade or pin back to make CI pass. A hold needs a reason, a linked upstream issue and an expiry date, and is tracked as debt.
- Fix security advisories by updating.

### Privacy, spend and CI
- Privacy first: no telemetry, analytics or phone-home code. Network calls only for the product's stated purpose.
- No paid service calls, cloud resources or new spend without the owner's explicit approval. Add a dependency only with a stated need.
- Private repositories run CI only on the self-hosted runners, with no hosted fallback. Public repositories never use self-hosted runners.
- Never cancel CI runs, and never set `cancel-in-progress: true`.

### Writing and attribution
- No AI or tool attribution anywhere: no `Co-authored-by` trailer naming a tool, model or bot, no "Generated with" lines, and no tool names as credit in commits, PRs, issues, release notes, comments or docs.
- No em dashes, en dashes or emoji in anything written to the repository or forge.
- Instruction files name no individuals. Say "the owner" or "the maintainer".
<!-- end agent-baseline v1 -->

## Verify
`cargo test --manifest-path tools/5a22lm-cli/Cargo.toml` and `cargo run --release --manifest-path tools/5a22lm-cli/Cargo.toml -- all`. `all` covers the auditor and its planted failures, the blank LoROM header and checksum, `mac-check`, `t0` (CRC-16, LFSR-16, argmax, softmax, SwiGLU, RoPE, RMSNorm, sampler, synthetic BPE, 512-logit scan, short-row rescale, one attention head), the lineage context check, the model-free tools rule, the model-free prefix rule, the model-free stress rule, the model-free agent rule, the same rule on the 65816, the scripted pad screen, and hygiene. The pad screen stores an H/V latch around the VRAM upload. The agent loop stores an H/V latch around the first round of the first scripted case. `all` does not publish either read as a time. `mac-check` is the parity half of the matrix bench. It is not an emulator wall clock. `convert` and `t3` are separate verbs. The pinned-checkpoint tests run when `models/stories260K.bin` and `models/tok512.bin` are present and return immediately when they are absent, so CI stays green without a weight file. CI separately builds Snes9x 1.63 and checks the exact title, seven model-free kernel images, live pad composition and the early-read control. Packed-model layer and token receipts require the local checkpoint. The author of a change does not certify it. CI does.

## Repository gates
- **Language rule:** the ROM is built only from ca65 65816 assembly in `src/` and converter-produced tables. No C, no cc65 runtime library, no third-party 65816 code, no copied routines. Tooling stays in `tools/` and `test/` and is never linked into the ROM.
- **Period hardware only:** plain LoROM or HiROM cartridges and their SRAM. No code may assume an MCU, FPGA compute engine or RAM size that no commercial board of that class had. SA-1 is an optional, separately labeled track.
- **No committed weights or images:** never commit `.bin`, `.pt`, `.gguf`, `.sfc`, `.smc` or `.rom` files, or any Nintendo or commercial firmware.
- **Parity before speed:** no speed number in docs, commits or PRs without its parity tier and status beside it. No real-hardware claim without the recorded setup.
- **Math changes:** any change to number formats, tables or kernels updates `docs/math.md` in the same PR, including bounds.
- **Look:** period SNES color. A field, an ink, and a highlight from the 15-bit palette, in the range of a 1991-1995 game. No neon, and no phosphor terminal.

## Deeper docs
- [README.md](README.md): pitch, language rule, how it runs.
- [ROADMAP.md](ROADMAP.md): waves and the parity ladder.
- [PRINCIPLES.md](PRINCIPLES.md): goals and non-goals.
- [docs/math.md](docs/math.md): formats, bounds, multiply cost, memory budgets, speed estimate, model sizing.
- [docs/research.md](docs/research.md) and [docs/prior-art.md](docs/prior-art.md): sourced platform facts and prior work.
- [docs/feature-parity.md](docs/feature-parity.md): every `ricohlm` feature and its SNES counterpart.
