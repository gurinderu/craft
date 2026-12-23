//! What each `craft-kernel` rule must answer, written out here and never read back from the
//! function it judges: a specification that called it would hold whatever it did (realm
//! `@nick/craft`, node #1052).
//!
//! `craft-kernel`'s own property tests include this module by path, so one specification stands
//! under Kani, under `cargo test` in the workspace and under the fuzz target.

pub mod harm;
pub mod pace;
pub mod quorum;
pub mod verdict;
