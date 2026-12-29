//! The plugin root a `craft` binary's prompts name. A released binary is fetched to
//! `~/.craft/bin/<version>/craft`, outside any craft checkout, so looking above itself finds no root;
//! the driver hands it one with `--craft-root`, which wins over that walk and is kept in the run's
//! state, so submit renders its later prompts with the same root.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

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

/// A repository whose `origin/main` is its first commit, with a Rust file added after it.
fn repo(d: &Path) {
    git(d, &["init", "-q", "-b", "main"]);
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: add f"]);
}

/// A plugin root as an installed copy holds it: its manifest, naming `version`.
fn plugin(d: &Path, version: &str) {
    std::fs::create_dir_all(d.join(".claude-plugin")).unwrap();
    std::fs::write(
        d.join(".claude-plugin/plugin.json"),
        format!(r#"{{"name":"craft","version":"{version}"}}"#),
    )
    .unwrap();
}

/// The built binary copied to `dir/bin/<v>/craft`, as the fetcher lays it out: no checkout above it.
///
/// A `cp` child makes the copy, not `std::fs::copy`. A write handle opened in this process is
/// inherited by any child another test thread forks meanwhile, and stays open until that child execs,
/// so running the copy fails with ETXTBSY. A rename would not help: the leaked handle points at the
/// inode. Opened only inside `cp`, the handle is closed by the time `cp` exits.
fn fetched(dir: &Path) -> PathBuf {
    let bin = dir.join("bin/9.9.9/craft");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    let ok = Command::new("cp")
        .arg(env!("CARGO_BIN_EXE_craft"))
        .arg(&bin)
        .status()
        .unwrap();
    assert!(ok.success(), "cp of the built binary");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

/// `review start` by `exe` over `repo`, with `root` as `--craft-root` when given, then the scout's
/// answer submitted: the first lens prompt and the context the run's state keeps.
fn start(exe: &Path, repo: &Path, run: &Path, root: Option<&Path>) -> (String, Value) {
    let mut cmd = Command::new(exe);
    // Never the machine's own code graph (realm @nick/craft, node #529).
    cmd.env("CRAFT_CODE_GRAPH", "");
    cmd.args(["review", "start", "--cwd"])
        .arg(repo)
        .arg("--run-dir")
        .arg(run)
        .env_remove("CRAFT_ROOT");
    if let Some(r) = root {
        cmd.arg("--craft-root").arg(r);
    }
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let step: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(step["tasks"][0]["id"], "scout-rust");
    // The project's memory is recalled beside the scout by default.
    assert_eq!(step["tasks"][1]["id"], "memory-recall");
    // The scout's answer, through the binary, brings a lens carrying an external catalogue path.
    let scout = r#"{"scout-rust": {"sizeBucket": "small", "lenses": ["reconciler"], "isLibrary": false,
        "securitySensitive": false, "intent": "", "churn": [], "repoRules": [], "notes": ""},
        "memory-recall": {"backend": "none", "why": "no memory configured", "decisions": []}}"#;
    let answers = run.with_extension("answers.json");
    std::fs::write(&answers, scout).unwrap();
    let out = Command::new(exe)
        .env("CRAFT_CODE_GRAPH", "")
        .args(["review", "submit", "--run"])
        .arg(run)
        .arg("--answers")
        .arg(&answers)
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let step: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(step["tasks"][0]["id"], "lens-rust-reconciler-r1");
    let prompt = std::fs::read_to_string(step["tasks"][0]["promptFile"].as_str().unwrap()).unwrap();
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    (prompt, state["context"].clone())
}

#[test]
fn a_fetched_binary_given_the_root_names_the_real_catalogue_paths() {
    let tmp = tempfile::tempdir().unwrap();
    let (code, root) = (tmp.path().join("repo"), tmp.path().join("plugin"));
    std::fs::create_dir_all(&code).unwrap();
    repo(&code);
    plugin(&root, "1.2.3");
    let exe = fetched(tmp.path());

    let (bare, context) = start(&exe, &code, &tmp.path().join("run-bare"), None);
    assert_eq!(
        context["craftRoot"],
        Value::Null,
        "nothing above the binary"
    );
    assert!(
        bare.contains("`${CLAUDE_PLUGIN_ROOT}/skills/distributed-races/catalogue.md`.")
            && !bare.contains("plugins/cache"),
        "without a root only the plugin variable is named: {bare}"
    );

    let (given, context) = start(&exe, &code, &tmp.path().join("run"), Some(&root));
    let root = root.display().to_string();
    assert_eq!(
        (&context["craftRoot"], &context["craftVersion"]),
        (&Value::from(root.clone()), &Value::from("1.2.3")),
        "the root and its version are kept in state.json for submit"
    );
    assert!(
        given.contains(&format!("`{root}/skills/distributed-races/catalogue.md`, `${{CLAUDE_PLUGIN_ROOT}}/skills/distributed-races/catalogue.md`, `${{CLAUDE_CONFIG_DIR:-$HOME/.claude}}/plugins/cache/craft/craft-review/1.2.3/skills/distributed-races/catalogue.md`, `${{CLAUDE_CONFIG_DIR:-$HOME/.claude}}/plugins/cache/craft/craft/1.2.3/skills/distributed-races/catalogue.md`")),
        "{given}"
    );
}

#[test]
fn the_given_root_wins_over_the_checkout_above_the_binary() {
    let tmp = tempfile::tempdir().unwrap();
    let (code, root) = (tmp.path().join("repo"), tmp.path().join("plugin"));
    std::fs::create_dir_all(&code).unwrap();
    repo(&code);
    plugin(&root, "1.2.3");
    // The built binary sits in this checkout's target/, under its own manifest.
    let exe = Path::new(env!("CARGO_BIN_EXE_craft"));
    let (_, context) = start(exe, &code, &tmp.path().join("run"), Some(&root));
    assert_eq!(
        context["craftRoot"],
        Value::from(root.display().to_string())
    );
}

/// The gate `review start` ran over the fixture, with `extra` arguments, as its state keeps it.
fn gate_of(extra: &[&str]) -> Value {
    state_of(extra)["gate"].clone()
}

#[test]
fn a_launchers_degraded_recall_handed_on_is_kept_even_when_it_starts_with_a_dash() {
    let state = state_of(&["--no-gate", "--recall-degraded=-q refused: q required"]);
    assert_eq!(
        state["memory"]["source"]["recallDegraded"], "-q refused: q required",
        "{}",
        state["memory"]
    );
}

#[test]
fn recall_degraded_is_taken_only_with_an_equals_sign_a_text_and_no_recall() {
    // Space-separated, it would take the next flag as its text: refused, as a missing value is.
    for extra in [
        &["--no-recall", "--recall-degraded", "--no-gate"][..],
        &["--no-recall", "--recall-degraded", "-q refused"][..],
        // A plain text, space-separated: only `require_equals` refuses it.
        &["--no-recall", "--recall-degraded", "kg refused"][..],
        &["--no-recall", "--recall-degraded="][..],
        &["--no-recall", "--recall-degraded= \u{1b} "][..],
        &["--recall-degraded=q refused"][..],
    ] {
        let tmp = tempfile::tempdir().unwrap();
        let code = tmp.path().join("repo");
        std::fs::create_dir_all(&code).unwrap();
        repo(&code);
        let out = Command::new(env!("CARGO_BIN_EXE_craft"))
            .env("CRAFT_CODE_GRAPH", "")
            .args(["review", "start", "--cwd"])
            .arg(&code)
            .arg("--run-dir")
            .arg(tmp.path().join("run"))
            .args(extra)
            .output()
            .unwrap();
        assert!(!out.status.success(), "{extra:?} was taken");
        assert!(
            !tmp.path().join("run").join("state.json").exists(),
            "{extra:?}"
        );
    }
}

/// The state `review start` wrote over the fixture, with `extra` arguments.
fn state_of(extra: &[&str]) -> Value {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    std::fs::create_dir_all(&code).unwrap();
    repo(&code);
    let run = tmp.path().join("run");
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_CODE_GRAPH", "")
        .args(["review", "start", "--no-recall", "--cwd"])
        .arg(&code)
        .arg("--run-dir")
        .arg(&run)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap()
}

#[test]
fn no_gate_runs_no_tool_on_the_branch_and_says_so() {
    let skipped = gate_of(&["--no-gate"]);
    assert!(skipped["tracks"].is_null(), "{skipped}");
    assert!(
        skipped["skipped"].as_str().unwrap().contains("--no-gate"),
        "{skipped}"
    );
    let ran = gate_of(&[]);
    assert_eq!(ran["tracks"][0]["profile"], "rust", "{ran}");
}

/// A fetched binary over the fixture: `review start --record`, the harness naming `harness` as its
/// plugin root and `start_root` as `--record-root` when given, then the scout's answer submitted
/// with `submit_root` as `--record-root` when given;
/// the root the run's telemetry keeps for its writes after each, and the root the prompts name.
fn filing_roots(
    harness: Option<&Path>,
    start_root: Option<&Path>,
    submit_root: Option<&Path>,
) -> (Value, Value, Value) {
    let home = tempfile::tempdir().unwrap();
    filing_roots_in(home.path(), harness, start_root, submit_root)
}

/// [`filing_roots`] with `home` as the user's home, which holds the plugin cache.
fn filing_roots_in(
    home: &Path,
    harness: Option<&Path>,
    start_root: Option<&Path>,
    submit_root: Option<&Path>,
) -> (Value, Value, Value) {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    std::fs::create_dir_all(&code).unwrap();
    repo(&code);
    let (exe, run) = (fetched(tmp.path()), tmp.path().join("run"));
    let craft = |args: &[&str], root: Option<&Path>| {
        let mut cmd = Command::new(&exe);
        cmd.args(args)
            .env_remove("CRAFT_ROOT")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("XDG_CACHE_HOME")
            .env("HOME", home);
        match harness {
            Some(h) => cmd.env("CLAUDE_PLUGIN_ROOT", h),
            None => cmd.env_remove("CLAUDE_PLUGIN_ROOT"),
        };
        if let Some(r) = root {
            cmd.arg("--record-root").arg(r);
        }
        let out = cmd.output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let filing = std::fs::read_to_string(run.join("filing.json")).unwrap();
        serde_json::from_str::<Value>(&filing).unwrap()["ctx"]["root"].clone()
    };
    let (code, run_dir) = (code.display().to_string(), run.display().to_string());
    let started = craft(
        &[
            "review",
            "start",
            "--no-recall",
            "--no-gate",
            "--record",
            "9.9.9",
            "--cwd",
            &code,
            "--run-dir",
            &run_dir,
        ],
        start_root,
    );
    let state = std::fs::read_to_string(run.join("state.json")).unwrap();
    let prompts_root =
        serde_json::from_str::<Value>(&state).unwrap()["context"]["craftRoot"].clone();
    let answers = tmp.path().join("answers.json");
    std::fs::write(
        &answers,
        r#"{"scout-rust": {"sizeBucket": "small", "lenses": ["errors"], "isLibrary": false,
        "securitySensitive": false, "intent": "", "churn": [], "repoRules": [], "notes": ""}}"#,
    )
    .unwrap();
    let answers = answers.display().to_string();
    let submitted = craft(
        &["review", "submit", "--run", &run_dir, "--answers", &answers],
        submit_root,
    );
    (started, submitted, prompts_root)
}

/// A plugin root as an installed copy holds it when `is_plugin`, else a directory that is none.
fn plugin_with_writer(d: &Path, is_plugin: bool) {
    if is_plugin {
        plugin(d, "1.2.3");
    } else {
        std::fs::create_dir_all(d).unwrap();
    }
}

#[test]
fn a_binary_given_no_root_stamps_the_harness_plugin_when_it_is_one() {
    let tmp = tempfile::tempdir().unwrap();
    let (held, bare) = (tmp.path().join("held"), tmp.path().join("bare"));
    plugin_with_writer(&held, true);
    plugin_with_writer(&bare, false);
    let held_str = Value::from(held.display().to_string());
    assert_eq!(filing_roots(Some(&held), None, None).0, held_str);
    assert_eq!(
        filing_roots(Some(&bare), None, None).0,
        Value::Null,
        "no plugin there"
    );
}

#[test]
fn a_binary_under_no_plugin_stamps_its_own_versions_installed_copy() {
    let home = tempfile::tempdir().unwrap();
    let cache = home.path().join(".claude/plugins/cache/craft");
    let copy = |name: &str, reviews: bool| {
        let root = cache.join(name).join(env!("CARGO_PKG_VERSION"));
        plugin_with_writer(&root, true);
        if reviews {
            std::fs::create_dir_all(root.join("skills/review-rules")).unwrap();
            std::fs::write(root.join("skills/review-rules/SKILL.md"), "rules").unwrap();
        }
        Value::from(root.display().to_string())
    };
    let stamped = |copy: Value| {
        let (started, submitted, prompts_root) = filing_roots_in(home.path(), None, None, None);
        assert_eq!((started, submitted), (copy.clone(), copy));
        assert_eq!(
            prompts_root,
            Value::Null,
            "the prompts keep the binary's own root"
        );
    };
    stamped(copy("craft", true));
    // After the split: the review under its own name, `craft` an empty plugin beside it.
    std::fs::remove_dir_all(cache.join("craft")).unwrap();
    let _empty = copy("craft", false);
    stamped(copy("craft-review", true));
}

/// OpenCode's cached copy of craft's package of this version, as OpenCode 2.x lays it under
/// `home`'s `.cache`, writable by this user alone: one an OpenCode run would take (realm
/// @nick/craft, node #953).
fn opencode_copy(home: &Path) -> PathBuf {
    let version = env!("CARGO_PKG_VERSION");
    let generation = home.join(".cache/opencode/npm/git-craft-a/1");
    let package = generation.join("node_modules/craft-opencode");
    plugin(&package.join("integrations/claude-code"), version);
    std::fs::create_dir_all(package.join("skills/review-rules")).unwrap();
    std::fs::write(package.join("skills/review-rules/SKILL.md"), "rules").unwrap();
    std::fs::write(
        generation.join("package.json"),
        format!(
            r#"{{"dependencies": {{"craft-opencode": "github:gurinderu/craft#opencode-v{version}"}}}}"#
        ),
    )
    .unwrap();
    let ok = Command::new("chmod")
        .args(["-R", "go-w"])
        .arg(home)
        .status()
        .unwrap();
    assert!(ok.success());
    package.join("integrations/claude-code")
}

/// A Claude Code run — `review start` and `submit`, which the Workflow drives — never takes
/// OpenCode's cached copy, laid as an OpenCode run would take it: under no plugin and with no
/// Claude Code copy, it stamps no root and its prompts name none.
#[test]
fn a_claude_code_run_never_takes_opencode_s_cached_copy() {
    let home = tempfile::tempdir().unwrap();
    let copy = opencode_copy(home.path());
    assert!(copy.join(".claude-plugin/plugin.json").is_file());
    let roots = filing_roots_in(home.path(), None, None, None);
    assert_eq!(roots, (Value::Null, Value::Null, Value::Null));
}

#[test]
fn a_run_started_with_no_root_takes_the_one_a_later_submit_names_and_keeps_it() {
    let tmp = tempfile::tempdir().unwrap();
    let held = tmp.path().join("held");
    plugin_with_writer(&held, true);
    let (started, submitted, _) = filing_roots(None, None, Some(&held));
    assert_eq!(
        (started, submitted),
        (Value::Null, Value::from(held.display().to_string()))
    );
}

#[test]
fn the_usage_limit_help_points_a_stopped_run_at_resume() {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_CODE_GRAPH", "")
        .args(["review", "submit", "--help"])
        .output()
        .unwrap();
    let help = String::from_utf8_lossy(&out.stdout);
    let limit = help
        .split("--limit")
        .nth(1)
        .and_then(|s| s.split("--resume").next())
        .unwrap();
    assert!(!limit.contains("without it resumes"), "{limit}");
    assert!(limit.contains("resets"), "{limit}");
}

#[test]
fn a_record_root_stamps_the_run_and_names_nothing_in_the_prompts() {
    let tmp = tempfile::tempdir().unwrap();
    let held = tmp.path().join("held");
    plugin_with_writer(&held, true);
    let (started, _, prompts_root) = filing_roots(None, Some(&held), None);
    assert_eq!(
        (started, prompts_root),
        (Value::from(held.display().to_string()), Value::Null),
        "stamped with it; the prompts keep the binary's own root (none above a fetched one)"
    );
}
