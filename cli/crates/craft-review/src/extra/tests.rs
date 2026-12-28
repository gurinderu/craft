use super::missed::exit_reason;
use super::*;
use crate::state::RunState;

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
        def("craft-review:reviewer", "Reviews code.", "Read", ""),
        def("Craft-Review:Nix", "Reviews code.", "Read", ""),
        def("craft-reviewer:own", "Reviews code.", "Read", ""),
        def("my-craft-review:own", "Reviews code.", "Read", ""),
        def("reader", "Finds files.", "Read", ""),
    ];
    assert_eq!(
        pick_reviewers(&defs),
        [
            "reviewer",
            "critic",
            "craft-reviewer:own",
            "my-craft-review:own"
        ]
    );
    assert!(may_edit("*", "") && may_edit("", "Edit") && !may_edit("Read", ""));
}

#[test]
fn a_reviewer_another_file_of_its_name_lets_edit_is_not_picked() {
    let read_only = def("foo", "Reviews code.", "Read", "");
    let editing = def("foo", "Mechanical execution.", "Read, Edit", "");
    let other = def("bar", "Reviews code.", "Read", "");
    let both = [read_only.clone(), editing.clone(), other];
    assert_eq!(pick_reviewers(&both), ["bar"]);
    assert_eq!(
        pick_reviewers(&[editing, read_only.clone()]),
        [] as [&str; 0]
    );
    assert_eq!(pick_reviewers(&[read_only.clone(), read_only]), ["foo"]);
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

/// What discovery chooses in the session's project `session` for a review of `repo`.
fn discover(session: &std::path::Path, repo: &std::path::Path) -> (Vec<String>, String) {
    let c = chosen(declared(session, repo).as_deref());
    (c.agents, c.read)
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
    let mut kept = run(&[], "Approve");
    kept.chain.unchanged = Some(crate::rereview::unchanged::Unchanged::default());
    assert_eq!(
        exit_reason(&kept),
        ("nothing changed since the round it builds on", false)
    );
}

/// A state saved before the run's own reviewers were kept apart (no `asked`): under a list, each
/// agent of a run that named any, or whose list replaced its request, counts as the run's own; one
/// a discovering run's list added stays the list's own.
#[test]
fn a_state_saved_without_the_runs_own_reviewers_counts_them_by_how_they_were_chosen() {
    let saved = |v: serde_json::Value| serde_json::from_value::<Extra>(v).unwrap();
    for how in ["named", "listed"] {
        let e = saved(serde_json::json!({"how": how, "agents": ["r"], "listed": ["r"]}));
        assert!(e.needed("r") && !e.listed_only("r"), "{how}");
    }
    let e = saved(serde_json::json!({"how": "discovered", "agents": ["r"], "listed": ["r"]}));
    assert!(!e.needed("r") && e.listed_only("r"));
    let e = saved(serde_json::json!({"how": "named", "agents": ["r"]}));
    assert!(e.needed("r") && !e.listed_only("r"), "no list: as before");
}
