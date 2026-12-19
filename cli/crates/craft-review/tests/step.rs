//! The step protocol end to end over a fixture repository with a real git diff: the scout, the
//! lens rounds, the dedup, the verifiers, the report.

mod common;

use common::{
    answers, assert_contains_all, fixture, ids, lens, opts, prompt_of, scout, small_run, submit,
    titled, verdict,
};
use craft_review::Error;
use craft_review::git::GitError;
use craft_review::status;
use craft_review::step::{self, StepError};
use serde_json::{Map, Value, json};

#[test]
fn start_renders_the_scout_over_the_diff() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let s = step::start(&opts(repo.path(), out.path())).unwrap();
    assert_eq!(s["done"], json!(false));
    let task = &s["tasks"][0];
    let run = out.path().join("run");
    let at = |p: &str| json!(run.join(p).display().to_string());
    assert_eq!(
        task,
        &json!({
            "id": "scout-rust", "label": "scout:rust", "model": "haiku",
            "promptFile": at("tasks/scout-rust.md"),
            "schemaFile": at("tasks/scout-rust.schema.json"),
            "answerFile": at("answers/scout-rust.json"), "kind": "scout",
        }),
        "the task names its files and what it is for, and carries no prompt or schema text"
    );
    assert_eq!(
        s["phase"],
        json!("scout"),
        "the step names the phase its tasks run in"
    );
    let prompt = prompt_of(task);
    for want in [
        "You are scouting a Rust diff",
        "git diff --stat 'origin/main'...HEAD -- '*.rs'",
        r#"choose from ["correctness","security","money","concurrency","errors","performance","intent","tests","maintainability","compat","invariants","design","sql-queries","complexity","safety","api-idioms","api-boundary","reconciler","failure-windows"]"#,
        r#"EXCEPT ["money","performance","maintainability","design","sql-queries","failure-windows"]"#,
        "Decide what is \"in play\" from the diff",
        "Return repo-relative paths, at most 5",
    ] {
        assert!(prompt.contains(want), "{want}: {prompt}");
    }
    assert!(
        !prompt.contains("{{"),
        "an unrendered placeholder: {prompt}"
    );
    let schema: Value = serde_json::from_str(
        &std::fs::read_to_string(run.join("tasks/scout-rust.schema.json")).unwrap(),
    )
    .unwrap();
    assert!(
        !schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("sizeBucket")),
        "the binary counts the size; the scout is not asked for it"
    );
    assert!(
        prompt.contains("counted by the engine over its files: 1 — its size is small"),
        "{prompt}"
    );
    assert_eq!(status::status(&run).unwrap()["phase"], json!("scout"));
    let again = step::start(&opts(repo.path(), out.path())).unwrap_err();
    assert!(
        matches!(again, Error::Step(StepError::RunExists(_))),
        "{again}"
    );
    assert!(
        again.to_string().ends_with("holds a run already"),
        "{again}"
    );
}

/// The three lens answers of a small run's round 1.
fn round1(errors: &[Value]) -> Value {
    json!({
        "lens-rust-errors-r1": lens("errors", errors),
        "lens-rust-correctness-r1": lens("correctness", &[]),
        "lens-rust-intent-r1": lens("intent", &[]),
        "lens-rust-tests-r1": lens("tests", &[]),
    })
}

/// Round 1 finds four (a High pair worded twice at one spot), round 2 only a known place: the
/// pool goes to the dedup.
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a step of the test below, failing loudly like it"
)]
fn lens_rounds(run: &std::path::Path) {
    let run = run.to_path_buf();
    // Round 1: two lenses report one defect in other words at one spot, and one more each.
    let s = submit(
        &run,
        json!({
            "lens-rust-errors-r1": lens("errors", &[titled("High", 1, "f returns 1 where 0 is claimed"), titled("Medium", 1, "no doc")]),
            "lens-rust-correctness-r1": lens("correctness", &[]),
            "lens-rust-intent-r1": lens("intent", &[titled("High", 1, "f returns 1, where 0 is claimed!"), titled("Low", 1, "naming")]),
            "lens-rust-tests-r1": lens("tests", &[]),
        }),
    );
    assert_eq!(
        ids(&s),
        ["lens-rust-errors-r2", "lens-rust-intent-r2",],
        "only the lenses that found something run again"
    );
    let p = prompt_of(&s["tasks"][0]);
    assert!(
        p.contains("src/lib.rs:1 f returns 1 where 0 is claimed\nsrc/lib.rs:1 f returns 1, where 0 is claimed!\nsrc/lib.rs:1 no doc\nsrc/lib.rs:1 naming"),
        "the pool, worst first: {p}"
    );
    assert_eq!(
        status::status(&run).unwrap()["phase"],
        json!("lenses round 2")
    );

    // Round 2 re-surfaces a known place only: dry, so the pool goes to the dedup.
    let s = submit(
        &run,
        json!({
            "lens-rust-errors-r2": lens("errors", &[titled("Medium", 1, "No  DOC")]),
            "lens-rust-intent-r2": lens("intent", &[]),
        }),
    );
    assert_eq!(ids(&s), ["dedup-rust"]);
    let p = prompt_of(&s["tasks"][0]);
    assert!(
        p.contains("2. src/lib.rs:1 [High] (intent) f returns 1, where 0 is claimed! — wrong"),
        "{p}"
    );
    let st = status::status(&run).unwrap();
    assert_eq!(
        (st["phase"].clone(), st["pool"].clone()),
        (json!("dedup"), json!(4))
    );
    assert_eq!(
        st["rounds"][1],
        json!({"round": 2, "agents": 2, "returned": 2, "newFindings": 0, "raw": 1})
    );
}

/// The finished step `s` holds one unverified Low apart from its `report`: counted, in
/// `unverified.md` beside the report as the `entry` line, not in the report itself.
#[expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "a test helper: a missing field fails the test loudly"
)]
fn held_apart(s: &Value, report: &str, entry: &str) {
    let title = entry.rsplit(" — ").next().unwrap();
    assert!(!report.contains(title), "held apart: {report}");
    let file = s["unverifiedLow"]["file"].as_str().unwrap();
    assert_eq!(s["unverifiedLow"]["count"], json!(1));
    let beside =
        std::path::Path::new(s["report"].as_str().unwrap()).with_file_name("unverified.md");
    assert_eq!(std::path::Path::new(file), beside);
    let held = std::fs::read_to_string(file).unwrap();
    assert!(held.contains(entry), "{held}");
}

#[test]
fn a_full_run_goes_scout_lenses_two_rounds_dedup_verify_done() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    common::sized(repo.path(), "medium");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let s = submit(
        &run,
        json!({"scout-rust": scout("medium", &["errors", "bogus"])}),
    );
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1"
        ]
    );
    assert_eq!(s["tasks"][0]["label"], json!("lens:rust:errors r1"));
    assert_contains_all(
        &prompt_of(&s["tasks"][2]),
        &[
            "You are the **intent** review lens for a Rust diff",
            "INTENT (what the change should do): add f, which never fails",
            "HOT FILES (scrutinize harder): src/lib.rs",
            "REPO RULES `AGENTS.md`",
            "ALREADY-FOUND (do not re-report these PLACES",
            "none yet",
            "feat: add f, which never fails",
            "--merge-base 'origin/main' -- '*.rs'",
        ],
    );
    let st = status::status(&run).unwrap();
    assert_eq!(
        (st["phase"].clone(), st["round"].clone()),
        (json!("lenses round 1"), json!(1))
    );
    assert_eq!(st["profiles"][0]["plan"]["maxRounds"], json!(2));

    lens_rounds(&run);

    // The model groups nothing; the same-spot pass merges the High pair.
    let s = submit(&run, json!({"dedup-rust": {"groups": []}}));
    assert_eq!(ids(&s), ["verify-2-v0", "verify-2-v1", "verify-batch-0"]);
    assert_eq!(status::status(&run).unwrap()["phase"], json!("verify"));
    assert_eq!(
        (&s["phase"], &s["tasks"][0]["kind"], &s["tasks"][2]["kind"]),
        (&json!("verify"), &json!("verify"), &json!("verifyBatch"))
    );
    let s = submit(
        &run,
        json!({
            "verify-2-v0": verdict(false),
            "verify-2-v1": verdict(false),
            "verify-batch-0": {"verdicts": [{"index": 0, "refuted": true, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "documented"}]},
        }),
    );
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("Block"))
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert_contains_all(
        &report,
        &[
            "Plan: medium diff, full review, at most 2 round(s). Lenses planned: errors, correctness, intent, tests; ran: errors, correctness, intent, tests.",
            "- Round 1: 4 lens(es) dispatched, 4 returned, 4 new finding(s).",
            "- Round 2: 2 lens(es) dispatched, 2 returned, 0 new finding(s).",
            "Held back, no diff signal for them: money, performance, maintainability.",
            "## Confirmed findings\n\n- **High** `src/lib.rs:1` — f returns 1 where 0 is claimed (errors, intent)",
            "(same defect also reported by: intent)",
            "## Unverified findings\n\n1 Low or Info finding(s) no verifier checked are not listed here: they are in `unverified.md` beside this report.",
            "## Refuted findings\n\n- **Medium** `src/lib.rs:1` — no doc (errors)",
            "3 finding(s) reported: 1 confirmed, 0 suspected, 1 refuted, 1 unverified.",
            "dedup before verification: 4 → 3 (1 cross-lens duplicate(s) merged)",
        ],
    );
    held_apart(&s, &report, "- **Low** `src/lib.rs:1` — naming (intent)");
    let mut reported: Vec<Value> = s["findings"].as_array().unwrap().clone();
    reported.sort_by_key(|f| f["tier"].as_str().unwrap().to_owned());
    assert_eq!(
        reported,
        [
            json!({"severity": "High", "file": "src/lib.rs", "line": 1, "title": "f returns 1 where 0 is claimed", "ruleId": "", "tier": "confirmed"}),
            json!({"severity": "Low", "file": "src/lib.rs", "line": 1, "title": "naming", "ruleId": "", "tier": "unverified"}),
        ],
        "the finished step carries the reported findings for the run record, the refuted one left out"
    );
    assert_eq!(
        (&s["line"], &s["base"], &s["uncovered"], &s["notRun"]),
        (
            &json!("Block"),
            &json!("origin/main"),
            &json!([]),
            &json!([])
        )
    );
    finished_telemetry(&s);
    assert_eq!(status::status(&run).unwrap()["phase"], json!("done"));
    let late = step::submit(&run, Some(&Map::new())).unwrap_err();
    assert!(matches!(late, Error::Step(StepError::Done(_))), "{late}");
    assert!(late.to_string().contains("is done"), "{late}");
}

/// What the full run's finished step carries for the run record's lens yield and verification,
/// in review's record shape: a row per planned lens, the merged High under the lens that kept it.
#[expect(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    reason = "a step of the test above, failing loudly like it"
)]
fn finished_telemetry(s: &Value) {
    let row = |lens: &str, ran: bool, tiers: [u64; 4], high: u64| {
        let [confirmed, suspected, refuted, unverified] = tiers;
        json!({"dimension": format!("rust:{lens}"), "ran": ran, "verdict": "", "findingCount": confirmed,
               "bySeverity": {"Critical": 0, "High": high, "Medium": 0, "Low": 0, "Info": 0},
               "confirmedCount": confirmed, "suspectedCount": suspected, "refutedCount": refuted,
               "unverifiedCount": unverified, "rounds": 2})
    };
    // The correctness and tests lenses found nothing in round 1, so they did not run again (realm
    // @nick/craft, node #625).
    let once = |lens: &str| {
        let mut r = row(lens, true, [0, 0, 0, 0], 0);
        r["rounds"] = json!(1);
        r
    };
    assert_eq!(
        s["dimensions"],
        json!([
            row("errors", true, [1, 0, 1, 0], 1),
            once("correctness"),
            row("intent", true, [0, 0, 0, 1], 0),
            once("tests")
        ])
    );
    assert_eq!(
        s["verification"],
        json!({"candidates": 2, "confirmed": 1, "refuteRate": 0.5, "unverified": 1, "thinned": 0,
               "suspected": 0, "refuted": 1, "votes": {"sent": 3, "returned": 3}})
    );
    // Round 1's four raw findings dedup to three, one confirmed (a High); round 2's one copy adds
    // none; no seed, extra or critic finding, so the rounds hold every confirmed one.
    let pick = |r: &Value| {
        let keys = [
            "round",
            "raw",
            "newUnique",
            "confirmed",
            "confirmedMediumPlus",
            "suspected",
        ];
        keys.map(|k| r[k].clone())
    };
    let rows: Vec<_> = s["lensRounds"]
        .as_array()
        .unwrap()
        .iter()
        .map(pick)
        .collect();
    assert_eq!(
        rows,
        [
            [1, 4, 3, 1, 1, 0].map(|n| json!(n)),
            [2, 1, 0, 0, 0, 0].map(|n| json!(n))
        ]
    );
    assert_eq!(s["lensRounds"][0]["confirmedBySeverity"]["High"], 1);
    assert_eq!(
        (&s["seedYield"]["unique"], &s["unattributedConfirmed"]),
        (&json!(0), &json!(0))
    );
    let in_rounds: u64 = s["lensRounds"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["confirmed"].as_u64())
        .sum();
    let apart = s["seedYield"]["confirmed"].as_u64().unwrap()
        + s["unattributedConfirmed"].as_u64().unwrap();
    assert_eq!(
        Some(in_rounds + apart),
        s["verification"]["confirmed"].as_u64(),
        "the rounds, the seeds and the unattributed add up to every confirmed finding"
    );
}

#[test]
fn a_lens_asked_again_holds_the_round_and_one_that_never_answers_makes_it_incomplete() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    let mut first = round1(&[]);
    first["lens-rust-errors-r1"] = json!({"lens": "errors"});
    let s = submit(&run, first);
    assert_eq!(
        ids(&s),
        ["lens-rust-errors-r1"],
        "only the refused answer is asked for again"
    );
    let p = prompt_of(&s["tasks"][0]);
    assert!(
        p.contains("Your previous answer was invalid: it does not match the schema"),
        "{p}"
    );
    let st = status::status(&run).unwrap();
    assert_eq!(st["tasks"][0]["retries"], json!(1));
    assert_eq!(st["tasks"][1]["state"], json!("answered"));
    submit(&run, json!({"lens-rust-errors-r1": "not json"}));
    let s = submit(&run, json!({}));
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("INCOMPLETE"))
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains(
            "## Not run\n\n- rust lenses that never returned — errors: no answer was submitted"
        ),
        "{report}"
    );
    assert!(
        report.contains("ran: correctness, intent, tests."),
        "{report}"
    );
}

#[test]
fn a_scout_that_never_answers_runs_the_conservative_plan_and_says_so() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(repo.path(), out.path())).unwrap();
    for _ in 0..2 {
        let s = submit(&run, json!({"scout-rust": {"sizeBucket": "tiny"}}));
        assert_eq!(ids(&s), ["scout-rust"]);
    }
    let s = submit(&run, json!({}));
    let lenses = ids(&s);
    assert_eq!(
        lenses.len(),
        10,
        "the security floor, the always set, tests and negative-space: {lenses:?}"
    );
    let ns = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"] == "lens-rust-negative-space-r1")
        .unwrap();
    assert!(
        prompt_of(ns).contains("You are the **negative-space** review lens for a Rust change.")
    );
    let st = status::status(&run).unwrap();
    assert!(
        st["notRun"][0]
            .as_str()
            .unwrap()
            .starts_with("rust scout classification")
    );
    let empty: Map<String, Value> = lenses
        .iter()
        .map(|id| (id.clone(), lens("x", &[])))
        .collect();
    let s = step::submit(&run, Some(&empty)).unwrap();
    // The fallback plan is security-sensitive, so its critic is asked even of an empty pool.
    assert_eq!(ids(&s), ["critic-rust"]);
    let s = common::past_critic(&run, s);
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("INCOMPLETE")),
        "a dry first round ends the lenses; the fallback plan is no clean pass"
    );
}

#[test]
fn a_run_of_low_and_info_findings_ends_unverified_with_no_verifier() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    // From the intent lens: a Low the errors lens reports is on a failure path and is verified.
    let s = submit(
        &run,
        json!({
            "lens-rust-errors-r1": lens("errors", &[]),
            "lens-rust-correctness-r1": lens("correctness", &[]),
            "lens-rust-intent-r1": lens("intent", &[titled("Low", 1, "a"), titled("Info", 2, "b")]),
            "lens-rust-tests-r1": lens("tests", &[]),
        }),
    );
    assert_eq!(ids(&s), ["dedup-rust"]);
    let s = submit(&run, json!({"dedup-rust": {"groups": [[0, 1]]}}));
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("Approve"))
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("1 finding(s) reported: 0 confirmed, 0 suspected, 0 refuted, 1 unverified"),
        "the model's group merged: {report}"
    );
    assert!(
        report.contains("1 Low/Info finding(s) NOT VERIFIED"),
        "{report}"
    );
}

#[test]
fn a_low_on_a_failure_path_buys_a_batch_verifier() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    let s = submit(&run, round1(&[titled("Low", 1, "a")]));
    assert_eq!(
        ids(&s),
        ["verify-batch-0"],
        "an errors-lens Low is verified"
    );
    let one = json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "r"}]});
    let s = submit(&run, json!({"verify-batch-0": one}));
    assert_eq!(s["done"], json!(true));
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(report.contains("1 confirmed"), "{report}");
}

#[test]
fn a_batch_verdict_missing_an_index_is_asked_again() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    submit(
        &run,
        round1(&[titled("Medium", 1, "a"), titled("Medium", 2, "b")]),
    );
    let s = submit(&run, json!({"dedup-rust": {"groups": []}}));
    assert_eq!(ids(&s), ["verify-batch-0"]);
    let one = json!({"verdicts": [{"index": 0, "refuted": false, "citedLineMatches": true, "reachable": true, "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": false, "confirmedHarmLevel": "none", "reason": "r"}]});
    let s = submit(&run, json!({"verify-batch-0": one}));
    assert!(prompt_of(&s["tasks"][0]).contains("no verdict for index 1"));
}

#[test]
fn an_answer_for_no_pending_task_is_refused_and_changes_nothing() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let err = step::submit(&run, Some(&answers(json!({"verify-7": {}})))).unwrap_err();
    assert!(
        matches!(&err, Error::Step(StepError::UnknownTask(id)) if id == "verify-7"),
        "{err}"
    );
    assert_eq!(
        err.to_string(),
        "answer for verify-7, which is no pending task of this run"
    );
    assert_eq!(
        status::status(&run).unwrap()["tasks"][0]["retries"],
        json!(0)
    );
}

#[test]
fn lenses_with_no_findings_approve_and_a_diff_of_inert_files_no_lens_read_holds_at_warning() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let (run, _) = small_run(repo.path(), out.path());
    let s = submit(&run, round1(&[]));
    assert_eq!(s["verdict"], json!("Approve"));

    let repo = fixture(false);
    let out = tempfile::tempdir().unwrap();
    let s = step::start(&opts(repo.path(), out.path())).unwrap();
    assert_eq!(
        (s["done"].clone(), s["verdict"].clone()),
        (json!(true), json!("Warning (nothing to review)"))
    );
    assert!(
        s["capped"]
            .to_string()
            .contains("changed files no profile took — NOT reviewed by any lens: src/notes.txt"),
        "{s}"
    );
}

#[test]
fn a_light_pass_runs_one_round_of_the_scoped_lenses() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    let mut o = opts(repo.path(), out.path());
    o.light = true;
    common::sized(repo.path(), "large");
    step::start(&o).unwrap();
    let s = submit(
        &run,
        json!({"scout-rust": scout("large", &["errors", "invariants"])}),
    );
    assert_eq!(
        ids(&s),
        [
            "lens-rust-errors-r1",
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1",
            "lens-rust-security-r1",
            "lens-rust-concurrency-r1",
            "lens-rust-safety-r1"
        ],
        "the security floor's diff-scoped lenses too, a large plan; no signal buys a gated one"
    );
    let st = status::status(&run).unwrap();
    assert_eq!(
        st["profiles"][0]["plan"]["lightSkipped"],
        json!(["invariants", "compat", "negative-space"])
    );
    assert_eq!(st["profiles"][0]["plan"]["maxRounds"], json!(1));
    let low = titled("Low", 2, "naming");
    let mut answers = round1(&[low]);
    for l in ["security", "concurrency", "safety"] {
        answers[format!("lens-rust-{l}-r1")] = lens(l, &[]);
    }
    let s = submit(&run, answers);
    assert_eq!(
        s["verdict"],
        json!("Warning"),
        "a light round never approves"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    // A Low no verifier was spent on is held apart, its note with it.
    let held = std::fs::read_to_string(s["unverifiedLow"]["file"].as_str().unwrap()).unwrap();
    assert!(
        held.contains("(NOT VERIFIED: light pass: only Medium and above are verified"),
        "{held}"
    );
    for want in [
        "## Verdict\n\nWarning — a light round (depth=light) never approves: Approve comes only from a full round (the whole diff, `depth=full`) · light pass (depth=light) -- see \"Light pass\" below for what it skipped",
        "no verifier checked are not listed here: they are in `unverified.md` beside this report.",
        "## Light pass -- what it skipped\n⚠️ This was a LIGHT pass (depth=light), not a full review, and its verdict covers only what it ran: the whole-diff lenses invariants, compat, negative-space were NOT dispatched (it DID run intent, which the diff called for);",
    ] {
        assert!(report.contains(want), "{want}: {report}");
    }
}

#[test]
fn a_base_that_is_no_commit_is_refused() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let mut o = opts(repo.path(), out.path());
    for base in ["--output=/tmp/x", "nope"] {
        o.base = Some(base.into());
        let err = step::start(&o).unwrap_err();
        assert!(
            matches!(&err, Error::Git(GitError::NotACommit { base: b, .. }) if b == base),
            "{err}"
        );
        assert!(err.to_string().contains("is not a commit"), "{err}");
    }
}

/// A profile whose round found something only through a lens that runs in the first round alone
/// goes dry: no lens of it may run again, so no round 2 is dispatched though its plan allows two
/// (realm @nick/craft, node #625).
#[test]
fn a_profile_whose_only_yield_was_a_first_round_lens_runs_no_second_round() {
    let repo = fixture(true);
    std::fs::write(repo.path().join("src/more.rs"), "pub fn g() {}\n").unwrap();
    common::git(repo.path(), &["add", "."]);
    common::git(repo.path(), &["commit", "-qm", "feat: add g"]);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    common::sized(repo.path(), "medium");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("medium", &["errors"])}));
    let lenses = ids(&s);
    assert!(
        lenses.contains(&"lens-rust-design-r1".to_owned()),
        "{lenses:?}"
    );
    let mut answers = Map::new();
    for id in &lenses {
        let name = id.trim_start_matches("lens-rust-").trim_end_matches("-r1");
        let found = if name == "design" {
            vec![titled("Medium", 1, "a second implementation of f")]
        } else {
            Vec::new()
        };
        answers.insert(id.clone(), lens(name, &found));
    }
    let s = submit(&run, Value::Object(answers));
    let next = ids(&s);
    assert!(
        next.first().is_some_and(|id| id.starts_with("verify-")),
        "straight to verification, no round 2 and no empty step: {next:?}"
    );
    assert_eq!(
        status::status(&run).unwrap()["rounds"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

/// A large Rust run over a change adding a file, its scout answered: the run and its first lens
/// step.
#[expect(
    clippy::unwrap_used,
    reason = "a step of the test below, failing loudly like it"
)]
fn new_file_run(out: &std::path::Path) -> (tempfile::TempDir, std::path::PathBuf, Value) {
    let repo = fixture(true);
    std::fs::write(repo.path().join("src/more.rs"), "pub fn g() {}\n").unwrap();
    common::git(repo.path(), &["add", "."]);
    common::git(repo.path(), &["commit", "-qm", "feat: add g"]);
    let run = out.join("run");
    common::sized(repo.path(), "large");
    step::start(&opts(repo.path(), out)).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("large", &["errors"])}));
    (repo, run, s)
}

/// Answers every lens task of `s` with no finding but `dead`'s, which keeps answering off its
/// schema until it dies; the step after the round.
fn round_with_a_death(run: &std::path::Path, s: &Value, dead: &str) -> Value {
    let mut answers = Map::new();
    for id in ids(s) {
        let name = id.trim_start_matches("lens-rust-");
        let name = name.rsplit_once("-r").map_or(name, |(n, _)| n);
        answers.insert(id.clone(), lens(name, &[]));
    }
    answers.insert(dead.to_owned(), json!("not json"));
    let mut s = submit(run, Value::Object(answers));
    for _ in 0..5 {
        if !ids(&s).contains(&dead.to_owned()) {
            break;
        }
        s = submit(run, json!({ dead: "not json" }));
    }
    s
}

/// A dispatch that died after its retries within its round is a hole the verdict reads as
/// INCOMPLETE, never sent again: a later round sends only what found something new, and a profile
/// whose dispatches died or found nothing starts no round at all — none that could die whole and
/// read as the usage limit (realm @nick/craft, node #625).
#[test]
fn a_dead_dispatch_is_a_hole_and_never_runs_again() {
    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = new_file_run(out.path());
    assert!(ids(&s).contains(&"lens-rust-design-r1".to_owned()), "{s}");
    let s = round_with_a_death(&run, &s, "lens-rust-design-r1");
    assert!(
        !ids(&s).iter().any(|id| id.starts_with("lens-rust-")),
        "nothing new and the dead dispatch not sent again: no round 2: {:?}",
        ids(&s)
    );
    assert!(s.get("stopped").is_none(), "{s}");
    assert_eq!(
        status::status(&run).unwrap()["rounds"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let s = common::past_critic(&run, s);
    assert_eq!(
        (&s["done"], &s["verdict"]),
        (&json!(true), &json!("INCOMPLETE")),
        "the hole is the verdict's: {s}"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("rust lenses that never returned — design: "),
        "{report}"
    );

    let out = tempfile::tempdir().unwrap();
    let (_repo, run, s) = new_file_run(out.path());
    let mut answers = Map::new();
    for id in ids(&s) {
        let name = id.trim_start_matches("lens-rust-").trim_end_matches("-r1");
        let found = if name == "errors" {
            vec![titled("Medium", 1, "f returns 1")]
        } else {
            Vec::new()
        };
        answers.insert(id.clone(), lens(name, &found));
    }
    answers.insert("lens-rust-design-r1".into(), json!("not json"));
    let mut s = submit(&run, Value::Object(answers));
    for _ in 0..5 {
        if !ids(&s).contains(&"lens-rust-design-r1".to_owned()) {
            break;
        }
        s = submit(&run, json!({"lens-rust-design-r1": "not json"}));
    }
    assert_eq!(
        ids(&s),
        ["lens-rust-errors-r2"],
        "round 2 sends what found something new, not the dead dispatch"
    );
}

/// A dispatch that answered in round 1 and died in its round-2 rerun is a hole too: the answer it
/// owed in round 2 is lost, and the verdict is INCOMPLETE (realm @nick/craft, node #625).
#[test]
fn a_dispatch_that_answered_then_died_in_its_rerun_makes_the_verdict_incomplete() {
    let repo = fixture(true);
    let out = tempfile::tempdir().unwrap();
    let run = out.path().join("run");
    common::sized(repo.path(), "medium");
    step::start(&opts(repo.path(), out.path())).unwrap();
    let s = submit(&run, json!({"scout-rust": scout("medium", &["errors"])}));
    let mut first = Map::new();
    for id in ids(&s) {
        let name = id.trim_start_matches("lens-rust-").trim_end_matches("-r1");
        let found = if name == "errors" {
            vec![titled("Medium", 1, "f returns 1")]
        } else {
            Vec::new()
        };
        first.insert(id.clone(), lens(name, &found));
    }
    let s = submit(&run, Value::Object(first));
    assert_eq!(ids(&s), ["lens-rust-errors-r2"]);
    let s = round_with_a_death(&run, &s, "lens-rust-errors-r2");
    let mut s = s;
    for _ in 0..4 {
        if s["done"] == json!(true) {
            break;
        }
        let votes: Map<String, Value> =
            ids(&s).into_iter().map(|id| (id, verdict(false))).collect();
        s = submit(&run, Value::Object(votes));
    }
    assert_eq!(
        (&s["done"], &s["verdict"]),
        (&json!(true), &json!("INCOMPLETE")),
        "{s}"
    );
    let report = std::fs::read_to_string(s["report"].as_str().unwrap()).unwrap();
    assert!(
        report.contains("rust lenses that never returned — errors: "),
        "{report}"
    );
}
