//! When a chain is carried over a rebase, and what each unmet condition says (realm @nick/craft,
//! node #1059).

use std::path::{Path, PathBuf};

use super::{Rebased, carry};
use crate::chain::{Covered, Key, RoundRecord, file_record, now_ms, record};
use crate::git::tests::git;

/// A branch `b` of three reviewed commits — the last two append the same line, so make one patch —
/// off a trunk that has since gone on, `HEAD` detached there.
struct Branch {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    runs: PathBuf,
    /// Where the branch left the trunk, and its commits, oldest first.
    left: String,
    old: Vec<String>,
}

fn commit(dir: &Path, file: &str, text: &[u8]) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-qm", file]);
    git(dir, &["rev-parse", "HEAD"])
}

impl Branch {
    fn new() -> Self {
        Self::over(&[])
    }

    /// A branch as [`Self::new`]'s, off a trunk that holds `files` too.
    fn over(files: &[(&str, &[u8])]) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let (dir, runs) = (tmp.path().join("repo"), tmp.path().join("runs"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&runs).unwrap();
        git(&dir, &["init", "-q", "-b", "b"]);
        // A mode set in the index alone is no edit of the tree, as where files have no modes.
        git(&dir, &["config", "core.fileMode", "false"]);
        for (file, text) in files {
            let at = dir.join(file);
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(at, text).unwrap();
        }
        let left = commit(&dir, "z.txt", b"z\nz\nz\nz\n");
        let old = vec![
            commit(&dir, "a.rs", b"fn a() {}\n"),
            commit(&dir, "z.txt", b"z\nz\nz\nz\nz\n"),
            commit(&dir, "z.txt", b"z\nz\nz\nz\nz\nz\n"),
        ];
        let branch = Self {
            _tmp: tmp,
            dir,
            runs,
            left,
            old,
        };
        branch.to(&branch.left);
        let trunk = commit(&branch.dir, "trunk.rs", b"fn t() {}\n");
        branch.git(&["update-ref", "refs/remotes/origin/main", &trunk]);
        branch.file("r1", &branch.round());
        branch
    }

    fn git(&self, args: &[&str]) -> String {
        git(&self.dir, args)
    }

    fn to(&self, commit: &str) {
        self.git(&["checkout", "-q", "--detach", commit]);
    }

    /// Stands the reviewed commits at `which` again on `HEAD`.
    fn pick(&self, which: &[usize]) {
        for i in which {
            self.git(&["cherry-pick", &self.old[*i]]);
        }
    }

    fn commit(&self, file: &str, text: &[u8]) -> String {
        commit(&self.dir, file, text)
    }

    /// The finished round that read the branch over a clean tree.
    fn round(&self) -> RoundRecord {
        RoundRecord {
            started_at_ms: 10,
            covered: Some(Covered {
                merge_base: self.left.clone(),
                ..Covered::default()
            }),
            ..record("/r", "b", &self.old[2], 1, Vec::new())
        }
    }

    fn file(&self, run: &str, round: &RoundRecord) {
        let dir = self.runs.join(run);
        std::fs::create_dir_all(&dir).unwrap();
        file_record(&dir, round).unwrap();
    }

    fn carry(&self, base: &str, delta: bool) -> Result<Rebased, String> {
        let key = Key {
            repo: "/r",
            branch: "b",
            scope: "",
        };
        let got = carry(&self.runs, &self.dir, key, (base, delta));
        got.map(|(_, r)| r).map_err(|e| e.to_string())
    }

    fn refused(&self, why: &str) {
        let got = self.carry("origin/main", false).unwrap_err();
        assert!(got.contains(why), "want {why:?}: {got}");
    }
}

#[test]
fn commits_that_stand_again_first_and_in_order_carry_the_chain_to_the_last_of_them() {
    let b = Branch::new();
    b.pick(&[0, 1, 2]);
    b.git(&["commit", "-q", "--amend", "-m", "reworded"]);
    let to = b.git(&["rev-parse", "HEAD"]);
    let want = Rebased {
        from: b.old[2].clone(),
        to,
        onto: b.git(&["rev-parse", "origin/main"]),
    };
    assert_eq!(b.carry("origin/main", false), Ok(want.clone()));
    // What came after them, a commit of the same patch included, moves nothing.
    b.commit("z.txt", b"z\nz\nz\nz\nz\nz\nz\n");
    b.git(&["commit", "-q", "--allow-empty", "-m", "empty"]);
    assert_eq!(b.carry("origin/main", false), Ok(want.clone()));
    // A delta names the last reviewed commit, which says nothing of where the branch starts.
    assert_eq!(b.carry(&b.old[2], true), Ok(want));
}

#[test]
fn a_history_that_does_not_start_with_the_very_commits_is_refused() {
    let b = Branch::new();
    let differs = "does not make the patch of";
    let again = |how: &dyn Fn(), why: &str| {
        b.to("origin/main");
        how();
        b.refused(why);
    };
    let inserted = || {
        b.commit("new.rs", b"fn n() {}\n");
        b.pick(&[0, 1, 2]);
    };
    again(&inserted, differs);
    again(&|| b.pick(&[0, 1]), "fewer commits than round 1 read");
    let dropped = || {
        b.pick(&[1, 2]);
        b.commit("new.rs", b"fn n() {}\n");
    };
    again(&dropped, differs);
    again(&|| b.pick(&[1, 0, 2]), differs);
    let squashed = || {
        b.pick(&[0, 1, 2]);
        b.git(&["reset", "-q", "--soft", "HEAD~2"]);
        b.git(&["commit", "-qm", "squashed"]);
        b.commit("new.rs", b"fn n() {}\n");
    };
    again(&squashed, differs);
    let edited = |text: &'static [u8]| {
        std::fs::write(b.dir.join("a.rs"), text).unwrap();
        b.git(&["commit", "-qa", "--amend", "--no-edit"]);
        b.pick(&[1, 2]);
    };
    for text in [b"fn a() {1}\n".as_slice(), b"fn a()  {}\n", b"fn a() {}"] {
        let how = || {
            b.pick(&[0]);
            edited(text);
        };
        again(&how, differs);
    }
}

/// An empty commit makes no patch, so nothing says it is the same one, though it stands in place.
#[test]
fn an_empty_commit_among_those_read_is_refused() {
    let b = Branch::new();
    b.to(&b.old[2]);
    b.git(&["commit", "-q", "--allow-empty", "-m", "empty"]);
    let head = b.git(&["rev-parse", "HEAD"]);
    let round = RoundRecord { head, ..b.round() };
    b.file("r1", &round);
    b.to("origin/main");
    b.pick(&[0, 1, 2]);
    b.git(&["commit", "-q", "--allow-empty", "-m", "empty"]);
    b.refused("has no patch to compare");
}

#[test]
fn a_merge_in_either_history_is_refused() {
    let b = Branch::new();
    b.pick(&[0, 1, 2]);
    b.to("origin/main~1");
    let side = b.commit("side.rs", b"fn s() {}\n");
    b.to("origin/main");
    b.pick(&[0, 1, 2]);
    b.git(&["merge", "-q", "--no-edit", &side]);
    b.refused("a merge among the commits of the rewritten branch");
    b.to(&b.old[2]);
    b.git(&["merge", "-q", "--no-edit", &side]);
    let head = b.git(&["rev-parse", "HEAD"]);
    let round = RoundRecord { head, ..b.round() };
    b.file("r1", &round);
    b.to("origin/main");
    b.pick(&[0, 1, 2]);
    b.commit("side.rs", b"fn s() {}\n");
    b.refused("a merge among the commits that round read");
}

/// A round that did not finish, read what no commit holds, does not say what it read, or whose head
/// is gone has nothing to compare; nor has one that read from elsewhere than the branch's start.
#[test]
fn a_round_whose_read_no_commit_holds_is_refused() {
    let b = Branch::new();
    b.pick(&[0, 1, 2]);
    let covered = |c: Covered| RoundRecord {
        covered: Some(c),
        ..b.round()
    };
    let from = |merge_base: &str| {
        covered(Covered {
            merge_base: merge_base.to_owned(),
            ..Covered::default()
        })
    };
    let dirty = Covered {
        dirty: true,
        ..b.round().covered.unwrap()
    };
    let cases = [
        (
            RoundRecord {
                incomplete: true,
                ..b.round()
            },
            "round 1 ended INCOMPLETE",
        ),
        (
            RoundRecord {
                covered: None,
                ..b.round()
            },
            "does not say what",
        ),
        (covered(dirty), "read uncommitted changes"),
        (
            RoundRecord {
                head: "1".repeat(40),
                ..b.round()
            },
            "is no longer in this repository",
        ),
        (from(&b.git(&["rev-parse", "HEAD"])), "do not start where"),
        // Over a delta alone, the commits before it never were read.
        (from(&b.old[0]), "does not make the patch of"),
        (from(&b.old[2]), "read no commit"),
    ];
    for (round, why) in cases {
        b.file("r1", &round);
        b.refused(why);
    }
}

/// A `fresh` run its red gate ended set the chain aside, wherever the rewrite left its marker; one
/// from before the round says nothing of it.
#[test]
fn a_chain_a_red_fresh_run_set_aside_is_not_taken_up_again() {
    let b = Branch::new();
    b.pick(&[0, 1, 2]);
    let marker = |head: &str, at: u64| RoundRecord {
        restart: true,
        started_at_ms: at,
        finished_at_ms: at,
        ..record("/r", "b", head, 1, Vec::new())
    };
    b.file("marker", &marker(&b.old[2], 5));
    b.carry("origin/main", false).unwrap();
    b.file("marker", &marker(&b.old[2], 20));
    b.refused("set the chain aside");
    // On the history, with the round filed since: the marker keeps names a carry would lose.
    b.file("marker", &marker(&b.git(&["rev-parse", "HEAD"]), 5));
    assert!(now_ms() > 5);
    b.refused("set the chain aside");
}

/// `git patch-id` reads no line past a NUL, so two such commits would pass for one; a binary file's
/// patch names its whole blobs, so it stands for itself.
#[test]
fn a_patch_git_cannot_tell_from_another_is_refused_and_a_binary_one_is_told_by_its_content() {
    let late = |end: &str| [b"x\n".repeat(5000).as_slice(), b"q\0", end.as_bytes()].concat();
    let cases = [
        (late("one\n"), late("two\n"), "a NUL byte"),
        (late("one\n"), late("one\n"), "a NUL byte"),
        (
            b"\0one".to_vec(),
            b"\0two".to_vec(),
            "does not make the patch",
        ),
        (b"\0one".to_vec(), b"\0one".to_vec(), ""),
    ];
    for (was, now, why) in cases {
        let b = Branch::new();
        b.to(&b.old[2]);
        let head = b.commit("data", &was);
        let round = RoundRecord { head, ..b.round() };
        b.file("r1", &round);
        b.to("origin/main");
        b.pick(&[0, 1, 2]);
        b.commit("data", &now);
        if why.is_empty() {
            b.carry("origin/main", false).unwrap();
        } else {
            b.refused(why);
        }
    }
}

/// A branch over another branch, both moved onto the trunk that went on: a delta is told from the
/// trunk, so the other branch's commits come first and nothing says any reviewed one was edited.
#[test]
fn a_delta_over_a_branch_that_is_not_the_trunks_is_refused_for_its_base() {
    let mut b = Branch::new();
    b.to(&b.left);
    let parent = b.commit("parent.rs", b"fn p() {}\n");
    b.pick(&[0, 1, 2]);
    let head = b.git(&["rev-parse", "HEAD"]);
    b.left.clone_from(&parent);
    let round = RoundRecord { head, ..b.round() };
    b.file("r1", &round);
    b.to("origin/main");
    b.git(&["cherry-pick", &parent]);
    let moved = b.git(&["rev-parse", "HEAD"]);
    b.pick(&[0, 1, 2]);
    let why = b.carry(&b.old[2], true).unwrap_err();
    assert!(why.contains("not on origin's default branch"), "{why}");
    assert!(!why.contains("patch"), "{why}");
    // Named, the branch it stands on is where both sides are told from.
    b.carry(&moved, false).unwrap();
}

#[test]
fn a_base_git_cannot_find_is_refused() {
    let b = Branch::new();
    b.pick(&[0, 1, 2]);
    assert!(b.carry("--all", false).unwrap_err().contains("could not"));
    assert!(b.carry("gone", false).unwrap_err().contains("could not"));
    b.git(&["update-ref", "-d", "refs/remotes/origin/main"]);
    let got = b.carry(&b.old[2], true).unwrap_err();
    assert!(got.contains("leaves its base is not known"), "{got}");
}

mod replay;
