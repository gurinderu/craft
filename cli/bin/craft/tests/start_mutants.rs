//! How a review's start runs the change's mutants (realm @nick/craft, nodes #645, #648): this binary
//! is their worker, its hidden `__craft-mutants` command writing what it came to; the reviewer's
//! profile's `[mutants]` turns them off or names their budget, and `--no-gate` runs none. The gate's
//! cargo and cargo-mutants are a stand-in on the PATH; HOME is a private temporary directory, off
//! any shared one.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;
#[path = "../../../test-support/private_tmp.rs"]
mod private_tmp;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// A cargo whose every command passes, `mutants --version` answering as cargo-mutants.
const CARGO: &str = "#!/bin/sh\n[ \"$1 $2\" = 'mutants --version' ] && { echo 'cargo-mutants 27.1.0'; exit 0; }\nexit 0\n";

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// A Cargo package under `t` whose branch changes `src/lib.rs` over `origin/main`, its reviewer's
/// profile holding `mutants` as its `[mutants]` section; the checkout and the home.
fn package(t: &Path, mutants: &str) -> (PathBuf, PathBuf) {
    let (code, home) = (t.join("repo"), t.join("home"));
    std::fs::set_permissions(t, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    std::fs::create_dir_all(code.join("src")).unwrap();
    // A home and a `.craft` only their user may write, as the mutants' copies need (realm
    // @nick/craft, node #653).
    for d in [&home, &home.join(".craft")] {
        std::fs::create_dir_all(d).unwrap();
        std::fs::set_permissions(d, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    }
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(
        code.join("Cargo.toml"),
        "[package]\nname = \"f\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["commit", "-qam", "feat: f"]);
    // `init --write` writes the `[mutants]` section itself, from its own flags.
    let flags: &[&str] = match mutants {
        "off = true" => &["--mutants", "off"],
        "budget_secs = 77" => &["--mutants-budget", "77"],
        _ => &[],
    };
    let mut args = vec!["init", "--write", "--cwd", code.to_str().unwrap()];
    args.extend(flags);
    let out = craft(t, &args);
    assert!(out.status.success(), "{out:?}");
    (code, home)
}

/// craft with the stand-in cargo first on the PATH, HOME `t/home`.
fn craft(t: &Path, args: &[&str]) -> Output {
    let bin = t.join("bin");
    if !bin.join("cargo").exists() {
        std::fs::create_dir_all(&bin).unwrap();
        common::write_executable(&bin.join("cargo"), CARGO).unwrap();
    }
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .env("HOME", t.join("home"))
        .env("PATH", path)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap()
}

/// The state of the run `review start` opened over `code` with `extra`, and its directory.
fn started(t: &Path, code: &Path, extra: &[&str]) -> (Value, PathBuf) {
    let run = t.join("run");
    let mut args = vec!["review", "start", "--no-recall", "--cwd"];
    args.extend([code.to_str().unwrap(), "--run-dir", run.to_str().unwrap()]);
    args.extend(extra);
    let out = craft(t, &args);
    assert!(out.status.success(), "{out:?}");
    let state = std::fs::read_to_string(run.join("state.json")).unwrap();
    (serde_json::from_str(&state).unwrap(), run)
}

fn notes(state: &Value) -> String {
    let all = state["notes"].as_array().unwrap().iter();
    all.filter_map(Value::as_str).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_profiles_budget_reaches_the_worker_this_binary_runs() {
    let tmp = private_tmp::tempdir().unwrap();
    let (code, home) = package(tmp.path(), "budget_secs = 77");
    let (state, run) = started(tmp.path(), &code, &[]);
    assert_eq!(state["gate"]["mutants"]["dir"], json!(run.join("mutants")));
    assert_eq!(state["context"]["mutants"], json!(true));
    let request = std::fs::read_to_string(run.join("mutants/request.json")).unwrap();
    let request: Value = serde_json::from_str(&request).unwrap();
    assert_eq!(request["budgetSecs"], json!(77));
    // The worker is `__craft-mutants`: it writes what it came to, here the stand-in's no outcomes.
    let result = run.join("mutants/result.json");
    let deadline = Instant::now() + Duration::from_secs(30);
    while !result.exists() {
        assert!(Instant::now() < deadline, "the worker wrote no result");
        std::thread::sleep(Duration::from_millis(50));
    }
    let came: Value = serde_json::from_str(&std::fs::read_to_string(result).unwrap()).unwrap();
    assert_eq!(came["ran"], json!("broken"), "{came}");
    // Its copy of the checkout was made in the user's own directory, private to them (realm
    // @nick/craft, node #653), never the shared temp directory.
    for made in [".craft/scratch", ".craft/scratch/mutants"] {
        let made = home.join(made);
        let bits = std::os::unix::fs::PermissionsExt::mode(
            &std::fs::metadata(&made).unwrap().permissions(),
        );
        assert_eq!(bits & 0o777, 0o700, "{}", made.display());
    }
}

#[test]
fn off_in_the_profile_or_no_gate_launches_no_worker_and_says_why() {
    for (mutants, extra, why) in [
        (
            "off = true",
            &[][..],
            "did not run: off in the reviewer's profile",
        ),
        (
            "",
            &["--no-gate"][..],
            "did not run: the run ran no gate of its own",
        ),
    ] {
        let tmp = private_tmp::tempdir().unwrap();
        let (code, _home) = package(tmp.path(), mutants);
        let (state, run) = started(tmp.path(), &code, extra);
        assert!(notes(&state).contains(why), "{why}: {}", notes(&state));
        assert_eq!(state["context"]["mutants"], Value::Null, "{why}");
        assert!(!run.join("mutants/request.json").exists(), "{why}");
    }
}

#[test]
fn the_hidden_worker_command_writes_a_result_for_a_request_it_cannot_read() {
    let tmp = private_tmp::tempdir().unwrap();
    let out = craft(
        tmp.path(),
        &["__craft-mutants", tmp.path().to_str().unwrap()],
    );
    assert!(out.status.success(), "{out:?}");
    let came = std::fs::read_to_string(tmp.path().join("result.json")).unwrap();
    let came: Value = serde_json::from_str(&came).unwrap();
    assert_eq!(came["ran"], json!("broken"));
    assert!(
        came["message"].as_str().unwrap().contains("request.json"),
        "{came}"
    );
}

/// Each repository variable git sets or honours that a hook may hand on, with a value pointing at
/// the checkout: listed here apart from the code's own list, so a variable it drops is caught.
fn hook_vars(code: &Path) -> Vec<(&'static str, std::ffi::OsString)> {
    let git = code.join(".git");
    let at = |p: &Path| p.as_os_str().to_owned();
    vec![
        ("GIT_DIR", at(&git)),
        ("GIT_WORK_TREE", at(code)),
        ("GIT_IMPLICIT_WORK_TREE", "1".into()),
        ("GIT_INDEX_FILE", at(&git.join("index"))),
        ("GIT_OBJECT_DIRECTORY", at(&git.join("objects"))),
        ("GIT_ALTERNATE_OBJECT_DIRECTORIES", at(&git.join("objects"))),
        ("GIT_COMMON_DIR", at(&git)),
        ("GIT_GRAFT_FILE", at(&git.join("info/grafts"))),
        ("GIT_NO_REPLACE_OBJECTS", "1".into()),
        ("GIT_REPLACE_REF_BASE", "refs/replace/".into()),
        ("GIT_PREFIX", "src/".into()),
        ("GIT_SHALLOW_FILE", at(&git.join("shallow"))),
        ("GIT_NAMESPACE", "hook".into()),
        ("GIT_INTERNAL_SUPER_PREFIX", "super/".into()),
    ]
}

/// None of [`hook_vars`] in `env`, as `env` printed it.
fn none_of_the_hooks(env: &str) {
    for (var, _) in hook_vars(Path::new("/")) {
        let set = format!("{var}=");
        assert!(!env.lines().any(|l| l.starts_with(&set)), "{var}: {env}");
    }
}

/// A worker started by a git hook (a linked worktree's sets an absolute `GIT_DIR`) hands none of
/// the hook's repository variables to cargo-mutants, which would hand them to the tests it runs in
/// the copy; and starts it beside the copy, not in the checkout, whose cargo config would apply
/// (realm @nick/craft, node #653).
#[test]
fn the_worker_starts_cargo_mutants_beside_the_copy_with_no_repository_of_a_hook_s() {
    let tmp = private_tmp::tempdir().unwrap();
    let (code, _home) = package(tmp.path(), "");
    // The checkout's toolchain, which rustup reads from the directory cargo starts in.
    std::fs::write(
        code.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"1.99.0\"\n",
    )
    .unwrap();
    let (dir, seen) = (tmp.path().join("run/mutants"), tmp.path().join("seen"));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&seen).unwrap();
    let cargo = tmp.path().join("bin/record-cargo");
    common::write_executable(
        &cargo,
        &format!(
            "#!/bin/sh\nenv > '{s}/env'\npwd > '{s}/pwd'\ncat rust-toolchain.toml > '{s}/toolchain' 2>/dev/null\nexit 0\n",
            s = seen.display()
        ),
    )
    .unwrap();
    let scratch = tmp.path().join("scratch");
    let request = json!({"top": code, "workspace": "", "base": "origin/main", "inside": false,
        "budgetSecs": 60, "cargo": cargo, "nix": "nix", "scratch": scratch});
    std::fs::write(dir.join("request.json"), request.to_string()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["__craft-mutants", dir.to_str().unwrap()])
        .env("HOME", tmp.path().join("home"))
        .envs(hook_vars(&code))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let env = std::fs::read_to_string(seen.join("env"))
        .unwrap_or_else(|e| panic!("cargo-mutants was not started ({e}): {out:?}"));
    none_of_the_hooks(&env);
    let pwd = PathBuf::from(std::fs::read_to_string(seen.join("pwd")).unwrap().trim());
    assert!(
        pwd.starts_with(std::fs::canonicalize(&scratch).unwrap()) && !pwd.starts_with(&code),
        "{}",
        pwd.display()
    );
    assert_eq!(
        // Read while cargo-mutants ran: the copy is removed once the worker is done.
        std::fs::read_to_string(seen.join("toolchain"))
            .ok()
            .as_deref(),
        Some("[toolchain]\nchannel = \"1.99.0\"\n"),
        "the checkout's toolchain file selects its toolchain where cargo-mutants starts"
    );
}

/// The probe of cargo-mutants starts outside the checkout, whose cargo config (an `[alias]
/// mutants`) would answer for it, and hands it none of a hook's repository variables (realm
/// @nick/craft, node #653).
#[test]
fn the_probe_starts_outside_the_checkout_with_no_repository_of_a_hook_s() {
    let tmp = private_tmp::tempdir().unwrap();
    let (bin, seen) = (tmp.path().join("bin"), tmp.path().join("seen"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&seen).unwrap();
    common::write_executable(
        &bin.join("cargo"),
        &format!(
            "#!/bin/sh\nif [ \"$1 $2\" = 'mutants --version' ]; then env > '{s}/env'; pwd > '{s}/pwd'; cat rust-toolchain.toml > '{s}/toolchain' 2>/dev/null; echo 'cargo-mutants 27.1.0'; fi\nexit 0\n",
            s = seen.display()
        ),
    )
    .unwrap();
    let (code, _home) = package(tmp.path(), "");
    std::fs::write(
        code.join("rust-toolchain.toml"),
        "[toolchain]\nchannel = \"1.99.0\"\n",
    )
    .unwrap();
    let run = tmp.path().join("run");
    let mut args = vec!["review", "start", "--no-recall", "--cwd"];
    args.extend([code.to_str().unwrap(), "--run-dir", run.to_str().unwrap()]);
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(&args)
        .env("HOME", tmp.path().join("home"))
        .env("PATH", path)
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_ROOT")
        .envs(hook_vars(&code))
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let env = std::fs::read_to_string(seen.join("env"))
        .unwrap_or_else(|e| panic!("the probe did not run ({e}): {out:?}"));
    none_of_the_hooks(&env);
    let pwd = PathBuf::from(std::fs::read_to_string(seen.join("pwd")).unwrap().trim());
    let code = std::fs::canonicalize(&code).unwrap();
    assert!(!pwd.starts_with(&code), "{}", pwd.display());
    assert_eq!(
        std::fs::read_to_string(seen.join("toolchain"))
            .ok()
            .as_deref(),
        Some("[toolchain]\nchannel = \"1.99.0\"\n"),
        "the probe answers under the checkout's toolchain, as the run does"
    );
}
