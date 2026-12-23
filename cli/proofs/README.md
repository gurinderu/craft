# `craft-proofs` — Formal Specifications & Kani Proof Harnesses

Standalone crate (excluded from `cli/Cargo.toml` workspace members) holding formal specification
predicates and Kani bounded model-checking harnesses for [`craft-kernel`](../crates/craft-kernel).

## Layout

- `src/specs/` — what each kernel rule must answer, written out and never read back from the rule
  it judges: `pace` (the whole lane state after each step, and the bounds of a wait), `harm` (the
  ceiling table, the demotion, the test-strength hold), `quorum` (a panel's decision) and `verdict`
  (the verdict table and the guarantees a reader relies on).
- `src/composed.rs` — the harm rules in the order `craft-review` calls them; not a specification.
- `src/proofs/` — `#[cfg(kani)] #[kani::proof]` harnesses holding `craft-kernel` to the
  specifications, a module per specification. A harness over a slice names its largest length and
  its unwind bound. Production code stays free of Kani attributes.
- `src/tests/` — the same specifications under `cargo test`, without Kani: exhaustively where the
  domain is finite, over a grid of edges where it is not.

`craft-kernel`'s property tests include `src/specs/` by path, so the workspace's own `cargo test`
holds the rules to the same specifications; the `pace_sequence` fuzz target uses them too. A kernel
function no production crate calls is not proved here: it leaves the kernel.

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
