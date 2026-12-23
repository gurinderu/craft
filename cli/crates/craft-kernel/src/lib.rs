//! Pure, zero-dependency decision kernels for `craft`.
//!
//! This crate isolates deterministic state machines and policy evaluators from async runtimes,
//! JSON wire formats, and filesystem I/O so they can be verified exhaustively (Kani proofs,
//! property tests, and fuzzing) while production crates delegate directly to them.

pub mod pace;
pub mod verdict;

/// The specifications the Kani proofs hold these rules to, held here by property tests too
/// (`cli/proofs/src/specs`).
#[cfg(test)]
#[path = "../../../proofs/src/specs/mod.rs"]
pub mod specs;

// The specifications name this crate as the proofs do.
#[cfg(test)]
extern crate self as craft_kernel;
