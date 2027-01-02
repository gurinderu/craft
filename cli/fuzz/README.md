# `craft-fuzz` — Standalone `cargo-fuzz` Targets

Standalone fuzzing workspace (excluded from `cli/Cargo.toml` workspace members so `cargo test`
and `just gate` stay fast and require no nightly toolchain).

## Targets

- `plain_line` — `craft_store::plain::line`. On any text: no control, bidirectional or invisible
  character survives, whitespace is folded, the result is already a line, and plain ASCII words come
  through. On a text put together from the input's words, with whole escape sequences, control
  strings and hidden characters within them and sequences left open at the line ends between them:
  the words alone come through. What is left of a malformed sequence in the middle of a line is not
  judged beyond the first check.
- `vlq_decode` — `craft_engine_map::vlq::{decode_vlq, decode_mappings}`. On any text, and on
  mappings written from known numbers: every number, every running column and source position, and
  whether the text is refused, against the target's own reading in a wider type. Which error refuses
  it is not checked.
- `rubric_boundaries` — `craft_review::rubric_inline::{defang_fences, trusted_rubric_prefix,
  inlined_skills, strip_inlined_blocks}`. Untrusted text keeps neither fence marker and is otherwise
  untouched; a prompt is craft's own up to each of the 28 boundaries, but not up to one cut short
  by a character or led by a dash; the seven rubrics above it, and only they, are named and
  stripped. The target states the boundaries and the rubrics itself, so a new one is added there
  too: one the product has and the target lacks is not noticed.
- `pace_sequence` — `craft_kernel::pace::LaneState` over any sequence of steps, each held to the
  specification in `cli/proofs/src/specs/pace.rs`.

## Running

Requires `cargo-fuzz` and a nightly Rust toolchain (do not replace the pinned toolchain in
`cli/rust-toolchain.toml`). `corpus/` is where a run writes what it finds, ignored by git; the
committed seed is only read, so it comes second. From the repository's root:

```sh
mkdir -p cli/fuzz/corpus/{plain_line,vlq_decode,rubric_boundaries}
cargo +nightly fuzz run --fuzz-dir cli/fuzz plain_line cli/fuzz/corpus/plain_line cli/fuzz/seeds/plain_line -- -dict=cli/fuzz/dict/plain_line.dict -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz vlq_decode cli/fuzz/corpus/vlq_decode cli/fuzz/seeds/vlq_decode -- -dict=cli/fuzz/dict/vlq_decode.dict -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz rubric_boundaries cli/fuzz/corpus/rubric_boundaries cli/fuzz/seeds/rubric_boundaries -- -dict=cli/fuzz/dict/rubric_boundaries.dict -max_total_time=60
cargo +nightly fuzz run --fuzz-dir cli/fuzz pace_sequence -- -max_total_time=60
```

`pace_sequence` starts from nothing: its input is binary, and it reaches its subject in seconds.

## Seed

`seeds/<target>/` holds a few inputs a target, named for what they show; `dict/<target>.dict` the
pieces the fuzzer puts together. Each of the three targets takes its input as UTF-8 text, so a seed
is a plain file with that text and nothing more — in `vlq_decode` a final newline is part of the
mappings, and no digit. The repository checks text files out with LF, so a CRLF is a dictionary's
piece and never a seed's:

```sh
printf '%s' '+///////////P,C' > cli/fuzz/seeds/vlq_decode/columns-overflow
printf '\033]0;open\nnext\n' > cli/fuzz/seeds/plain_line/my-case
```
