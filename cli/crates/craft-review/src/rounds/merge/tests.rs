//! One check per lens and part of the change (realm @nick/craft, node #845): which profiles'
//! dispatches are one task, and what that task's answer is to each of them.
use serde_json::{Value, json};

use super::super::{Owners, Part, Rounds, round_tasks, tasks};
use crate::agent::Model;
use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::{LensIn, PromptContext, lens_prompt};
use crate::state::{Task, TaskKind, TaskState};
use crate::units::Slice;

mod kept;

fn plan_of(lenses: &[&str]) -> Plan {
    Plan {
        size_bucket: "large".into(),
        lenses: lenses.iter().map(|l| (*l).to_owned()).collect(),
        max_rounds: 3,
        verify_votes: 3,
        is_library: false,
        security_sensitive: false,
        intent: String::new(),
        spec: String::new(),
        churn: Vec::new(),
        repo_rules: Vec::new(),
        surface_dropped: Vec::new(),
        light_skipped: Vec::new(),
        metrics_dropped: Vec::new(),
        signal_skipped: Vec::new(),
        profile_off: Vec::new(),
        allowed: None,
        data_skipped: Vec::new(),
        data_files: Vec::new(),
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// Each task as `profiles lens [slice]`, its profiles joined by `+`.
fn checks(tasks: &[Task]) -> Vec<String> {
    tasks
        .iter()
        .filter_map(|t| {
            let TaskKind::Lens { slice, .. } = &t.kind else {
                return None;
            };
            let (lens, members) = t.kind.lens_members()?;
            let mut s = format!("{} {lens}", members.join("+"));
            if let Some(k) = slice {
                s.push_str(&format!(" {k}"));
            }
            Some(s)
        })
        .collect()
}

fn first_round() -> Rounds {
    Rounds {
        round: 1,
        ..Rounds::default()
    }
}

/// One check reads from one commit: a profile's lens that starts later is no part of another's that
/// reads the whole range (realm @nick/craft, node #1058).
#[test]
fn dispatches_that_start_at_different_commits_are_two_checks() {
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let plan = plan_of(&["errors"]);
    let d = |profile, start: Option<&str>| super::super::Dispatch {
        profile,
        plan: &plan,
        lens: "errors",
        own: Vec::new(),
        slice: None,
        start: start.map(|c| crate::narrow::Start {
            commit: c.into(),
            ..crate::narrow::Start::default()
        }),
    };
    for (a, b, n) in [
        (None, Some("c"), 2),
        (Some("c"), Some("d"), 2),
        (Some("c"), Some("c"), 1),
    ] {
        let got = super::checks(vec![d(&rust, a), d(&general, b)]);
        assert_eq!(got.len(), n, "{a:?} {b:?}");
    }
}

/// A narrowed check two profiles share is told of the files of each changed since, and of the commits
/// since the one both start at (realm @nick/craft, node #1058).
#[test]
fn a_narrowed_check_of_two_profiles_reads_what_changed_of_each_part() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let plan = Plan {
        churn: strings(&["src/a.rs", "src/b.rs", "deploy/app.yaml", "deploy/b.yaml"]),
        ..plan_of(&["errors"])
    };
    let rf = strings(&["src/a.rs", "src/b.rs"]);
    let gf = strings(&["deploy/app.yaml", "deploy/b.yaml"]);
    let parts: [Part<'_>; 2] = [((&rust, &plan), &rf, &[]), ((&general, &plan), &gf, &[])];
    let from = |file: &str| json!({"commit": "c1", "round": 1, "files": [file]});
    let narrow = json!({"starts": {"rust:errors": from("src/b.rs"), "general:errors": from("deploy/b.yaml")}});
    let r = Rounds {
        narrow: serde_json::from_value(narrow).unwrap(),
        ..first_round()
    };
    let got = round_tasks(&ctx, &parts, &r).unwrap();
    assert_eq!(checks(&got), ["rust+general errors"]);
    let p = &got[0].prompt;
    assert!(
        p.contains("--merge-base 'c1' -- ':(literal)src/b.rs' ':(literal)deploy/b.yaml'"),
        "{p}"
    );
    for read in ["src/a.rs", "deploy/app.yaml", "'main'"] {
        assert!(!p.contains(read), "{read}: {p}");
    }
}

/// The first line of the general profile's brief of `lens`, which every prompt of it holds.
fn general_brief(lens: &str) -> String {
    let text = crate::content::text(&format!("lens-briefs/general-{lens}")).unwrap();
    text.lines().next().unwrap().to_owned()
}

const RUST: [&str; 1] = ["src/a.rs"];
const YAML: [&str; 1] = ["deploy/app.yaml"];

#[test]
fn a_lens_two_profiles_plan_over_their_parts_is_one_check_with_each_refinement_for_its_files() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let (rp, gp) = (plan_of(&["errors"]), plan_of(&["errors"]));
    let (rf, gf) = (strings(&RUST), strings(&YAML));
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(checks(&got), ["rust+general errors"], "one check, not two");
    let t = &got[0];
    assert_eq!(
        (t.id.as_str(), t.label.as_str()),
        ("lens-rust-errors-r1", "lens:rust+general:errors r1")
    );
    let p = &t.prompt;
    assert_eq!(
        p.matches(&general_brief("errors")).count(),
        1,
        "the general brief once: {p}"
    );
    assert_eq!(
        p.matches("REFINEMENT, for files matching").count(),
        1,
        "the Rust refinement only: {p}"
    );
    assert!(
        p.contains("Rust REFINEMENT, for files matching `*.rs` only"),
        "{p}"
    );
    assert!(
        p.contains("-- '*.rs' ':(literal)deploy/app.yaml'`"),
        "both parts read: {p}"
    );
    assert!(p.contains("(a Rust and source diff)"), "{p}");
    assert!(
        p.contains("=== INLINED RUBRIC: rust-review ===")
            && p.contains("=== INLINED RUBRIC: rust-navigation ===")
            && p.contains("=== INLINED RUBRIC: review-rules ==="),
        "{p}"
    );
    assert!(
        p.contains("For the Rust files: RULE ID") && p.contains("For the source files: RULE ID"),
        "{p}"
    );
}

#[test]
fn a_lens_rust_does_not_refine_is_one_check_with_the_general_brief_alone() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let (rp, gp) = (plan_of(&["money"]), plan_of(&["money"]));
    let (rf, gf) = (strings(&RUST), strings(&YAML));
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(checks(&got), ["rust+general money"]);
    let p = &got[0].prompt;
    assert_eq!(p.matches(&general_brief("money")).count(), 1, "{p}");
    assert!(!p.contains("REFINEMENT"), "no refinement: {p}");
}

#[test]
fn one_profiles_dispatch_renders_as_it_always_did() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let rust = Profile::rust().unwrap();
    let plan = plan_of(&["errors"]);
    let files = strings(&RUST);
    let got = tasks(&ctx, (&rust, &plan), &files, &[], &first_round()).unwrap();
    let pathspec = ctx.pathspec(&rust, &files);
    let at = LensIn {
        profile: &rust,
        lens: "errors",
        plan: &plan,
        pathspec: &pathspec,
        prior: "none yet",
    };
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].prompt, lens_prompt(&ctx, &at).unwrap());
    assert_eq!(got[0].label, "lens:rust:errors r1");
    assert_eq!(
        json!(got[0].kind).get("with"),
        None,
        "no member beside its own"
    );
}

#[test]
fn a_lens_declared_by_different_profiles_is_never_one_check() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general, sql) = (
        Profile::rust().unwrap(),
        Profile::load("general").unwrap(),
        Profile::load("sql").unwrap(),
    );
    let rp = plan_of(&["safety", "sql-queries"]);
    let gp = plan_of(&["sql-queries"]);
    let sp = plan_of(&["sql-queries"]);
    let (rf, gf, sf) = (
        strings(&RUST),
        strings(&["web/app.ts"]),
        strings(&["db/q.sql"]),
    );
    let parts: [Part<'_>; 3] = [
        ((&rust, &rp), &rf, &[]),
        ((&sql, &sp), &sf, &[]),
        ((&general, &gp), &gf, &[]),
    ];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(
        checks(&got),
        ["rust safety", "rust+general sql-queries", "sql sql-queries"],
        "the general profile's sql-queries is one check; the SQL profile's own is not theirs"
    );
    // A lens a profile replaced whole is its own, not the general one's.
    let mut replaced = rust.clone();
    for l in &mut replaced.lenses {
        if l.id == "errors" {
            l.base = Some("rust".into());
            l.refinements.clear();
        }
    }
    let (rp, gp) = (plan_of(&["errors"]), plan_of(&["errors"]));
    let parts: [Part<'_>; 2] = [((&replaced, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(checks(&got), ["rust errors", "general errors"]);
}

#[test]
fn a_check_carries_each_profile_once() {
    use super::super::Dispatch;
    let rust = Profile::rust().unwrap();
    let plan = plan_of(&["errors"]);
    let d = || Dispatch {
        profile: &rust,
        plan: &plan,
        lens: "errors",
        own: strings(&RUST),
        slice: None,
        start: None,
    };
    let got = super::checks(vec![d(), d()]);
    assert_eq!(
        got.iter().map(Vec::len).collect::<Vec<_>>(),
        [1, 1],
        "one profile's two dispatches of a lens over one part are two checks, never one carrying it twice"
    );
}

#[test]
fn a_profile_that_does_not_plan_the_lens_buys_it_for_none_of_its_files() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let (rp, gp) = (plan_of(&["intent"]), plan_of(&["errors"]));
    let (rf, gf) = (strings(&RUST), strings(&YAML));
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(checks(&got), ["rust intent", "general errors"]);
    let p = &got[1].prompt;
    assert!(!p.contains("REFINEMENT") && !p.contains("*.rs"), "{p}");
    assert!(p.contains("-- ':(literal)deploy/app.yaml'`"), "{p}");
}

#[test]
fn a_later_round_sends_each_profile_within_its_own_limit() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    assert!(
        general.lens("errors").unwrap().rounds.is_some(),
        "the general errors lens is limited"
    );
    assert!(
        rust.lens("errors").unwrap().rounds.is_none(),
        "the Rust one is not"
    );
    let (rp, gp) = (plan_of(&["errors"]), plan_of(&["errors"]));
    let (rf, gf) = (strings(&RUST), strings(&YAML));
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    let r = Rounds {
        round: 2,
        rerun: Some(strings(&["rust:errors", "general:errors"])),
        ..Rounds::default()
    };
    let got = round_tasks(&ctx, &parts, &r).unwrap();
    assert_eq!(
        checks(&got),
        ["rust errors"],
        "general's limit spent, Rust's not"
    );
    let pathspec = ctx.pathspec(&rust, &rf);
    let alone = lens_prompt(
        &ctx,
        &LensIn {
            profile: &rust,
            lens: "errors",
            plan: &rp,
            pathspec: &pathspec,
            prior: "none yet",
        },
    )
    .unwrap();
    assert_eq!(got[0].prompt, alone);
}

#[test]
fn directory_slices_of_one_key_are_one_check_and_a_unit_batch_never() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    let (rp, gp) = (plan_of(&["errors"]), plan_of(&["errors"]));
    let rf = strings(&["src/a.rs", "lib/b.rs"]);
    let gf = strings(&["src/app.yaml", "web/c.ts"]);
    let rs = [
        Slice::loose("src".into(), strings(&["src/a.rs"])),
        Slice::loose("lib".into(), strings(&["lib/b.rs"])),
    ];
    let gs = [
        Slice::loose("src".into(), strings(&["src/app.yaml"])),
        Slice::loose("web".into(), strings(&["web/c.ts"])),
    ];
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &rs), ((&general, &gp), &gf, &gs)];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(
        checks(&got),
        [
            "rust+general errors src",
            "rust errors lib",
            "general errors web"
        ]
    );
    let p = &got[0].prompt;
    assert!(p.contains("YOUR SLICE: `src` — 2 changed file(s)"), "{p}");
    assert!(
        p.contains("-- ':(literal)src/a.rs' ':(literal)src/app.yaml'`"),
        "{p}"
    );
    let mut batch = Slice::loose("src".into(), strings(&["src/a.rs"]));
    batch.units = strings(&["src"]);
    let rs = [batch];
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &rs), ((&general, &gp), &gf, &gs)];
    let got = round_tasks(&ctx, &parts, &first_round()).unwrap();
    assert_eq!(
        checks(&got),
        [
            "rust errors src",
            "general errors src",
            "general errors web"
        ],
        "a unit batch is no one else's"
    );
}

fn merged(round: u32, answer: Option<Value>) -> Task {
    merged_of("errors", round, answer)
}

fn merged_of(lens: &str, round: u32, answer: Option<Value>) -> Task {
    let mut t = Task::new(
        format!("lens-rust-{lens}-r{round}"),
        "l".into(),
        "p".into(),
        Model::Opus,
        json!({}),
        TaskKind::Lens {
            profile: "rust".into(),
            lens: lens.into(),
            round,
            slice: None,
            with: strings(&["general"]),
        },
    );
    if let Some(a) = answer {
        t.answer = Some(a);
        t.state = TaskState::Answered;
    } else {
        t.state = TaskState::Failed;
        t.error = Some("it timed out".into());
    }
    t
}

fn f(file: &str, title: &str) -> Value {
    json!({"severity": "Medium", "title": title, "file": file, "line": 1})
}

fn owners() -> Owners {
    let by_path = [("src/a.rs", "rust"), ("deploy/app.yaml", "general")]
        .into_iter()
        .map(|(f, p)| (f.to_owned(), p.to_owned()))
        .collect();
    Owners::new("/work/repo", "/work/repo", by_path)
}

#[test]
fn a_checks_findings_are_each_the_profile_whose_part_holds_their_file() {
    let mut r = first_round();
    let answer = json!({"lens": "errors", "findings": [
        f("deploy/app.yaml", "yaml"), f("src/a.rs", "rust"), f("docs/x.md", "elsewhere")
    ]});
    let added = r.absorb(&[merged(1, Some(answer))], &owners());
    let by: Vec<(&str, &str)> = r
        .pool
        .iter()
        .map(|g| (g["title"].as_str().unwrap(), g["profile"].as_str().unwrap()))
        .collect();
    assert_eq!(
        by,
        [("yaml", "general"), ("rust", "rust"), ("elsewhere", "rust")],
        "a file in no part goes to the first"
    );
    assert!(r.pool.iter().all(|g| g["source"] == "errors"));
    assert_eq!((added["rust"], added["general"]), (2, 1));
    assert_eq!(r.expected, ["rust:errors", "general:errors"]);
    assert_eq!(r.returned, ["rust:errors", "general:errors"]);
    assert_eq!(r.rerun, Some(strings(&["general:errors", "rust:errors"])));
    assert_eq!(r.yields[0].agents, 1, "one agent");
    assert_eq!(r.ran("general", &plan_of(&["errors"])), ["errors"]);
}

#[test]
fn a_dead_check_is_a_hole_for_each_profile_it_carried() {
    let mut r = first_round();
    let added = r.absorb(&[merged(1, None)], &owners());
    assert_eq!((added["rust"], added["general"]), (0, 0));
    assert_eq!(r.holes("rust"), ["errors: it timed out"]);
    assert_eq!(r.holes("general"), ["errors: it timed out"]);
}

#[test]
fn only_the_profile_whose_files_held_something_new_is_sent_again() {
    let ctx = PromptContext::fixture("/work/repo", "main");
    let mut r = first_round();
    let answer = json!({"lens": "correctness", "findings": [f("src/a.rs", "rust")]});
    r.absorb(&[merged_of("correctness", 1, Some(answer))], &owners());
    assert_eq!(r.rerun, Some(strings(&["rust:correctness"])));
    let (rust, general) = (Profile::rust().unwrap(), Profile::load("general").unwrap());
    assert!(
        general.lens("correctness").unwrap().rounds.is_none(),
        "no limit holds it back"
    );
    let (rp, gp) = (plan_of(&["correctness"]), plan_of(&["correctness"]));
    let (rf, gf) = (strings(&RUST), strings(&YAML));
    let parts: [Part<'_>; 2] = [((&rust, &rp), &rf, &[]), ((&general, &gp), &gf, &[])];
    r.round = 2;
    let got = round_tasks(&ctx, &parts, &r).unwrap();
    assert_eq!(checks(&got), ["rust correctness"]);
}

#[test]
fn a_check_spends_one_agent_and_is_counted_for_each_profile() {
    let mut r = first_round();
    let t = merged(1, Some(json!({"lens": "errors", "findings": []})));
    r.count_sent([&t], [&t]);
    assert_eq!((r.sent, r.first), (1, 1), "one agent, not two");
    let mut tally = crate::telemetry::Tally::default();
    tally.dispatched(&[t]);
    assert_eq!(
        tally.rounds.keys().collect::<Vec<_>>(),
        ["general:errors", "rust:errors"]
    );
    assert_eq!(tally.answered.len(), 2);
}

#[test]
fn a_state_without_the_carried_profiles_still_reads() {
    let kind: TaskKind = serde_json::from_value(
        json!({"kind": "lens", "profile": "rust", "lens": "errors", "round": 1}),
    )
    .unwrap();
    assert_eq!(kind.lens_members(), Some(("errors", vec!["rust"])));
    let critic: TaskKind =
        serde_json::from_value(json!({"kind": "criticLens", "profile": "rust", "lens": "money"}))
            .unwrap();
    assert_eq!(critic.lens_members(), Some(("money", vec!["rust"])));
    let with = json!(merged(1, None).kind);
    assert_eq!(with["with"], json!(["general"]));
}

#[test]
fn the_strongest_model_and_a_shared_agent_run_the_check() {
    use super::{shared_agent, strongest};
    use crate::agent::AgentKind;
    assert_eq!(
        strongest([Model::Haiku, Model::Sonnet].into_iter()),
        Model::Sonnet
    );
    assert_eq!(
        strongest([Model::Sonnet, Model::Opus].into_iter()),
        Model::Opus
    );
    assert_eq!(strongest(std::iter::empty()), Model::Opus);
    let rr = Some(AgentKind::RustReviewer);
    assert_eq!(shared_agent([rr, rr].into_iter()), rr);
    assert_eq!(shared_agent([rr, None].into_iter()), None);
    assert_eq!(shared_agent([None, rr].into_iter()), None);
    assert_eq!(shared_agent(std::iter::empty()), None);
}
