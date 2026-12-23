# `craft-fuzz` — Standalone `cargo-fuzz` Targets

Standalone fuzzing workspace (excluded from `cli/Cargo.toml` workspace members so `cargo test`
and `just gate` stay fast and require no nightly toolchain).

## Targets

- `plain_line` — `craft_store::plain::line`: no control, bidirectional or invisible character
  survives, whitespace is folded, the result is already a line, and plain ASCII words come through.
- `vlq_decode` — `craft_engine_map::vlq::{decode_vlq, decode_mappings}`: no panic or overflow on any
  text, and as many lines, segments and numbers as were written.
- `rubric_boundaries` — `craft_review::rubric_inline::{defang_fences, inlined_skills,
  strip_inlined_blocks}`: untrusted text yields no rubric, and only the trusted block is stripped.
- `pace_sequence` — `craft_kernel::pace::LaneState` over any sequence of steps, each held to the
  specification in `cli/proofs/src/specs/pace.rs`.

## Running

Requires `cargo-fuzz` and a nightly Rust toolchain (do not replace the pinned toolchain in
`cli/rust-toolchain.toml`):

```sh
cargo +nightly fuzz run --fuzz-dir cli/fuzz plain_line -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz vlq_decode -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz rubric_boundaries -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz pace_sequence -- -max_total_time=60
```
