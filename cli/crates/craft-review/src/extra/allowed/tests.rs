use super::*;
use crate::extra::{not_reached, request, section};

/// A run of `files` the coverage exit ended before its lenses, with `extra` asked for.
fn ended(files: &[&str], extra: Extra) -> RunState {
    let mut s: RunState = serde_json::from_value(serde_json::json!({
        "version": crate::state::STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": "h", "dirty": false,
                 "files": files, "stat": "", "log": ""},
        "tracks": [], "light": false, "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    s.gate = crate::gate::Gate::not_asked();
    s.exit = Some(crate::coverage::Exit {
        verdict: "INCOMPLETE (no language profile)".into(),
        line: String::new(),
        not_run: None,
        listed: None,
    });
    s.extra = extra;
    s
}

fn list(lenses: &[&str], widened: bool) -> Allowed {
    Allowed {
        lenses: lenses.iter().map(|l| (*l).to_owned()).collect(),
        widened,
    }
}

#[test]
fn a_run_ended_before_its_lenses_names_the_reviewers_the_allowed_list_cut() {
    let listed = list(&["extra:reviewer"], false);
    let mut e = request(Some("reviewer, ghost, bad/name"), false);
    let note = allow(&mut e, &listed).unwrap();
    assert!(
        note.contains("names the project's own reviewers reviewer"),
        "{note}"
    );
    assert_eq!(
        (e.how, e.agents.as_slice()),
        (How::Listed, ["reviewer".to_owned()].as_slice())
    );
    assert!(e.sought.is_empty(), "the run named it: no search");
    let mut run = ended(&["a.zig"], e);
    not_reached(&mut run);
    let text = section(&run);
    assert!(
        text.contains("Chosen: named by the reviewer's allowed list.\nRan: none.\nCut by the reviewer's allowed list: extra:ghost, extra:bad/name.\n- \u{26a0}\u{fe0f} coverage gap: reviewer -- not run"),
        "{text}"
    );
    assert!(!text.contains("coverage gap: ghost"), "{text}");
    assert!(
        run.not_run.iter().all(|n| !n.contains("reviewer")),
        "{:?}",
        run.not_run
    );
    assert!(
        run.capped
            .iter()
            .any(|c| c
                .starts_with("extra lens reviewer the reviewer's allowed list names — not run")),
        "{:?}",
        run.capped
    );

    let mut e = request(Some("ghost"), false);
    assert_eq!(allow(&mut e, &list(&["rust:errors"], false)), None);
    assert_eq!(e.how, How::Off);
    let mut run = ended(&["a.zig"], e);
    not_reached(&mut run);
    assert_eq!(
        section(&run),
        "\n\n## Extra lenses\nCut by the reviewer's allowed list: extra:ghost.\n"
    );

    let mut e = request(Some("ghost"), false);
    assert_eq!(allow(&mut e, &list(&["extra:reviewer"], true)), None);
    assert_eq!(e.agents, ["ghost"], "--all-lenses runs it");
    let mut run = ended(&["a.zig"], e);
    not_reached(&mut run);
    assert!(
        section(&run).contains(
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them: extra:ghost."
        ),
        "{}",
        section(&run)
    );
}

#[test]
fn a_list_is_the_composition_of_the_reviewers_whatever_the_run_asked() {
    for asked in [
        request(None, true),
        request(None, false),
        request(Some("off"), true),
    ] {
        let mut e = asked;
        let note = allow(&mut e, &list(&["extra:reviewer"], false));
        assert!(note.is_some());
        assert_eq!(
            (e.how, e.agents.clone(), e.sought.clone()),
            (
                How::Listed,
                vec!["reviewer".to_owned()],
                vec!["reviewer".to_owned()]
            )
        );
    }
    let mut e = request(None, true);
    let note = allow(&mut e, &list(&["rust:errors"], false)).unwrap();
    assert!(
        note.contains("names none of the project's own reviewers: none is discovered or run"),
        "{note}"
    );
    assert_eq!(e.how, How::Off);
    assert_eq!(
        allow(&mut request(None, false), &list(&["rust:errors"], false)),
        None
    );
}

#[test]
fn a_listed_reviewer_the_project_lacks_does_not_run_and_says_why() {
    let mut e = request(None, true);
    allow(&mut e, &list(&["extra:a", "extra:b"], false));
    seek(&mut e, &["a".to_owned()], "read");
    assert_eq!(e.agents, ["a"]);
    assert_eq!(
        e.failed,
        [Failed {
            agent: "b".into(),
            why: "not found among the session project's reviewing agents under .claude/agents"
                .into()
        }]
    );
    assert!(e.sought.is_empty());
    let mut e = request(None, true);
    allow(&mut e, &list(&["extra:a"], false));
    seek(&mut e, &[], DISCOVERY_SKIPPED);
    assert!(e.agents.is_empty());
    assert_eq!(e.failed[0].why, format!("not found: {DISCOVERY_SKIPPED}"));
}

#[test]
fn reviewers_run_alone_only_while_some_are_left_to_run_under_a_list() {
    let mut run = ended(&["a.rs"], request(Some("reviewer"), false));
    assert!(!alone(&run), "no list");
    run.context.allowed = Some(list(&["extra:reviewer"], false));
    assert!(alone(&run));
    run.extra.how = How::Off;
    assert!(
        !alone(&run),
        "off: no task would mark them reached, and the rounds would spin"
    );
    run.extra.how = How::Listed;
    run.extra.reached = true;
    assert!(!alone(&run));
    run.extra.reached = false;
    run.extra.agents.clear();
    assert!(!alone(&run));
}

#[test]
fn a_listed_reviewer_the_run_did_not_name_is_sought_beside_one_it_named() {
    let mut e = request(Some("reviewer"), false);
    allow(&mut e, &list(&["extra:reviewer", "extra:ghost"], false));
    assert_eq!(e.agents, ["reviewer", "ghost"]);
    assert_eq!(e.sought, ["ghost"], "the run vouched for reviewer alone");
}

#[test]
fn reviewers_never_reached_say_only_what_the_list_cut() {
    let mut e = request(Some("reviewer"), false);
    allow(&mut e, &list(&["extra:reviewer"], false));
    let run = ended(&["a.rs"], e);
    assert_eq!(section(&run), "", "not reached and nothing cut");
}

#[test]
fn a_discovered_reviewer_that_could_not_run_is_said_never_a_gap() {
    let mut e = request(None, true);
    e.reached = true;
    e.failed.push(Failed {
        agent: "critic".into(),
        why: "died".into(),
    });
    let mut run = ended(&["a.rs"], e);
    run.exit = None;
    let text = section(&run);
    assert!(
        text.contains("- critic could not run: died (discovered, not named, so no coverage gap)."),
        "{text}"
    );
}
