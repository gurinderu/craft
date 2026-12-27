# Rust Testing

Self-contained guide to testing Rust: what to reach for, the TDD loop in Rust terms, and the commands. Deep examples live in the sections below.

## When to Use

- Writing tests for new functions, methods, traits, or modules
- Adding coverage to existing code
- Choosing the right testing crate for a case (table-driven, property, mock, snapshot)
- Setting up the test runner and CI for a Rust project

## Pick the right tool

| Situation | Reach for | Where |
|---|---|---|
| One behavior, one input | plain `#[test]` | [Core](#core-unit-integration-and-doc-tests) |
| Function returns `Result` / can panic | `?` in test / `#[should_panic]` | [Core](#core-unit-integration-and-doc-tests) |
| Cross-crate / public API behavior | integration test in `tests/` | [Core](#core-unit-integration-and-doc-tests) |
| Show usage in the docs | doc test (` ``` ` in `///`) | [Core](#core-unit-integration-and-doc-tests) |
| Same logic, many input/output pairs | `rstest` `#[case]` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Shared setup across tests | `rstest` `#[fixture]` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| `async fn` under test | `#[tokio::test]` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Invariant must hold for *all* inputs | `proptest` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Isolate a unit from a trait dependency | `mockall` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Behavior spec in Given/When/Then (or Gherkin `.feature`) | plain test, or `cucumber` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Assert on large/structured output | `insta` snapshot | [Tooling](#tooling-snapshots-runner-coverage-ci) |
| Faster runs, better output, CI | `cargo nextest` | [Tooling](#tooling-snapshots-runner-coverage-ci) |
| Prove what's tested | `cargo llvm-cov` | [Tooling](#tooling-snapshots-runner-coverage-ci) |
| Find crashes/panics on adversarial bytes (parser, untrusted input, `unsafe`) | `cargo-fuzz` | [Advanced](#advanced-async-table-driven-property-and-mocks) |
| Check tests actually *catch* bugs, not just run | `cargo-mutants` | [Tooling](#tooling-snapshots-runner-coverage-ci) |
| Check a change's tests catch its own breakage | `cargo mutants --in-diff <diff file>` | [Tooling](#tooling-snapshots-runner-coverage-ci) |

> Benchmarking (`criterion`, `cargo bench`) is **not** testing — it belongs to `rust-review/performance.md`, not here.

## The TDD loop in Rust

Discipline is RED → GREEN → REFACTOR. In Rust the mechanics are:

```rust
// RED — write the test first; stub the impl with todo!() so it compiles but fails
pub fn slugify(s: &str) -> String { todo!() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lowercases_and_dashes() {
        assert_eq!(slugify("Hello World"), "hello-world");
    }
}
// `cargo test` → panics at "not yet implemented" = RED
```

```rust
// GREEN — minimal code to pass
pub fn slugify(s: &str) -> String {
    s.to_lowercase().replace(' ', "-")
}
// `cargo test` → PASS. Now REFACTOR with the test as a safety net.
```

Rules that keep the loop honest:
- Watch the test **fail first** — a test that was never red proves nothing.
- One behavior per test; the name states the scenario (`rejects_empty_input`, not `test1`).
- Tests must be independent — no shared mutable state, no ordering assumptions.

## Command cheatsheet

```bash
cargo test                     # all tests (unit + integration + doc)
cargo test name_substring      # only tests whose name matches
cargo test -- --nocapture      # show println!/dbg! output
cargo test --lib               # unit tests only
cargo test --test api          # one integration binary (tests/api.rs)
cargo test --doc               # doc tests only
cargo test -- --include-ignored  # also run #[ignore] tests
cargo test --no-fail-fast      # don't stop at first failure
```

(For `cargo nextest` and coverage, see [Tooling](#tooling-snapshots-runner-coverage-ci).)

## DO / DON'T

**DO**
- Test behavior, not implementation details.
- Prefer `assert_eq!` over `assert!(a == b)` — better failure messages.
- Return `Result` from tests and use `?` instead of unwrapping each step.
- Put unit tests in a `#[cfg(test)] mod tests` next to the code; integration tests in `tests/`.
- Quarantine or fix flaky tests immediately — never `#[ignore]` and forget.

**DON'T**
- Use `#[should_panic]` when you could assert `result.is_err()` (panic tests can pass for the wrong reason).
- Mock everything — prefer a real or in-memory implementation when feasible; mock only at true boundaries.
- Use `thread::sleep` to "wait" in async tests — use `tokio::time::pause`/`advance` or channels.
- Assert on debug-formatted blobs by hand when a snapshot (`insta`) is clearer.

## Project defaults

This collection targets the latest stable toolchain:

```toml
[package]
edition = "2024"
```

Test crates are `[dev-dependencies]` — they never ship in the final binary.

## Boundaries

This rubric covers writing and running Rust tests. Adjacent concerns belong elsewhere:

- Benchmarking and profiling (`criterion`, `cargo bench`, flamegraphs) → `rust-review/performance.md`.
- Fake-port unit tests and hexagonal adapter layering (what to fake vs. integrate) → `rust-review/architecture.md`.
- Deriving BDD scenarios from requirements → specification by example.
- Reporting and owning skipped-test status (don't let "no Docker" pass as "covered").
- Flagging weak or missing tests in a diff → `rust-review`.

## Core: unit, integration, and doc tests

The standard-library testing surface — no extra crates needed.

### Unit tests

Live in the same file as the code, in a `#[cfg(test)]` module so they're compiled only for `cargo test`.

```rust
// src/user.rs
#[derive(Debug)]   // unwrap_err() below prints the Ok value it did not expect
pub struct User {
    pub name: String,
    pub email: String,
}

impl User {
    pub fn new(name: impl Into<String>, email: impl Into<String>) -> Result<Self, String> {
        let email = email.into();
        if !email.contains('@') {
            return Err(format!("invalid email: {email}"));
        }
        Ok(Self { name: name.into(), email })
    }
}

#[cfg(test)]
mod tests {
    use super::*; // bring the parent module (incl. private items) into scope

    #[test]
    fn creates_user_with_valid_email() {
        let user = User::new("Alice", "alice@example.com").unwrap();
        assert_eq!(user.name, "Alice");
    }

    #[test]
    fn rejects_invalid_email() {
        let err = User::new("Bob", "not-an-email").unwrap_err();
        assert!(err.contains("invalid email"));
    }
}
```

Unit tests can reach **private** items — that's their advantage over integration tests.

#### Assertions

```rust
assert_eq!(a, b);                              // equality (preferred — prints both sides)
assert_ne!(a, b);                              // inequality
assert!(cond);                                 // boolean
assert_eq!(got, 42, "context: {got}");         // custom message
assert!((x - y).abs() < f64::EPSILON);         // float comparison — never == on floats
assert!(matches!(val, Foo::Bar(_)));           // shape match without full PartialEq
```

### Testing `Result` and panics

#### Result-returning code

```rust
#[test]
fn parse_rejects_garbage() {
    let result = parse_config("}{");
    assert!(result.is_err());
    assert!(matches!(result.unwrap_err(), ConfigError::Parse(_))); // assert the variant
}

// Let the test itself return Result and use `?` — failure prints the full error.
#[test]
fn parse_accepts_valid() -> Result<(), Box<dyn std::error::Error>> {
    let config = parse_config(r#"port = 8080"#)?;
    assert_eq!(config.port, 8080);
    Ok(())
}
```

#### Panics

```rust
#[test]
#[should_panic]
fn panics_on_empty() {
    process(&[]);
}

#[test]
#[should_panic(expected = "index out of bounds")] // substring of the panic message
fn panics_with_message() {
    let v: Vec<i32> = vec![];
    let _ = v[0];
}
```

Prefer `is_err()` over `#[should_panic]` when the code returns `Result` — a panic test can pass for an unrelated panic.

### Integration tests

Each file in `tests/` is compiled as a **separate crate** that links your library like a real user — so it sees only the public API.

```text
my_crate/
├── src/
│   └── lib.rs
└── tests/
    ├── api.rs          # `cargo test --test api`
    ├── db.rs
    └── common/
        └── mod.rs      # shared helpers (a subdir avoids it becoming its own test binary)
```

```rust
// tests/api.rs
use my_crate::{App, Config};

mod common; // tests/common/mod.rs

#[test]
fn health_endpoint_returns_ok() {
    let app = App::new(Config::test_default());
    let response = app.handle("/health");
    assert_eq!(response.status, 200);
}
```

Put a helper in `tests/common/mod.rs` (not `tests/common.rs`) so the test harness doesn't treat it as a standalone test binary.

#### Real dependencies with `testcontainers`

For an adapter that talks to a real database/queue (the part fakes can't prove — your actual
SQL), spin the dependency up in a throwaway Docker container per test run instead of mocking it.
This is the integration layer above the fake-port unit tests (→ `rust-review/architecture.md`).

```toml
[dev-dependencies]
testcontainers = "0.27"
testcontainers-modules = { version = "0.15", features = ["postgres"] }
```

```rust
use testcontainers_modules::{postgres::Postgres, testcontainers::runners::AsyncRunner};

#[tokio::test]
async fn repo_persists_author() {
    let pg = Postgres::default().start().await.unwrap();      // ephemeral container
    let url = format!("postgres://postgres:postgres@127.0.0.1:{}/postgres",
                      pg.get_host_port_ipv4(5432).await.unwrap());
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::migrate!().run(&pool).await.unwrap();               // real schema

    let repo = Sqlite::new(pool);                             // the real outbound adapter
    let saved = repo.create_author(&req()).await.unwrap();
    assert_eq!(repo.get(saved.id).await.unwrap(), Some(saved));
    // container is torn down when `pg` drops
}
```

Use a real container over a mock when the thing under test *is* the integration (queries,
migrations, transactions). Keep these tests separate from fast unit tests (a `--ignored` flag or
a separate target) so the suite stays quick when Docker isn't around — and note when they're
skipped (don't let "no Docker" silently pass as "covered").

### Doc tests

Code blocks in `///` docs are compiled and run by `cargo test --doc`. They keep your examples from rotting.

```rust
/// Adds two numbers.
///
/// ```
/// use my_crate::add;
/// assert_eq!(add(2, 3), 5);
/// ```
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

/// Parses a config string.
///
/// ```
/// # use my_crate::parse_config;
/// let cfg = parse_config("port = 8080").unwrap();
/// assert_eq!(cfg.port, 8080);
/// ```
///
/// Lines starting with `#` are hidden from rendered docs but still compiled.
pub fn parse_config(input: &str) -> Result<Config, ParseError> {
    let _ = input;
    Ok(Config { port: 8080 })
}

pub struct Config {
    pub port: u16,
}

#[derive(Debug)]
pub struct ParseError;
```

Block annotations: ` ```no_run ` compiles but doesn't execute; ` ```ignore ` skips compilation; ` ```should_panic ` expects a panic; ` ```compile_fail ` asserts it must *not* compile.

## Advanced: async, table-driven, property, and mocks

Adds four crates. All go in `[dev-dependencies]`:

```toml
[dev-dependencies]
tokio    = { version = "1.52", features = ["macros", "rt-multi-thread", "test-util"] }
rstest   = "0.26"
proptest = "1.11"
mockall  = "0.14"
```

### Async tests (`tokio`)

`#[tokio::test]` spins up a runtime per test.

```rust
#[tokio::test]
async fn fetches_data() {
    let client = TestClient::new().await;
    let items = client.get("/data").await.unwrap();
    assert_eq!(items.len(), 3);
}
```

#### Timeouts without wall-clock waiting

The `test-util` feature lets you control time, so "timeout" tests run instantly and deterministically.

```rust
#[tokio::test(start_paused = true)] // clock starts frozen
async fn times_out() {
    use std::time::Duration;
    let result = tokio::time::timeout(Duration::from_secs(30), slow_op()).await;
    // No real 30s wait — paused time auto-advances when all tasks are idle.
    assert!(result.is_err(), "should have timed out");
}
```

Never `std::thread::sleep` in async tests — it blocks the runtime. Use `tokio::time::sleep`, `pause`/`advance`, or a channel/`Notify` to synchronize.

### Table-driven tests (`rstest`)

#### Cases — one test body, many input/output rows

```rust
use rstest::rstest;

#[rstest]
#[case("hello", 5)]
#[case("", 0)]
#[case("über", 5)] // 4 chars, 5 bytes — proves we mean bytes
fn byte_length(#[case] input: &str, #[case] expected: usize) {
    assert_eq!(input.len(), expected);
}
```

Each case is reported as its own test, so a single failing row is easy to spot.

#### Fixtures — shared setup injected by argument name

```rust
use rstest::{fixture, rstest};

#[fixture]
fn db() -> TestDb {
    TestDb::new_in_memory()
}

#[rstest]
fn insert_then_get(db: TestDb) {
    db.insert("k", "v");
    assert_eq!(db.get("k"), Some("v".into()));
}
```

`rstest` also composes with async: `#[rstest] #[tokio::test] async fn ...` and async fixtures.

### Property-based tests (`proptest`)

Instead of fixed inputs, assert an invariant over *generated* inputs; proptest shrinks any failure to a minimal counterexample.

```rust
use proptest::prelude::*;

proptest! {
    // round-trip: decode(encode(x)) == x for any string
    #[test]
    fn encode_decode_roundtrip(input in ".*") {
        let decoded = decode(&encode(&input)).unwrap();
        prop_assert_eq!(input, decoded);
    }

    // metamorphic: sorting never changes length, and output is ordered
    #[test]
    fn sort_is_well_behaved(mut v in prop::collection::vec(any::<i32>(), 0..100)) {
        let len = v.len();
        v.sort();
        prop_assert_eq!(v.len(), len);
        prop_assert!(v.windows(2).all(|w| w[0] <= w[1]));
    }
}
```

#### Custom strategies

Build generators for your own valid inputs:

```rust
use proptest::prelude::*;

fn valid_email() -> impl Strategy<Value = String> {
    ("[a-z]{1,10}", "[a-z]{1,5}").prop_map(|(u, d)| format!("{u}@{d}.com"))
}

proptest! {
    #[test]
    fn accepts_valid_emails(email in valid_email()) {
        prop_assert!(User::new("Test", &email).is_ok());
    }
}
```

Use `prop_assert!`/`prop_assert_eq!` inside `proptest!` (not `assert!`) so shrinking reports cleanly.

### Fuzzing (`cargo-fuzz`)

Property tests assert an invariant over *structured* inputs; fuzzing throws *adversarial bytes* at code and watches for panics, crashes, or sanitizer-detected memory errors. Reach for it on anything that eats untrusted input — parsers, decoders, deserializers, `unsafe`/FFI. `cargo-fuzz` drives libFuzzer and needs the **nightly** toolchain (it uses `-Z` flags for sanitizers).

```bash
cargo install cargo-fuzz
cargo +nightly fuzz init            # create the fuzz/ crate + a first target
cargo +nightly fuzz add parse_url   # add another target
cargo +nightly fuzz list
cargo +nightly fuzz run parse_url   # fuzz until a crash (Ctrl-C to stop)
```

A target is a function fed pseudo-random bytes; keep it total (don't `unwrap` the *input* itself) so only real bugs trip it:

```rust
// fuzz/fuzz_targets/parse_url.rs
#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let _ = url::Url::parse(s);   // a panic in here = a found bug
    }
});
```

For non-byte inputs, derive `Arbitrary` and take a typed argument — libFuzzer builds the value from the raw bytes (structure-aware fuzzing):

```rust
use arbitrary::Arbitrary;

#[derive(Arbitrary, Debug)]
struct Cmd { name: String, args: Vec<u32> }

fuzz_target!(|cmd: Cmd| { let _ = run(&cmd); });
```

A crash is written to `fuzz/artifacts/<target>/`; reproduce it, then shrink it:

```bash
cargo +nightly fuzz run  parse_url fuzz/artifacts/parse_url/crash-<hash>   # reproduce
cargo +nightly fuzz tmin parse_url fuzz/artifacts/parse_url/crash-<hash>   # minimize
```

Commit the corpus and crash artifacts as regression seeds. Full guide: the [Rust Fuzz Book](https://rust-fuzz.github.io/book/). Fuzzing `unsafe`/FFI for undefined behavior pairs naturally with Miri → `rust-review/unsafe.md`.

### Mocking (`mockall`)

When a unit depends on a trait you can't (or don't want to) run for real — network, clock, payment gateway — generate a mock with `#[automock]` and program expectations.

```rust
use mockall::{automock, predicate::eq};

#[automock]
trait UserRepository {
    fn find_by_id(&self, id: u64) -> Option<User>;
}

#[test]
fn service_returns_user_when_found() {
    let mut repo = MockUserRepository::new();
    repo.expect_find_by_id()
        .with(eq(42))                  // arg matcher
        .times(1)                      // call-count expectation
        .returning(|_| Some(User { id: 42, name: "Alice".into() }));

    let service = UserService::new(Box::new(repo));
    assert_eq!(service.get_user(42).unwrap().name, "Alice");
}
```

Mock at the boundary, not everywhere: over-mocking tests your mocks instead of your code. If an in-memory fake is simple, prefer it.

### BDD: behavior as executable spec

BDD is specification by example: each rule is a `Given` (context) → `When` (action) →
`Then` (outcome) scenario. The acceptance criteria you write while planning a feature *are*
these scenarios — BDD just makes them executable, so the spec and the test are the same
artifact ("living documentation"). Two levels, pick by audience.

> The *process* — deriving scenarios from requirements, choosing examples, driving outside-in —
> is specification by example. This section is the Rust mechanics for running them.

#### Lightweight — Given/When/Then, no crate

Structure an ordinary test along the three beats. Costs nothing, reads as a spec, and is the
right default for developer-facing behavior:

```rust
#[test]
fn withdrawing_more_than_balance_is_rejected() {
    // given
    let mut account = Account::with_balance(100);
    // when
    let result = account.withdraw(150);
    // then
    assert_eq!(result, Err(AccountError::Insufficient { available: 100 }));
    assert_eq!(account.balance(), 100); // and: balance unchanged
}
```

The test *name* is the spec sentence; the three blocks are the scenario. Most BDD value comes
from this discipline alone — no framework required.

#### Full Gherkin — `cucumber`

When non-developers (product, QA) should read or write the specs, use `.feature` files in
Gherkin and bind steps in Rust with [`cucumber`](https://github.com/cucumber-rs/cucumber):

```toml
[dev-dependencies]
cucumber = "0.23"
tokio = { version = "1", features = ["macros", "rt-multi-thread"] }

[[test]]
name = "cucumber"
harness = false        # cucumber ships its own runner
```

```gherkin
# tests/features/account.feature
Feature: Withdrawals
  Scenario: rejecting an overdraft
    Given an account with balance 100
    When I withdraw 150
    Then the withdrawal is rejected
    And the balance is still 100
```

```rust
// tests/cucumber.rs
use cucumber::{given, when, then, World};

#[derive(Debug, Default, World)]
struct AccountWorld { account: Account, last: Option<Result<(), AccountError>> }

#[given(regex = r"^an account with balance (\d+)$")]
async fn given_balance(w: &mut AccountWorld, n: u64) {
    w.account = Account::with_balance(n);
}

#[when(regex = r"^I withdraw (\d+)$")]
async fn when_withdraw(w: &mut AccountWorld, n: u64) {
    w.last = Some(w.account.withdraw(n));
}

#[then("the withdrawal is rejected")]
async fn then_rejected(w: &mut AccountWorld) {
    assert!(matches!(w.last, Some(Err(_))));
}

#[then(regex = r"^the balance is still (\d+)$")]
async fn then_balance(w: &mut AccountWorld, n: u64) {
    assert_eq!(w.account.balance(), n);
}

#[tokio::main]
async fn main() {
    AccountWorld::run("tests/features").await;
}
```

Run with `cargo test --test cucumber`. The `World` is the per-scenario state; steps match by
regex (or cucumber expressions) and mutate it.

**Choose deliberately:** Gherkin adds a parsing/indirection layer and a separate runner — worth
it only when the `.feature` files are genuinely read by non-developers. For developer-only
behavior, the lightweight Given/When/Then test is clearer and cheaper.

## Tooling: snapshots, runner, coverage, CI

### Snapshot testing (`insta`)

For output too large or structured to hand-write assertions for — serialized structs, rendered text, ASTs. `insta` stores the expected value in a `.snap` file; on change it shows a diff you accept or reject.

```toml
[dev-dependencies]
insta = { version = "1.47", features = ["json"] } # json/yaml/redactions optional
```

```rust
#[test]
fn renders_invoice() {
    let invoice = Invoice::sample();
    insta::assert_debug_snapshot!(invoice);        // Debug repr
    // insta::assert_json_snapshot!(invoice);      // serde_json (needs Serialize)
    // insta::assert_snapshot!(render(&invoice));  // a String
}
```

Workflow:

```bash
cargo install cargo-insta     # one-time
cargo test                    # first run writes .snap.new and fails
cargo insta review            # interactively accept/reject changes
```

Commit `.snap` files — they are the assertions. Use redactions to mask volatile fields (timestamps, ids) so snapshots stay stable.

### Test runner (`cargo nextest`)

A faster runner with clearer output: runs each test in its own process (better isolation), parallelizes harder, and prints a concise summary. It does **not** run doc tests — keep `cargo test --doc` for those.

```bash
cargo install cargo-nextest   # or via taiki-e/install-action in CI

cargo nextest run             # all tests
cargo nextest run -E 'test(parse)'   # filter by expression
cargo nextest run --no-capture
cargo test --doc              # doc tests separately
```

### Coverage (`cargo llvm-cov`)

Source-based coverage via LLVM instrumentation.

```bash
cargo install cargo-llvm-cov          # one-time (or taiki-e/install-action)

cargo llvm-cov                        # summary table
cargo llvm-cov --html                 # open target/llvm-cov/html/index.html
cargo llvm-cov --lcov --output-path lcov.info   # for CI uploaders
cargo llvm-cov nextest                # run coverage through nextest
cargo llvm-cov --fail-under-lines 80  # gate in CI
```

#### Targets — treat as guidance, not a fetish

| Code | Line target |
|---|---|
| Critical business logic | ~100% |
| Public API | 90%+ |
| General code | 80%+ |
| Generated / FFI bindings | exclude |

High coverage of weak assertions proves nothing. Coverage tells you what was *executed*, not what was *checked*.

#### Find risky code: `cargo-crap`

Coverage alone doesn't tell you *where* low coverage matters most. The CRAP metric (Change Risk
Anti-Patterns) combines cyclomatic **complexity** with **coverage** — high-complexity,
low-coverage functions score worst and are where bugs hide. `cargo-crap` reads the lcov file
`cargo llvm-cov` produces:

```bash
cargo binstall cargo-crap                        # or: cargo install cargo-crap
cargo llvm-cov --lcov --output-path lcov.info
cargo crap --lcov lcov.info                       # report the worst offenders
cargo crap --lcov lcov.info --fail-above --threshold 30   # gate in CI
cargo crap --lcov lcov.info --format github               # CI annotations
cargo crap --lcov lcov.info --format pr-comment           # PR comment
```

For a mature codebase prefer **baseline mode** over an absolute threshold — fail only on
*regression*, so quality ratchets up without a big-bang cleanup:

```bash
cargo crap --lcov lcov.info --format json --output baseline.json   # capture once
cargo crap --lcov lcov.info --baseline baseline.json --fail-regression
```

This aims your testing effort at the functions that combine risk and neglect — better signal
than chasing a uniform coverage percentage.

### Mutation testing (`cargo-mutants`)

Coverage proves a line *ran*; it can't prove a test would *notice* if that line were wrong.
Mutation testing does: `cargo-mutants` makes small edits to your code — delete a function body,
flip `<` to `>`, replace a return with a default — rebuilds, and reruns the suite for each. A
mutant that *survives* (tests still pass) is a hole in your assertions.

```bash
cargo install cargo-mutants
cargo mutants                       # mutate the whole crate, report survivors
cargo mutants -f src/parser.rs      # scope to one file
cargo mutants -p my-crate           # only mutants from this workspace package
cargo mutants --list                # list the mutants, run nothing
```

Each mutant lands in a bucket: **caught** (a test failed — good), **missed** (survived — write a
test that kills it), **unviable** (didn't compile), or **timeout**. Aim it at critical logic, not
the whole tree — it rebuilds per mutant, so it's much slower than coverage. Run `--help` for
baseline and CI options.

- **Which tests each mutant runs.** By default only the tests of the mutant's own package.
  Arguments after `--` go to every mutant's `cargo test`, so `-- -p app -p lib` runs both
  packages' tests for each mutant, and a slow binary suite multiplies the run (observed: a 4-hour
  run whose mutants mostly sat in a crate whose own tests take a second). When another package's
  tests really must judge the mutants, use `--test-package <own>,<other>`, naming the mutated
  package too (`--test-package` replaces its tests, it does not add to them: a mutant only the own
  package catches then reads as missed), or `--test-workspace true` for all of them.
- **Waiting for a run.** It takes minutes to hours: wait for it without ending your turn. Run it in
  the foreground where the shell allows no time limit. Otherwise start it in the background, keep
  its PID and wait on it in calls each shorter than the shell's limit (`for _ in $(seq 10); do kill
  -0 "$pid" 2>/dev/null || break; sleep 30; done`, about five minutes), issued again until the PID
  is gone: a wait the limit cut off is not the end of the run. `pgrep -x cargo-mutants` only when
  the PID is lost: it also finds other runs on the machine. Never wait on `pgrep -f <pattern>` from
  a shell whose own command line holds the pattern: it finds itself and never ends.

#### Mutants on a change's diff

To check a change rather than the crate, mutate only the code its diff touches — `-D, --in-diff
<FILE>` ("Include only mutants in code touched by this diff"; observed in cargo-mutants 27.1.0):

```bash
cd <the cargo workspace root>                               # where you run cargo mutants
git diff --relative origin/main...HEAD > /tmp/change.diff   # paths relative to this directory
cargo mutants --in-diff /tmp/change.diff --list             # which mutants the diff selects
cargo mutants --in-diff /tmp/change.diff                    # run them
```

- **The diff's paths must be relative to the cargo workspace root**, not the git root. When the
  workspace sits in a subdirectory of the repository (`cli/`, say), a plain `git diff` writes
  `cli/src/…` paths and cargo-mutants selects nothing: observed in 27.1.0, a repo-root diff of a
  Rust change selected no mutants ("No mutants to filter", exit 0) while the same range with
  `git diff --relative` from the workspace root selected 14. Where the workspace is the git root,
  both are the same.
- **Check the paths before reading zero selected mutants as clean** — cargo-mutants exits 0
  whether the paths missed or the diff truly holds nothing to mutate (it touches only tests,
  comments or attributes, or only deletes lines). Read the `--list` count and the diff's paths
  before reading a run as covered.
- The argument is a file: in 27.1.0 `--in-diff -` is read as a file named `-`, not stdin.
- Write the diff at the commit you test: its lines must match the tree.
- The selection is by touched lines, so a one-line function next to a changed line can come along.
- Each **missed** mutant is a test the change lacks: write the test that fails on it, or name the
  mutant as equivalent (it changes no observable behaviour) with why. The report of the check names
  which test fails without which change.
- This is a check of the change, run while developing it — not a step of the project's gate: a
  whole-tree run per push costs a rebuild per mutant.

### CI (GitHub Actions)

Format and lint gate first (cheap, fail fast), then tests, then coverage.

```yaml
name: ci
on: [push, pull_request]

jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy, rustfmt

      - name: Format
        run: cargo fmt --check
      - name: Clippy
        run: cargo clippy --all-targets -- -D warnings

      - uses: taiki-e/install-action@v2
        with:
          tool: cargo-nextest,cargo-llvm-cov

      - name: Tests
        run: cargo llvm-cov nextest --lcov --output-path lcov.info --fail-under-lines 80
      - name: Doc tests
        run: cargo test --doc
```

`cargo llvm-cov nextest` runs the suite once and produces coverage in the same pass; doc tests run separately because nextest doesn't cover them.
