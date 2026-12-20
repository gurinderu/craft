//! Pure, zero-dependency decision kernels for `craft`.
//!
//! This crate isolates deterministic state machines and policy evaluators from async runtimes,
//! JSON wire formats, and filesystem I/O so they can be verified exhaustively (Kani proofs,
//! property tests, and fuzzing) while production crates delegate directly to them.

pub mod pace;
pub mod verdict;
