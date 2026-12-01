use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::time::{Duration, Instant};

use serde_json::json;

use super::Gh;
use crate::hook::role::reply::command::Target;
use crate::hook::role::reply::deadline::Deadline;

const HEAD: &str = "cccccccccccccccccccccccccccccccccccccccc";
const OLD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// A stand-in `gh` in `dir` that waits `secs` per call, keeps its arguments in `args`, and answers
/// `gh pr view` with the PR of author `me` reviewed by `you` on `OLD`, and the review comments with
/// `comments`.
fn stub(dir: &Path, secs: &str, comments: &str) -> std::path::PathBuf {
    let view = json!({"url": "https://github.com/o/r/pull/7", "headRefOid": HEAD,
        "baseRefName": "main", "author": {"login": "me"},
        "reviews": [{"author": {"login": "you"}, "commit": {"oid": OLD}}]});
    std::fs::write(dir.join("view.json"), view.to_string()).unwrap();
    std::fs::write(dir.join("comments"), comments).unwrap();
    let gh = dir.join("gh");
    let here = dir.display();
    std::fs::write(
        &gh,
        format!(
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{here}/args'\nsleep {secs}\ncase $1 in pr) cat '{here}/view.json' ;; api) cat '{here}/comments' ;; esac\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
    gh
}

fn target(selector: &str) -> Target {
    Target {
        selector: Some(selector.to_owned()),
        repo: Some("o/r".to_owned()),
        host: None,
    }
}

#[test]
fn the_author_s_own_review_comments_are_left_out_and_another_s_kept() {
    let d = tempfile::tempdir().unwrap();
    let comments = format!("me\t{HEAD}\nyou\t{OLD}\n\t{OLD}\n");
    let gh = stub(d.path(), "0", &comments);
    let deadline = Deadline::after(Duration::from_secs(20));
    let gh = Gh {
        program: gh.as_os_str(),
        deadline: &deadline,
    };
    let pr = gh.pr(d.path(), &target("7")).unwrap().unwrap();
    assert_eq!(
        pr.reviewed,
        [OLD],
        "the author's comment on the head is no review"
    );
    assert_eq!((pr.head.as_str(), pr.base.as_deref()), (HEAD, Some("main")));
    std::fs::write(d.path().join("comments"), format!("bot\t{HEAD}\n")).unwrap();
    let pr = gh.pr(d.path(), &target("7")).unwrap().unwrap();
    assert_eq!(
        pr.reviewed,
        [OLD, HEAD],
        "another's comment on the head is a review"
    );
}

#[test]
fn the_selector_goes_after_the_end_of_gh_s_flags() {
    let d = tempfile::tempdir().unwrap();
    let gh = stub(d.path(), "0", "");
    let deadline = Deadline::after(Duration::from_secs(20));
    let gh = Gh {
        program: gh.as_os_str(),
        deadline: &deadline,
    };
    gh.pr(d.path(), &target("--web")).unwrap();
    let args = std::fs::read_to_string(d.path().join("args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "pr view --json url,headRefOid,baseRefName,author,reviews -R o/r -- --web",
            "api --paginate repos/o/r/pulls/7/comments?per_page=100 --jq .[] | [.user.login, .original_commit_id] | @tsv",
        ]
    );
}

#[test]
fn the_calls_share_one_deadline() {
    let d = tempfile::tempdir().unwrap();
    let gh = stub(d.path(), "1", "");
    let deadline = Deadline::after(Duration::from_millis(1500));
    let gh = Gh {
        program: gh.as_os_str(),
        deadline: &deadline,
    };
    let started = Instant::now();
    let why = gh.pr(d.path(), &target("7")).unwrap_err();
    assert!(why.contains("did not answer within"), "{why}");
    assert!(
        started.elapsed() < Duration::from_millis(1900),
        "{:?}",
        started.elapsed()
    );
}
