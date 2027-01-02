# `craft-proofs` — Formal Specifications & Kani Proof Harnesses

Standalone crate (excluded from `cli/Cargo.toml` workspace members) holding formal specification
predicates and Kani bounded model-checking harnesses for [`craft-kernel`](../crates/craft-kernel).

## Layout

- `src/specs/` — what each kernel rule must answer, written out and never read back from the rule
  it judges: `pace` (the whole lane state after each step, and the exact wait its jitter draws),
  `harm` (the ceiling table, the demotion, a severity's rank, the test-strength hold), `quorum` (a
  panel's decision) and `verdict` (the verdict table and the guarantees a reader relies on).
- `src/composed.rs` — the harm rules in the order `craft-review` calls them; not a specification.
- `src/proofs/` — `#[cfg(kani)] #[kani::proof]` harnesses holding `craft-kernel` to the
  specifications, a module per specification. A harness over a slice names its largest length and
  its unwind bound. Production code stays free of Kani attributes.
- `src/tests/` — the same specifications under `cargo test`, without Kani: exhaustively where the
  domain is finite, over a grid of edges where it is not.

`craft-kernel`'s property tests include `src/specs/` by path, so the workspace's own `cargo test`
holds the rules to the same specifications; the `pace_sequence` fuzz target uses them too. A kernel
function no production crate calls is not proved here: it leaves the kernel.

## What is proved, and over what range

- `harm` — every input: the domains are finite.
- `pace` — one step from any lane state, for any first wait and any ceiling, none among them; the
  other fields of the config are production's constants, not symbolic. A lane's life of any length
  is a sequence of such steps. A wait is proved exact for any answers of the jitter: half the
  backoff and what the jitter draws of its other half, or the hint up to its cap and what it draws
  of a quarter more, whichever is longer. That is proved on `wait_ms` itself
  (`a_wait_is_the_longer_of_its_two`); the three harnesses of a refusal put the specification's wait
  in its place, asked with the jitter the step hands over, so they rest on that proof and catch a
  step that hands over another.
- `quorum` — the majority over every pair of counts; a panel's decision for panels of up to five
  votes. The property test in `craft-kernel` samples panels of up to twelve.
- `verdict` — runs of up to four findings under every combination of caps. The property test samples
  up to sixteen.

Not proved here: what `craft-agent` and `craft-review` do around the kernel — clocks, model names,
JSON. Their own tests hold that.

## Running

Standard unit tests (no Kani required):

```sh
cargo test --manifest-path cli/proofs/Cargo.toml
```

Kani formal verification (requires `kani-verifier` at the version `.github/workflows/formal.yml`
pins):

```sh
cargo kani --manifest-path cli/proofs/Cargo.toml
```

One harness: add `--harness <part of its name>`. The whole set takes minutes, most of it in the
backoff, wait and refusal harnesses.
