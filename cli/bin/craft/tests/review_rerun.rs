//! A review `craft review run` drives keeps its command in its state, and a resume by `craft review
//! run --run` — with no plugin root named, by a binary that has none above it — runs in the root the
//! run saved and names its own command everywhere it says how to resume, even for a run an older
//! binary started (realm @nick/craft, nodes #855, #856).
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;
#[path = "common/fetched.rs"]
mod fetched;
#[path = "common/moved.rs"]
mod moved;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// A repository whose branch changes `src/lib.rs` over `origin/main`.
fn branch(code: &Path) {
    let git = |args: &[&str]| {
        let mut c = Command::new("git");
        c.arg("-C")
            .arg(code)
            .args(["-c", "user.name=t", "-c", "user.email=t@t"]);
        assert!(
            c.args(args).output().unwrap().status.success(),
            "git {args:?}"
        );
    };
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "init"]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&["commit", "-qam", "feat: f"]);
}

struct Bench {
    tmp: tempfile::TempDir,
    exe: PathBuf,
}

impl Bench {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        branch(&tmp.path().join("repo"));
        let script = "#!/bin/sh\ncat > /dev/null\necho 'the stand-in host refuses' >&2\nexit 1\n";
        common::write_executable(&tmp.path().join("codex"), script).unwrap();
        let exe = fetched::fetched(tmp.path());
        Self { tmp, exe }
    }

    /// A bench whose review started from this checkout's plugin root and stopped at its first
    /// round, with the run's directory.
    fn started() -> (Self, PathBuf) {
        let b = Self::new();
        let start = b.start_flags(&b.path("repo"));
        b.stopped_naming(&b.review(&start), "1");
        let run = b.path("run");
        (b, run)
    }

    /// The flags of a start over the repository at `cwd` into the bench's run directory, from
    /// this checkout's plugin root.
    fn start_flags(&self, cwd: &Path) -> Vec<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let run = self.path("run");
        let mut start = words(&["--no-recall", "--no-gate", "--depth", "light"]);
        start.extend(words(&["--base", "origin/main", "--concurrency", "1"]));
        for (flag, path) in [("--cwd", cwd), ("--run-dir", &run), ("--craft-root", &root)] {
            start.extend([flag.to_owned(), path.display().to_string()]);
        }
        start
    }

    fn path(&self, p: &str) -> PathBuf {
        self.tmp.path().join(p)
    }

    /// `craft review run` on codex with `flags`, under the bench's HOME and no `CRAFT_ROOT`.
    fn review(&self, flags: &[String]) -> Output {
        self.review_at(self.tmp.path(), &self.path("codex"), flags)
    }

    /// [`Bench::review`] started in `dir`, its host binary `host_bin`.
    fn review_at(&self, dir: &Path, host_bin: &Path, flags: &[String]) -> Output {
        Command::new(&self.exe)
            .current_dir(dir)
            .args(["review", "run", "--backend", "codex", "--host-bin"])
            .arg(host_bin)
            .args(flags)
            .env("HOME", self.path("home"))
            .env("CRAFT_CODE_GRAPH", "")
            .env_remove("CLAUDE_PLUGIN_ROOT")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("CRAFT_ROOT")
            .output()
            .unwrap()
    }

    /// The resume of the bench's run with `concurrency`.
    fn resume(&self, concurrency: &str) -> String {
        format!(
            "craft review run --backend codex --run '{}' --host-bin '{}' --concurrency '{concurrency}'",
            self.path("run").display(),
            self.path("codex").display()
        )
    }

    fn state(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.path("run/state.json")).unwrap()).unwrap()
    }

    /// The run stopped, its answer, its report and its state naming the resume with
    /// `concurrency`, never the step protocol's.
    fn stopped_naming(&self, out: &Output, concurrency: &str) {
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{said}");
        let resume = self.resume(concurrency);
        let hint =
            format!("To resume it once agents can answer again: this command again, `{resume}`.");
        assert!(said.lines().any(|l| l == hint), "{said}");
        assert!(
            said.contains(&format!("Resume once agents answer again: `{resume}`")),
            "{said}"
        );
        assert!(!said.contains("craft review submit"), "{said}");
        let report = std::fs::read_to_string(self.path("run/report.md")).unwrap();
        assert!(report.contains(&format!("`{resume}`")), "{report}");
        assert!(!report.contains("craft review submit"), "{report}");
        let flags = json!([
            ["--host-bin", self.path("codex")],
            ["--concurrency", concurrency]
        ]);
        assert_eq!(
            self.state()["driven"],
            json!({"backend": "codex", "flags": flags})
        );
    }
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn a_driven_review_resumes_in_its_saved_root_naming_its_latest_command() {
    let (b, run) = Bench::started();
    // No root named, none above the binary, none installed: the one the run saved.
    let at = run.to_str().unwrap();
    let resumed = |n: &str| b.review(&words(&["--run", at, "--concurrency", n]));
    b.stopped_naming(&resumed("2"), "2");
    // A run an older binary started kept no command: this one names its own.
    let mut state = b.state();
    state.as_object_mut().unwrap().remove("driven");
    std::fs::write(b.path("run/state.json"), state.to_string()).unwrap();
    b.stopped_naming(&resumed("3"), "3");
}

/// A review whose saved root became the developer plugin goes on, with no flag, in the installed
/// copy that holds the review, and says it moved.
#[test]
fn a_resume_leaves_a_saved_root_without_the_review_for_the_installed_copy() {
    let (b, run) = Bench::started();
    let saved = moved::developer(&b.path("developer"));
    let mut state = b.state();
    state["context"]["craftRoot"] = json!(saved);
    std::fs::write(b.path("run/state.json"), state.to_string()).unwrap();
    let copy = moved::installed(&b.path("home"));
    let resume = words(&["--run", run.to_str().unwrap(), "--concurrency", "2"]);
    b.stopped_naming(&b.review(&resume), "2");
    let state = b.state();
    assert_eq!(state["context"]["craftRoot"], json!(copy));
    let notes = state["notes"].as_array().unwrap();
    assert!(
        notes.contains(&json!(moved::note(&copy, &saved))),
        "{notes:?}"
    );
}

/// A publication of a run by `--comment` runs no task: the run keeps the command that drove it
/// and the root its start saved, and notes no root it never ran its tasks in.
#[test]
fn a_publication_keeps_the_command_and_root_that_drove_the_run() {
    let (b, run) = Bench::started();
    let before = b.state();
    let other = b.path("other-root");
    std::fs::create_dir_all(other.join(".claude-plugin")).unwrap();
    std::fs::write(other.join(".claude-plugin/plugin.json"), "{}").unwrap();
    let mut publish = words(&["--run", run.to_str().unwrap(), "--comment"]);
    publish.extend(words(&["--concurrency", "5", "--craft-root"]));
    publish.push(other.display().to_string());
    let out = b.review(&publish);
    let after = b.state();
    let said = String::from_utf8_lossy(&out.stderr);
    for key in ["driven", "notes", "context"] {
        assert_eq!(after[key], before[key], "{key}: {said}");
    }
}

/// A resume whose run's state cannot be told which command drives it says so before its step
/// runs (realm @nick/craft, node #856).
#[test]
fn a_resume_that_cannot_tell_its_run_its_command_says_so() {
    let (b, run) = Bench::started();
    let blocker = b.path("run/state.json.tmp");
    std::fs::create_dir(&blocker).unwrap();
    let out = b.review(&words(&["--run", run.to_str().unwrap()]));
    std::fs::remove_dir(&blocker).unwrap();
    let log = String::from_utf8_lossy(&out.stderr);
    assert!(
        log.contains("could not be told which command drives it now (writing "),
        "{log}"
    );
}

/// A resume started from another directory with a relative `--host-bin` saves the binary its tasks
/// run: the one found in the repository they start in, not where the resume was started (realm
/// @nick/craft, node #856).
#[test]
fn a_resume_from_elsewhere_saves_the_host_bin_its_tasks_run() {
    let (b, run) = Bench::started();
    let repo = b.path("repo").canonicalize().unwrap();
    std::fs::create_dir_all(repo.join("bin")).unwrap();
    let script = std::fs::read_to_string(b.path("codex")).unwrap();
    common::write_executable(&repo.join("bin/codex"), &script).unwrap();
    let elsewhere = b.path("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let resume = words(&["--run", run.to_str().unwrap()]);
    let out = b.review_at(&elsewhere, Path::new("bin/codex"), &resume);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    let host = repo.join("bin/codex").display().to_string();
    assert_eq!(b.state()["driven"]["flags"], json!([["--host-bin", host]]));
    assert!(said.contains(&format!("--host-bin '{host}'")), "{said}");
}

/// A start given its host binary by a relative path saves it as its tasks find it, in the
/// repository as the start reads it rather than the path craft was given (`..` and all), and its
/// answer names the same command (realm @nick/craft, node #856).
#[test]
fn a_start_saves_the_host_bin_its_tasks_run() {
    let b = Bench::new();
    let elsewhere = b.path("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let start = b.start_flags(Path::new("../repo"));
    let out = b.review_at(&elsewhere, Path::new("bin/codex"), &start);
    let said = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{said}");
    let repo = b.path("repo").canonicalize().unwrap();
    let host = repo.join("bin/codex").display().to_string();
    assert_eq!(b.state()["driven"]["flags"][0], json!(["--host-bin", host]));
    // Every resume line the answer gives — its hint and the run's own — names that binary.
    let named = said.matches(&format!("--host-bin '{host}'")).count();
    assert!(named >= 2, "{said}");
    assert_eq!(said.matches("--host-bin '").count(), named, "{said}");
}

/// A run keeps which models it was told, so a later one of its commit told others reads it again
/// (realm @nick/craft, node #1054).
#[test]
fn a_run_told_other_models_is_known_by_them() {
    let told = |models: &str| {
        let b = Bench::new();
        let mut start = b.start_flags(&b.path("repo"));
        start.extend(words(&["--models", models]));
        let out = b.review(&start);
        let said = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(1), "{said}");
        let models = &b.state()["chain"]["depth"]["same"]["on other models"];
        models.as_str().unwrap().to_owned()
    };
    assert_ne!(told("gpt-5"), told("gpt-6"));
}
