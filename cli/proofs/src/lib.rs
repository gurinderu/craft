//! Standalone formal specifications and Kani proof harnesses for `craft-kernel`.
//!
//! A specification (`specs`) writes out what a kernel rule must answer and never calls the rule it
//! judges. The Kani harnesses (`proofs`, compiled only under `#[cfg(kani)]`) hold the rules to them
//! over every input within the bounds each harness names; `tests` runs the same specifications under
//! plain `cargo test`, and `craft-kernel`'s property tests include them by path.

pub mod composed;
pub mod specs;

#[cfg(kani)]
pub mod proofs;

#[cfg(test)]
mod tests;
