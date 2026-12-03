use super::*;
use crate::extra::{DISCOVERY_SKIPPED, Definition, Failed, not_reached, request, section};

/// A run of `files` the coverage exit ended before its lenses, with `extra` asked for.
pub(super) fn ended(files: &[&str], extra: Extra) -> RunState {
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

pub(super) fn list(lenses: &[&str], widened: bool) -> Allowed {
    Allowed {
        lenses: lenses.iter().map(|l| (*l).to_owned()).collect(),
        widened,
    }
}

#[test]
fn a_run_ended_before_its_lenses_names_the_reviewers_the_allowed_list_cut() {
    let listed = list(&["extra:reviewer", "extra:solo"], false);
    let mut e = request(Some("reviewer, ghost, bad/name"), false);
    let note = allow(&mut e, &listed).unwrap();
    assert!(
        note.contains("names the project's own reviewers reviewer, solo: each runs, whatever the run asked for, when the session's project has an agent file of that name under .claude/agents and none of that name can edit; where those files are not read (the reviewed repo is not the session's project), one the run itself named runs as asked and one only the list names is a gap"),
        "{note}"
    );
    assert_eq!(
        (e.how, e.agents.as_slice()),
        (
            How::Listed,
            ["reviewer".to_owned(), "solo".to_owned()].as_slice()
        )
    );
    assert_eq!(
        e.sought,
        ["reviewer", "solo"],
        "sought though the run named it: a name no agent answers to is never handed out"
    );
    let mut run = ended(&["a.zig"], e);
    not_reached(&mut run);
    let text = section(&run);
    assert!(
        text.contains("Chosen: named by the reviewer's allowed list.\nRan: none.\nCut by the reviewer's allowed list: extra:ghost, extra:bad/name.\n- \u{26a0}\u{fe0f} coverage gap: reviewer -- not run"),
        "{text}"
    );
    assert!(!text.contains("coverage gap: ghost"), "{text}");
    // The run named `reviewer`: what its review needed, as without a list; `solo` the list alone
    // added, a coverage gap.
    assert_eq!(
        run.not_run,
        [
            "extra lens reviewer -- not run: no language profile covers the diff, so its review did not happen"
        ],
    );
    assert!(
        run.capped.len() == 1
            && run.capped[0]
                .starts_with("extra lens solo the reviewer's allowed list names — not run"),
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

/// An agent file named `name`, its `tools` and `disallowedTools` as given, describing no review.
fn def(name: &str, tools: &str, disallowed: &str) -> Definition {
    Definition {
        name: name.into(),
        description: "Checks things.".into(),
        tools: tools.into(),
        disallowed: disallowed.into(),
    }
}

#[test]
fn a_name_two_agent_files_declare_runs_only_when_neither_can_edit() {
    let read = def("a", "Read", "");
    assert_eq!(
        refusal(&[read.clone(), def("a", "Read, Grep", "")], "a"),
        None
    );
    for defs in [
        [read.clone(), def("a", "Edit", "")],
        [def("a", "Edit", ""), read],
    ] {
        assert_eq!(
            refusal(&defs, "a").as_deref(),
            Some("the agent `a` can edit files"),
            "{defs:?}"
        );
    }
}

#[test]
fn a_listed_reviewer_runs_on_its_agent_file_and_one_failing_the_check_says_which() {
    let mut e = request(None, true);
    allow(
        &mut e,
        &list(&["extra:a", "extra:b", "extra:c", "extra:d"], false),
    );
    let defs = [
        def("a", "Read, Grep", ""),
        def("c", "", ""),
        def("d", "", "Edit, Write, MultiEdit, NotebookEdit"),
    ];
    seek(&mut e, Some(&defs));
    assert_eq!(e.agents, ["a", "d"]);
    assert_eq!(
        e.failed,
        [
            Failed {
                agent: "b".into(),
                why: "no agent file `b` under .claude/agents".into()
            },
            Failed {
                agent: "c".into(),
                why: "the agent `c` can edit files".into()
            }
        ]
    );
    assert!(e.sought.is_empty());
}

#[test]
fn discovery_skipped_hands_out_only_what_the_run_itself_named() {
    let mut e = request(Some("a"), false);
    allow(&mut e, &list(&["extra:a", "extra:b"], false));
    seek(&mut e, None);
    assert_eq!(e.agents, ["a"]);
    assert_eq!(
        e.failed,
        [Failed {
            agent: "b".into(),
            why: format!("not found: {DISCOVERY_SKIPPED}")
        }]
    );
}

#[test]
fn reviewers_are_reached_alone_only_until_reached_under_a_list() {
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
    assert!(
        alone(&run),
        "none left to run: still reached, so the report says each that did not"
    );
}

#[test]
fn every_listed_reviewer_is_sought_one_the_run_names_too_included() {
    let mut e = request(Some("reviewer"), false);
    allow(&mut e, &list(&["extra:reviewer", "extra:ghost"], false));
    assert_eq!(e.agents, ["reviewer", "ghost"]);
    assert_eq!(
        e.sought,
        ["reviewer", "ghost"],
        "the run's naming vouches for none"
    );
    seek(&mut e, Some(&[]));
    assert!(e.agents.is_empty(), "neither declared: neither handed out");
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
