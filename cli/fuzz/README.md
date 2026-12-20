# `craft-fuzz` — Standalone `cargo-fuzz` Targets

Standalone fuzzing workspace (excluded from `cli/Cargo.toml` workspace members so `cargo test`
and `just gate` stay fast and require no nightly toolchain).

## Targets

- `plain_line` — fuzzes `craft_store::plain::line` for panic freedom, control-character stripping,
  and idempotence (`line(&line(s)) == line(s)`).
- `vlq_decode` — fuzzes `craft_engine_map::vlq::{decode_vlq, decode_mappings}` for panic and
  overflow freedom on arbitrary UTF-8 inputs.
- `rubric_boundaries` — fuzzes `craft_review::rubric_inline::{defang_fences, inlined_skills, strip_inlined_blocks}`
  for untrusted boundary isolation and defang safety.
- `pace_sequence` — fuzzes `craft_kernel::pace::LaneState` over arbitrary operation sequences
  against all AIMD invariants.

## Running

Requires `cargo-fuzz` and a nightly Rust toolchain (do not replace the pinned toolchain in
`cli/rust-toolchain.toml`):

```sh
cargo +nightly fuzz run --fuzz-dir cli/fuzz plain_line -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz vlq_decode -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz rubric_boundaries -- -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz pace_sequence -- -max_total_time=60
```
