use super::*;

fn def(name: &str, description: &str, tools: &str, disallowed: &str) -> Definition {
    Definition {
        name: name.into(),
        description: description.into(),
        tools: tools.into(),
        disallowed: disallowed.into(),
    }
}

#[test]
fn a_request_is_named_off_or_left_to_discovery() {
    assert_eq!(request(None, true).how, How::Discovered);
    assert_eq!(request(None, false).how, How::Off);
    for off in ["", "off", "none", "false", " , "] {
        assert_eq!(request(Some(off), true).how, How::Off, "{off:?}");
    }
    let named = request(Some("reviewer, team.security-v2 reviewer bad/name"), false);
    assert_eq!(named.how, How::Named);
    assert_eq!(named.agents, ["reviewer", "team.security-v2"]);
    assert_eq!(named.failed.len(), 1);
    assert_eq!(named.failed[0].why, "not an agent type name");
}

#[test]
fn reviewers_are_those_that_review_and_cannot_edit() {
    let defs = [
        def(
            "reviewer",
            "Cold review of a finished batch. Not for writing fixes.",
            "Read, Grep, Bash",
            "",
        ),
        def("worker", "Mechanical execution; writes code files.", "", ""),
        def("auditor", "Audits the diff for security.", "Read, Edit", ""),
        def(
            "critic",
            "A critic of changes.",
            "",
            "Edit, Write, MultiEdit, NotebookEdit",
        ),
        def("inherits", "Reviews code.", "", "Edit"),
        def(
            "fixer",
            "Reviews the diff and applies fixes to the code.",
            "Read",
            "",
        ),
        def("craft:reviewer", "Reviews code.", "Read", ""),
        def("reader", "Finds files.", "Read", ""),
    ];
    assert_eq!(pick_reviewers(&defs), ["reviewer", "critic"]);
    assert!(may_edit("*", "") && may_edit("", "Edit") && !may_edit("Read", ""));
}

#[test]
fn frontmatter_reads_scalars_blocks_and_lists() {
    let text = "---\nname: \"team.rev\"\ndescription: >\n  Reviews the change,\n  read-only.\ntools:\n  - Read\n  - Grep\ndisallowedTools: [Edit, 'Write']\nmodel: opus\n---\nBody: not read.\n";
    let d = parse_definition(text, "file");
    assert_eq!(
        d,
        def(
            "team.rev",
            "Reviews the change, read-only.",
            "Read Grep",
            "Edit Write"
        )
    );
    assert_eq!(parse_definition("no frontmatter", "stem").name, "stem");
    assert_eq!(
        parse_definition("---\ndescription: x\n---\n", "stem").name,
        "stem"
    );
}

#[test]
fn discovery_reads_the_session_project_and_skips_a_foreign_repository() {
    let project = tempfile::tempdir().unwrap();
    let agents = project.path().join(".claude").join("agents");
    std::fs::create_dir_all(&agents).unwrap();
    std::fs::write(
        agents.join("reviewer.md"),
        "---\ndescription: Reviews code.\ntools: Read\n---\n",
    )
    .unwrap();
    let (found, _) = discover(project.path(), project.path());
    assert_eq!(found, ["reviewer"]);
    let foreign = tempfile::tempdir().unwrap();
    let (none, why) = discover(project.path(), foreign.path());
    assert!(none.is_empty());
    assert_eq!(why, DISCOVERY_SKIPPED);
    let empty = tempfile::tempdir().unwrap();
    let (none, why) = discover(empty.path(), empty.path());
    assert!(none.is_empty());
    assert!(why.contains("declares no agent"), "{why}");
}

#[test]
fn a_run_ended_on_nothing_to_review_needs_no_extra_lens_held_or_not() {
    let run = |files: &[&str], verdict: &str| {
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
            verdict: verdict.into(),
            line: String::new(),
            not_run: None,
            listed: None,
        });
        s
    };
    let nothing = ("nothing reviewable changed", false);
    assert_eq!(
        exit_reason(&run(&["a.md"], crate::coverage::NOTHING_TO_REVIEW)),
        nothing
    );
    assert_eq!(
        exit_reason(&run(&["ops.md"], crate::coverage::NOTHING_TO_REVIEW_HELD)),
        nothing
    );
    assert_eq!(
        exit_reason(&run(&["a.zig"], "INCOMPLETE (no language profile)")),
        ("no language profile covers the diff", true)
    );
    assert_eq!(
        exit_reason(&run(&[], "INCOMPLETE (empty diff)")),
        ("the diff is empty", false)
    );
}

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
