//! A round nothing changed before inherits the last verdict only when the branch's rounds read as
//! closely as it asks and by the same means: a full review is not answered by a light one, a gated
//! one by one without a gate, nor any by one under another profile (realm @nick/craft, node #1054).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::git;
use common::rounds::{at, clean_round, commit, drive, ended_at_once, read_again, repo};
use craft_review::composition::State;
use craft_review::gate::GateSetup;
use craft_review::gate::mutants::{BUDGET, MutantsSetup};
use craft_review::project::{self, CodeGraph, GraphState, IntegrationPoint, ProjectProfile};
use craft_review::sources::{Git, SourcesSetup, spec};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// What the reason says of a round the code graph did not answer.
const NO_GRAPH: &str = "without an answer of the code graph";

/// What a run asks beyond a plain one.
type Ask = fn(&mut StartOptions);

fn asking(repo: &Path, runs: &Path, name: &str, ask: Ask) -> StartOptions {
    let mut o = at(repo, runs, name);
    ask(&mut o);
    o
}

fn plain(_: &mut StartOptions) {}

fn light(o: &mut StartOptions) {
    o.light = true;
}

fn strict(o: &mut StartOptions) {
    o.strict = true;
}

fn all_lenses(o: &mut StartOptions) {
    o.all_lenses = true;
}

fn unit(o: &mut StartOptions) {
    o.unit_scope = true;
}

fn extra(o: &mut StartOptions) {
    o.extra_lenses = Some("reviewer".into());
}

fn optional(o: &mut StartOptions) {
    o.optional = Some("all".into());
}

fn composed(o: &mut StartOptions) {
    o.lenses = vec![("rust:concurrency".into(), State::Off)];
}

/// A gate whose tools are not installed: over a change of no crate it has nothing to establish, and
/// over a crate it stays unknown.
fn gated(o: &mut StartOptions) {
    o.gate = Some(GateSetup {
        path: Some("/nowhere".into()),
        ..GateSetup::default()
    });
}

fn mutated(o: &mut StartOptions) {
    gated(o);
    o.mutants = Some(MutantsSetup {
        exe: PathBuf::from("/nowhere/craft"),
        budget: BUDGET,
        off: false,
        cargo: "/nowhere/cargo".into(),
        nix: "/nowhere/nix".into(),
        note: String::new(),
        scratch: None,
    });
}

fn unlisted(o: &mut StartOptions) {
    o.allowed_unread = "not TOML".into();
}

fn controlled(o: &mut StartOptions) {
    o.project.controllers = true;
    o.project.security_paths = vec!["src".into()];
}

fn unconfirmed(o: &mut StartOptions) {
    o.project_unread = "not TOML".into();
}

/// The reviewer's profile, kept beside the runs, with `points` and `graph`.
fn profiled(o: &mut StartOptions, points: Vec<IntegrationPoint>, graph: Option<CodeGraph>) {
    let projects = o.run_dir.with_file_name("projects");
    let (path, common) = project::profile_path(&projects, &o.cwd).unwrap();
    let mut profile = ProjectProfile::new(common, points, Vec::new()).unwrap();
    profile.code_graph = graph;
    project::save(&path, &profile).unwrap();
    // Every source is in the cache already, so a run gets the ones it asks for.
    let cache = o.run_dir.with_file_name("sources");
    for p in &profile.integrations {
        let parts = spec::repo_parts(&p.repo).unwrap();
        let segments = spec::cache_segments(&parts, &p.repo, &p.rev);
        std::fs::create_dir_all(segments.iter().fold(cache.clone(), |d, s| d.join(s))).unwrap();
    }
    o.sources = Some(SourcesSetup {
        projects,
        cache: Ok(cache),
        git: Git::prompt_free(),
        code_graph: String::new(),
    });
}

fn pointless(o: &mut StartOptions) {
    profiled(o, Vec::new(), None);
}

fn point(rev: &str) -> Vec<IntegrationPoint> {
    let at = format!("kube-ovn=https://example.com/kube-ovn/kube-ovn@{rev}");
    vec![IntegrationPoint::parse(&at).unwrap()]
}

fn pointed(o: &mut StartOptions) {
    profiled(o, point("v1.0.0"), None);
}

fn repointed(o: &mut StartOptions) {
    profiled(o, point("v1.1.0"), None);
}

/// A code graph the profile records, its program beside the runs.
fn graph_missing(o: &mut StartOptions) {
    let tool = o.run_dir.with_file_name("cbm").display().to_string();
    profiled(o, Vec::new(), Some(CodeGraph::indexed(&tool, "theirs")));
}

/// The graph's program put beside the runs, holding the numbers of the branch's own file.
fn stand_in(o: &StartOptions) {
    let (tool, _) = common::cbm::stand_in(o.run_dir.parent().unwrap(), &o.cwd);
    let of_lib = std::fs::read_to_string(&tool).unwrap();
    let of_lib = of_lib.replace("web/app.ts", "src/lib.rs");
    common::exe::write_executable(&tool, &of_lib).unwrap();
}

/// The same graph, there.
fn graphed(o: &mut StartOptions) {
    stand_in(o);
    graph_missing(o);
}

/// The profile records the program beside the runs in `state`.
fn recorded(o: &mut StartOptions, state: GraphState) {
    let tool = o.run_dir.with_file_name("cbm").display().to_string();
    profiled(o, Vec::new(), Some(CodeGraph { tool, state }));
}

/// A code graph the profile records as answering, though it has not indexed the repository yet.
fn unindexed_missing(o: &mut StartOptions) {
    let note = "none of its projects indexes this repository".into();
    recorded(o, GraphState::Unindexed { note });
}

fn unindexed(o: &mut StartOptions) {
    stand_in(o);
    unindexed_missing(o);
}

/// No graph in the profile: the review looks for the program beside the runs itself.
fn unrecorded(o: &mut StartOptions) {
    pointless(o);
    let tool = o.run_dir.with_file_name("cbm").display().to_string();
    o.sources.as_mut().unwrap().code_graph = tool;
}

/// No graph in the profile, and one there that the review finds itself.
fn found(o: &mut StartOptions) {
    stand_in(o);
    unrecorded(o);
}

fn frugal(o: &mut StartOptions) {
    o.lens_agents = Some(4);
}

fn lavish(o: &mut StartOptions) {
    o.lens_agents = Some(50);
}

fn hosted(o: &mut StartOptions) {
    o.runtime = Some("pi".into());
}

fn modelled(o: &mut StartOptions) {
    o.models = Some("haiku everywhere".into());
}

fn newer(o: &mut StartOptions) {
    o.craft_version = Some("9.9.10".into());
}

fn rootless(o: &mut StartOptions) {
    o.craft_root = None;
}

fn recalling(o: &mut StartOptions) {
    o.recall = true;
}

fn degraded(o: &mut StartOptions) {
    o.recall_degraded = Some("its query failed".into());
}

fn record(id: &str, reason: &str) -> Value {
    json!({
        "id": id, "kind": "decision", "title": "g is unnamed on purpose", "scope": "src/other.rs",
        "reason": reason, "when": "2026-01-02"
    })
}

fn given(o: &mut StartOptions) {
    o.prior_decisions = Some(Ok(json!([record("d-1", "the caller wants it")])));
}

fn given_more(o: &mut StartOptions) {
    let both = [record("d-1", "the caller wants it"), record("d-2", "so")];
    o.prior_decisions = Some(Ok(json!(both)));
}

fn given_edited(o: &mut StartOptions) {
    o.prior_decisions = Some(Ok(json!([record("d-1", "no caller wants it")])));
}

/// A record whose decision `who` made: only a human's sets a High aside.
fn decided(o: &mut StartOptions, who: &str) {
    let mut d = record("d-1", "the caller wants it");
    d.as_object_mut()
        .unwrap()
        .insert("decidedBy".into(), json!(who));
    o.prior_decisions = Some(Ok(json!([d])));
}

fn given_by_human(o: &mut StartOptions) {
    decided(o, "human");
}

fn given_by_agent(o: &mut StartOptions) {
    decided(o, "agent");
}

fn given_unread(o: &mut StartOptions) {
    o.prior_decisions = Some(Err("not JSON".into()));
}

/// For each case, a round asked `first` does not answer a run asking `then`: it reads the whole
/// diff again, naming `why`, and once that round finished the same ask is met.
fn read_all_once(cases: &[(&str, Ask, Ask, &str)]) {
    for (name, first, then, why) in cases {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&asking(repo.path(), runs.path(), "r1", *first));
        let again = asking(repo.path(), runs.path(), "r2", *then);
        let s = read_again(&again, why);
        // A list that cannot be read is never known to be the same.
        if *name == "unread" {
            continue;
        }
        drive(&again.run_dir, s, &[]);
        let met = step::start(&asking(repo.path(), runs.path(), "r3", *then)).unwrap();
        ended_at_once(&met);
    }
}

#[test]
fn a_run_asking_more_than_the_last_round_did_reads_it_all_once() {
    read_all_once(&[
        ("full", light, plain, "light depth"),
        ("strict", plain, strict, "without strict mode"),
        ("all", plain, all_lenses, "without every lens"),
        ("unit", plain, unit, "outside unit mode"),
        ("extra", plain, extra, "without the extra lens `reviewer`"),
        ("optional", plain, optional, "without the optional lens"),
        ("gate", plain, gated, "without the mechanical gate"),
        ("mutants", gated, mutated, "without the mutants"),
    ]);
}

/// What the reviewer's profile says of the project decides the lenses and what they read.
#[test]
fn a_run_under_another_profile_than_the_last_round_reads_it_all_once() {
    const LENSES: &str = "another choice of lenses";
    const PROJECT: &str = "other project properties";
    const POINTS: &str = "other integration points";
    read_all_once(&[
        ("composed", composed, plain, LENSES),
        ("unlisted", unlisted, plain, LENSES),
        ("properties", plain, controlled, PROJECT),
        ("confirmed", unconfirmed, plain, PROJECT),
        ("points", pointless, pointed, POINTS),
        ("deployed", pointed, repointed, POINTS),
        ("graph", found, graphed, "another code graph"),
    ]);
}

#[test]
fn a_run_read_by_other_means_than_the_last_round_reads_it_all_once() {
    const COPY: &str = "another version or copy of craft";
    read_all_once(&[
        ("budget", frugal, lavish, "`--lens-agents`"),
        ("host", plain, hosted, "on another host than this run"),
        ("models", plain, modelled, "on other models than this run"),
        ("version", plain, newer, COPY),
        ("rubrics", rootless, plain, COPY),
        ("recall", recalling, plain, "`--no-recall`"),
        ("degraded", degraded, plain, "`--recall-degraded`"),
    ]);
}

#[test]
fn a_run_given_other_records_than_the_last_round_reads_it_all_once() {
    read_all_once(&[
        ("record", plain, given, "`d-1`"),
        ("more", given, given_more, "`d-2`"),
        ("edited", given, given_edited, "`d-1`"),
        ("demoted", given_by_human, given_by_agent, "`d-1`"),
        ("withdrawn", given, plain, "is not given a memory record"),
        ("fewer", given_more, given, "were (`d-2`)"),
        ("unread", plain, given_unread, "could not be read"),
    ]);
}

/// What a run does not ask for never costs a reading.
#[test]
fn a_run_asking_less_than_the_last_round_did_keeps_its_verdict() {
    let more: [Ask; 5] = [plain, strict, all_lenses, extra, mutated];
    for first in more {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        let one = clean_round(&asking(repo.path(), runs.path(), "r1", first));
        for (name, then) in [("r2", plain as Ask), ("r3", light)] {
            let done = step::start(&asking(repo.path(), runs.path(), name, then)).unwrap();
            ended_at_once(&done);
            let kept = &done["reReview"]["unchanged"]["verdict"];
            assert_eq!(kept, &one["verdict"]);
        }
    }
}

/// A round over fix commits reads them alone, so the chain is no deeper than its shallowest round,
/// and rounds that read by different means answer no run.
#[test]
fn a_fix_round_carries_the_weakest_depth_of_its_chain() {
    const RECORDS: &str = "were not given the same memory records";
    let cases: [(Ask, Ask, Ask, &str); 10] = [
        (light, plain, plain, "light depth"),
        (plain, light, plain, "light depth"),
        (plain, strict, strict, "without strict mode"),
        (plain, extra, extra, "without the extra lens"),
        (plain, gated, gated, "without the mechanical gate"),
        (plain, given, given, RECORDS),
        (given, plain, plain, RECORDS),
        (plain, given_unread, plain, RECORDS),
        (controlled, plain, plain, "other project properties"),
        (plain, frugal, frugal, "`--lens-agents`"),
    ];
    for (first, fix, then, why) in cases {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&asking(repo.path(), runs.path(), "r1", first));
        commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
        clean_round(&asking(repo.path(), runs.path(), "r2", fix));
        read_again(&asking(repo.path(), runs.path(), "r3", then), why);
    }
}

#[test]
fn the_same_ask_after_a_fix_round_is_met() {
    for ask in [plain as Ask, light, strict, extra, mutated] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&asking(repo.path(), runs.path(), "r1", ask));
        commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
        clean_round(&asking(repo.path(), runs.path(), "r2", ask));
        ended_at_once(&step::start(&asking(repo.path(), runs.path(), "r3", ask)).unwrap());
    }
}

/// The rounds craft's own fix loop runs: a full one, light ones over the fixes, and a light repeat.
#[test]
fn light_fix_rounds_after_a_full_one_answer_a_light_run() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&asking(repo.path(), runs.path(), "r1", plain));
    for (name, fixed) in [("r2", "2"), ("r3", "3")] {
        let text = format!("pub fn f() -> u8 {{ {fixed} }}\n");
        commit(repo.path(), "src/lib.rs", &text);
        clean_round(&asking(repo.path(), runs.path(), name, light));
    }
    ended_at_once(&step::start(&asking(repo.path(), runs.path(), "r4", light)).unwrap());
}

/// The fixture's branch over a crate of its own, so its gate has something to establish.
fn crate_repo() -> tempfile::TempDir {
    let repo = repo();
    let manifest = "[package]\nname = \"f\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    std::fs::write(repo.path().join("Cargo.toml"), manifest).unwrap();
    git(repo.path(), &["add", "."]);
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    repo
}

/// A gate that could not build the crate said nothing of it: once its tools are there, the run
/// asking for the gate gets one.
#[test]
fn a_gate_that_established_nothing_does_not_count_as_run() {
    let repo = crate_repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&asking(repo.path(), runs.path(), "r1", gated));
    let tools = tempfile::tempdir().unwrap();
    common::exe::write_executable(&tools.path().join("cargo"), "#!/bin/sh\n").unwrap();
    let installed = |name: &str| StartOptions {
        gate: Some(GateSetup {
            path: Some(tools.path().into()),
            ..GateSetup::default()
        }),
        ..at(repo.path(), runs.path(), name)
    };
    let s = read_again(&installed("r2"), "one that established nothing");
    drive(&runs.path().join("r2"), s, &[]);
    ended_at_once(&step::start(&installed("r3")).unwrap());
}

/// A graph the profile records and the round could not ask is one it judged without: each repeat
/// reads again until it answers, and once more then.
#[test]
fn a_code_graph_that_did_not_answer_does_not_count_as_asked() {
    let cases: [(Ask, Ask); 2] = [(graph_missing, graphed), (unindexed_missing, unindexed)];
    for (missing, there) in cases {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        let asked = |name: &str, ask: Ask| asking(repo.path(), runs.path(), name, ask);
        clean_round(&asked("r1", missing));
        for (name, ask) in [("r2", missing), ("r3", there)] {
            let s = read_again(&asked(name, ask), NO_GRAPH);
            drive(&runs.path().join(name), s, &[]);
        }
        ended_at_once(&step::start(&asked("r4", there)).unwrap());
    }
}

/// A graph no profile records is asked of a round only once its program is there: with none, or
/// with one `craft init` found not answering, each repeat keeps its verdict.
#[test]
fn a_code_graph_no_profile_records_costs_a_reading_only_once_it_is_there() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let asked = |name: &str, ask: Ask| asking(repo.path(), runs.path(), name, ask);
    clean_round(&asked("r1", unrecorded));
    for name in ["r2", "r3"] {
        ended_at_once(&step::start(&asked(name, unrecorded)).unwrap());
    }
    let s = read_again(&asked("r4", found), NO_GRAPH);
    drive(&runs.path().join("r4"), s, &[]);
    ended_at_once(&step::start(&asked("r5", found)).unwrap());
    // Gone again, what it answered stands.
    std::fs::remove_file(runs.path().join("cbm")).unwrap();
    ended_at_once(&step::start(&asked("r6", unrecorded)).unwrap());
}

/// Nor is one whose section this craft cannot read.
#[test]
fn a_code_graph_the_profile_says_does_not_answer_is_asked_of_no_round() {
    let silent: Ask = |o| {
        stand_in(o);
        let note = "it did not answer".into();
        recorded(o, GraphState::Unavailable { note });
    };
    let unread: Ask = |o| {
        stand_in(o);
        let note = "of another shape".into();
        recorded(o, GraphState::Unreadable { note });
    };
    for ask in [silent, unread] {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&asking(repo.path(), runs.path(), "r1", ask));
        ended_at_once(&step::start(&asking(repo.path(), runs.path(), "r2", ask)).unwrap());
    }
}

/// What the graph leaves out of every answer on this commit, here rows that do not read as a
/// caller, no later run would get either.
#[test]
fn a_code_graph_whose_answer_is_as_whole_as_it_gets_counts_as_asked() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let partly: Ask = |o| {
        graphed(o);
        let tool = o.run_dir.with_file_name("cbm");
        let text = std::fs::read_to_string(&tool).unwrap();
        let odd = text.replace(r#"*) echo '{"rows":[]}'"#, r#"*) echo '{"rows":[["x"]]}'"#);
        assert_ne!(odd, text);
        common::exe::write_executable(&tool, &odd).unwrap();
    };
    clean_round(&asking(repo.path(), runs.path(), "r1", partly));
    let list = std::fs::read_to_string(runs.path().join("r1/state.json")).unwrap();
    assert!(list.contains("caller rows unreadable"), "{list}");
    ended_at_once(&step::start(&asking(repo.path(), runs.path(), "r2", partly)).unwrap());
}

/// Mutants of a crate that never started answered nothing of this commit; ones that answered for
/// the whole change meet any budget, as a change of no crate, which has none, does.
#[test]
fn only_mutants_that_answered_meet_a_run_asking_for_them() {
    let repo = crate_repo();
    let runs = tempfile::tempdir().unwrap();
    let asked = |name: &str| asking(repo.path(), runs.path(), name, mutated);
    clean_round(&asked("r1"));
    let link = runs.path().join("r1/round.json");
    let mut raw: Value = serde_json::from_str(&std::fs::read_to_string(&link).unwrap()).unwrap();
    // As though its gate had built the crate, which the mutants go beside.
    *raw.pointer_mut("/covered/depth/gate").unwrap() = json!(true);
    let mutants = raw.pointer_mut("/covered/depth/mutants").unwrap();
    assert_eq!(*mutants, json!(0));
    *mutants = json!(u64::MAX);
    std::fs::write(&link, raw.to_string()).unwrap();
    ended_at_once(&step::start(&asked("met")).unwrap());
    *raw.pointer_mut("/covered/depth/mutants").unwrap() = json!(0);
    std::fs::write(&link, raw.to_string()).unwrap();
    read_again(&asked("r2"), "without the mutants");
}

/// The gate judges one commit: a round that read the fixes without it leaves this head ungated.
#[test]
fn a_gate_of_an_earlier_head_does_not_count() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    clean_round(&asking(repo.path(), runs.path(), "r1", mutated));
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    clean_round(&asking(repo.path(), runs.path(), "r2", plain));
    read_again(
        &asking(repo.path(), runs.path(), "r3", gated),
        "without the mechanical gate",
    );
}
