//! What a run checks before it keeps the graph's answer for its head (realm @nick/craft, node
//! #89): the index named the key's head, the checkout still stands as the key says, the run was
//! not stopped, and it holds the key's lock. An answer the time cut and none kept is one the next run
//! asks again; what the graph leaves out of every answer is not.

use std::path::Path;
use std::time::Duration;

use super::kept::{Scratch, cognitive, kept_files};
use crate::cancel::Cancel;
use crate::consumers::answer::Answer;
use crate::consumers::kept::{Key, answered, answered_within, key};
use crate::consumers::symbols::Symbol;
use crate::consumers::{Consumers, graph};
use crate::gate::lines::Lines;

/// The hook the stand-in runs while the graph is asked its numbers.
fn while_asked(s: &Scratch, hook: &str) {
    std::fs::write(s.t.path().join("rows.json.hook"), hook).unwrap();
}

#[test]
fn an_edit_while_the_graph_is_asked_keeps_nothing() {
    let s = Scratch::new(false);
    s.answers(2, "");
    let lib = s.repo.join("src/lib.rs");
    while_asked(
        &s,
        &format!("printf '// edited\\n' >> '{}'\n", lib.display()),
    );
    let (c, _) = s.run("base");
    assert_eq!(cognitive(&c), [2], "{c:?}");
    assert!(
        kept_files(&s.kept()).is_empty(),
        "kept for a tree edited meanwhile"
    );
}

#[test]
fn a_commit_while_the_graph_is_asked_keeps_nothing() {
    let s = Scratch::new(false);
    s.answers(2, "");
    let commit = format!(
        "git -C '{}' -c user.name=t -c user.email=t@example.com commit -q --allow-empty -m x\n",
        s.repo.display()
    );
    while_asked(&s, &commit);
    let (c, _) = s.run("base");
    assert_eq!(cognitive(&c), [2], "{c:?}");
    assert!(
        kept_files(&s.kept()).is_empty(),
        "kept for a head moved meanwhile"
    );
}

#[test]
fn an_index_naming_another_commit_than_the_head_keeps_nothing() {
    let s = Scratch::naming(false, "base");
    s.answers(2, "");
    let (c, _) = s.run("base");
    assert_eq!(cognitive(&c), [2], "{c:?}");
    assert!(
        kept_files(&s.kept()).is_empty(),
        "kept from another commit's index"
    );
}

/// What keeping a lasting answer of `s`'s head comes to under `cancel`, the run stopped while it
/// asks when `stop`: how many answers stand kept after it.
fn kept_after(s: &Scratch, cancel: &Cancel, stop: bool) -> usize {
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let walk = crate::consumers::graph::walk(&s.graph.tool);
    let k = key(&s.repo, &diff, (&s.graph.tool, walk), &[], true).unwrap();
    let ask = || {
        if stop {
            cancel.cancel();
        }
        let answer = Answer {
            indexed: true,
            head: diff.head.clone(),
            ..Answer::default()
        };
        (answer, true)
    };
    answered(Some((&k, &s.kept())), ask, cancel);
    kept_files(&s.kept()).len()
}

#[test]
fn a_run_stopped_while_it_asked_keeps_nothing() {
    let s = Scratch::new(false);
    assert_eq!(kept_after(&s, &Cancel::default(), true), 0);
    assert_eq!(
        kept_after(&s, &Cancel::default(), false),
        1,
        "nothing kept at all"
    );
}

#[test]
fn a_run_without_the_key_s_lock_keeps_nothing() {
    let s = Scratch::new(false);
    // The key's lock cannot be made: where its directory goes stands a file.
    std::fs::create_dir_all(s.kept()).unwrap();
    let locks = s.kept().join("locks");
    std::fs::write(&locks, "").unwrap();
    assert_eq!(kept_after(&s, &Cancel::default(), false), 0);
    std::fs::remove_file(&locks).unwrap();
    assert_eq!(
        kept_after(&s, &Cancel::default(), false),
        1,
        "nothing kept at all"
    );
}

#[test]
fn a_run_beside_waits_out_a_holder_that_spends_both_its_budgets() {
    let s = Scratch::new(false);
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let walk = crate::consumers::graph::walk(&s.graph.tool);
    let k = key(&s.repo, &diff, (&s.graph.tool, walk), &[], true).unwrap();
    // Short budgets: the holder spends an index's and its questions' whole.
    let budget = std::time::Duration::from_secs(2);
    let wait = crate::consumers::graph::held_at_most(budget);
    let answer = |cognitive: &str| Answer {
        indexed: true,
        skipped: cognitive.into(),
        head: diff.head.clone(),
        ..Answer::default()
    };
    let dir = s.kept();
    let none = Cancel::default();
    let (first, second) = std::thread::scope(|sc| {
        let holder = sc.spawn(|| {
            let ask = || {
                std::thread::sleep(budget * 2);
                (answer("the holder's"), true)
            };
            answered_within(Some((&k, &dir)), (ask, wait), &none)
        });
        std::thread::sleep(std::time::Duration::from_millis(300));
        let beside = answered_within(
            Some((&k, &dir)),
            (|| (answer("asked beside"), true), wait),
            &none,
        );
        (holder.join().unwrap(), beside)
    });
    assert_eq!(first.0.skipped, "the holder's");
    assert_eq!(
        second.0.skipped, "the holder's",
        "the run beside gave up and asked"
    );
    assert!(second.1.starts_with("not asked again"), "{}", second.1);
}

/// The key of `s`'s head.
fn key_of(s: &Scratch) -> Key {
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let walk = graph::walk(&s.graph.tool);
    key(&s.repo, &diff, (&s.graph.tool, walk), &[], true).unwrap()
}

/// What `s`'s graph answers when its time is over before any question (3 s: less than the share
/// kept for reading the index again), its index ready as it stood: an answer that may be kept.
fn time_cut(s: &Scratch) -> (Answer, bool) {
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let locks = s.t.path().join("locks");
    let none = Cancel::default();
    let ready = graph::ready(&s.repo, &diff.merge_base, (&s.graph, &locks), &none);
    let found = [Symbol {
        name: "k8s_rule_to_api".into(),
        file: "src/lib.rs".into(),
        line: 1,
    }];
    let changed = Lines::parse(
        "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -0,0 +1 @@\n+a\n",
    );
    let ready = ready.map(|r| r.with_left(Duration::from_secs(3)));
    let (answer, lasts) = Answer::of(ready, &found, &changed, true);
    assert!(lasts, "{answer:?}");
    assert!(answer.skipped.contains("budget ran out"), "{answer:?}");
    (answer, lasts)
}

/// Whether the round counts whose graph answer is the one a run takes `at`, cut by the time when it
/// asks, and whether it did ask.
fn counts(s: &Scratch, at: Option<(&Key, &Path)>) -> (bool, bool) {
    let mut asked = false;
    let ask = || {
        asked = true;
        time_cut(s)
    };
    let (answer, _) = answered(at, ask, &Cancel::default());
    let mut list = Consumers::default();
    answer.into_list(&mut list);
    assert!(!list.graph_skipped.is_empty(), "{list:?}");
    (list.graph_answered(), asked)
}

#[test]
fn an_answer_the_time_cut_counts_once_kept_and_when_taken_as_kept() {
    let s = Scratch::new(false);
    let (k, dir) = (key_of(&s), s.kept());
    assert_eq!(counts(&s, Some((&k, &dir))), (true, true));
    assert_eq!(kept_files(&dir).len(), 1);
    assert_eq!(counts(&s, Some((&k, &dir))), (true, false), "asked again");
}

#[test]
fn an_answer_the_time_cut_and_no_run_could_keep_does_not_count() {
    let s = Scratch::new(false);
    assert_eq!(counts(&s, None), (false, true), "no key");

    // The key's lock cannot be made: where its directory goes stands a file.
    let (k, dir) = (key_of(&s), s.kept());
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("locks"), "").unwrap();
    assert_eq!(counts(&s, Some((&k, &dir))), (false, true), "no lock");

    // Its index names no commit.
    let s = Scratch::naming(false, "-q --verify nowhere");
    let (k, dir) = (key_of(&s), s.kept());
    assert_eq!(counts(&s, Some((&k, &dir))), (false, true), "no head");
    assert!(kept_files(&dir).is_empty());
}

#[test]
fn an_answer_the_time_cut_whose_keep_failed_does_not_count() {
    // A directory stands where the answer goes, so it cannot be put there.
    let s = Scratch::new(false);
    let (k, dir) = (key_of(&s), s.kept());
    assert_eq!(counts(&s, Some((&k, &dir))), (true, true));
    let file = kept_files(&dir).remove(0);
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    assert_eq!(counts(&s, Some((&k, &dir))), (false, true), "not renamed");
    std::fs::remove_dir(&file).unwrap();
    assert_eq!(counts(&s, Some((&k, &dir))), (true, true));
}

#[cfg(unix)]
#[test]
fn an_answer_the_time_cut_beside_an_unwritable_directory_does_not_count() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new(false);
    let (k, dir) = (key_of(&s), s.kept());
    // The lock is there already; the answer beside it cannot be written.
    assert_eq!(counts(&s, Some((&k, &dir))), (true, true));
    std::fs::remove_file(kept_files(&dir).remove(0)).unwrap();
    let mode = |m| std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(m)).unwrap();
    mode(0o500);
    if std::fs::write(dir.join("probe"), "").is_ok() {
        mode(0o700);
        return; // A user no mode holds back.
    }
    let told = counts(&s, Some((&k, &dir)));
    mode(0o700);
    assert_eq!(told, (false, true));
}

/// The next run gets no more of what the graph leaves out of every answer, kept or not.
#[test]
fn a_gap_of_the_index_s_own_counts_though_its_answer_was_not_kept() {
    let s = Scratch::naming(false, "base");
    s.answers(2, r#",["short"]"#);
    let (c, _) = s.run("base");
    assert!(kept_files(&s.kept()).is_empty());
    assert_eq!(c.metrics_unread.len(), 1, "{c:?}");
    assert!(c.graph_answered(), "{c:?}");
}
