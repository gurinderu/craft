//! After an INCOMPLETE round, a lens it finished is told of what changed for it though the file's own
//! text did not, or though the file left the range (realm @nick/craft, node #1058).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::after_incomplete::{
    LENSES, branch, drive, incomplete, lenses, names, only, past_scout, prompt, round, whole,
};
use common::rounds::{at, commit, link_of, report};
use common::{git, git_in};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

/// The lenses round 1 finished.
const FINISHED: [&str; 3] = ["correctness", "intent", "tests"];

fn head(done: &Value) -> String {
    done["head"].as_str().unwrap().to_owned()
}

/// [`commit`] of a file git may not know yet.
fn add(repo: &Path, file: &str, text: &str) {
    std::fs::write(repo.join(file), text).unwrap();
    git(repo, &["add", file]);
    git(repo, &["commit", "-qm", "change"]);
}

/// The trunk writes `text` to `file` and the branch merges it, keeping its own side of a conflict.
fn merge_trunk(repo: &Path, file: &str, text: &str) {
    git(repo, &["checkout", "-q", "-b", "trunk", "origin/main"]);
    add(repo, file, text);
    git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(repo, &["checkout", "-q", "main"]);
    git(repo, &["merge", "-q", "--no-edit", "-X", "ours", "trunk"]);
}

/// The merge leaves the file as round 1 read it, and the range now undoes the trunk's fix; a later
/// fix of the same file would show its own lines alone.
#[test]
fn a_merge_that_drops_the_trunk_s_side_of_a_file_is_read_whole() {
    for fix in [None, Some("pub fn f() -> u8 { 4 }\n")] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), |_| ());
        merge_trunk(repo.path(), "src/lib.rs", "pub fn trunk_fix() {}\n");
        if let Some(text) = fix {
            commit(repo.path(), "src/lib.rs", text);
        }
        let asked = at(repo.path(), runs.path(), "r2");
        let s = past_scout(&asked);
        assert_eq!(names(&s), LENSES, "{fix:?}");
        for (_, p) in lenses(&s) {
            whole(&p);
        }
        let done = drive(&asked.run_dir, s, &[], &[]);
        assert_eq!(done["lensScope"], json!("full"), "no lens was narrowed");
        let said = report(&done);
        assert!(!said.contains("Not sent"), "{said}");
        let why = "Read the whole range, as `src/lib.rs` is not where this range starts what it was where it was read from: correctness, intent, tests.";
        assert!(said.contains(why), "{said}");
    }
}

#[test]
fn a_merge_that_leaves_a_lens_s_files_alone_does_not_send_it_again() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let lost = ["lens-rust-errors", "lens-rust-tests"];
    round(&at(repo.path(), runs.path(), "r1"), &lost, &[]);
    merge_trunk(repo.path(), "src/trunk.rs", "pub fn t() {}\n");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert_eq!(names(&s), ["errors", "tests"], "{s}");
    let r2 = head(&drive(&asked.run_dir, s, &lost[..1], &[]));
    // Nor in the round after that, which sends it what was fixed since alone.
    let s = past_scout(&at(repo.path(), runs.path(), "r3"));
    assert_eq!(names(&s), ["errors"], "{s}");
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    let s = past_scout(&at(repo.path(), runs.path(), "r4"));
    assert_eq!(names(&s), LENSES, "{s}");
    for name in FINISHED {
        only(&prompt(&s, name), &r2, "src/other.rs");
    }
}

/// A lens not sent, as nothing of its part changed, is filed as read over the range that said so:
/// its files are at that range's start what they were at the start of its reading.
#[test]
fn a_lens_not_sent_is_filed_as_read_over_the_range_of_the_round_that_did_not_send_it() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let read = |run: &str| {
        let link = link_of(&runs.path().join(run));
        let mut reads = link["lensReads"]["reads"].as_array().unwrap().iter();
        let r = reads.find(|r| r["lens"] == json!("correctness")).unwrap();
        (r["from"].clone(), r["through"].clone(), r["round"].clone())
    };
    let lost = ["lens-rust-errors", "lens-rust-tests"];
    round(&at(repo.path(), runs.path(), "r1"), &lost, &[]);
    merge_trunk(repo.path(), "src/trunk.rs", "pub fn t() {}\n");
    let trunk = std::process::Command::new("git")
        .arg("-C")
        .arg(repo.path())
        .args(["rev-parse", "origin/main"])
        .output();
    let base = String::from_utf8(trunk.unwrap().stdout).unwrap();
    assert_ne!(read("r1").0, json!(base.trim()));
    let r2 = round(&at(repo.path(), runs.path(), "r2"), &lost[..1], &[]);
    assert_eq!(read("r2"), (json!(base.trim()), json!(head(&r2)), json!(1)));
}

/// The rest of the change may have rested on what the fix took back.
#[test]
fn a_file_restored_to_its_base_is_shown_to_the_finished_lenses() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    git(
        repo.path(),
        &["checkout", "-q", "origin/main", "--", "src/other.rs"],
    );
    git(repo.path(), &["commit", "-qm", "fix: undo"]);
    let s = past_scout(&at(repo.path(), runs.path(), "r2"));
    assert_eq!(names(&s), LENSES, "{s}");
    whole(&prompt(&s, "errors"));
    for name in FINISHED {
        only(&prompt(&s, name), &r1, "src/other.rs");
    }
}

#[test]
fn an_added_file_deleted_beside_an_edit_is_shown_to_the_finished_lenses() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    add(repo.path(), "src/new.rs", "pub fn guard() {}\n");
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    git(repo.path(), &["rm", "-q", "src/new.rs"]);
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 7 }\n");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    for name in FINISHED {
        let p = prompt(&s, name);
        only(&p, &r1, "src/other.rs");
        only(&p, &r1, "src/new.rs");
        assert!(!p.contains("src/lib.rs"), "{name}: {p}");
    }
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["verdict"], json!("Warning"), "{done}");
    let said = report(&done);
    assert!(
        !said.contains("holds no blob"),
        "a deleted file is no gap: {said}"
    );
}

/// The range knows no such rename, the trunk holding neither name: both are files changed since.
#[test]
fn an_added_file_renamed_since_is_shown_at_both_its_names() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    add(repo.path(), "src/mine.rs", &big("mine()"));
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    git(repo.path(), &["mv", "src/mine.rs", "src/yours.rs"]);
    git(repo.path(), &["commit", "-qm", "fix: name"]);
    let s = past_scout(&at(repo.path(), runs.path(), "r2"));
    whole(&prompt(&s, "errors"));
    for name in FINISHED {
        let p = prompt(&s, name);
        only(&p, &r1, "src/yours.rs");
        only(&p, &r1, "src/mine.rs");
        assert!(!p.contains("src/lib.rs"), "{name}: {p}");
    }
}

/// A round some lens of which read less than its range is no full review, whatever its range is.
#[test]
fn a_narrowed_round_is_recorded_as_a_delta() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = incomplete(repo.path(), runs.path(), |_| ());
    assert_eq!(r1["lensScope"], json!("full"), "{r1}");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert_eq!(s["lensScope"], json!("delta"), "{s}");
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["lensScope"], json!("delta"), "{done}");
    let said = report(&done);
    assert!(
        !said.contains("its lenses reviewed the whole diff again"),
        "{said}"
    );
    assert!(
        said.contains("its lenses were sent over the whole diff, or only over what changed since an earlier round read their part; the lines on this round's lenses say which"),
        "{said}"
    );
    assert!(!said.contains("so the whole diff is read again"), "{said}");
    assert!(said.contains("## Would narrow (shadow)"), "{said}");
    assert!(!said.contains("this round ran every lens"), "{said}");
}

/// Thirty functions, the eleventh of which does `ten`: a file git pairs with its like as a rename.
fn big(ten: &str) -> String {
    let line = |i: u8| match i {
        10 => format!("pub fn f10() {{ {ten} }}\n"),
        _ => format!("pub fn f{i}() {{ step({i}); }}\n"),
    };
    (0..30).map(line).collect()
}

/// What the trunk or a fix does after round 1 read the branch.
type Then = fn(&Path);

/// Commits `then` on the trunk, which the branch merges, keeping its own side; what `resolve` does of
/// the merge goes into it.
fn trunk_then(repo: &Path, then: Then, resolve: Then) {
    git(repo, &["checkout", "-q", "-B", "trunk", "origin/main"]);
    then(repo);
    git(repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(repo, &["checkout", "-q", "main"]);
    let merge = [
        "merge",
        "-q",
        "--no-commit",
        "--no-ff",
        "-X",
        "ours",
        "trunk",
    ];
    // A rename against a deletion is left for `resolve`.
    git_in(repo).args(merge).output().unwrap();
    resolve(repo);
    git(repo, &["add", "-A", "src"]);
    git(repo, &["commit", "-qm", "merge"]);
}

/// [`branch`] after a trunk that holds `src/big.rs`.
fn with_big() -> tempfile::TempDir {
    let repo = branch();
    let there = |d: &Path| add(d, "src/big.rs", &big("old()"));
    trunk_then(repo.path(), there, |_| ());
    repo
}

/// Renames `src/big.rs` to `src/moved.rs` with an edit.
fn rename(repo: &Path) {
    git(repo, &["mv", "src/big.rs", "src/moved.rs"]);
    add(repo, "src/moved.rs", &big("mine()"));
}

/// The trunk fixes a line of `src/big.rs`, and the branch merges it.
fn trunk_fixes_big(repo: &Path) {
    let fix = |d: &Path| add(d, "src/big.rs", &big("trunk_security_fix()"));
    trunk_then(repo, fix, |_| ());
}

/// A renamed file is listed at its new path alone, but what its old path was and became is read with
/// it.
#[test]
fn a_change_under_a_renamed_file_sends_the_finished_lenses_over_the_whole_range() {
    let base = "`src/big.rs` is not where this range starts";
    let pair = "`src/moved.rs` was read as a rename";
    let since = "`src/big.rs`, which a file of its part was renamed from, changed";
    let cases: [(&str, bool, Then, &str); 6] = [
        (
            "the merge drops the trunk's fix of the old path",
            true,
            trunk_fixes_big,
            base,
        ),
        (
            "the trunk deletes the old path",
            true,
            |d| {
                let gone = |d: &Path| {
                    git(d, &["rm", "-q", "src/big.rs"]);
                    git(d, &["commit", "-qm", "fix: drop big"]);
                };
                trunk_then(d, gone, |_| ());
            },
            pair,
        ),
        (
            "a fix brings the old path back",
            true,
            |d| {
                git(d, &["checkout", "-q", "origin/main", "--", "src/big.rs"]);
                git(d, &["commit", "-qm", "fix: keep big too"]);
            },
            pair,
        ),
        (
            "a fix undoes the rename",
            true,
            |d| {
                git(d, &["rm", "-q", "src/moved.rs"]);
                git(d, &["checkout", "-q", "origin/main", "--", "src/big.rs"]);
                git(d, &["commit", "-qm", "fix: no rename"]);
            },
            since,
        ),
        ("a fix renames a file", false, rename, since),
        (
            "a fix renames a file without the trunk's change",
            false,
            |d| {
                trunk_fixes_big(d);
                rename(d);
            },
            base,
        ),
    ];
    for (what, before, then, why) in cases {
        let (repo, runs) = (with_big(), tempfile::tempdir().unwrap());
        if before {
            rename(repo.path());
        }
        incomplete(repo.path(), runs.path(), |_| ());
        then(repo.path());
        reads_whole(&at(repo.path(), runs.path(), "r2"), what, why);
    }
}

/// The range pairs the trunk's file the merge dropped with one of the branch's own.
#[test]
fn a_trunk_file_dropped_as_a_rename_of_the_branch_s_own_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let d = repo.path();
    add(d, "src/mine.rs", &big("mine()"));
    incomplete(d, runs.path(), |_| ());
    trunk_then(
        d,
        |d| add(d, "src/theirs.rs", &big("theirs()")),
        |d| git(d, &["rm", "-qf", "src/theirs.rs"]),
    );
    reads_whole(&at(d, runs.path(), "r2"), "dropped", "`src/mine.rs`");
}

/// [`big`] in comments: added functions call for checks the answers of these tests do not mark, which
/// leaves a lens's read unfinished.
fn table(ten: &str) -> String {
    big(ten).replace("pub fn", "// fn")
}

/// The trunk deletes a file one of the branch's own is like, then takes it back, and the branch
/// deletes it: a rename no range the lenses read ever showed, though round 1's start and round 2's
/// head, which no round read together, pair the two files the same way.
#[test]
fn a_deletion_the_trunk_took_back_between_two_incomplete_rounds_is_read_whole() {
    let lost = ["lens-rust-errors", "lens-rust-tests"];
    for fixed in [true, false] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        let d = repo.path();
        trunk_then(d, |d| add(d, "src/big.rs", &table("old()")), |_| ());
        add(d, "src/mine.rs", &table("mine()"));
        let r1 = head(&round(&at(d, runs.path(), "r1"), &lost, &[]));
        let drop_big = |d: &Path| {
            git(d, &["rm", "-q", "src/big.rs"]);
            git(d, &["commit", "-qm", "chore: drop big"]);
        };
        trunk_then(d, drop_big, |_| ());
        if fixed {
            commit(d, "src/lib.rs", "pub fn f() -> u8 { 7 }\n");
        }
        // Round 2 leans on round 1: what it finished is sent the fix alone, or not at all.
        let asked = at(d, runs.path(), "r2");
        let s = past_scout(&asked);
        for name in ["correctness", "intent"] {
            assert_eq!(names(&s).iter().any(|n| n == name), fixed, "{name}: {s}");
            if fixed {
                only(&prompt(&s, name), &r1, "src/lib.rs");
            }
        }
        drive(&asked.run_dir, s, &lost[..1], &[]);
        let back = |d: &Path| git(d, &["revert", "--no-edit", "HEAD"]);
        trunk_then(d, back, |_| ());
        drop_big(d);
        let asked = at(d, runs.path(), "r3");
        let s = past_scout(&asked);
        for name in FINISHED {
            whole(&prompt(&s, name));
        }
        let said = report(&drive(&asked.run_dir, s, &[], &[]));
        let why = "Read the whole range, as `src/mine.rs` was read as a rename";
        let line = said.lines().find(|l| l.starts_with(why));
        let named = |n: &&str| line.is_some_and(|l| l.contains(*n));
        assert!(["correctness", "intent"].iter().all(named), "{said}");
    }
}

/// Asserts the round `asked` sends every lens over the whole range, the finished ones for `why`.
#[track_caller]
fn reads_whole(asked: &StartOptions, what: &str, why: &str) {
    let s = past_scout(asked);
    // A lens round 1 did not plan may join them.
    let sent = names(&s);
    let every = LENSES.iter().all(|l| sent.iter().any(|n| n == l));
    assert!(every, "{what}: {sent:?}");
    for (_, p) in lenses(&s) {
        whole(&p);
    }
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let line = said
        .lines()
        .find(|l| l.ends_with(": correctness, intent, tests."));
    assert!(
        line.is_some_and(|l| l.starts_with("Read the whole range, as") && l.contains(why)),
        "{what}: {said}"
    );
}

/// A rename nothing touched since is what the lenses read, and so is an edit of the renamed file.
#[test]
fn a_rename_nothing_changed_under_is_not_read_again() {
    let (repo, runs) = (with_big(), tempfile::tempdir().unwrap());
    let d = repo.path();
    rename(d);
    let r1 = head(&incomplete(d, runs.path(), |_| ()));
    let s = past_scout(&at(d, runs.path(), "r2"));
    assert_eq!(names(&s), ["errors"], "{s}");
    commit(d, "src/moved.rs", &big("mine(2)"));
    let s = past_scout(&at(d, runs.path(), "r3"));
    for name in FINISHED {
        only(&prompt(&s, name), &r1, "src/moved.rs");
    }
}
