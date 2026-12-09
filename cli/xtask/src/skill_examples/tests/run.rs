//! The check end to end over a scratch checkout, with an example crate of no dependencies, through the real cargo.

use std::path::Path;

use super::super::baseline::FILE;
use super::super::cargo::{CRATE, scratch};
use super::super::{NAME, run};
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{dir, put, run as ran};

const MANIFEST: &str = "[package]\nname = \"examples\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n\n[lib]\npath = \"lib.rs\"\n";
const LOCK: &str = "version = 4\n\n[[package]]\nname = \"examples\"\nversion = \"0.0.0\"\n";

const SKILL: &str = "# A skill

```rust
fn good() -> u8 { 1 }
```

```rust
fn fragment() -> Thing { make() }
```

```rust
fn wrong() -> u8 {
    \"x\"
}
```

```rust
let a = x.unwrap(); // ✗ panics
```

```rust,compile_fail,E0382
fn moved() { let s = String::new(); drop(s); drop(s); }
```

```text
not rust
```
";

const SUSPECT: &str = r#"{"suspects": [{"file": "skills/a/SKILL.md", "code": "E0308", "line": "\"x\"", "reason": "a test's"}]}"#;

fn checkout(baseline: &str) -> tempfile::TempDir {
    let root = dir();
    put(root.path(), &format!("{CRATE}/Cargo.toml"), MANIFEST);
    put(root.path(), &format!("{CRATE}/Cargo.lock"), LOCK);
    put(root.path(), FILE, baseline);
    put(root.path(), "skills/a/SKILL.md", SKILL);
    put(
        root.path(),
        "skills/a/notes.txt",
        "```rust\nnot read\n```\n",
    );
    root
}

fn check(root: &Path) -> crate::scratch::Ran {
    ran(run, root, &[])
}

#[test]
fn checks_each_block_and_passes_when_the_only_suspect_is_in_the_baseline() {
    let root = checkout(SUSPECT);
    let got = check(root.path());
    assert_eq!(got.code, PASSED, "{}{}", got.out, got.err);
    assert!(
        got.out
            .starts_with("5 rust blocks in skills/: 4 checked, 1 skipped\n"),
        "{}",
        got.out
    );
    assert!(
        got.out
            .contains("skipped   1  an anti-pattern: a line marked ✗"),
        "{}",
        got.out
    );
    assert!(got.out.contains("passed    2\n"), "{}", got.out);
    assert!(
        got.out
            .contains("failed    2\n      1  fragment\n      1  SUSPECT\n"),
        "{}",
        got.out
    );
    assert!(
        got.out
            .contains("SUSPECT               skills/a/SKILL.md:13: E0308 mismatched types"),
        "{}",
        got.out
    );
    assert!(
        scratch(root.path())
            .join("tests/skill_example_004.rs")
            .is_file()
    );
    assert!(
        !scratch(root.path())
            .join("tests/skill_example_005.rs")
            .exists()
    );
}

#[test]
fn a_suspect_outside_the_baseline_and_a_stale_entry_fail() {
    let root = checkout(r#"{"suspects": []}"#);
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(
        got.err
            .contains("FAIL  SUSPECT not in the baseline: skills/a/SKILL.md E0308 at `\"x\"`"),
        "{}",
        got.err
    );
    let stale = SUSPECT.replace("E0308", "E0599");
    put(root.path(), FILE, &stale);
    let got = check(root.path());
    assert!(
        got.err.contains("baseline entry no longer occurs"),
        "{}",
        got.err
    );
}

#[test]
fn an_unreadable_baseline_fails_before_cargo_runs() {
    let root = checkout("{");
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(got.err.starts_with(&format!("FAIL  {FILE}")), "{}", got.err);
    assert!(!scratch(root.path()).exists());
}

#[test]
fn a_crate_cargo_cannot_build_fails_the_check() {
    let root = checkout(SUSPECT);
    put(root.path(), &format!("{CRATE}/Cargo.lock"), "version = 4\n");
    let got = check(root.path());
    assert_eq!(got.code, FAILED);
    assert!(
        got.err.contains("cargo check could not check the examples"),
        "{}",
        got.err
    );
}

#[test]
fn takes_no_arguments() {
    let root = checkout(SUSPECT);
    let got = ran(run, root.path(), &["x"]);
    assert_eq!(got.code, USAGE);
    assert!(got.err.starts_with(&format!("{NAME}: takes no arguments")));
}
