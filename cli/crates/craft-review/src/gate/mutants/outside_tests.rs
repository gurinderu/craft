//! A workspace whose crate reads a file above it (realm @nick/craft, node #653): its mutants are
//! tested, as cargo-mutants' own copy of the workspace alone would not build; and a baseline that
//! still fails is said with its cause. First over a stand-in that copies as cargo-mutants 27.1.0
//! does — only the `-d` directory, unless `--in-place` —, then over cargo-mutants itself where it
//! is installed.
#![cfg(unix)]

use std::path::Path;
use std::time::Duration;

use super::super::tests::{exe, git};
use super::worker::{self, Came};
use super::{Mutants, join};

/// A checkout whose workspace `ws/` holds a crate reading `data.txt` above it; the branch under
/// review changes `big`, and `main` is the base.
fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(d.join("ws/src")).unwrap();
    std::fs::write(d.join(".gitignore"), "target\n").unwrap();
    std::fs::write(d.join("data.txt"), "hello\n").unwrap();
    std::fs::write(
        d.join("ws/Cargo.toml"),
        "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    let lib = |cmp: &str| {
        format!(
            "pub const DATA: &str = include_str!(\"../../data.txt\");\npub fn big(x: i32) -> bool {{ x {cmp} 10 }}\n#[cfg(test)]\nmod t {{\n    #[test]\n    fn d() {{\n        assert_eq!(super::DATA, \"hello\\n\");\n        assert!(super::big(11));\n    }}\n}}\n"
        )
    };
    std::fs::write(d.join("ws/src/lib.rs"), lib(">")).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["checkout", "-q", "-b", "change"]);
    std::fs::write(d.join("ws/src/lib.rs"), lib(">=")).unwrap();
    git(d, &["commit", "-qam", "feat: big"]);
    dir
}

/// Runs the worker over `top`'s workspace `ws` with `cargo`, and joins it.
fn run(top: &Path, run: &Path, cargo: &str) -> (Came, Vec<serde_json::Value>, String) {
    let dir = run.join("mutants");
    std::fs::create_dir_all(&dir).unwrap();
    let req = worker::Request {
        top: top.to_owned(),
        workspace: "ws".into(),
        base: "main".into(),
        inside: false,
        budget_secs: 300,
        cargo: cargo.into(),
        nix: "nix".into(),
    };
    std::fs::write(
        dir.join(worker::REQUEST),
        serde_json::to_string(&req).unwrap(),
    )
    .unwrap();
    worker::work(&dir).unwrap();
    let came =
        serde_json::from_str(&std::fs::read_to_string(dir.join(worker::RESULT)).unwrap()).unwrap();
    let mut m = Mutants {
        dir: dir.display().to_string(),
        top: top.display().to_string(),
        workspace: "ws".into(),
        base: "main".into(),
        joined: false,
        short: String::new(),
    };
    let (found, line) = join(&mut m, Duration::ZERO);
    (came, found, line.unwrap())
}

const SURVIVED: &str = r#"{"outcomes":[{"scenario":"Baseline","summary":"Success"},{"scenario":{"Mutant":{"name":"src/lib.rs:2:30: replace big -> bool with true","file":"src/lib.rs","function":{"function_name":"big","return_type":"-> bool","span":{"start":{"line":2,"column":1},"end":{"line":2,"column":40}}},"span":{"start":{"line":2,"column":30},"end":{"line":2,"column":38}},"replacement":"true","genre":"FnValue"}},"summary":"MissedMutant"}],"total_mutants":1,"end_time":"t"}"#;
const FAILED: &str = r#"{"outcomes":[{"scenario":"Baseline","summary":"Failure"}],"total_mutants":1,"end_time":"t"}"#;

/// A stand-in cargo-mutants: it copies the `-d` directory alone unless `--in-place`, as 27.1.0
/// does, and its baseline passes only where `../data.txt` is beside that directory; it names the
/// directory it was given in `<bin>/dir`.
fn standin(bin: &Path) -> String {
    std::fs::write(bin.join("ok.json"), SURVIVED).unwrap();
    std::fs::write(bin.join("failed.json"), FAILED).unwrap();
    let script = format!(
        r#"#!/bin/sh
[ "$2" = --version ] && {{ echo 'cargo-mutants 27.1.0'; exit 0; }}
inplace=; out=; d=
while [ $# -gt 0 ]; do case "$1" in -o) out=$2; shift;; -d) d=$2; shift;; --in-place) inplace=1;; esac; shift; done
echo "$d" > '{bin}/dir'
if [ -z "$inplace" ]; then c=$(mktemp -d); cp -R "$d" "$c/ws"; d="$c/ws"; fi
mkdir -p "$out/mutants.out/log"
if [ -f "$d/../data.txt" ]; then cp '{bin}/ok.json' "$out/mutants.out/outcomes.json"; exit 2; fi
echo "error: couldn't read \`src/../../data.txt\`: No such file or directory (os error 2)" > "$out/mutants.out/log/baseline.log"
cp '{bin}/failed.json' "$out/mutants.out/outcomes.json"
exit 4
"#,
        bin = bin.display()
    );
    let path = bin.join("cargo");
    exe::write_executable(&path, &script).unwrap();
    path.display().to_string()
}

#[test]
fn a_crate_reading_a_file_above_its_workspace_has_its_mutants_tested_in_a_copy_of_the_checkout() {
    let (top, dir, bin) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (came, found, line) = run(top.path(), dir.path(), &standin(bin.path()));
    assert_eq!(came, Came::Exited { code: Some(2) }, "{line}");
    assert_eq!(found.len(), 1, "{line}");
    assert_eq!(found[0]["file"], "ws/src/lib.rs");
    assert!(line.contains("1 survived of 1 tested"), "{line}");
    let given = std::fs::read_to_string(bin.path().join("dir")).unwrap();
    assert!(
        given.trim().starts_with(&dir.path().display().to_string()),
        "the run's own copy is mutated, never the checkout: {given}"
    );
    assert!(
        !dir.path().join("mutants").join(worker::TREE).exists(),
        "the copy is removed once the run ends"
    );
}

#[test]
fn a_baseline_that_still_fails_is_said_with_the_cause_its_log_gives() {
    let (top, dir, bin) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    std::fs::remove_file(top.path().join("data.txt")).unwrap();
    let (came, found, line) = run(top.path(), dir.path(), &standin(bin.path()));
    assert_eq!(came, Came::Exited { code: Some(4) });
    assert!(found.is_empty());
    assert!(
        line.contains("error: couldn't read `src/../../data.txt`: No such file or directory")
            && line.contains("baseline.log"),
        "{line}"
    );
}

/// Over cargo-mutants itself, where the cargo on the PATH has it; elsewhere it says it was skipped.
#[test]
fn cargo_mutants_itself_tests_the_mutants_of_a_crate_reading_above_its_workspace() {
    let has = std::process::Command::new("cargo")
        .args(["mutants", "--version"])
        .output()
        .is_ok_and(|o| o.status.success());
    if !has {
        #[expect(
            clippy::print_stdout,
            reason = "a skipped case says so in the test's output"
        )]
        {
            println!("skipped: cargo-mutants is not installed where this test's cargo runs");
        }
        return;
    }
    let (top, dir) = (repo(), tempfile::tempdir().unwrap());
    let (came, found, line) = run(top.path(), dir.path(), "cargo");
    assert_eq!(came, Came::Exited { code: Some(2) }, "{line}");
    assert!(line.contains("survived of 3 tested"), "{line}");
    assert!(
        found.iter().all(|f| f["file"] == "ws/src/lib.rs") && !found.is_empty(),
        "{found:?}"
    );
}
