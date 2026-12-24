use std::path::Path;

use super::super::tests::git;
use super::super::{Since, read_diff, zero_context_diff};
use super::{read, read_with};

fn write(d: &Path, file: &str, text: &str) {
    std::fs::write(d.join(file), text).unwrap();
}

fn commit(d: &Path, message: &str) -> String {
    git(d, &["add", "-A"]);
    git(d, &["commit", "-qm", message]);
    git(d, &["rev-parse", "HEAD"])
}

/// A branch `feat` over `main`, its first commit reviewed (returned): `main` then moves on in
/// `main.rs` and `shared.rs` (`main_shared`), and the branch merges it after its review.
fn reviewed_then_main(d: &Path, main_shared: &str) -> String {
    git(d, &["init", "-q", "-b", "main"]);
    write(d, "lib.rs", "one\n");
    write(d, "shared.rs", "base\n");
    commit(d, "init");
    git(d, &["checkout", "-qb", "feat"]);
    write(d, "lib.rs", "two\n");
    let reviewed = commit(d, "feat: reviewed");
    git(d, &["checkout", "-q", "main"]);
    write(d, "main.rs", "from main\n");
    write(d, "shared.rs", main_shared);
    commit(d, "chore: main moves on");
    git(d, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(d, &["checkout", "-q", "feat"]);
    reviewed
}

fn merge_main(d: &Path) {
    git(d, &["merge", "-q", "--no-edit", "main"]);
}

fn files(diff: &super::Diff) -> Vec<String> {
    let mut f = diff.files.clone();
    f.sort();
    f
}

#[test]
fn a_delta_across_a_main_merge_holds_only_the_branchs_own_change() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    write(d, "lib.rs", "three\n");
    commit(d, "fix: after the merge");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    assert_eq!(
        files(&plain),
        ["lib.rs", "main.rs"],
        "the old delta holds main's file"
    );
    let diff = read(d, plain, None).unwrap();
    assert_eq!(files(&diff), ["lib.rs"]);
    let across = diff.across.clone().unwrap();
    let main = git(d, &["rev-parse", "main"]);
    assert_eq!(across.parent, main);
    assert_eq!(across.merge, git(d, &["rev-parse", "HEAD~1"]));
    assert!(across.conflicted.is_empty() && across.fallback.is_empty());
    assert!(across.seams.is_empty());
    assert_eq!(diff.since(), Since::Commit(&across.synthetic));
    assert_eq!(
        across.keep,
        format!("refs/craft/delta/{}", across.synthetic)
    );
    assert_eq!(git(d, &["rev-parse", &across.keep]), across.synthetic);
    let parents = git(d, &["rev-list", "--parents", "-n", "1", &across.synthetic]);
    assert_eq!(parents, format!("{} {reviewed} {main}", across.synthetic));
    let text = zero_context_diff(d, diff.since()).unwrap();
    assert!(
        text.contains("b/lib.rs") && !text.contains("main.rs"),
        "{text}"
    );
    assert!(diff.log.contains("fix: after the merge"), "{}", diff.log);
    assert!(!diff.log.contains("main moves on"), "{}", diff.log);
    assert!(diff.stat.contains("lib.rs") && !diff.stat.contains("main.rs"));
}

#[test]
fn a_conflicted_merge_keeps_its_markers_so_the_resolution_is_the_delta() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    reviewed_then_main(d, "main\n");
    write(d, "shared.rs", "branch\n");
    let reviewed = commit(d, "feat: shared");
    // The merge stops on the conflict: the branch resolves it its own way.
    let stopped = std::process::Command::new("git")
        .arg("-C")
        .arg(d)
        .args(["merge", "-q", "--no-edit", "main"])
        // An identity of its own: a runner with none would refuse the merge before it starts.
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(!stopped.status.success());
    let merging = d.join(".git/MERGE_HEAD");
    assert!(
        merging.exists(),
        "stopped on the conflict, not before: {stopped:?}"
    );
    write(d, "shared.rs", "resolved\n");
    commit(d, "merge main");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain, None).unwrap();
    let across = diff.across.clone().unwrap();
    assert_eq!(across.conflicted, ["shared.rs"]);
    assert_eq!(across.seams, ["shared.rs"]);
    assert_eq!(files(&diff), ["shared.rs"]);
    let at_base = git(d, &["show", &format!("{}:shared.rs", across.synthetic)]);
    assert!(
        at_base.contains("<<<<<<<") && at_base.contains(">>>>>>>"),
        "{at_base}"
    );
    let text = zero_context_diff(d, diff.since()).unwrap();
    assert!(
        text.contains("+resolved") && text.contains("-<<<<<<<"),
        "{text}"
    );
}

#[test]
fn a_delta_with_no_merge_is_read_as_before() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    write(d, "lib.rs", "three\n");
    commit(d, "fix");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain.clone(), None).unwrap();
    assert_eq!(diff, plain);
    assert_eq!(diff.since(), Since::MergeBase(&plain.merge_base));
    assert_eq!(git(d, &["for-each-ref", "refs/craft/"]), "");
    let json = serde_json::to_value(&diff).unwrap();
    assert!(json.get("across").is_none(), "{json}");
}

#[test]
fn a_git_that_cannot_merge_trees_falls_back_to_the_whole_delta_saying_why() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    write(d, "lib.rs", "three\n");
    commit(d, "fix");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let old = |_: &Path, _: &str, _: &str| Err::<(String, Vec<String>), _>("too old".to_owned());
    let diff = read_with(d, plain.clone(), None, &old).unwrap();
    let across = diff.across.clone().unwrap();
    assert_eq!(across.fallback, "too old");
    assert!(across.synthetic.is_empty() && across.keep.is_empty());
    assert_eq!(across.parent, git(d, &["rev-parse", "main"]));
    assert_eq!(files(&diff), ["lib.rs", "main.rs"]);
    assert_eq!(diff.since(), Since::MergeBase(&plain.merge_base));
    assert_eq!(git(d, &["for-each-ref", "refs/craft/"]), "");
}

#[test]
fn an_unsupported_merge_tree_is_named_as_needing_a_newer_git() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    git(d, &["init", "-q", "-b", "main"]);
    write(d, "a", "a\n");
    let one = commit(d, "one");
    let why = super::merge_tree(d, "--bogus", &one).unwrap_err();
    assert!(why.contains("needs git 2.38 or later"), "{why}");
    // Its parent is none: git refuses the words as one that does not know `--merge-base` does.
    let why = super::replayed(d, &one, &one).unwrap_err();
    assert!(why.contains("needs git 2.40 or later"), "{why}");
}

#[test]
fn a_branch_of_the_branchs_own_merged_back_stays_in_the_delta() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    git(d, &["checkout", "-qb", "sub"]);
    write(d, "sub.rs", "own work\n");
    commit(d, "feat: sub");
    git(d, &["checkout", "-q", "feat"]);
    git(d, &["merge", "-q", "--no-ff", "--no-edit", "sub"]);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain.clone(), None).unwrap();
    assert_eq!(diff, plain);
    assert_eq!(files(&diff), ["sub.rs"]);
}

#[test]
fn main_merged_twice_is_taken_out_by_its_last_merge() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    write(d, "lib.rs", "three\n");
    commit(d, "fix one");
    git(d, &["checkout", "-q", "main"]);
    write(d, "later.rs", "main again\n");
    commit(d, "chore: main again");
    git(d, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(d, &["checkout", "-q", "feat"]);
    merge_main(d);
    write(d, "lib.rs", "four\n");
    commit(d, "fix two");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain, None).unwrap();
    let across = diff.across.as_ref().unwrap();
    assert_eq!(across.parent, git(d, &["rev-parse", "main"]));
    assert_eq!(across.merge, git(d, &["rev-parse", "HEAD~1"]));
    assert_eq!(files(&diff), ["lib.rs"]);
}

#[test]
fn the_same_merge_makes_the_same_synthetic_commit() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let a = read(d, plain.clone(), None).unwrap().across.unwrap();
    let b = read(d, plain, None).unwrap().across.unwrap();
    assert_eq!(a.synthetic, b.synthetic);
}

#[test]
fn a_seam_names_the_file_both_changed_and_the_delta_holds_only_the_branchs_hunk() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    git(d, &["init", "-q", "-b", "main"]);
    let helper = "fn helper(x: u8) -> u8 {\n    x\n}\n\n// middle\n// of\n// the\n// file\n\n";
    write(d, "util.rs", &format!("{helper}fn tail() {{}}\n"));
    commit(d, "init");
    git(d, &["checkout", "-qb", "feat"]);
    write(d, "lib.rs", "one\n");
    let reviewed = commit(d, "feat: reviewed");
    git(d, &["checkout", "-q", "main"]);
    let changed = helper.replace("    x\n", "    x + 1\n");
    write(d, "util.rs", &format!("{changed}fn tail() {{}}\n"));
    commit(d, "main: helper adds one");
    git(d, &["checkout", "-q", "feat"]);
    merge_main(d);
    write(
        d,
        "util.rs",
        &format!("{changed}fn tail() {{}}\n\nfn calls() -> u8 {{\n    helper(1)\n}}\n"),
    );
    commit(d, "feat: call the helper");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain, None).unwrap();
    let across = diff.across.clone().unwrap();
    assert_eq!(across.seams, ["util.rs"]);
    let text = zero_context_diff(d, diff.since()).unwrap();
    assert!(text.contains("+    helper(1)"), "{text}");
    assert!(
        !text.contains("x + 1"),
        "main's hunk is not the delta's: {text}"
    );
    let shown = across.main_change(&reviewed, "util.rs");
    assert_eq!(
        shown,
        format!("git diff '{reviewed}...{}' -- 'util.rs'", across.parent)
    );
    let main = git(
        d,
        &[
            "diff",
            &format!("{reviewed}...{}", across.parent),
            "--",
            "util.rs",
        ],
    );
    assert!(
        main.contains("+    x + 1") && !main.contains("helper(1)"),
        "{main}"
    );
}

#[test]
fn a_keep_ref_is_let_go_by_a_later_write_once_over_a_week_old() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let tree = git(d, &["rev-parse", "HEAD^{tree}"]);
    let old = git(d, &["commit-tree", &tree, "-m", "old"]);
    let recent = git(d, &["commit-tree", &tree, "-m", "recent"]);
    let dated = |c: &str, date: Option<&str>| {
        let mut cmd = std::process::Command::new("git");
        cmd.arg("-C")
            .arg(d)
            .args(["update-ref", "--create-reflog", "-m", "t"])
            .arg(format!("refs/craft/delta/{c}"))
            .arg(c)
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t");
        if let Some(date) = date {
            cmd.env("GIT_COMMITTER_DATE", date);
        }
        assert!(cmd.output().unwrap().status.success());
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let days_ago = |n: u64| format!("@{} +0000", now - n * 24 * 60 * 60);
    dated(&old, Some(&days_ago(8)));
    dated(&recent, Some(&days_ago(3)));
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let synthetic = read(d, plain, None).unwrap().across.unwrap().synthetic;
    let mut left: Vec<String> = git(d, &["for-each-ref", "--format=%(refname)", "refs/craft/"])
        .lines()
        .map(str::to_owned)
        .collect();
    left.sort();
    let mut want = vec![
        format!("refs/craft/delta/{recent}"),
        format!("refs/craft/delta/{synthetic}"),
    ];
    want.sort();
    assert_eq!(left, want);
}

#[test]
fn only_an_object_name_first_is_read_as_the_merged_tree() {
    let tree = "0123456789abcdef0123456789abcdef01234567";
    assert_eq!(
        super::written(&format!("{tree}\0")),
        Some((tree.to_owned(), vec![]))
    );
    let both = super::written(&format!("{tree}\0a.rs\0b c.rs\0"));
    assert_eq!(
        both,
        Some((
            tree.to_owned(),
            vec!["a.rs".to_owned(), "b c.rs".to_owned()]
        ))
    );
    let short = "0123456789abcdef0123456789abcdef0123456";
    let not_hex = format!("{short}g");
    for text in ["", "usage: git merge-tree", short, &not_hex] {
        assert_eq!(super::written(text), None, "{text}");
    }
}

/// A branch with a commit `b0`, a sub-branch forked there adding `sub.txt`, then the reviewed
/// commit, then the sub-branch merged back with `--no-ff`; `main` its own init only. The reviewed
/// commit.
fn sub_forked_before_review(d: &Path, trunk: bool) -> String {
    git(d, &["init", "-q", "-b", "main"]);
    write(d, "lib.rs", "one\n");
    commit(d, "init");
    if trunk {
        git(d, &["update-ref", "refs/remotes/origin/main", "main"]);
    }
    git(d, &["checkout", "-qb", "feat"]);
    write(d, "lib.rs", "b0\n");
    commit(d, "b0");
    git(d, &["checkout", "-qb", "sub"]);
    write(d, "sub.txt", "own work\n");
    commit(d, "sub");
    git(d, &["checkout", "-q", "feat"]);
    write(d, "lib.rs", "reviewed\n");
    let reviewed = commit(d, "reviewed");
    git(d, &["merge", "-q", "--no-ff", "--no-edit", "sub"]);
    reviewed
}

#[test]
fn a_sub_branch_forked_before_the_review_stays_in_the_delta_when_the_trunk_is_known() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = sub_forked_before_review(d, true);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain.clone(), None).unwrap();
    assert_eq!(diff, plain, "no merge of the trunk's taken out");
    assert_eq!(files(&diff), ["sub.txt"]);
}

#[test]
fn with_no_trunk_known_the_heuristic_takes_it_out_and_says_the_trunk_was_unknown() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = sub_forked_before_review(d, false);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let across = read(d, plain, None).unwrap().across.unwrap();
    assert!(!across.synthetic.is_empty());
    assert_eq!(across.trunk, "", "no trunk named");
}

#[test]
fn a_main_merge_names_the_trunk_it_was_found_on() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let across = read(d, plain, None).unwrap().across.unwrap();
    assert_eq!(across.trunk, "origin/main");
}

#[test]
fn a_main_that_merged_the_reviewed_commit_is_still_taken_out() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    // The reviewed commit lands on main, which moves on, and the branch merges it back.
    git(d, &["checkout", "-q", "main"]);
    git(d, &["merge", "-q", "--no-ff", "--no-edit", &reviewed]);
    write(d, "later.rs", "main again\n");
    commit(d, "chore: later");
    git(d, &["update-ref", "refs/remotes/origin/main", "main"]);
    git(d, &["checkout", "-q", "feat"]);
    // Not fast-forwarded: a branch's own merge is what is taken out.
    git(d, &["merge", "-q", "--no-ff", "--no-edit", "main"]);
    write(d, "lib.rs", "three\n");
    commit(d, "fix");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    assert!(files(&plain).contains(&"later.rs".to_owned()));
    let diff = read(d, plain, None).unwrap();
    assert_eq!(files(&diff), ["lib.rs"]);
}

/// When `refs/craft/delta/<c>` was last written, by its reflog.
fn kept_at(d: &Path, c: &str) -> u64 {
    let at = git(
        d,
        &[
            "reflog",
            "show",
            "-1",
            "--date=unix",
            "--format=%gd",
            &format!("refs/craft/delta/{c}"),
        ],
    );
    at.rsplit_once("@{")
        .unwrap()
        .1
        .trim_end_matches('}')
        .parse()
        .unwrap()
}

#[test]
fn keeping_the_same_base_again_dates_it_anew_so_no_cleanup_takes_it() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let synthetic = read(d, plain, None).unwrap().across.unwrap().synthetic;
    let name = format!("refs/craft/delta/{synthetic}");
    // Dated a long time ago, then kept again by a run that makes the same base.
    git(d, &["update-ref", "-d", &name]);
    let again = std::process::Command::new("git")
        .arg("-C")
        .arg(d)
        .args([
            "update-ref",
            "--create-reflog",
            "-m",
            "t",
            &name,
            &synthetic,
        ])
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .env("GIT_COMMITTER_DATE", "@1000000000 +0000")
        .output()
        .unwrap();
    assert!(again.status.success());
    assert_eq!(kept_at(d, &synthetic), 1_000_000_000);
    assert_eq!(super::keep(d, &synthetic), Some(name.clone()));
    assert!(kept_at(d, &synthetic) > 1_000_000_000, "re-kept, dated now");
    let tree = git(d, &["rev-parse", "HEAD^{tree}"]);
    let other = git(d, &["commit-tree", &tree, "-m", "other"]);
    assert!(super::keep(d, &other).is_some());
    assert_eq!(
        git(d, &["rev-parse", &name]),
        synthetic,
        "another run's cleanup left it"
    );
}

#[test]
fn a_keep_ref_is_let_go_only_while_it_still_names_what_was_read() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    git(d, &["init", "-q", "-b", "main"]);
    write(d, "a", "a\n");
    let one = commit(d, "one");
    write(d, "a", "b\n");
    let two = commit(d, "two");
    let name = "refs/craft/delta/x";
    git(d, &["update-ref", name, &two]);
    assert!(!super::let_go(d, name, &one), "rewritten since it was read");
    assert_eq!(git(d, &["rev-parse", name]), two);
    assert!(super::let_go(d, name, &two));
    let gone = super::super::git(d, &["rev-parse", "--verify", "--quiet", name]);
    assert!(gone.is_err(), "{gone:?}");
}

#[test]
fn the_merged_sides_change_is_spelled_quoted_for_a_shell() {
    let a = super::Across {
        parent: "p".into(),
        ..super::Across::default()
    };
    assert_eq!(
        a.main_change("it's", "a b's.rs"),
        r"git diff 'it'\''s...p' -- 'a b'\''s.rs'"
    );
}

#[test]
fn a_change_that_cannot_be_read_from_the_synthetic_base_falls_back_saying_why() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    write(d, "lib.rs", "three\n");
    commit(d, "fix");
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    // The merge is made, then the index breaks: the change after it cannot be read.
    let breaks = |cwd: &Path, ours: &str, theirs: &str| {
        let made = super::merge_tree(cwd, ours, theirs);
        std::fs::write(cwd.join(".git/index"), "not an index").unwrap();
        made
    };
    let diff = read_with(d, plain.clone(), None, &breaks).unwrap();
    let across = diff.across.clone().unwrap();
    assert!(across.synthetic.is_empty() && across.keep.is_empty());
    assert!(
        across
            .fallback
            .starts_with("the change could not be read from the synthetic base "),
        "{}",
        across.fallback
    );
    assert_eq!(diff.files, plain.files);
    assert_eq!(diff.since(), Since::MergeBase(&plain.merge_base));
}

/// Writes `name` naming `commit` with its reflog dated `date`.
fn kept_dated(d: &Path, name: &str, commit: &str, date: &str) {
    git(d, &["update-ref", "-d", name]);
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(d)
        .args(["update-ref", "--create-reflog", "-m", "t", name, commit])
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(out.status.success());
}

#[test]
fn a_ref_kept_again_after_the_cleanup_listed_it_is_not_let_go() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let synthetic = read(d, plain, None).unwrap().across.unwrap().synthetic;
    let name = format!("refs/craft/delta/{synthetic}");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    // Over a week old when a cleanup lists it; a run keeps it again before the cleanup lets go.
    kept_dated(d, &name, &synthetic, "@1000000000 +0000");
    let listed = super::kept(d);
    assert_eq!(listed, [(name.clone(), synthetic.clone())]);
    assert!(super::keep(d, &synthetic).is_some());
    for (old, oid) in listed {
        assert!(!super::let_go_stale(d, &old, &oid, now), "kept again since");
    }
    assert_eq!(git(d, &["rev-parse", &name]), synthetic);
    let later = now + 8 * 24 * 60 * 60;
    assert!(
        super::let_go_stale(d, &name, &synthetic, later),
        "a week and a day later"
    );
    assert_eq!(super::kept(d), []);
}

#[test]
fn a_resumed_run_makes_its_base_again_when_it_is_gone_and_keeps_it() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let diff = read(d, plain, None).unwrap();
    let synthetic = diff.across.clone().unwrap().synthetic;
    let name = format!("refs/craft/delta/{synthetic}");
    // Stopped past the week: its ref let go and the commit pruned.
    git(d, &["update-ref", "-d", &name]);
    git(
        d,
        &["reflog", "expire", "--expire-unreachable=now", "--all"],
    );
    git(d, &["gc", "-q", "--prune=now"]);
    assert!(!super::super::has_commit(d, &synthetic), "pruned");
    assert_eq!(super::touch(d, &diff), Ok(()));
    assert!(
        super::super::has_commit(d, &synthetic),
        "made again, the same commit"
    );
    assert_eq!(git(d, &["rev-parse", &name]), synthetic);
}

#[test]
fn a_base_that_cannot_be_made_again_says_why() {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let reviewed = reviewed_then_main(d, "base\n");
    merge_main(d);
    let plain = read_diff(d, Some(&reviewed), None).unwrap();
    let mut diff = read(d, plain, None).unwrap();
    if let Some(a) = diff.across.as_mut() {
        a.synthetic = "0123456789abcdef0123456789abcdef01234567".into();
    }
    let why = super::touch(d, &diff).unwrap_err();
    assert!(
        why.contains("0123456789abcdef0123456789abcdef01234567"),
        "{why}"
    );
}
