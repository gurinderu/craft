//! Commits `git patch-id` gives one id though they do not make one change: only replaying the old
//! one tells them apart (realm @nick/craft, node #1059).

use std::path::Path;

use super::Branch;
use crate::chain::RoundRecord;
use crate::git::patch;

/// Two functions alike in all but their names, a guard at the top of those `guarded`, `head` before
/// them.
fn twins(head: &str, guarded: [bool; 2]) -> Vec<u8> {
    let body = |name: &str, guard: bool| {
        let guard = if guard {
            "    if i >= len { return 0; }\n"
        } else {
            ""
        };
        format!(
            "fn {name}() {{\n    // a\n    // b\n    // c\n{guard}    // d\n    // e\n    // f\n}}\n"
        )
    };
    let [one, two] = guarded;
    let text = [
        head,
        &body("read_admin", one),
        "\n\n\n",
        &body("read_user", two),
    ];
    text.concat().into_bytes()
}

/// The patch id of the commit `of`.
fn id(dir: &Path, of: &str) -> String {
    let ids = patch::ids(dir, &format!("{of}^"), of).unwrap();
    ids[of].clone()
}

/// A branch whose last reviewed commit is `was`, and whose rewrite makes `now` in its place; its
/// reviewed head and the image of it.
fn rewritten(files: &[(&str, &[u8])], was: &dyn Fn(&Branch), now: &dyn Fn(&Branch)) -> Branch {
    let mut b = Branch::over(files);
    b.to(&b.old[2]);
    was(&b);
    let head = b.git(&["rev-parse", "HEAD"]);
    let round = RoundRecord {
        head: head.clone(),
        ..b.round()
    };
    b.file("r1", &round);
    b.to("origin/main");
    b.pick(&[0, 1, 2]);
    now(&b);
    b.old.push(head);
    b
}

/// The reviewed head and its image make patches of one id: the comparison of ids alone would carry
/// the chain.
#[track_caller]
fn one_id(b: &Branch) {
    let now = b.git(&["rev-parse", "HEAD"]);
    assert_eq!(id(&b.dir, b.old.last().unwrap()), id(&b.dir, &now));
}

#[test]
fn a_hunk_moved_to_a_place_with_the_same_context_is_refused() {
    let guard = |guarded| {
        move |b: &Branch| {
            b.commit("twins.rs", &twins("", guarded));
        }
    };
    let files: &[(&str, &[u8])] = &[("twins.rs", &twins("", [false, false]))];
    let (was, moved) = (guard([true, false]), guard([false, true]));
    let b = rewritten(files, &was, &moved);
    one_id(&b);
    b.refused("does not make the change of");
    let b = rewritten(files, &was, &was);
    b.carry("origin/main", false).unwrap();
}

/// `git patch-id` leaves out the path of a file whose patch has no text when it follows a binary
/// one.
#[test]
fn a_file_with_no_text_after_a_binary_one_is_told_by_its_path() {
    let change = |b: &Branch, kind: &str, path: &str| {
        std::fs::write(b.dir.join("a.png"), b"\0a").unwrap();
        match kind {
            "mode" => {}
            "empty" => std::fs::write(b.dir.join(path), b"").unwrap(),
            _ => std::fs::write(b.dir.join(path), b"\0b").unwrap(),
        }
        b.git(&["add", "."]);
        if kind == "mode" {
            b.git(&["update-index", "--chmod=+x", path]);
        }
        b.git(&["commit", "-qm", kind]);
    };
    let files: &[(&str, &[u8])] = &[("deploy.sh", b"d\n"), ("wipe.sh", b"w\n")];
    for (kind, was, now) in [
        ("mode", "deploy.sh", "wipe.sh"),
        ("empty", "b.py", "c.py"),
        ("binary", "b.png", "c.png"),
    ] {
        let b = rewritten(files, &|b| change(b, kind, was), &|b| change(b, kind, now));
        one_id(&b);
        b.refused("does not make the change of");
        let b = rewritten(files, &|b| change(b, kind, was), &|b| change(b, kind, was));
        b.carry("origin/main", false).unwrap();
    }
}

/// The trunk's own edit of the file, above the branch's: the commit stands lower than it was read,
/// where git itself moves it.
#[test]
fn a_file_the_new_base_changed_elsewhere_carries_the_chain() {
    let files: &[(&str, &[u8])] = &[("twins.rs", &twins("", [false, false]))];
    let b = Branch::over(files);
    b.to(&b.old[2]);
    let head = b.commit("twins.rs", &twins("", [false, true]));
    let round = RoundRecord { head, ..b.round() };
    b.file("r1", &round);
    b.to("origin/main");
    let trunk = b.commit("twins.rs", &twins("//! new\n\n\n\n", [false, false]));
    b.git(&["update-ref", "refs/remotes/origin/main", &trunk]);
    b.pick(&[0, 1, 2]);
    let to = b.commit("twins.rs", &twins("//! new\n\n\n\n", [false, true]));
    assert_eq!(b.carry("origin/main", false).unwrap().to, to);
}

/// The trunk renamed the directory a reviewed commit adds a file to: git would not replay it
/// without asking, whatever the branch made of it.
#[test]
fn a_commit_git_cannot_replay_cleanly_is_refused() {
    let files: &[(&str, &[u8])] = &[("d/x.rs", b"fn x() {}\n"), ("d/y.rs", b"fn y() {}\n")];
    let b = Branch::over(files);
    b.to(&b.old[2]);
    let head = b.commit("d/new.rs", b"fn n() {}\n");
    let round = RoundRecord { head, ..b.round() };
    b.file("r1", &round);
    b.to("origin/main");
    b.git(&["mv", "d", "e"]);
    b.git(&["commit", "-qm", "renamed"]);
    let trunk = b.git(&["rev-parse", "HEAD"]);
    b.git(&["update-ref", "refs/remotes/origin/main", &trunk]);
    b.pick(&[0, 1, 2]);
    std::fs::create_dir(b.dir.join("d")).unwrap();
    b.commit("d/new.rs", b"fn n() {}\n");
    b.refused("conflicts when replayed");
}

/// Each commit is replayed, not the range alone: a guard put in the other function and taken out
/// again leaves the tree the old commits left, but no lens read the commits that did it.
#[test]
fn a_moved_hunk_a_later_commit_takes_back_is_refused() {
    let twice = |guarded| {
        move |b: &Branch| {
            b.commit("twins.rs", &twins("", guarded));
            b.commit("twins.rs", &twins("", [false, false]));
        }
    };
    let files: &[(&str, &[u8])] = &[("twins.rs", &twins("", [false, false]))];
    let b = rewritten(files, &twice([true, false]), &twice([false, true]));
    let old = b.old.last().unwrap();
    b.git(&["diff", "--exit-code", old, "HEAD", "--", "twins.rs"]);
    b.refused("does not make the change of");
}
