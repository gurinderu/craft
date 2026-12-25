use serde_json::json;

use super::admit::followups;
use super::*;
use crate::state::{RunState, Task, TaskState};

/// A run of one Rust track planned as `plan`, read from the JSON a state file holds.
pub(super) fn run_with(plan: &serde_json::Value) -> RunState {
    let mut run: RunState = serde_json::from_value(json!({
        "version": crate::state::STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "m", "head": "h", "dirty": false, "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["src/lib.rs"], "plan": plan}],
        "light": false, "phase": "verify", "tasks": [], "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": []
    }))
    .unwrap();
    run.critic.stage = Stage::Asked;
    run
}

pub(super) fn plan(
    size: &str,
    security: bool,
    lenses: &[&str],
    surface_dropped: &[&str],
) -> serde_json::Value {
    json!({"sizeBucket": size, "lenses": lenses, "maxRounds": 1, "verifyVotes": 1, "isLibrary": false,
           "securitySensitive": security, "intent": "", "spec": "", "churn": [], "repoRules": [],
           "surfaceDropped": surface_dropped, "lightSkipped": []})
}

#[test]
fn a_critic_is_asked_only_on_a_large_or_security_sensitive_full_review() {
    let profiles = vec![Profile::rust().unwrap()];
    let small = run_with(&plan("small", false, &["errors"], &[]));
    assert!(tasks(&small, &profiles).unwrap().is_empty());
    let large = run_with(&plan("large", false, &["errors"], &[]));
    let asked = tasks(&large, &profiles).unwrap();
    assert_eq!(asked.len(), 1);
    assert!(
        asked[0]
            .prompt
            .contains("choose ONLY from: [\"correctness\",\"security\",\"money\"")
    );
    let mut light = run_with(&plan("small", true, &["errors"], &[]));
    light.light = true;
    assert!(
        tasks(&light, &profiles).unwrap().is_empty(),
        "no critic on a light pass"
    );
}

#[test]
fn the_critic_admits_a_candidate_and_refuses_an_optional_or_surface_gated_one() {
    let profiles = vec![Profile::rust().unwrap()];
    let mut run = run_with(&plan("large", false, &["errors"], &["invariants"]));
    let mut critic = Task::new(
        "critic-rust".into(),
        "critic:rust".into(),
        String::new(),
        crate::agent::Model::Opus,
        json!({}),
        TaskKind::Critic {
            profile: "rust".into(),
        },
    );
    critic.state = TaskState::Answered;
    critic.answer = Some(
        json!({"missingLenses": ["safety", "api-idioms", "invariants", "errors", "nonsense", "safety"],
                                "notes": "src/lib.rs has no finding"}),
    );
    run.tasks = vec![critic];
    let lenses = followups(&mut run, &profiles).unwrap();
    let ids: Vec<&str> = lenses.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(
        ids,
        ["critic-lens-rust-safety"],
        "only the candidate the gates admit, once"
    );
    assert!(
        lenses[0]
            .prompt
            .contains("Earlier lenses already produced 0 findings")
    );
    assert_eq!(run.critic.notes, ["src/lib.rs has no finding"]);
    assert!(
        run.notes
            .iter()
            .any(|n| n.contains("optional lens api-idioms") && n.contains("NOT dispatched"))
    );
    assert!(
        run.notes
            .iter()
            .any(|n| n.contains("surface-gated lens invariants"))
    );
    assert!(section(&run).contains("## Coverage gaps\n\nsrc/lib.rs has no finding"));
}

#[test]
fn a_follow_up_finding_the_pool_holds_is_not_new_and_a_dead_lens_is_a_gap() {
    let mut run = run_with(&plan("large", false, &["errors"], &[]));
    run.rounds.pool = vec![json!({"file": "src/lib.rs", "line": 1, "title": "known"})];
    let lens = |id: &str, lens: &str, answer: Option<serde_json::Value>| {
        let mut t = Task::new(
            id.into(),
            id.into(),
            String::new(),
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::CriticLens {
                profile: "rust".into(),
                lens: lens.into(),
                with: Vec::new(),
            },
        );
        t.state = if answer.is_some() {
            TaskState::Answered
        } else {
            TaskState::Failed
        };
        t.answer = answer;
        t
    };
    run.tasks = vec![
        lens(
            "a",
            "safety",
            Some(json!({"findings": [
            {"file": "src/lib.rs", "line": 1, "title": "Known"},
            {"file": "src/lib.rs", "line": 2, "title": "new"}]})),
        ),
        lens("b", "concurrency", None),
        lens("c", "complexity", None),
    ];
    run.tasks[1].marks.consumers = vec!["src/x.rs:9".into()];
    let fresh = fresh(&mut run, &[Profile::rust().unwrap()]);
    assert_eq!(fresh.len(), 1);
    assert_eq!(
        (fresh[0]["source"].as_str(), fresh[0]["profile"].as_str()),
        (Some("safety"), Some("rust"))
    );
    assert_eq!(run.not_run.len(), 1);
    assert!(run.not_run[0].starts_with("rust critic follow-up lens concurrency"));
    // A dead metrics-only lens is a coverage gap, as on the rounds' path: it caps, never INCOMPLETE.
    assert_eq!(run.capped.len(), 1, "{:?}", run.capped);
    assert_eq!(
        craft_store::gap::key(&run.capped[0]),
        "rust critic follow-up lens complexity"
    );
    let (_, detail) = run.capped[0].split_once(craft_store::gap::SEP).unwrap();
    assert!(
        detail.starts_with("dispatched and returned no findings"),
        "{detail}"
    );
    // The line only the dead lens was shown is named as such.
    assert_eq!(run.rounds.unanswered(), ["src/x.rs:9"]);
}

#[test]
fn a_failed_critic_lens_preserves_its_task_error_in_not_run_and_capped() {
    let mut run = run_with(&plan("large", false, &["errors"], &[]));
    let failed = |id: &str, lens: &str, error: &str| {
        let mut t = Task::new(
            id.into(),
            id.into(),
            String::new(),
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::CriticLens {
                profile: "rust".into(),
                lens: lens.into(),
                with: Vec::new(),
            },
        );
        t.state = TaskState::Failed;
        t.error = Some(error.into());
        t
    };
    run.tasks = vec![
        failed("a", "concurrency", "  timed out after 180s  "),
        failed("b", "complexity", "  provider 503  "),
    ];
    assert!(fresh(&mut run, &[Profile::rust().unwrap()]).is_empty());
    assert_eq!(
        run.not_run,
        ["rust critic follow-up lens concurrency — timed out after 180s"]
    );
    assert_eq!(run.capped.len(), 1, "{:?}", run.capped);
    assert_eq!(
        craft_store::gap::key(&run.capped[0]),
        "rust critic follow-up lens complexity"
    );
    let (_, detail) = run.capped[0].split_once(craft_store::gap::SEP).unwrap();
    assert_eq!(detail, "provider 503");
}

#[test]
fn a_failed_critic_lens_without_an_error_falls_back_to_critic_dead() {
    let mut run = run_with(&plan("large", false, &["errors"], &[]));
    let failed = |id: &str, lens: &str, error: Option<&str>| {
        let mut t = Task::new(
            id.into(),
            id.into(),
            String::new(),
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::CriticLens {
                profile: "rust".into(),
                lens: lens.into(),
                with: Vec::new(),
            },
        );
        t.state = TaskState::Failed;
        t.error = error.map(str::to_owned);
        t
    };
    run.tasks = vec![
        failed("a", "concurrency", None),
        failed("b", "money", Some("   ")),
        failed("c", "complexity", Some("   ")),
    ];
    assert!(fresh(&mut run, &[Profile::rust().unwrap()]).is_empty());
    assert_eq!(
        run.not_run,
        [
            format!(
                "rust critic follow-up lens concurrency — {}",
                crate::gaps::CRITIC_DEAD
            ),
            format!(
                "rust critic follow-up lens money — {}",
                crate::gaps::CRITIC_DEAD
            ),
        ]
    );
    assert_eq!(run.capped.len(), 1, "{:?}", run.capped);
    let (_, detail) = run.capped[0].split_once(craft_store::gap::SEP).unwrap();
    assert_eq!(detail, crate::gaps::CRITIC_DEAD);
}

#[test]
fn the_verification_pass_of_the_critic_runs_under_ids_of_its_own() {
    let mut run = run_with(&plan("large", false, &[], &[]));
    let task = |id: &str| {
        Task::new(
            id.into(),
            id.into(),
            String::new(),
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::Dedup,
        )
    };
    let mut tasks = vec![task("verify-0-v0")];
    relabel(&run, &mut tasks);
    assert_eq!(tasks[0].id, "verify-0-v0");
    run.critic.stage = Stage::Verifying;
    relabel(&run, &mut tasks);
    relabel(&run, &mut tasks);
    assert_eq!(tasks[0].id, "critic-verify-0-v0");
}

#[test]
fn a_metrics_lens_is_no_candidate_without_an_index() {
    let profiles = vec![Profile::rust().unwrap()];
    let mut run = run_with(&plan("large", false, &["errors"], &[]));
    let asked = tasks(&run, &profiles).unwrap();
    assert!(
        !asked[0].prompt.contains("\"complexity\""),
        "no index, no complexity: {}",
        asked[0].prompt
    );
    run.context.graph_project = "craft-review-x".into();
    run.context.consumers.graph_indexed = true;
    run.context.consumers.metrics = vec![crate::complexity::tests::measured("src/a.rs", "f")];
    let asked = tasks(&run, &profiles).unwrap();
    assert!(
        asked[0].prompt.contains("\"complexity\""),
        "{}",
        asked[0].prompt
    );
}

/// A lens that reads nothing of its part — a per-file lens over a general part of nothing but data
/// — is no critic candidate, and one the critic names anyway is refused, never rendered with an
/// empty pathspec that would read the whole change (realm @nick/craft, node #625).
#[test]
fn the_critic_never_admits_a_lens_with_nothing_to_read() {
    let profiles = vec![Profile::load("general").unwrap()];
    let mut run = run_with(&plan("large", true, &["intent", "security"], &[]));
    run.tracks[0].profile = "general".into();
    run.tracks[0].files = vec!["api/rows.csv".into(), "api/sample.json".into()];
    let asked = tasks(&run, &profiles).unwrap();
    let prompt = &asked[0].prompt;
    for absent in ["\"correctness\"", "\"money\"", "\"errors\""] {
        assert!(!prompt.contains(absent), "{absent}: {prompt}");
    }
    assert!(prompt.contains("\"compat\""), "{prompt}");
    let mut critic = Task::new(
        "critic-general".into(),
        "critic:general".into(),
        String::new(),
        crate::agent::Model::Opus,
        json!({}),
        TaskKind::Critic {
            profile: "general".into(),
        },
    );
    critic.state = TaskState::Answered;
    critic.answer =
        Some(json!({"missingLenses": ["money", "compat", "money", "nonsense"], "notes": "n"}));
    run.tasks = vec![critic];
    let lenses = followups(&mut run, &profiles).unwrap();
    let ids: Vec<&str> = lenses.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["critic-lens-general-compat"]);
    assert!(lenses[0].prompt.contains("api/rows.csv"));
    let refused = |n: &&String| n.contains("which reads nothing of this part");
    assert_eq!(
        run.notes.iter().filter(refused).collect::<Vec<_>>(),
        [&"[general] the completeness critic named the lens money, which reads nothing of this part (data and prose only, read by the whole-diff lenses and security) — NOT dispatched".to_owned()],
        "once, and nothing for a name that is no lens"
    );
}

/// The same over a general part of nothing but prose, which no per-file lens reads either (realm
/// @nick/craft, node #934): the lens the critic names is refused with its note, a whole-diff one
/// admitted over the prose.
#[test]
fn the_critic_never_admits_a_per_file_lens_over_a_part_of_prose_alone() {
    let profiles = vec![Profile::load("general").unwrap()];
    let mut run = run_with(&plan("large", true, &["intent", "security"], &[]));
    run.tracks[0].profile = "general".into();
    run.tracks[0].files = vec!["README.md".into(), "docs/cli.md".into()];
    let mut critic = Task::new(
        "critic-general".into(),
        "critic:general".into(),
        String::new(),
        crate::agent::Model::Opus,
        json!({}),
        TaskKind::Critic {
            profile: "general".into(),
        },
    );
    critic.state = TaskState::Answered;
    critic.answer = Some(json!({"missingLenses": ["money", "compat"], "notes": "n"}));
    run.tasks = vec![critic];
    let lenses = followups(&mut run, &profiles).unwrap();
    let ids: Vec<&str> = lenses.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, ["critic-lens-general-compat"]);
    assert!(lenses[0].prompt.contains("README.md"));
    let refused = |n: &&String| n.contains("which reads nothing of this part");
    assert_eq!(
        run.notes.iter().filter(refused).collect::<Vec<_>>(),
        [&"[general] the completeness critic named the lens money, which reads nothing of this part (data and prose only, read by the whole-diff lenses and security) — NOT dispatched".to_owned()],
    );
}

#[test]
fn a_lens_the_reviewers_profile_turned_off_is_no_candidate_for_the_critic() {
    use crate::composition::{Composition, State, hold};
    let rust = Profile::rust().unwrap();
    let files = ["src/lib.rs".to_owned()];
    let mut p = plan("large", false, &["errors"], &[]);
    p["signalSkipped"] = json!(["performance"]);
    let mut plan: crate::plan::Plan = serde_json::from_value(p).unwrap();
    let open = super::candidates(&rust, &plan, true, &files);
    assert!(
        open.contains(&"money".to_owned()) && open.contains(&"performance".to_owned()),
        "{open:?}"
    );
    let off = [("rust:money", State::Off), ("rust:performance", State::Off)]
        .map(|(l, s)| (l.to_owned(), s));
    let c = Composition::of(&off, std::slice::from_ref(&rust)).unwrap();
    assert!(hold(&mut plan, &c, "rust", &[]).is_empty());
    let named = super::candidates(&rust, &plan, true, &files);
    assert!(
        !named.contains(&"money".to_owned()) && !named.contains(&"performance".to_owned()),
        "neither the unpicked lens nor the one held back for its signal: {named:?}"
    );
}
