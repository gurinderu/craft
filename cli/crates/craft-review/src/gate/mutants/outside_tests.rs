//! A workspace whose crate reads a file above it (realm @nick/craft, node #653): its mutants are
//! tested, as cargo-mutants' own copy of the workspace alone would not build; and a baseline that
//! still fails is said with its cause. First over a stand-in that copies as cargo-mutants 27.1.0
//! does — only the `-d` directory, unless `--in-place` —, then over cargo-mutants itself where it
//! is installed.
#![cfg(unix)]

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::super::tests::{exe, git};
use super::worker::{self, Came};
use super::{Mutants, join};

/// A checkout whose workspace `ws/` holds a crate reading `data.txt` above it and whose test asks
/// git for its files, an untracked `ws/extra.txt` among them; the branch under review changes
/// `big`, and `main` is the base.
pub(super) fn repo() -> tempfile::TempDir {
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
            "pub const DATA: &str = include_str!(\"../../data.txt\");\npub fn big(x: i32) -> bool {{ x {cmp} 10 }}\n#[cfg(test)]\nmod t {{\n    #[test]\n    fn d() {{\n        assert_eq!(super::DATA, \"hello\\n\");\n        assert!(super::big(11));\n        let listed = std::process::Command::new(\"git\").args([\"ls-files\"]).output().unwrap();\n        let listed = String::from_utf8(listed.stdout).unwrap();\n        assert!(listed.lines().any(|l| l == \"extra.txt\"), \"{{listed}}\");\n    }}\n}}\n"
        )
    };
    std::fs::write(d.join("ws/src/lib.rs"), lib(">")).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["checkout", "-q", "-b", "change"]);
    std::fs::write(d.join("ws/src/lib.rs"), lib(">=")).unwrap();
    git(d, &["commit", "-qam", "feat: big"]);
    std::fs::write(d.join("ws/extra.txt"), "not yet committed\n").unwrap();
    dir
}

/// The request for `top`'s workspace `ws` with `cargo`, its copy made under `run/scratch`.
pub(super) fn request(top: &Path, run: &Path, cargo: &str, budget_secs: u64) -> worker::Request {
    // Private whatever the umask: the copies' way must be (realm @nick/craft, node #653).
    std::fs::set_permissions(run, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::create_dir_all(run.join("mutants")).unwrap();
    worker::Request {
        exact: false,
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
    let link = std::fs::read_link("/proc/self/ns/pid").unwrap();
    let ns = link
        .to_str()
        .unwrap()
        .trim_start_matches("pid:[")
        .trim_end_matches(']')
        .to_owned();
    let stale = run
        .join("scratch")
        .join(format!("craft-mutants-{pid}-{who}-{ns}-0"));
    std::fs::create_dir_all(stale.join("cli/target")).unwrap();
    std::fs::set_permissions(
        run.join("scratch"),
        std::os::unix::fs::PermissionsExt::from_mode(0o700),
    )
    .unwrap();
    stale
}

/// The copies left under `run/scratch`.
pub(super) fn left(run: &Path) -> usize {
    std::fs::read_dir(run.join("scratch")).map_or(0, Iterator::count)
}

/// Runs the worker over `top`'s workspace `ws` with `cargo`, and joins it.
pub(super) fn run(top: &Path, run: &Path, cargo: &str) -> (Came, Vec<serde_json::Value>, String) {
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
        exact: false,
        dir: dir.display().to_string(),
        top: top.display().to_string(),
        workspace: "ws".into(),
        base: "main".into(),
        joined: false,
        short: String::new(),
        ..Mutants::default()
    };
    let (found, line) = join(&mut m, Duration::ZERO);
    (came, found, line.unwrap())
}

const SURVIVED: &str = r#"{"outcomes":[{"scenario":"Baseline","summary":"Success"},{"scenario":{"Mutant":{"name":"src/lib.rs:2:30: replace big -> bool with true","file":"src/lib.rs","function":{"function_name":"big","return_type":"-> bool","span":{"start":{"line":2,"column":1},"end":{"line":2,"column":40}}},"span":{"start":{"line":2,"column":30},"end":{"line":2,"column":38}},"replacement":"true","genre":"FnValue"}},"summary":"MissedMutant"}],"total_mutants":1,"end_time":"t"}"#;
const FAILED: &str = r#"{"outcomes":[{"scenario":"Baseline","summary":"Failure"}],"total_mutants":1,"end_time":"t"}"#;

/// A stand-in cargo-mutants: it copies the `-d` directory alone unless `--in-place`, as 27.1.0
/// does, and its baseline passes only where `../data.txt` is beside that directory and git, asked
/// there, lists the checkout's untracked `extra.txt`, as the crate's own test asks it; it names the
/// directory it was given in `<bin>/dir`, and keeps the toolchain file beside where it starts in
/// `<bin>/toolchain`.
pub(super) fn standin(bin: &Path) -> String {
    std::fs::write(bin.join("ok.json"), SURVIVED).unwrap();
    std::fs::write(bin.join("failed.json"), FAILED).unwrap();
    let script = format!(
        r#"#!/bin/sh
{answers}inplace=; out=; d=
while [ $# -gt 0 ]; do case "$1" in -o) out=$2; shift;; -d) d=$2; shift;; --in-place) inplace=1;; esac; shift; done
echo "$d" > '{bin}/dir'
[ ! -f rust-toolchain.toml ] || cp rust-toolchain.toml '{bin}/toolchain'
stat -c %a "$(dirname "$(dirname "$d")")" > '{bin}/mode'
if [ -z "$inplace" ]; then c=$(mktemp -d); cp -R "$d" "$c/ws"; d="$c/ws"; fi
mkdir -p "$out/mutants.out/log"
if [ -f "$d/../data.txt" ] && git -C "$d" ls-files | grep -qx extra.txt; then cp '{bin}/ok.json' "$out/mutants.out/outcomes.json"; exit 2; fi
echo "error: couldn't read \`src/../../data.txt\`: No such file or directory (os error 2)" > "$out/mutants.out/log/baseline.log"
cp '{bin}/failed.json' "$out/mutants.out/outcomes.json"
exit 4
"#,
        answers = super::tests::answers(bin, LIST, META),
        bin = bin.display()
    );
    let path = bin.join("cargo");
    exe::write_executable(&path, &script).unwrap();
    path.display().to_string()
}

/// The fixture's one mutant, and its package's metadata: a library alone.
const LIST: &str = r#"[{"name":"src/lib.rs:2:30: replace big -> bool with true","package":"fx","file":"src/lib.rs"}]"#;
const META: &str =
    r#"{"packages":[{"name":"fx","targets":[{"name":"fx","kind":["lib"]}]}],"version":1}"#;

#[test]
fn a_crate_reading_a_file_above_its_workspace_has_its_mutants_tested_in_a_copy_of_the_checkout() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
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
    assert_eq!(
        worker::COPY_AT_RESULT.get(),
        Some(true),
        "the copy is removed only once the result is written"
    );
    assert!(
        !line.contains("still there") && !line.ends_with("; "),
        "{line}"
    );
}

/// The toolchain file carried is the checkout's, as rustup reads it there — one the copy leaves
/// out, an ignored file, among them —, beside the copy where cargo-mutants starts.
#[test]
fn the_checkout_s_toolchain_file_is_carried_beside_the_copy_even_where_the_copy_leaves_it_out() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    std::fs::write(
        top.path().join(".gitignore"),
        "target\nrust-toolchain.toml\n",
    )
    .unwrap();
    std::fs::write(
        top.path().join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"x\"\n",
    )
    .unwrap();
    let (_, _, line) = run(top.path(), dir.path(), &standin(bin.path()));
    assert_eq!(
        std::fs::read_to_string(bin.path().join("toolchain"))
            .ok()
            .as_deref(),
        Some("[toolchain]\nchannel = \"x\"\n"),
        "{line}"
    );
}

/// A cargo-mutants that answers its version and otherwise sleeps.
pub(super) fn sleeper(bin: &Path) -> String {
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
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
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
fn a_worker_that_panics_after_its_copy_leaves_no_copy() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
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
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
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
        // Written to the process's stderr, not through `eprintln!`, which the test harness keeps
        // from a passing test's output: a skip shows wherever the suite runs, CI's `rust` job
        // among them, which installs no cargo-mutants. The stand-in tests above hold the same
        // behaviour there.
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: cargo-mutants is not installed where this test's cargo runs, so the real run over a crate reading above its workspace was not made\n",
        ));
        return;
    }
    let (top, dir) = (repo(), crate::gate::tests::private_tmp::tempdir().unwrap());
    let status = || {
        let out = std::process::Command::new("git")
            .args(["status", "--porcelain", "--ignored"])
            .current_dir(top.path())
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap()
    };
    let before = (
        status(),
        std::fs::read(top.path().join("ws/src/lib.rs")).unwrap(),
    );
    let (came, found, line) = run(top.path(), dir.path(), "cargo");
    assert_eq!(came, Came::Exited { code: Some(2) }, "{line}");
    assert_eq!(
        (
            status(),
            std::fs::read(top.path().join("ws/src/lib.rs")).unwrap()
        ),
        before,
        "the checkout is neither mutated nor built in"
    );
    assert!(line.contains("survived of 3 tested"), "{line}");
    assert!(
        found.iter().all(|f| f["file"] == "ws/src/lib.rs") && !found.is_empty(),
        "{found:?}"
    );
}

#[test]
fn cargo_mutants_starts_beside_the_copy_with_its_paths_whole_and_no_repository_of_the_caller_s() {
    let mut req = worker::Request {
        exact: false,
        top: PathBuf::from("/checkout"),
        workspace: "ws".into(),
        base: "main".into(),
        inside: false,
        budget_secs: 30,
        cargo: "cargo".into(),
        nix: "nix".into(),
        scratch: None,
    };
    let (dir, tree) = (Path::new("run/mutants"), Path::new("/scratch/copy-1/tree"));
    let out = dir.join("runs/1");
    let (program, cmd) = super::command::mutants(&req, (dir, tree, &out), &[]);
    assert_eq!(program, "cargo");
    assert_eq!(
        cmd.get_current_dir(),
        Some(Path::new("/scratch/copy-1")),
        "not the checkout, whose cargo config would apply"
    );
    let args: Vec<String> = cmd
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let here = std::env::current_dir().unwrap();
    for (flag, at) in [
        ("--in-diff", here.join("run/mutants/change.diff")),
        ("-o", here.join("run/mutants/runs/1")),
        ("-d", PathBuf::from("/scratch/copy-1/tree/ws")),
    ] {
        let i = args.iter().position(|a| a == flag).unwrap();
        assert_eq!(args[i + 1], at.display().to_string(), "{flag}");
    }
    let removed: Vec<&std::ffi::OsStr> = cmd
        .get_envs()
        .filter(|(_, v)| v.is_none())
        .map(|(k, _)| k)
        .collect();
    for var in [
        "GIT_DIR",
        "GIT_WORK_TREE",
        "GIT_INDEX_FILE",
        "GIT_COMMON_DIR",
    ] {
        assert!(removed.contains(&std::ffi::OsStr::new(var)), "{var}");
    }
    let target = cmd
        .get_envs()
        .find(|(k, _)| *k == "CARGO_TARGET_DIR")
        .and_then(|(_, v)| v);
    assert_eq!(
        target,
        Some(std::ffi::OsStr::new("/scratch/copy-1/target")),
        "its builds beside the copy, not in a target directory the caller's environment names"
    );
    let ceiling = |cmd: &std::process::Command| {
        cmd.get_envs()
            .find(|(k, _)| *k == "GIT_CEILING_DIRECTORIES")
            .and_then(|(_, v)| v)
            .map(std::ffi::OsStr::to_owned)
    };
    let bound = Some(std::ffi::OsString::from("/scratch/copy-1:/scratch"));
    assert_eq!(
        ceiling(&cmd),
        bound,
        "git started there or in the copy looks for no repository above them"
    );
    req.inside = true;
    let (program, cmd) = super::command::mutants(&req, (dir, tree, &out), &[]);
    assert_eq!(program, "nix");
    let args: Vec<String> = cmd
        .get_args()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let flake = args
        .iter()
        .position(|a| a == "--no-write-lock-file")
        .unwrap()
        + 1;
    assert_eq!(
        args[flake], "/checkout",
        "the checkout's flake, named whole"
    );
    assert!(
        cmd.get_envs().any(|(k, v)| k == "CARGO_TARGET_DIR"
            && v == Some(std::ffi::OsStr::new("/scratch/copy-1/target"))),
        "in the dev shell too"
    );
    assert_eq!(ceiling(&cmd), bound, "the dev shell's hook too");
}

#[test]
fn a_cargo_that_cannot_start_is_missing_or_broken_by_why() {
    let (top, dir, bin) = (
        repo(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let mutants = dir.path().join("mutants");
    let absent = bin.path().join("no-cargo");
    let req = request(top.path(), dir.path(), absent.to_str().unwrap(), 30);
    let (came, _) = worker::run(&mutants, &req, std::time::Instant::now());
    assert_eq!(came, Came::Missing);
    let unrunnable = bin.path().join("cargo");
    std::fs::write(&unrunnable, "not a program").unwrap();
    let req = request(top.path(), dir.path(), unrunnable.to_str().unwrap(), 30);
    let (came, _) = worker::run(&mutants, &req, std::time::Instant::now());
    assert!(
        matches!(&came, Came::Broken { message } if message.contains("could not start")),
        "{came:?}"
    );
}
