# Reproducing the stock platform checks

Run these commands from the repository root. The host requires Rust and the
project's ca65 and ld65. The executable is under the CLI crate's target
directory. The [lineage verification guide](https://github.com/pueo-labs/ricohlm/blob/main/docs/verification.md)
is the starting point for the parity tiers.

```sh
cargo test --manifest-path tools/5a22lm-cli/Cargo.toml
cargo clippy --manifest-path tools/5a22lm-cli/Cargo.toml --all-targets -- -D warnings
cargo build --release --manifest-path tools/5a22lm-cli/Cargo.toml
cli=tools/5a22lm-cli/target/release/5a22lm-cli
"$cli" all
"$cli" rom-check build/blank.sfc
```

The public CI job runs the model-free cases, logs its Rust host triple,
assembler and linker hashes, and hashes the exact checked blank image.
A green job covers the synthetic inputs in that revision. Checkpoint tests
require local pinned files in `models/`. The full emulator checks also
require locally installed libretro cores.

| Question | Run after building | Evidence |
| --- | --- | --- |
| Does the integer host stay close to float? | `"$cli" t3` | T3 top-1 agreement, KL and saturation counts on the pinned checkpoint. |
| Do the packed data fit? | `"$cli" layout` | Logical range readback, bank addresses and image capacity. |
| Does the full tokenizer run on cartridge? | `"$cli" tokenize --text "Once upon a time" --emu` | Exact ID sequence from the independent cores that expose WRAM. Only the pinned tokenizer is needed. |
| Do the banked Wq and W2 rows match the integer forward pass? | `"$cli" projection --scaled --kernel chain --position 50 --emu` | Both stock mappings, every raw and scaled row, saturation count. Repeat at positions 0 and 255. Host supplies the two input activations. |
| Does the token ID produce the correct attention inputs? | `"$cli" projection --from-token --kernel chain --position 50 --emu` | All normalized bytes, query/key/value projections, rotated query and key, and the packed query and 68-byte KV record match Rust. W2 still uses a supplied activation. |
| Does BOS produce the checkpoint's first greedy choice? | `"$cli" first-token --emu` | Both stock mappings match the Rust model on 340 cache bytes, 512 signed logits and token 403. Model-free CI repeats the comparison on synthetic weights. |
| Can the agent rank its five actions with a compact classifier? | `"$cli" first-token --tools-only --emu` | At BOS both cores match the full Rust classifier on all five logits, the winning tool, the gap and the decision to accept or request phrase scoring. |
| Can all eight query heads use the resident KV block? | `"$cli" attention-replay --emu` | All 64 layer-zero mixed lanes at positions 1, 50 and 255. Rust supplies the packed checkpoint operands. |
| Does the cartridge continue a prompt from its own cache? | `"$cli" sequence --prompt "By the lamp, Tom" --count 16 --emu` | Compare each greedy prediction, each tool ranking and margin, every cache record and the final 512 logits in both mappings. Count includes prompt positions. |
| Does the controller sample belong to the current frame? | `"$cli" pad-live` | Sixteen consecutive port-one button masks under a visible display, checked against the exact frames sent. A second ROM reads one poll early and must fail. |
| Does the rendered screen or an arithmetic control regress? | `"$cli" emu` | Cold title and pad pixels, result windows, planted checks and labeled timing spans. A core with no exported WRAM contributes framebuffer evidence only. |

At position zero the token-driven path also matches the complete layer-zero residual. The five-layer diagnostic checks every layer's KV record and the classifier at BOS. The separate sequence diagnostic exercises multi-position attention and next-token feedback. The stock
hardware receipt also needs board and region, cartridge and memory setup,
image digest, input sequence and output IDs. See the [wave plan](../ROADMAP.md)
and [measured projection and attention bounds](math.md).
