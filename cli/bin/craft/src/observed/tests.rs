//! A submit holds the run's lock from taking the driver's observations, through the kind's step,
//! to forgetting them — pinned by trying the lock from another handle at each point — so a note
//! that lands meanwhile — a late one of the round being submitted — waits for it, and what the
//! note says it kept is in the run once it is done, never taken and forgotten under it.

use std::time::Duration;

use serde_json::json;

use super::{submit, submit_then};

/// Whether another handle on the run's lock finds it held.
fn locked(run: &std::path::Path) -> bool {
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .open(craft_step::claude::lock::file(run))
        .unwrap();
    match lock.try_lock() {
        Ok(()) => false,
        Err(std::fs::TryLockError::WouldBlock) => true,
        Err(std::fs::TryLockError::Error(e)) => panic!("{e}"),
    }
}

#[test]
fn a_note_that_lands_while_a_submit_runs_waits_and_what_it_kept_stays_in_the_run() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    let round = json!({"round": 1, "tasks": [
        {"id": "a", "on": "named", "agent": "craft:rust-reviewer", "got": "empty"},
        {"id": "a", "on": "default", "agent": "craft:rust-reviewer"},
    ]})
    .to_string();
    let late = "a word a host kept late".to_owned();
    let mut note = None;
    let mut forgot = false;
    let step = submit_then(
        run,
        "review",
        Some(&round),
        false,
        |_| {
            assert!(locked(run), "the kind's step runs under the run's lock");
            // The note step of the round still in flight: it lands now, in the submit's window.
            let (dir, said, word) = (run.to_owned(), round.clone(), late.clone());
            let lands = std::thread::spawn(move || {
                let held = craft_step::claude::note_lock(&dir).unwrap();
                craft_step::claude::noting(&held, &dir, Some(&said), &[word], &[]).unwrap()
            });
            std::thread::sleep(Duration::from_millis(300));
            assert!(
                !lands.is_finished(),
                "the note waits while the submit holds the run"
            );
            note = Some(lands);
            // The kind's step: it takes the notes the run kept, saves, and forgets them.
            let taken = craft_step::noted::kept(run).unwrap();
            craft_step::noted::forget(run);
            Ok(json!({"run": run.display().to_string(), "taken": taken}))
        },
        |dir| {
            assert!(
                locked(dir),
                "the observations are forgotten under the run's lock"
            );
            forgot = true;
            craft_step::claude::submitted(dir);
        },
    )
    .unwrap();
    assert!(forgot);
    assert!(
        step["taken"].to_string().contains("round 1: 1 task(s)"),
        "{step}"
    );
    let said = note.unwrap().join().unwrap();
    // The waiting note took the lock as the submit let it go; both done, neither holds it: asked
    // for up to a second, not once, as a one-shot probe failed under load.
    let began = std::time::Instant::now();
    while locked(run) && began.elapsed() < Duration::from_secs(1) {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(!locked(run), "let go once the submit and the note are done");
    assert!(said.contains(&late), "{said:?}");
    let in_run = craft_step::noted::kept(run).unwrap();
    for kept in &said {
        assert!(
            in_run.contains(kept),
            "the note said it kept {kept:?}; the run holds {in_run:?}"
        );
    }
}

#[test]
fn a_submit_waits_while_another_holds_the_runs_lock_and_goes_on_once_it_is_let_go() {
    let d = tempfile::tempdir().unwrap();
    let run = d.path();
    let hold = Duration::from_millis(200);
    let (holding, holds) = std::sync::mpsc::channel();
    std::thread::scope(|s| {
        s.spawn(move || {
            let lock = craft_step::claude::lock::hold(run).unwrap();
            holding.send(()).unwrap();
            std::thread::sleep(hold);
            drop(lock);
        });
        holds.recv().unwrap();
        let began = std::time::Instant::now();
        let mut ran = false;
        let step = submit(run, "review", None, false, |_| {
            ran = true;
            Ok(json!({"run": run.display().to_string()}))
        })
        .unwrap();
        assert!(ran, "{step}");
        assert!(began.elapsed() >= hold / 2, "{:?}", began.elapsed());
    });
}
