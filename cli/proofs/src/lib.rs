//! Standalone formal specifications and Kani proof harnesses for `craft-kernel`.
//!
//! Specifications (`specs`) are pure executable boolean predicates kept strictly separate from
//! production code (`craft-kernel`). Kani harnesses (`proofs`, compiled only under `#[cfg(kani)]`)
//! symbolically verify those predicates over all reachable inputs; standard unit tests (`tests`)
//! execute the exact same predicates on boundary cases under normal `cargo test`.

pub mod specs;

#[cfg(kani)]
pub mod proofs;

#[cfg(test)]
mod tests;
