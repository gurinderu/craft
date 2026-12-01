---
description: Retired — the Rust crate audit moved into /audit, the whole-project audit; this command runs nothing and is dropped after one release.
---

The craft Rust audit (`/rust-audit`) is retired: call no tool and run nothing. Answer the user in one short
paragraph: the Rust crate audit moved into `/audit`, craft's audit of the whole project, which on a Rust
project runs the Rust dimensions too (security, Miri, semver, build matrix, deps, unused crates, crate
decomposition, test coverage, contracts); to audit, run `/audit` (its arguments: `path`, `batch-bytes`,
`lens-agents`, `cwd`, `run`, `models`, `concurrency`, `dimensions`). This command is dropped after one
release.

What the user passed, which this command does not act on:

`$ARGUMENTS`
