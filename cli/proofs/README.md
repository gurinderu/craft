# `craft-proofs` — Formal Specifications & Kani Proof Harnesses

Standalone crate (excluded from `cli/Cargo.toml` workspace members) holding formal specification
predicates and Kani bounded model-checking harnesses for [`craft-kernel`](../crates/craft-kernel).

## Layout

- `src/specs/pace.rs` — Pure specification predicates for AIMD rate pacing (`width_in_bounds`,
  `hold_is_monotonic`, `counted_wait_no_double_count`, `stale_epoch_preserves_budget`,
  `give_up_soundness`).
- `src/specs/verdict.rs` — Pure specification predicates for review verdicts, harm capping, and
  verifier quorum (`confirmed_high_or_critical_always_blocks`, `incomplete_never_approves`,
  `light_or_gate_cap_or_gap_cap_never_approves`, `severity_never_exceeds_harm_ceiling`,
  `test_strength_only_stays_low_when_not_security_or_data_loss_or_missing`,
  `quorum_never_confirms_without_required_votes`).
- `src/proofs/pace.rs` & `src/proofs/verdict.rs` — `#[cfg(kani)] #[kani::proof]` harnesses verifying
  each predicate symbolically against `craft-kernel`. Production code stays 100% free of Kani
  attributes.
- `src/tests.rs` — Exhaustive and boundary unit tests running the same `specs/` predicates under
  standard `cargo test` without Kani installed.

## Running

Standard unit tests (no Kani required):

```sh
cargo test --manifest-path cli/proofs/Cargo.toml
```

Kani formal verification (requires `kani-verifier`, see `.github/workflows/formal.yml`):

```sh
cargo kani --manifest-path cli/proofs/Cargo.toml
```
