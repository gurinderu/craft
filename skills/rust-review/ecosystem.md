# Rust Ecosystem & Project Setup

Choosing dependencies, wiring up Cargo, and structuring a project — the decisions around the
code rather than in it. Deep Cargo mechanics and library/publishing concerns are in the
sections below.

## When to Use

- Adding or evaluating a dependency
- Structuring a project, workspace, or module tree
- Configuring `Cargo.toml`, features, edition, MSRV
- Preparing a library to publish (semver, docs, interop)

## Choosing a crate

A dependency is a long-term liability — vet before adding:

| Check | Why |
|---|---|
| Maintenance | recent commits/releases; open-issue responsiveness; not abandoned |
| Adoption | downloads / reverse-deps; widely-used crates are battle-tested |
| API surface & semver | post-1.0? churny pre-1.0 APIs cost you upgrades |
| Dependency weight | how many transitive deps + compile-time it drags in |
| License | compatible with yours (→ `rust-security`) |
| `unsafe` / soundness | audited? unsafe-surface scan → `rust-security` |

Prefer the ecosystem's de-facto crates (serde, tokio, clap, …) over novelty — they're
documented, supported, and what reviewers expect. Don't pull a crate for a few lines you can
write yourself; do pull one for anything security- or correctness-sensitive (crypto, parsing,
time).

## Cargo basics

```bash
cargo add serde --features derive    # edit Cargo.toml for you (cargo-edit, now built in)
cargo update                          # bump within semver ranges; updates Cargo.lock
cargo tree --locked                   # inspect the dependency graph (never rewrites Cargo.lock)
cargo tree -d --locked                # find duplicate versions
```

Commit `Cargo.lock` for binaries (reproducible builds), not for libraries (let consumers
resolve). Dependency versions, features, and workspaces → [Cargo](#cargo-dependencies-features-workspaces).

## Project defaults

```toml
[package]
edition = "2024"        # latest edition; opt into new idioms
rust-version = "1.85"   # declare your MSRV so Cargo can enforce it
```

- Use the **latest edition** for new projects (editions are opt-in and per-crate; they don't
  split the ecosystem).
- Declare **MSRV** (`rust-version`) if anyone consumes your crate — and test it (`cargo-hack`,
  `cargo-msrv`).
- Turn up clippy lints (`[lints.clippy]`) → `rust-review/idioms.md`.

## Project layout

| Shape | Use |
|---|---|
| single `src/main.rs` | a small binary |
| `src/lib.rs` + `src/main.rs` | logic in the lib (testable), thin binary on top — **preferred** for anything non-trivial |
| workspace (`[workspace] members = [...]`) | multiple related crates sharing a lockfile and `target/` |

Put real logic in a library crate and keep `main.rs` a thin shell — it makes the code testable
and reusable (this is also the spirit of `rust-review/architecture.md`). Module tree and `mod`/visibility
mechanics → `rust-review/idioms.md` (visibility) and `cargo.md` (workspaces). When and how to pull a module
out into its own crate (or merge an over-split one) → [Crate extraction](#crate-extraction-when-and-how).

## Supply-chain hygiene

```bash
cargo machete        # find unused dependencies
cargo tree -d --locked   # find duplicate/conflicting versions; no Cargo.lock (a library) → run it in a throwaway copy of the checkout
```

Trim what you don't use and de-duplicate the graph to keep the dependency liability in check.
Vulnerability/advisory scanning and license/supply-chain policy (`cargo-audit`/`cargo-deny`) →
`rust-security` (ties into `rust-review`'s and `rust-security`'s gates).

## Boundaries

- Publishing a library — semver discipline, public-API hygiene, doc conventions, interop →
  [Publishing a library](#publishing-a-library) (drawing on the Rust API Guidelines and Microsoft's Pragmatic
  Rust Guidelines).
- Dependency vulnerabilities, license/supply-chain policy, and unsafe-surface scanning
  (cargo-audit/deny/geiger) → `rust-security`.
- *Build* profiles for speed/size (LTO, codegen-units) → `rust-review/performance.md`.
- Build scripts (`build.rs`), `no_std`, and cross-compilation → [Build scripts and targets](#build-scripts-no_std-and-cross-compilation).
- Naming and visibility idioms → `rust-review/idioms.md`.
- When/how to extract code into its own crate, or merge an over-split one →
  [Crate extraction](#crate-extraction-when-and-how).

## Cargo: dependencies, features, workspaces

### Dependency versions and semver

```toml
[dependencies]
serde = "1.0"          # caret by default: >=1.0.0, <2.0.0 — any semver-compatible 1.x
tokio = "=1.40.0"      # exact pin (rarely needed; blocks patches)
rand  = "0.8"          # pre-1.0: 0.8 means >=0.8.0, <0.9.0 (minor is breaking here)
```

`"1.0"` is a caret range — Cargo takes the newest compatible version. For **pre-1.0** crates,
the *minor* is the breaking position (`0.8` ≠ `0.9`), so pin to the minor you tested. `Cargo.lock`
records the exact resolved versions.

### Features — additive, always

Features turn on optional functionality/dependencies. The cardinal rule: **features must be
additive** — enabling one must never remove or change behavior, because Cargo *unifies* the
union of all features requested anywhere in the dependency graph.

```toml
[features]
default = ["std"]
std = []
serde = ["dep:serde"]          # `dep:` ties a feature to an optional dependency
full = ["std", "serde"]

[dependencies]
serde = { version = "1.0", optional = true }   # pulled in only when the `serde` feature is on
```

Consequences of unification you must design around:

- **No mutually-exclusive features.** If crate A enables `foo` and crate B enables `bar`, your
  crate gets both. Don't make features that contradict each other.
- **Keep `default` minimal.** Consumers do `default-features = false` to slim builds; don't bury
  must-haves only in non-default features.
- **Name features for what they enable**, not with placeholder words: `serde`, `tls`, `async` —
  not `use-serde`, `with-tls`. The `use-`/`with-` prefixes are noise (C-FEATURE).
- Test the matrix with `cargo hack --feature-powerset check` so a feature combo doesn't fail to
  compile.

```toml
# consumer turning off defaults and picking features
serde = { version = "1.0", default-features = false, features = ["derive"] }
```

### Dependency kinds

```toml
[dependencies]          # needed at runtime
[dev-dependencies]      # tests, benches, examples only — never in the shipped artifact
[build-dependencies]    # used by build.rs
[target.'cfg(unix)'.dependencies]   # platform-specific
```

Test-only crates (`rstest`, `proptest`, `criterion`, `mockall`) belong in `[dev-dependencies]`
(see `rust-review/testing.md`).

### Workspaces

Group related crates so they share one `Cargo.lock`, one `target/`, and common dependency
versions:

```toml
# top-level Cargo.toml
[workspace]
resolver = "3"
members = ["crates/core", "crates/api", "crates/cli"]

[workspace.dependencies]            # declare once, inherit everywhere
serde = "1.0"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

```toml
# crates/api/Cargo.toml
[dependencies]
serde.workspace = true              # inherit the workspace version + features
core = { path = "../core" }         # intra-workspace path dependency
```

Workspaces keep versions consistent and builds fast (shared compilation). Use `resolver = "3"`
(implied by edition 2024, MSRV-aware feature resolution) — set it explicitly at the workspace
root, since the resolver is workspace-global and is *not* inherited from member crates' editions.

### Useful cargo subcommands

| Command | Does |
|---|---|
| `cargo add` / `cargo remove` | edit dependencies (built-in) |
| `cargo tree -d --locked` | find duplicate/conflicting versions (never rewrites Cargo.lock); with no Cargo.lock (a library) `--locked` refuses — run it in a throwaway copy of the checkout, never unlocked in place |
| `cargo hack` | feature-powerset / MSRV matrix checks |
| `cargo deny check` | licenses, advisories, banned/duplicate deps |
| `cargo machete` | unused dependencies |
| `cargo +nightly udeps` | unused deps (nightly, more thorough) |
| `cargo outdated` | dependencies behind their latest |

## Publishing a library

A library's API is a contract with strangers. The bar is higher than for an application:
breaking changes cost *everyone* downstream. Draws on the
[Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) and Microsoft's
[Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/) — read the latter's
*Libraries* chapter before a 1.0.

### Semver discipline

Once published, the version number is a promise. Breaking vs non-breaking:

| Breaking (major bump) | Non-breaking (minor/patch) |
|---|---|
| removing/renaming a `pub` item | adding a new `pub` item |
| adding a field to a struct with public fields | adding a field to a struct with private fields |
| adding a required trait method (no default) | adding a defaulted trait method |
| adding a variant to a non-`#[non_exhaustive]` enum | adding a variant to a `#[non_exhaustive]` enum |
| tightening a bound / changing a signature | loosening a bound |

Two tools that protect you:

- `#[non_exhaustive]` on public enums/structs reserves the right to add variants/fields without a
  major bump (consumers must use a wildcard arm / `..`).
- `cargo semver-checks` detects accidental breaking changes against the published version in CI.

Keep a `CHANGELOG.md` (the [Keep a Changelog](https://keepachangelog.com) format) recording every
user-visible change per release — Added / Changed / Deprecated / Removed / Fixed. It's how
consumers decide whether (and how) to upgrade; the git log is not a substitute (C-RELNOTES).

### Public API hygiene

- Expose the **minimum** — `pub(crate)` everything that isn't part of the contract; a smaller
  surface is less to keep stable.
- Implement the standard traits where they apply: `Debug` (almost always), `Clone`, `Default`,
  `PartialEq`, plus `From`/`TryFrom` for conversions (→ `rust-review/idioms.md`). Their absence is a papercut
  for consumers.
- Typed errors with `thiserror`, not `anyhow`, in a library (→ `rust-review/errors.md`).
- Don't leak your dependencies' types in your public API unless you mean to commit to their
  semver too (re-export deliberately).
- **Keep unstable deps out of your stable surface** (C-STABLE): a `1.0` crate that exposes a
  pre-`1.0` dependency's types in its public API inherits that dep's churn — each `0.x` bump can
  force a major bump on you. Either don't surface them, or depend publicly only on deps that are
  themselves `1.0`+.
- **`#[doc(hidden)]`** the items that must be `pub` for macros or internal wiring but aren't part
  of the contract — it keeps them out of the rendered docs and signals "not API" (C-HIDDEN).
- Gate optional integrations behind additive features (→ [Cargo](#cargo-dependencies-features-workspaces)).

### Documentation conventions

Docs are part of the API. `cargo doc --open` is how consumers learn your crate.

```rust
#![warn(missing_docs)]   // or deny — force every public item to be documented

/// Parses a configuration from TOML.
///
/// # Examples
/// ```
/// # use mycrate::parse;
/// let cfg = parse("port = 8080").unwrap();
/// assert_eq!(cfg.port, 8080);
/// ```
///
/// # Errors
/// Returns [`ParseError`] if the input isn't valid TOML.
///
/// # Panics
/// Panics if ... (document any panic path, or state it never panics).
pub fn parse(input: &str) -> Result<Config, ParseError> { /* ... */ }
```

- Crate-level docs in `//!` at the top of `lib.rs`: what it's for, a quickstart example.
- Document every `pub` item; the conventional sections are `# Examples`, `# Errors`, `# Panics`,
  `# Safety` (for `unsafe fn` — → `rust-review/unsafe.md`).
- Examples in docs are compiled and run as tests (→ `rust-review/testing.md` doc tests) — they can't rot.
- Link items with intra-doc links: ``[`ParseError`]`` resolves to the type's page.

### Interop & resilience (library UX)

- Accept generic/borrowed inputs (`impl AsRef<Path>`, `&str`) and return owned, concrete types —
  flexible to call, predictable to use.
- Make types `Send + Sync` where feasible so they work in async/multithreaded consumers.
- Prefer `#[non_exhaustive]` on error enums and config structs from day one — it buys you room.
- Don't panic in library code for recoverable conditions; return `Result` (→ `rust-review/errors.md`).

### Pre-publish checklist

```bash
cargo doc --no-deps        # docs build clean, no broken intra-doc links
cargo test --doc           # examples compile and pass
cargo semver-checks        # no accidental breaking change
cargo publish --dry-run    # metadata (license, description, repository) is complete
```

Fill in `license`, `description`, `repository`, `keywords`, and `categories` in `[package]` —
crates.io requires them and they're how people find the crate.

## Crate extraction: when and how

When does code belong in its own crate, and how do you pull it out — or, when an over-split
crate earns its keep, when do you merge it back. The shape of a workspace is a design decision
with real costs on both sides; make it on a driver, not a hunch.

### When to extract (each is a driver — you want at least one)

| Driver | Signal | Owner of the deeper "how" |
|---|---|---|
| Reuse | the code is (or will be) consumed by more than one crate/binary | [Cargo](#cargo-dependencies-features-workspaces) (workspaces) |
| Compile parallelism | a module is a recompile hotspot or serializes the build | [Compile times](#cutting-compile-times) |
| Dependency inversion | a port/trait + adapters belong behind a boundary so the core doesn't depend on the framework | `rust-review/architecture.md` (ports) |
| Trust boundary | a swappable/sandboxed plugin or FFI surface | `rust-review/unsafe.md` (FFI) |
| Independent release | the code must version / publish on its own cadence | [Publishing a library](#publishing-a-library) |
| Test isolation | heavy integration-test deps that shouldn't leak into the main build | `rust-review/testing.md` |
| God-crate split | one crate doing too much, with internally separable concerns | `rust-review/architecture.md` |

### How to extract

1. Add a workspace member: `[workspace] members = [..., "crates/foo"]`.
2. Move the module's files into the new crate; give it a `Cargo.toml` (name, version, edition).
3. Expose the **minimum** `pub` surface — the new crate boundary is now a public API (visibility
   → `rust-review/idioms.md`).
4. Re-export from the original crate (`pub use foo::…`) if downstream code shouldn't have to change
   its paths yet.
5. From here the new public surface has **semver** obligations like any library (→ [Publishing a library](#publishing-a-library)).

### When NOT to extract (the cost side)

Every crate boundary costs link time, `Cargo.toml` boilerplate, and cross-crate coordination, and
it ossifies an API across the boundary. So:

- **Don't** extract a single-consumer module that has no reuse / compile / boundary driver — it
  just adds ceremony.
- **Don't** extract prematurely — pulling out an API you're still reshaping freezes it before it's
  ready.
- **Reverse signal — merge back:** a crate with a single consumer and no boundary reason is
  over-split; fold it into its consumer.

## Build scripts, no_std, and cross-compilation

The build-time and target-portability layer of a Rust project.

### `build.rs` — build scripts

A `build.rs` at the crate root compiles and runs **before** the crate, for code generation,
linking native libs, or capturing build-time info. Use it sparingly — it runs on every consumer's
machine and slows builds.

```rust
// build.rs
fn main() {
    // 1. Tell cargo when to re-run (default: any file change — too broad)
    println!("cargo::rerun-if-changed=proto/api.proto");
    println!("cargo::rerun-if-changed=build.rs");

    // 2. Codegen into OUT_DIR (never write into src/)
    let out = std::env::var("OUT_DIR").unwrap();
    generate_into(&out);

    // 3. Native linking
    println!("cargo::rustc-link-lib=foo");          // -lfoo
    println!("cargo::rustc-link-search=/opt/foo/lib");

    // 4. Expose a value to the crate as an env var / cfg
    println!("cargo::rustc-env=BUILD_SHA={}", sha());
    println!("cargo::rustc-check-cfg=cfg(has_feature_x)");   // declare the cfg (required since 1.80)
    println!("cargo::rustc-cfg=has_feature_x");
}
```

In the crate, pull generated code with `include!(concat!(env!("OUT_DIR"), "/generated.rs"))`.
Rules: **write only to `OUT_DIR`** (src/ is read-only at build time); always emit
`rerun-if-changed`/`rerun-if-env-changed` or you get needless rebuilds; keep heavy logic in a
`[build-dependencies]` crate, not inline. Since Rust 1.80 any custom `cfg` you emit via
`cargo::rustc-cfg=` must also be declared with `cargo::rustc-check-cfg=cfg(...)` (emit it
unconditionally), or you get an "unexpected cfg" warning. `tonic-build`/`prost-build`
are build scripts; so is `cc` for compiling C.

### `no_std` — no standard library

For embedded, kernels, and WASM-minimal builds: drop `std`, keep `core` (and opt into `alloc`
if you have an allocator).

```rust
#![no_std]
extern crate alloc;                 // if you have a global allocator
use alloc::{vec::Vec, string::String};   // collections move from std:: to alloc::
use core::fmt;                       // most of std's non-alloc API lives in core::
```

- `core` = always available (no allocation, no OS): `Option`, `Result`, iterators, `fmt`, slices.
- `alloc` = heap types (`Vec`, `String`, `Box`, `Rc`) — needs a `#[global_allocator]`.
- `std` = `alloc` + OS (files, threads, net, time) — unavailable in `no_std`.
- A binary also needs `#![no_main]` + a `#[panic_handler]` (no default unwinder).

Write libraries `no_std`-friendly with a feature toggle so they work in both worlds:

```toml
[features]
default = ["std"]
std = []            # gate std-only APIs behind this
```

```rust
#![cfg_attr(not(feature = "std"), no_std)]
```

This is the foundation for embedded/bare-metal work — the domain patterns (hardware-ownership
singletons, ISR-safe sharing, `heapless`, RTIC/Embassy) are embedded conventions of their own; the ownership rules
are unchanged.

### Cross-compilation

Rust cross-compiles via **target triples** (`<arch>-<vendor>-<os>-<abi>`):

```bash
rustup target add aarch64-unknown-linux-musl     # add the std for a target
cargo build --release --target aarch64-unknown-linux-musl
```

- Pure-Rust crates cross-compile cleanly; ones with C deps need a cross **linker/toolchain**.
- **`cross`** (`cargo install cross`; `cross build --target ...`) runs the build in a Docker image
  with the toolchain preinstalled — the easiest path for C-linking targets.
- **musl** targets (`x86_64-unknown-linux-musl`) produce a **static** binary — ideal for
  `scratch`/distroless containers.

#### Conditional compilation

Compile different code per target/feature with `cfg`:

```rust
#[cfg(target_os = "linux")]      fn platform() { /* ... */ }
#[cfg(target_arch = "wasm32")]   fn platform() { /* ... */ }
#[cfg(feature = "std")]          use std::time::Instant;
```

`#[cfg(test)]` (→ `rust-review/testing.md`) is the same mechanism. Keep `cfg` blocks small and provide an
implementation for every supported target, or the build breaks where you forgot one.

## Cutting compile times

The counterpart to [rust-review/performance.md](performance.md). That rubric tunes the build to make the **binary
faster at runtime**; this one tunes it to make the **edit→compile→run loop faster**. The two axes
pull in opposite directions on several knobs — `codegen-units`, `lto`, `opt-level` — so keep the
axis you're on explicit. Same measure-first ethos: profile the build before tuning it.

### Measure first — where the time goes

- `cargo build --timings` — writes an HTML report under `target/cargo-timings/` showing each
  crate's compile time and the critical path. Read it before changing anything; the bottleneck is
  usually a handful of crates, not "Rust is slow".
- `cargo llvm-lines` — ranks functions by how much LLVM IR they generate; the top of the list is
  your monomorphization bloat (generic functions instantiated many times).
- `cargo +nightly rustc -- -Z self-profile` — deeper per-pass rustc profiling when `--timings`
  isn't enough.

### Faster linker — the cheapest big win

Linking is serial and often dominates incremental builds (you relink on every change). Switching
linkers needs no source changes:

```toml
# .cargo/config.toml
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=mold"]   # mold: fastest on Linux (install: apt / brew `mold`)
```

- **Linux:** `mold` is fastest; `lld` is a solid second.
- **macOS:** recent Xcode toolchains ship a fast default linker, so the old advice to bolt on
  `zld`/`lld` is mostly obsolete — measure before adding one.
- **Cross-platform fallback:** `lld` via `rustflags = ["-C", "link-arg=-fuse-ld=lld"]`.

### Dev profile tuning

The dev profile drives your inner loop. Tune it for rebuild speed:

```toml
# Cargo.toml
[profile.dev]
opt-level = 0                 # default; raise to 1 only if the dev loop is itself CPU-bound
debug = "line-tables-only"    # enough for backtraces, far less debuginfo to emit
split-debuginfo = "unpacked"  # macOS: keeps debuginfo out of the link step
incremental = true            # the dev default — keep it; recompiles only changed units

[profile.dev.package."*"]
opt-level = 2                 # optimize dependencies once; your own crate stays cheap to rebuild
```

When the loop only needs a type-check (not a run), `cargo check` skips codegen and is several
times faster than `cargo build`.

### `codegen-units` — calibration

A common reflex is to raise `codegen-units` "for parallelism". For **compile speed** this rarely
helps: the dev default is already 256, which saturates parallelism, and pushing higher buys
nothing. The levers that actually move compile time are the linker and crate granularity, not this
knob.

The opposite move — `codegen-units = 1` — is a **runtime** optimization (see
[rust-review/performance.md](performance.md)): it lets the optimizer see a whole crate at once and **costs**
compile time. Set it on `[profile.release]` for the shipped binary, never on the dev loop.

### Crate splitting — parallelism and incrementality

`rustc` parallelizes at *crate* granularity and the incremental cache is per crate. A single giant
crate therefore serializes compilation and forces a full recompile on any change. Splitting a
monolith into a workspace of focused crates lets cores work in parallel and confines a rebuild to
the crate you touched (and its dependents).

- Split along seams you already have — a library core, separate adapters, a thin binary. Workspace
  layout and dependency-weight tradeoffs → [Cargo](#cargo-dependencies-features-workspaces).
- **Caveat:** each crate boundary adds (de)serialization + linking cost, so over-splitting *raises*
  total time. Split where there's a real dependency seam; don't chase a thousand crates. (The
  widely-cited result behind this lever came from machine-generated code with hundreds of
  independent operators — a niche the lever generalizes from, not a target to copy.)

### Monomorphization is a compile-time cost

Every generic function is recompiled for each concrete type it's instantiated with. Heavy generics
and deep generic call trees multiply codegen and LLVM work — visible at the top of
`cargo llvm-lines`. To cut it:

- **Fewer instantiations:** prefer `&dyn Trait` at API boundaries that aren't hot — one compiled
  copy instead of N. The dispatch tradeoff (static vs `dyn` vs enum), including this compile-time
  dimension, is owned by `rust-review/traits.md`.
- **Thin generic shell, non-generic inner fn:** keep the generic surface tiny and forward to a
  single non-generic inner function, so only the small shell is monomorphized:

```rust
pub fn load<P: AsRef<Path>>(path: P) -> io::Result<Vec<u8>> {
    fn inner(path: &Path) -> io::Result<Vec<u8>> {
        // the real work — compiled once, not per P
        std::fs::read(path)
    }
    inner(path.as_ref())
}
```

Honest tradeoff: `dyn` adds an indirect call, and the inner-fn split is a touch more code — you
trade a little runtime for compile speed. Worth it on cold paths; measure on hot ones.

### Caching

- **`sccache`** caches compiled artifacts across builds and machines — most valuable in CI and when
  switching branches. Set `RUSTC_WRAPPER=sccache` (env or `.cargo/config.toml`).
- Trust the incremental cache; **don't `cargo clean` reflexively** — it throws away exactly the
  work you're trying to save.

### Trim dependencies and features

Every dependency and every enabled feature is more code to compile. The compile graph shrinks when
you:

- Disable defaults you don't use:
  `foo = { version = "1", default-features = false, features = [...] }`.
- Audit what you actually pull in with `cargo tree` (and `cargo tree -e features --locked` for feature
  edges). Dependency weight as a selection criterion → "Choosing a crate" above.

### Boundaries

- Tuning the build for a **faster runtime binary** (LTO, `codegen-units = 1`, `target-cpu`, PGO) →
  [rust-review/performance.md](performance.md). This section is its counterpart; where a knob appears in both, the
  effect is opposite.
- Workspace structure, dependency selection, and feature design → the sections above.
- Static vs `dyn` vs enum dispatch (the runtime side of the monomorphization tradeoff) →
  `rust-review/traits.md`.
