//! Answers read from the files the tasks' agents wrote, with no host copying them.

mod common;

use common::{
    answers, finding, fixture, ids, lens, opts, prompt_of, small_run, verdict, write_answer,
};
use craft_review::status;
use craft_review::step;
use serde_json::json;

#[test]
fn a_full_loop_reads_every_answer_from_its_file() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let (run2, s) = small_run(repo.path(), out.path());
    assert_eq!(run2, run);
    let mut medium = finding("Medium", 2);
    medium["title"] = json!("another");
    write_answer(
        &s,
        "lens-rust-errors-r1",
        &lens("errors", &[finding("High", 1), medium]).to_string(),
    );
    write_answer(
        &s,
        "lens-rust-correctness-r1",
        &lens("correctness", &[]).to_string(),
    );
    write_answer(&s, "lens-rust-intent-r1", &lens("intent", &[]).to_string());
    write_answer(&s, "lens-rust-tests-r1", &lens("tests", &[]).to_string());
    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["dedup-rust"]);
    write_answer(&s, "dedup-rust", r#"{"groups": []}"#);
    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["verify-0-v0", "verify-0-v1", "verify-batch-0"]);
    assert!(prompt_of(&s["tasks"][2]).contains("--- FINDING 0 ---"));
    write_answer(&s, "verify-0-v0", &verdict(false).to_string());
    write_answer(&s, "verify-0-v1", &verdict(false).to_string());
    let batch = json!({"verdicts": [{"index": 0, "refuted": true, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "no"}]});
    write_answer(&s, "verify-batch-0", &batch.to_string());
    let s = step::submit(&run, None).unwrap();
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("Block"))
    );
    for id in [
        "lens-rust-errors-r1",
        "dedup-rust",
        "verify-0-v0",
        "verify-0-v1",
        "verify-batch-0",
    ] {
        assert!(
            run.join(format!("answers/{id}.json")).is_file(),
            "{id}'s accepted answer is kept"
        );
    }
    let st = status::status(&run).unwrap();
    assert_eq!(
        (st["findings"].clone(), st["tiers"]["refuted"].clone()),
        (json!(2), json!(1))
    ); // The brief status says the run ended without what grows with it (realm @nick/craft, node #522).
    let brief = status::brief(&run).unwrap();
    assert_eq!(
        (
            brief["done"].clone(),
            brief["verdict"].clone(),
            brief["brief"].clone()
        ),
        (json!(true), json!("Block"), json!(true))
    );
    assert!(
        brief["line"]
            .as_str()
            .is_some_and(|l| l.starts_with("Block")),
        "{brief}"
    );
    assert_eq!(brief["report"], st["report"]);
    for big in ["findings", "tasks", "profiles", "notes", "filing"] {
        assert!(brief.get(big).is_none(), "{big} in {brief}");
    }
    weaker_parts_ride_the_brief(&run);
}

/// What a parent reads a weaker run by rides the brief status too: the stop, the degraded notes
/// and the worktree line, none of them growing with the findings (realm @nick/craft, node #522).
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a step of the test, failing loudly like it"
)]
fn weaker_parts_ride_the_brief(run: &std::path::Path) {
    let brief = status::brief(run).unwrap();
    for weaker in ["stop", "degraded", "worktree", "prComments", "sorting"] {
        assert!(brief.get(weaker).is_none(), "{weaker} in {brief}");
    }
    let mut held = craft_review::state::load(run).unwrap();
    held.stopped = Some(craft_review::stop::Stop {
        cause: craft_review::stop::Cause::Limit,
        text: "resets 5pm".into(),
        told: false,
    });
    held.degraded = vec!["round 1: 2 task(s) on `x` ran on the default agent type instead".into()];
    held.chain.worktree = Some("reviewed in craft's own worktree /w".into());
    craft_review::state::save(run, &held).unwrap();
    let weaker = status::brief(run).unwrap();
    assert_eq!(
        (
            weaker["stopped"].clone(),
            weaker["stop"].clone(),
            weaker["degraded"].clone(),
            weaker["worktree"].clone()
        ),
        (
            json!(true),
            json!({"cause": "limit", "text": "resets 5pm"}),
            json!(held.degraded),
            json!("reviewed in craft's own worktree /w")
        )
    );
}

/// A missing answer whose host reported an error names it in the failure, and its retry says only
/// that the host reported one (realm @nick/craft, node #639).
#[test]
fn a_missing_answer_names_the_error_its_host_reported() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let reported = ["scout-rust=provider.internal: upstream exploded".to_owned()];
    let said = step::Said {
        host_errors: &reported,
        ..step::Said::default()
    };
    let s = step::submit_with(&run, None, &said).unwrap();
    let prompt = prompt_of(&s["tasks"][0]);
    assert!(
        prompt.contains(
            "Your previous answer was invalid: no answer came back; its host reported an error. Answer again"
        ),
        "{s}"
    );
    assert!(!prompt.contains("upstream exploded"), "{prompt}");
    let state = craft_review::state::load(&run).unwrap();
    let scout = state.tasks.iter().find(|t| t.id == "scout-rust").unwrap();
    assert_eq!(
        scout.error.as_deref(),
        Some("no answer came back; its host reported: provider.internal: upstream exploded")
    );
}

#[test]
fn a_missing_an_unparsable_and_an_invalid_file_are_each_asked_again_then_fail() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(repo.path(), out.path())).unwrap();

    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["scout-rust"]);
    let prompt = prompt_of(&s["tasks"][0]);
    assert!(
        prompt.contains("Your previous answer was invalid: no answer came back. Answer again"),
        "the prompt file is rewritten with the note: {prompt}"
    );
    // An agent told to print its answer and write no file is neither told it should have written
    // one nor pointed at where: only Claude Code's agent writes it, its brief naming it (realm
    // @nick/craft, node #857).
    let answer = s["tasks"][0]["answerFile"].as_str().unwrap();
    assert!(!prompt.contains(answer), "{prompt}");
    assert!(!prompt.contains("answers/"), "{prompt}");
    assert!(!prompt.contains("file was written"), "{prompt}");

    write_answer(&s, "scout-rust", "{\"sizeBucket\": ");
    let s = step::submit(&run, None).unwrap();
    assert!(prompt_of(&s["tasks"][0]).contains("is not JSON"));
    assert!(
        !run.join("answers/scout-rust.json").exists()
            && run.join("answers/scout-rust.rejected-1.json").is_file(),
        "a refused file is set aside, so a retry that writes nothing is not read as it"
    );

    write_answer(&s, "scout-rust", "{\"sizeBucket\": \"small\"}");
    let s = step::submit(&run, None).unwrap();
    assert!(
        ids(&s).len() > 3,
        "a failed scout gives the conservative plan: {s}"
    );
    let st = status::status(&run).unwrap();
    assert!(
        st["notRun"][0]
            .as_str()
            .unwrap()
            .contains("does not match the schema"),
        "{st}"
    );
}

#[test]
fn answers_given_by_the_host_override_the_files() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let (_, s) = small_run(repo.path(), out.path());
    write_answer(&s, "lens-rust-errors-r1", "not json");
    let empty = json!({
        "lens-rust-errors-r1": lens("errors", &[]), "lens-rust-correctness-r1": lens("correctness", &[]), "lens-rust-intent-r1": lens("intent", &[]), "lens-rust-tests-r1": lens("tests", &[]),
    });
    let s = step::submit(&run, Some(&answers(empty))).unwrap();
    assert_eq!(s["verdict"], json!("Approve"));
}

/// A Rust lens's prompt file inlines its rubric without the whole-session gate sections, a
/// verifier carries no `RUBRIC SCOPE` (it re-runs a tool on its cited file), and every task's
/// file ends with its kind's time limit: the scout's 15 minutes, a lens's 90, a verifier's 30.
#[test]
fn a_rust_lens_inlines_its_rubric_without_gate_sections_and_every_task_keeps_its_time_limit() {
    let repo = fixture(true);
    let (scouted, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let started = step::start(&opts(repo.path(), scouted.path())).unwrap();
    let scout = prompt_of(&started["tasks"][0]);
    assert!(
        scout.ends_with(&craft_step::limit::line("scout")),
        "{scout}"
    );
    let (_, s) = small_run(repo.path(), out.path());
    for task in s["tasks"].as_array().unwrap() {
        let prompt = prompt_of(task);
        assert!(
            prompt.contains("=== INLINED RUBRIC: rust-review ==="),
            "{prompt}"
        );
        assert!(
            !prompt.contains("## Step 1 — Establish the gate"),
            "inlined rubric omits gate sections: {prompt}"
        );
        assert!(
            prompt.ends_with(&craft_step::limit::line("lens")),
            "{prompt}"
        );
        assert!(prompt.contains("TIME LIMIT: 90 minutes"), "{prompt}");
    }
    let run = out.path().join("run");
    let mut medium = finding("Medium", 2);
    medium["title"] = json!("another");
    // Untrusted finding prose naming a skill must not inject SKILL FILES into a verifier whose
    // exclusion catalogs are already inlined (nor clear `needsSkills: false`).
    let mut high = finding("High", 1);
    high["why"] = json!("the rust-review skill's checklist names this case");
    for id in ["errors", "correctness", "intent", "tests"] {
        let found = if id == "errors" {
            vec![high.clone(), medium.clone()]
        } else {
            Vec::new()
        };
        write_answer(
            &s,
            &format!("lens-rust-{id}-r1"),
            &lens(id, &found).to_string(),
        );
    }
    let s = step::submit(&run, None).unwrap();
    assert_eq!(ids(&s), ["dedup-rust"]);
    write_answer(&s, "dedup-rust", r#"{"groups": []}"#);
    let s = step::submit(&run, None).unwrap();
    let verifiers = s["tasks"].as_array().unwrap();
    assert!(!verifiers.is_empty(), "{s}");
    for task in verifiers {
        assert_inlined_verifier(task);
    }
}

fn assert_inlined_verifier(task: &serde_json::Value) {
    let prompt = prompt_of(task);
    assert!(
        prompt.contains("=== INLINED RUBRIC: rust-review:fp-rules ==="),
        "verifier must inline rust-review:fp-rules: {prompt}"
    );
    assert!(
        !prompt.contains("SKILL FILES:"),
        "untrusted finding prose must not inject SKILL FILES: {prompt}"
    );
    assert_eq!(
        task["needsSkills"],
        json!(false),
        "inlined verifier must stay inline-only: {task}"
    );
    assert!(!prompt.contains("RUBRIC SCOPE"), "{prompt}");
    assert!(
        prompt.ends_with(&craft_step::limit::line("verify")),
        "{prompt}"
    );
}
