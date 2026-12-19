//! What a run checks before it keeps the graph's answer for its head (realm @nick/craft, node
//! #89): the index named the key's head, the checkout still stands as the key says, the run was
//! not stopped, and it holds the key's lock.

use super::kept::{Scratch, cognitive, kept_files};
use crate::cancel::Cancel;
use crate::consumers::answer::Answer;
use crate::consumers::kept::{answered, answered_within, key};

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
