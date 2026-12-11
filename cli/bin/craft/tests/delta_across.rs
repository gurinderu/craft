//! A delta round after the branch merged its trunk (realm @nick/craft, node #923), end to end
//! through the binary: `craft review run` on a stand-in host reads the delta from a synthetic base
//! — its lens prompt diffs from it and names the seam file, its report names it, its files are the
//! branch's alone —; a git that cannot run `git merge-tree --write-tree` falls back to the whole
//! delta, the report saying so; and `craft review delta-base` prints the same base for a
//! reviewer's brief.
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

mod common;
#[path = "delta_across/rebased.rs"]
mod rebased;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

fn write(code: &Path, file: &str, text: &str) {
    std::fs::write(code.join(file), text).unwrap();
}

const HELPER: &str = "pub fn helper(x: u8) -> u8 {\n    x\n}\n\n// one\n// two\n// three\n\n";

/// A branch reviewed at its first commit; `main` then changes `helper` in `src/util.rs` and adds
/// `src/main_only.rs`, the branch merges it and adds a call of `helper` to `src/util.rs`. The
/// reviewed commit, and the commit `main` stands at.
fn merged_after_review(code: &Path) -> (String, String) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    write(code, "src/util.rs", HELPER);
    write(code, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["checkout", "-qb", "feat"]);
    write(code, "src/lib.rs", "pub fn f() -> u8 { 1 }\n");
    git(code, &["commit", "-qam", "feat: f"]);
    let reviewed = git(code, &["rev-parse", "HEAD"]);
    git(code, &["checkout", "-q", "main"]);
    let changed = HELPER.replace("    x\n", "    x + 1\n");
    write(code, "src/util.rs", &changed);
    write(code, "src/main_only.rs", "pub fn m() {}\n");
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "chore: main's helper adds one"]);
    let main = git(code, &["rev-parse", "HEAD"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(code, &["checkout", "-q", "feat"]);
    git(code, &["merge", "-q", "--no-edit", "main"]);
    let call = format!("{changed}pub fn calls() -> u8 {{\n    helper(1)\n}}\n");
    write(code, "src/util.rs", &call);
    git(code, &["commit", "-qam", "fix: call the helper"]);
    (reviewed, main)
}

/// A stand-in codex: keeps each prompt under `prompts/`, answers the scout, refuses every lens.
fn host(dir: &Path) -> PathBuf {
    let prompts = dir.join("prompts");
    std::fs::create_dir_all(&prompts).unwrap();
    let scout = r#"{"sizeBucket": "small", "lenses": ["errors"], "isLibrary": false, "securitySensitive": false, "intent": "", "churn": [], "repoRules": [], "notes": ""}"#;
    let script = format!(
        r#"#!/bin/sh
out=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then out="$2"; fi
  shift
done
f=$(mktemp '{prompts}/p.XXXXXX')
cat > "$f"
if grep -q sizeBucket "$f"; then
  printf '%s' '{scout}' > "$out"
  exit 0
fi
echo 'the stand-in host refuses' >&2
exit 1
"#,
        prompts = prompts.display()
    );
    let exe = dir.join("codex");
    common::write_executable(&exe, &script).unwrap();
    exe
}

fn prompts(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir.join("prompts"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect()
}

/// `craft review run` of a delta from `reviewed` on the stand-in host, `path` its PATH.
fn review(tmp: &Path, code: &Path, reviewed: &str, path: Option<&str>) -> Output {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args([
        "review",
        "run",
        "--backend",
        "codex",
        "--no-preflight",
        "--no-recall",
        "--no-gate",
    ])
    .args([
        "--delta",
        "--fresh",
        "--base",
        reviewed,
        "--concurrency",
        "1",
    ])
    .arg("--run-dir")
    .arg(tmp.join("run"))
    .arg("--host-bin")
    .arg(host(tmp))
    .arg("--cwd")
    .arg(code)
    .arg("--craft-root")
    .arg(checkout)
    .env("HOME", tmp.join("home"))
    .env("CRAFT_CODE_GRAPH", "")
    .env_remove("CLAUDE_PLUGIN_ROOT")
    .env_remove("CRAFT_ROOT");
    if let Some(path) = path {
        cmd.env("PATH", path);
    }
    cmd.output().unwrap()
}

fn state(tmp: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(tmp.join("run/state.json")).unwrap()).unwrap()
}

#[test]
fn a_delta_after_a_main_merge_is_reviewed_from_a_synthetic_base_with_its_seam() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, main) = merged_after_review(&code);
    let out = review(tmp.path(), &code, &reviewed, None);
    let st = state(tmp.path());
    let across = &st["diff"]["across"];
    let synthetic = across["synthetic"].as_str().unwrap();
    assert_eq!(across["parent"], main.as_str(), "{out:?}");
    assert_eq!(st["diff"]["files"], serde_json::json!(["src/util.rs"]));
    assert_eq!(across["seams"], serde_json::json!(["src/util.rs"]));
    assert_eq!(
        git(
            &code,
            &["rev-parse", &format!("refs/craft/delta/{synthetic}")]
        ),
        synthetic
    );
    let lens = prompts(tmp.path())
        .into_iter()
        .find(|p| !p.contains("sizeBucket"))
        .unwrap_or_else(|| panic!("no lens prompt: {out:?}"));
    assert!(
        lens.contains(&format!("git diff '{synthetic}' -- ")),
        "{lens}"
    );
    assert!(lens.contains("SEAM FILES"), "{lens}");
    let shown = format!("`src/util.rs` (`git diff '{reviewed}...{main}' -- 'src/util.rs'`)");
    assert!(lens.contains(&shown), "{lens}");
    let report = std::fs::read_to_string(tmp.path().join("run/report.md")).unwrap();
    assert!(
        report.contains(&format!("Delta base: the synthetic commit `{synthetic}`")),
        "{report}"
    );
    assert!(report.contains("Seam files"), "{report}");
    // Stopped past the week, its base let go and pruned: the resume makes it again and keeps it.
    let at = pruned_then_resumed(tmp.path(), &code, synthetic);
    assert!(at > 1_000_000_000, "dated anew on the resume");
    // A record a segment: the stop, then the resume's, each naming the base.
    let records = filed(&tmp.path().join("home"));
    assert_eq!(records.len(), 2);
    for record in records {
        assert_eq!(record["deltaBase"]["synthetic"], synthetic, "{record}");
        assert_eq!(
            record["deltaBase"]["seams"],
            serde_json::json!(["src/util.rs"])
        );
    }
}

/// The keep ref of `synthetic` in `code` let go and the commit pruned, then the stopped run under
/// `tmp` resumed: when the ref was last written, which the resume made the commit again for.
fn pruned_then_resumed(tmp: &Path, code: &Path, synthetic: &str) -> u64 {
    let keep = format!("refs/craft/delta/{synthetic}");
    git(code, &["update-ref", "-d", &keep]);
    // Stopped past the week: the ref let go, the commit pruned.
    git(
        code,
        &["reflog", "expire", "--expire-unreachable=now", "--all"],
    );
    git(code, &["gc", "-q", "--prune=now"]);
    let gone = Command::new("git")
        .arg("-C")
        .arg(code)
        .args(["cat-file", "-e", &format!("{synthetic}^{{commit}}")])
        .output()
        .unwrap();
    assert!(!gone.status.success(), "pruned");
    let run = tmp.join("run");
    let resumed = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args([
            "review",
            "run",
            "--backend",
            "codex",
            "--no-preflight",
            "--run",
        ])
        .arg(&run)
        .arg("--host-bin")
        .arg(tmp.join("codex"))
        .env("HOME", tmp.join("home"))
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .output()
        .unwrap();
    let at = git(
        code,
        &["reflog", "show", "-1", "--date=unix", "--format=%gd", &keep],
    );
    let at: u64 = at
        .rsplit_once("@{")
        .unwrap()
        .1
        .trim_end_matches('}')
        .parse()
        .unwrap();
    assert!(resumed.status.code().is_some(), "{resumed:?}");
    at
}

/// The run records the store under `home` holds: each file naming a `cliRun`.
fn filed(home: &Path) -> Vec<Value> {
    let mut found = Vec::new();
    let mut dirs = vec![home.to_owned()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                dirs.push(p);
            } else if let Ok(text) = std::fs::read_to_string(&p)
                && let Ok(v) = serde_json::from_str::<Value>(&text)
                && v.get("cliRun").is_some()
            {
                found.push(v);
            }
        }
    }
    found
}

/// A `PATH` whose git is one of before 2.38, which knows no `merge-tree --write-tree`, ahead of
/// the real one.
fn old_git(tmp: &Path) -> String {
    let old = tmp.join("old-git");
    std::fs::create_dir_all(&old).unwrap();
    let real = Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap();
    let real = String::from_utf8(real.stdout).unwrap().trim().to_owned();
    let wrapper = format!(
        "#!/bin/sh\nfor a in \"$@\"; do\n  if [ \"$a\" = merge-tree ]; then echo 'usage: git merge-tree <base-tree> <branch1> <branch2>' >&2; exit 129; fi\ndone\nexec '{real}' \"$@\"\n"
    );
    common::write_executable(&old.join("git"), &wrapper).unwrap();
    format!("{}:{}", old.display(), std::env::var("PATH").unwrap())
}

#[test]
fn a_git_without_merge_tree_falls_back_and_the_report_says_the_delta_holds_main() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, _) = merged_after_review(&code);
    let path = old_git(tmp.path());
    review(tmp.path(), &code, &reviewed, Some(&path));
    let st = state(tmp.path());
    let fallback = st["diff"]["across"]["fallback"].as_str().unwrap();
    assert!(fallback.contains("needs git 2.38 or later"), "{fallback}");
    let mut files: Vec<&str> = st["diff"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap())
        .collect();
    files.sort_unstable();
    assert_eq!(files, ["src/main_only.rs", "src/util.rs"]);
    let report = std::fs::read_to_string(tmp.path().join("run/report.md")).unwrap();
    assert!(
        report.contains("the delta includes every commit that merge brought"),
        "{report}"
    );
    assert!(
        report.contains("could not be read from a synthetic base"),
        "{report}"
    );
}

#[test]
fn a_delta_whose_only_change_is_a_clean_main_merge_has_nothing_to_review() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, _) = merged_after_review(&code);
    // Back to the merge itself: nothing of the branch's own after it.
    git(&code, &["reset", "-q", "--hard", "HEAD~1"]);
    let out = review(tmp.path(), &code, &reviewed, None);
    let st = state(tmp.path());
    assert_eq!(st["verdict"], "Warning (nothing to review)", "{out:?}");
    assert_eq!(st["diff"]["files"], serde_json::json!([]));
    let report = std::fs::read_to_string(tmp.path().join("run/report.md")).unwrap();
    assert!(
        report.contains("nothing of the branch's own changed since"),
        "{report}"
    );
    assert!(!report.contains("check the base"), "{report}");
    assert!(!report.contains("INCOMPLETE"), "{report}");
}

fn delta_base(code: &Path, base: &str) -> Value {
    delta_base_on(code, base, None)
}

/// `craft review delta-base --base <base>` in `code`, with `path` as its `PATH` when given.
fn delta_base_on(code: &Path, base: &str, path: Option<&str>) -> Value {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args(["review", "delta-base", "--base", base, "--cwd"])
        .arg(code);
    if let Some(p) = path {
        cmd.env("PATH", p);
    }
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

#[test]
fn delta_base_prints_the_synthetic_base_and_the_seams_a_reviewer_diffs() {
    let tmp = tempfile::tempdir().unwrap();
    let code = tmp.path().join("repo");
    let (reviewed, main) = merged_after_review(&code);
    let said = delta_base(&code, &reviewed);
    let base = said["base"].as_str().unwrap();
    assert_ne!(base, reviewed);
    assert_eq!(said["reviewed"], reviewed.as_str());
    assert_eq!(said["parent"], main.as_str());
    assert_eq!(said["trunk"], "origin/main");
    assert_eq!(said["keep"], format!("refs/craft/delta/{base}").as_str());
    assert_eq!(said["seams"][0]["file"], "src/util.rs");
    let context = format!("git diff '{reviewed}...{main}' -- 'src/util.rs'");
    assert_eq!(said["seams"][0]["context"], context.as_str());
    let files = git(&code, &["diff", "--name-only", base, "HEAD"]);
    assert_eq!(files, "src/util.rs", "the brief's diff is the branch's own");
    // No merge since the commit given: that commit itself.
    let head = git(&code, &["rev-parse", "HEAD"]);
    write(&code, "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    git(&code, &["commit", "-qam", "fix: two"]);
    let plain = delta_base(&code, &head);
    assert_eq!(
        plain,
        serde_json::json!({ "base": head, "reviewed": head, "seams": [] })
    );
}
