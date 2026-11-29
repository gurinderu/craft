# Tooling: snapshots, runner, coverage, CI

## Snapshot testing (`insta`)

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

## Test runner (`cargo nextest`)

A faster runner with clearer output: runs each test in its own process (better isolation), parallelizes harder, and prints a concise summary. It does **not** run doc tests — keep `cargo test --doc` for those.

```bash
cargo install cargo-nextest   # or via taiki-e/install-action in CI

cargo nextest run             # all tests
cargo nextest run -E 'test(parse)'   # filter by expression
cargo nextest run --no-capture
cargo test --doc              # doc tests separately
```

## Coverage (`cargo llvm-cov`)

Source-based coverage via LLVM instrumentation.

```bash
cargo install cargo-llvm-cov          # one-time (or taiki-e/install-action)

cargo llvm-cov                        # summary table
cargo llvm-cov --html                 # open target/llvm-cov/html/index.html
cargo llvm-cov --lcov --output-path lcov.info   # for CI uploaders
cargo llvm-cov nextest                # run coverage through nextest
cargo llvm-cov --fail-under-lines 80  # gate in CI
```

### Targets — treat as guidance, not a fetish

| Code | Line target |
|---|---|
| Critical business logic | ~100% |
| Public API | 90%+ |
| General code | 80%+ |
| Generated / FFI bindings | exclude |

High coverage of weak assertions proves nothing. Coverage tells you what was *executed*, not what was *checked*.

### Find risky code: `cargo-crap`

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

## Mutation testing (`cargo-mutants`)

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

### Mutants on a change's diff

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

## CI (GitHub Actions)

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
