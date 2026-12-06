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

/// The request for `top`'s workspace `ws` with `cargo`, its copy made under `run/scratch`.
fn request(top: &Path, run: &Path, cargo: &str, budget_secs: u64) -> worker::Request {
    std::fs::create_dir_all(run.join("mutants")).unwrap();
    std::fs::create_dir_all(run.join("scratch")).unwrap();
    worker::Request {
        top: top.to_owned(),
        workspace: "ws".into(),
        base: "main".into(),
        inside: false,
        budget_secs,
        cargo: cargo.into(),
        nix: "nix".into(),
        scratch: Some(run.join("scratch")),
    }
}

/// A copy under `run/scratch` named for a process that ran and is gone.
fn left_by_a_gone_worker(run: &Path) -> std::path::PathBuf {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = child.id();
    let who = craft_store::process_identity::query(pid).unwrap().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    let stale = run
        .join("scratch")
        .join(format!("craft-mutants-{pid}-{who}-0"));
    std::fs::create_dir_all(stale.join("cli/target")).unwrap();
    stale
}

/// The copies left under `run/scratch`.
fn left(run: &Path) -> usize {
    std::fs::read_dir(run.join("scratch")).unwrap().count()
}

/// Runs the worker over `top`'s workspace `ws` with `cargo`, and joins it.
fn run(top: &Path, run: &Path, cargo: &str) -> (Came, Vec<serde_json::Value>, String) {
    let dir = run.join("mutants");
    let req = request(top, run, cargo, 300);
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
stat -c %a "$(dirname "$(dirname "$d")")" > '{bin}/mode'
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
    let stale = left_by_a_gone_worker(dir.path());
    let (came, found, line) = run(top.path(), dir.path(), &standin(bin.path()));
    assert!(
        !stale.exists(),
        "the worker sweeps a copy a gone worker left"
    );
    assert_eq!(came, Came::Exited { code: Some(2) }, "{line}");
    assert_eq!(found.len(), 1, "{line}");
    assert_eq!(found[0]["file"], "ws/src/lib.rs");
    assert!(line.contains("1 survived of 1 tested"), "{line}");
    let given = std::fs::read_to_string(bin.path().join("dir")).unwrap();
    assert!(
        given
            .trim()
            .starts_with(&dir.path().join("scratch").display().to_string()),
        "the worker's own copy is mutated, never the checkout: {given}"
    );
    assert_eq!(
        std::fs::read_to_string(bin.path().join("mode"))
            .unwrap()
            .trim(),
        "700",
        "the copy sits in a directory only its user reaches"
    );
    assert_eq!(left(dir.path()), 0, "the copy is removed once the run ends");
}

/// A cargo-mutants that answers its version and otherwise sleeps.
fn sleeper(bin: &Path) -> String {
    let path = bin.join("cargo");
    exe::write_executable(
        &path,
        "#!/bin/sh\n[ \"$2\" = --version ] && { echo 'cargo-mutants 27.1.0'; exit 0; }\nsleep 30\n",
    )
    .unwrap();
    path.display().to_string()
}

#[test]
fn the_budget_counts_from_before_the_copy() {
    let (top, dir, bin) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    let began = std::time::Instant::now();
    let start = began.checked_sub(Duration::from_secs(60)).unwrap();
    let (came, copy) = worker::run(&dir.path().join("mutants"), &req, start);
    assert!(
        matches!(came, Came::TimedOut { secs } if secs >= 60),
        "{came:?}"
    );
    assert!(
        began.elapsed() < Duration::from_secs(15),
        "the time spent before cargo-mutants started is no part of the budget's count"
    );
    assert_eq!(
        left(dir.path()),
        1,
        "the copy outlives the run, for its result to be written first"
    );
    drop(copy);
    assert_eq!(left(dir.path()), 0);
}

#[test]
fn a_copy_no_later_worker_sweeps_is_named_in_the_report() {
    let (top, dir, bin) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let cargo = standin(bin.path());
    super::scratch::NO_IDENTITY.with(|n| n.set(true));
    let (came, _, line) = run(top.path(), dir.path(), &cargo);
    super::scratch::NO_IDENTITY.with(|n| n.set(false));
    assert_eq!(came, Came::Exited { code: Some(2) }, "{line}");
    assert!(
        line.contains("1 survived of 1 tested")
            && line.contains("no later worker removes its copy of the checkout")
            && line.contains("-unknown-"),
        "{line}"
    );
    let (_, _, line) = run(top.path(), dir.path(), &cargo);
    assert!(!line.contains("no later worker"), "{line}");
}

#[test]
fn a_worker_that_panics_after_its_copy_leaves_no_copy() {
    let (top, dir, bin) = (
        repo(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let req = request(top.path(), dir.path(), &sleeper(bin.path()), 30);
    let mutants = dir.path().join("mutants");
    worker::PANIC_AFTER_COPY.with(|p| p.set(true));
    let ran = std::panic::catch_unwind(|| worker::run(&mutants, &req, std::time::Instant::now()));
    worker::PANIC_AFTER_COPY.with(|p| p.set(false));
    assert!(ran.is_err(), "it panicked");
    assert_eq!(left(dir.path()), 0, "its copy went as it unwound");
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
