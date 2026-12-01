//! A submit holds the run's lock from taking the driver's observations to forgetting them, so a
//! note that lands meanwhile — a late one of the round being submitted — waits for it, and what
//! the note says it kept is in the run once it is done, never taken and forgotten under it.

use std::time::Duration;

use serde_json::json;

use super::submit;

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
    let step = submit(run, Some(&round), false, |_| {
        // The note step of the round still in flight: it lands now, in the submit's window.
        let (dir, said, word) = (run.to_owned(), round.clone(), late.clone());
        let lands = std::thread::spawn(move || {
            craft_step::claude::noting(&dir, Some(&said), &[word], &[]).unwrap()
        });
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            !lands.is_finished(),
            "the note waits while the submit holds the run"
        );
        note = Some(lands);
        // The kind's step: it takes the notes the run kept, saves, and forgets them.
        let taken = craft_step::noted::kept(run);
        craft_step::noted::forget(run);
        Ok(json!({"run": run.display().to_string(), "taken": taken}))
    })
    .unwrap();
    assert!(
        step["taken"].to_string().contains("round 1: 1 task(s)"),
        "{step}"
    );
    let said = note.unwrap().join().unwrap();
    assert!(said.contains(&late), "{said:?}");
    let in_run = craft_step::noted::kept(run);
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
        let step = submit(run, None, false, |_| {
            ran = true;
            Ok(json!({"run": run.display().to_string()}))
        })
        .unwrap();
        assert!(ran, "{step}");
        assert!(began.elapsed() >= hold / 2, "{:?}", began.elapsed());
    });
}
