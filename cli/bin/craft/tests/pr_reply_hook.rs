//! `craft hook pr-reply` as the harness runs it: the `PreToolUse` input of a Bash call on stdin, a
//! real repository whose AGENTS.md has role signs, a stub `gh` on `PATH` answering `gh pr view`
//! and the review comments, a run store as the record writer lays it out, a fresh HOME for the
//! hook log; the output and exit read as Claude Code and Codex read them (realm @nick/craft, #838,
//! #840).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::{Value, json};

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

fn commit(d: &Path, file: &str) -> String {
    std::fs::write(d.join(file), format!("{file}\n")).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", file]);
    git(d, &["rev-parse", "HEAD"])
}

/// A checkout `r` whose PR was reviewed on `reviewed`, with one fix commit on top, its `head`.
struct Repo {
    dir: tempfile::TempDir,
    r: PathBuf,
    reviewed: String,
    head: String,
}

fn repo() -> Repo {
    let dir = tempfile::tempdir().unwrap();
    let r = dir.path().join("r");
    std::fs::create_dir_all(dir.path().join("bin")).unwrap();
    std::fs::create_dir_all(&r).unwrap();
    git(&r, &["init", "-q", "-b", "main"]);
    std::fs::write(r.join("AGENTS.md"), "Every pull request gets a review.\n").unwrap();
    let reviewed = commit(&r, "a");
    let head = commit(&r, "fix");
    let repo = Repo {
        dir,
        r,
        reviewed,
        head,
    };
    repo.gh(&repo.head, &repo.reviewed);
    repo
}

impl Repo {
    fn path(&self, p: &str) -> PathBuf {
        self.dir.path().join(p)
    }

    /// `gh` answering the PR's `head` reviewed by another on `reviewed`, no review comments.
    fn gh(&self, head: &str, reviewed: &str) {
        let reviews = json!([{"author": {"login": "you"}, "commit": {"oid": reviewed}}]);
        self.gh_with(head, &reviews, "");
    }

    /// `gh` answering the PR's `head` with `reviews`, and `comments` as the review comments'
    /// authors and commits, `<login>\t<commit>` per line.
    fn gh_with(&self, head: &str, reviews: &Value, comments: &str) {
        let view = json!({"url": "https://github.com/o/r/pull/7", "headRefOid": head,
            "author": {"login": "me"}, "reviews": reviews});
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\ncase $1 in pr) printf '%s\\n' '{view}' ;; api) printf '{comments}' ;; esac\n",
            self.path("args").display()
        );
        let gh = self.path("bin/gh");
        std::fs::write(&gh, script).unwrap();
        std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Files a finished light delta re-review of `head`.
    fn file_run(&self, head: &str, verdict: &str) {
        let store = self.path("home/.craft/runs");
        std::fs::create_dir_all(&store).unwrap();
        let ts = "2026-12-01T10-00-00Z";
        let line = json!({"ts": ts, "kind": "workflow", "name": "review", "nested": false,
            "project": self.r, "branch": "feat/x", "head": head, "verdict": verdict, "dirty": false});
        let mut detail = line.clone();
        detail["lensScope"] = json!("delta");
        detail["depth"] = json!("light");
        detail["lensRounds"] = json!([{}]);
        std::fs::write(store.join("index.jsonl"), format!("{line}\n")).unwrap();
        std::fs::write(
            store.join(format!("{ts}-workflow-review.json")),
            detail.to_string(),
        )
        .unwrap();
    }

    /// The hook on `command`: its stdout parsed (`null` when empty); it must exit 0.
    fn hook(&self, command: &str) -> Value {
        let input = json!({"session_id": "s", "cwd": self.r, "hook_event_name": "PreToolUse",
            "tool_name": "Bash", "tool_input": {"command": command}, "tool_use_id": "u"});
        let path = format!(
            "{}:{}",
            self.path("bin").display(),
            std::env::var("PATH").unwrap_or_default()
        );
        let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
            .args(["hook", "pr-reply"])
            .env("PATH", path)
            .env("HOME", self.path("home"))
            .env_remove("CRAFT_ROLE_HOOK")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(0), "the hook exits 0");
        let text = String::from_utf8(out.stdout).unwrap();
        if text.trim().is_empty() {
            Value::Null
        } else {
            serde_json::from_str(&text).unwrap()
        }
    }

    /// The hook log's lines, their decisions.
    fn logged(&self) -> Vec<String> {
        let log = std::fs::read_to_string(self.path("home/.craft/hooks.jsonl")).unwrap();
        log.lines()
            .map(|l| serde_json::from_str::<Value>(l).unwrap())
            .inspect(|v| {
                assert_eq!(
                    (v["event"].as_str(), v["reason"].as_str()),
                    (Some("PreToolUse"), Some("pr-reply"))
                );
            })
            .map(|v| v["kind"].as_str().unwrap().to_owned())
            .collect()
    }
}

#[test]
fn a_reply_over_unreviewed_fixes_is_refused_and_passes_once_a_re_review_read_the_head() {
    let repo = repo();
    let refused = repo.hook("gh pr comment 7 --body 'fixed in the last commit'");
    let specific = &refused["hookSpecificOutput"];
    assert_eq!(specific["permissionDecision"], "deny", "{refused}");
    let why = specific["permissionDecisionReason"].as_str().unwrap();
    assert!(
        why.contains(&repo.reviewed) && why.contains(repo.head.get(..12).unwrap()),
        "{why}"
    );
    let asked = std::fs::read_to_string(repo.path("args")).unwrap();
    assert_eq!(
        asked.lines().collect::<Vec<_>>(),
        [
            "pr view --json url,headRefOid,baseRefName,author,reviews -- 7",
            "api --paginate repos/o/r/pulls/7/comments?per_page=100 --jq .[] | [.user.login, .original_commit_id] | @tsv",
        ]
    );
    repo.file_run(
        &repo.head,
        "INCOMPLETE (stopped: the host could not run the tasks)",
    );
    assert_eq!(
        repo.hook("gh pr review 7 --approve")["hookSpecificOutput"]["permissionDecision"],
        "deny"
    );
    repo.file_run(&repo.head, "Approve");
    assert_eq!(
        repo.hook("gh api repos/o/r/pulls/7/comments/5/replies -f body=ok"),
        Value::Null
    );
    assert_eq!(repo.logged(), ["refused", "refused", "passed-reviewed"]);
}

#[test]
fn no_fixes_a_waiver_and_a_failing_gh_pass_the_last_said() {
    let repo = repo();
    repo.gh(&repo.reviewed, &repo.reviewed);
    assert_eq!(
        repo.hook("gh pr comment 7 -b 'not fixing: by design'"),
        Value::Null
    );
    repo.gh(&repo.head, &repo.reviewed);
    assert_eq!(
        repo.hook("CRAFT_REREVIEW_WAIVED=1 gh pr comment 7 -b ok"),
        Value::Null
    );
    std::fs::write(
        repo.path("bin/gh"),
        "#!/bin/sh\necho 'HTTP 502' >&2\nexit 1\n",
    )
    .unwrap();
    let said = repo.hook("gh pr comment 7 -b ok");
    let line = said["systemMessage"].as_str().unwrap();
    assert!(
        line.starts_with("craft: could not check") && line.contains("HTTP 502"),
        "{line}"
    );
    assert!(said.get("hookSpecificOutput").is_none(), "never a refusal");
    assert_eq!(repo.logged(), ["passed-no-fixes", "waived", "not-checked"]);
}

#[test]
fn a_review_comment_s_commit_counts_and_the_author_s_own_review_does_not() {
    let repo = repo();
    // The author's reply in a thread files a review on the head of that moment (#838).
    let own = json!([{"author": {"login": "me"}, "commit": {"oid": repo.head}}]);
    repo.gh_with(
        &repo.head,
        &own,
        &format!("me\\t{}\\nyou\\t{}\\n", repo.head, repo.reviewed),
    );
    let refused = repo.hook("gh pr comment 7 -b 'fixed'");
    let why = refused["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap();
    assert!(why.contains(&repo.reviewed), "{why}");
    repo.gh_with(&repo.head, &own, "");
    assert_eq!(repo.hook("gh pr comment 7 -b 'fixed'"), Value::Null);
    assert_eq!(repo.logged(), ["refused", "no-review"]);
}

#[test]
fn a_here_document_reply_to_the_branch_s_own_pr_is_read_and_its_body_is_no_command() {
    let repo = repo();
    let refused = repo.hook("gh pr comment -F - <<'EOF'\nfixed; gh pr comment 9 too\nEOF\n");
    assert_eq!(
        refused["hookSpecificOutput"]["permissionDecision"], "deny",
        "{refused}"
    );
    let asked = std::fs::read_to_string(repo.path("args")).unwrap();
    assert_eq!(
        asked.lines().next(),
        Some("pr view --json url,headRefOid,baseRefName,author,reviews"),
        "the branch's own PR, no selector"
    );
    assert_eq!(
        repo.hook("cat > b.md <<'EOF'\ngh pr comment 7 -b x\nEOF\ngit push 2>&1"),
        Value::Null
    );
    assert_eq!(repo.logged(), ["refused"]);
}
