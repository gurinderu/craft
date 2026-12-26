//! A round of fix commits judges again only the open findings its fixes could have touched (realm
//! @nick/craft, node #1067): the others are asked about once, on the cheap model, and the ones
//! named untouched are carried open as they stand.

mod common;

use std::path::Path;

use common::after_incomplete::{self, only, prompt};
use common::rounds::{adjudicators, at, commit, drive, link_of, repo, report, round_one};
use common::{assert_contains_all, git, ids, prompt_of, scout, submit};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Value, json};

/// The one task that says which open findings the fixes could have touched.
const ASK: &str = "touched";
const ELSEWHERE: &str = "pub fn g() -> u8 { 7 }\n";

/// What an adjudicator answers of a finding still there.
fn stands() -> Value {
    json!({"status": "still-open", "currentLine": 1, "note": "", "invariant": "i", "attack": ""})
}

/// The selection's answer over `(id, verdict)`.
fn said(verdicts: &[(usize, &str)]) -> Value {
    let one = |(id, v): &(usize, &str)| json!({"id": id, "verdict": v, "why": "w"});
    json!({"findings": verdicts.iter().map(one).collect::<Vec<_>>()})
}

/// Round 2 over a fix in the file `file` after a round that left two Highs in `src/lib.rs`.
#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn after_fix(repo: &Path, runs: &Path, file: &str) -> Value {
    round_one(repo, runs);
    commit(repo, file, ELSEWHERE);
    // An empty directory is no file git leaves out of the change.
    std::fs::create_dir(repo.join("empty")).unwrap();
    step::start(&at(repo, runs, "r2")).unwrap()
}

#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
fn row<'a>(link: &'a Value, title: &str) -> &'a Value {
    let rows = link["ledger"].as_array().unwrap();
    rows.iter().find(|r| r["title"] == json!(title)).unwrap()
}

#[test]
fn a_fix_elsewhere_asks_once_which_findings_it_touched() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let s = after_fix(repo.path(), runs.path(), "src/other.rs");
    assert_eq!(ids(&s), ["scout-rust", ASK]);
    let ask = &s["tasks"][1];
    assert_eq!(ask["model"], json!("haiku"));
    assert_contains_all(
        &prompt_of(ask),
        &[
            "X: f returns 1",
            "Y: f has no error path",
            "+pub fn g() -> u8 { 7 }",
        ],
    );
    let s = submit(
        &runs.path().join("r2"),
        json!({"scout-rust": scout("small", &["errors"]), ASK: said(&[(0, "untouched"), (1, "touched")])}),
    );
    assert_eq!(ids(&s), ["adjudicate-1"], "before any lens");
    assert_eq!(s["phase"], json!("scout"));
    let s = submit(&runs.path().join("r2"), json!({"adjudicate-1": stands()}));
    assert!(ids(&s).iter().all(|id| id.starts_with("lens-")), "{s}");
}

#[test]
fn an_untouched_finding_is_carried_as_it_is() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r2 = runs.path().join("r2");
    after_fix(repo.path(), runs.path(), "src/other.rs");
    let resolved =
        json!({"status": "resolved", "currentLine": 1, "note": "", "invariant": "i", "attack": ""});
    submit(
        &r2,
        json!({"scout-rust": scout("small", &["errors"]), ASK: said(&[(0, "untouched"), (1, "touched")])}),
    );
    let s = submit(&r2, json!({"adjudicate-1": resolved}));
    assert_eq!(ids(&s), ["red-team-1"], "the judged one's red team stands");
    let done = drive(&r2, s, &[]);
    assert_eq!(done["verdict"], json!("Block"), "the carried High holds it");
    let re = &done["reReview"];
    assert_eq!((&re["resolved"], &re["stillOpen"]), (&json!(1), &json!(1)));
    assert_eq!(
        re["untouched"],
        json!([{"file": "src/lib.rs", "line": 1, "title": "X: f returns 1"}])
    );
    let (r1, link) = (link_of(&runs.path().join("r1")), link_of(&r2));
    let mut expected = row(&r1, "X: f returns 1").clone();
    assert_eq!(expected["roundsOpen"], json!(1));
    expected["roundsOpen"] = json!(2);
    assert_eq!(row(&link, "X: f returns 1"), &expected);
    assert_contains_all(
        &report(&done),
        &[
            "1 of the still-open ones was carried without an adjudicator",
            "- Still open (not judged again: no fix commit touched it): **High** `src/lib.rs:1` — X: f returns 1",
        ],
    );
}

#[test]
fn a_carried_finding_is_judged_once_a_later_fix_touches_it() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r2 = runs.path().join("r2");
    after_fix(repo.path(), runs.path(), "src/other.rs");
    let both = said(&[(0, "untouched"), (1, "untouched")]);
    let s = submit(
        &r2,
        json!({"scout-rust": scout("small", &["errors"]), ASK: both}),
    );
    assert_eq!(adjudicators(&s), 0, "{s}");
    let done = drive(&r2, s, &[]);
    assert_eq!(done["reReview"]["stillOpen"], json!(2), "{done}");
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 8 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", ASK], "asked again of the next fix");
    drive(&runs.path().join("r3"), s, &[]);
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    let done = drive(&runs.path().join("r4"), s, &[]);
    assert_eq!(done["reReview"].get("untouched"), None, "{done}");
}

#[test]
fn a_changed_file_sends_its_findings_straight_to_their_judges() {
    for (what, change) in [
        (
            "a commit",
            &(|d: &Path| {
                commit(d, "src/lib.rs", "pub fn f() -> u8 { 0 }\n");
            }) as &dyn Fn(&Path),
        ),
        ("an uncommitted edit", &|d| {
            commit(d, "src/other.rs", ELSEWHERE);
            std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 0 }\n").unwrap();
        }),
        ("a rename", &|d| {
            git(d, &["mv", "src/lib.rs", "src/moved.rs"]);
            git(d, &["commit", "-qm", "fix"]);
        }),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        round_one(repo.path(), runs.path());
        change(repo.path());
        let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
        assert_eq!(adjudicators(&s), 2, "{what}: {:?}", ids(&s));
        assert!(!ids(&s).contains(&ASK.to_owned()), "{what}");
    }
}

/// The trunk's own change of the finding's file is no fix of the branch, and yet the code the
/// finding stands on is not what its last judge read.
#[test]
fn a_file_the_merged_trunk_changed_is_judged() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    std::fs::write(d.join("src/lib.rs"), "\n\n\n\npub fn f() -> u8 { 1 }\n").unwrap();
    git(d, &["commit", "-qam", "chore: room"]);
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    commit(d, "src/lib.rs", "\n\n\n\npub fn f() -> u8 { 2 }\n");
    round_one(d, runs.path());
    git(d, &["checkout", "-q", "--detach", "origin/main"]);
    commit(d, "src/lib.rs", "// trunk\n\n\n\npub fn f() -> u8 { 1 }\n");
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(d, &["checkout", "-q", "main"]);
    git(d, &["merge", "-q", "--no-ff", "-m", "merge", "origin/main"]);
    commit(d, "src/other.rs", ELSEWHERE);
    let s = step::start(&at(d, runs.path(), "r2")).unwrap();
    assert_eq!(adjudicators(&s), 2, "{:?}", ids(&s));
    // The branch takes the trunk's change back: the file is as the prior round read it, yet it is
    // in the change this round reads.
    commit(d, "src/lib.rs", "\n\n\n\npub fn f() -> u8 { 2 }\n");
    let s = step::start(&at(d, runs.path(), "r2-back")).unwrap();
    assert_eq!(adjudicators(&s), 2, "{:?}", ids(&s));
}

/// Asserts round `name` asks nothing and gives both open findings their adjudicators.
#[expect(clippy::unwrap_used, reason = "test helper fails loudly")]
#[track_caller]
fn judges_both(repo: &Path, runs: &Path, name: &str) {
    let s = step::start(&at(repo, runs, name)).unwrap();
    assert_eq!(adjudicators(&s), 2, "{name}: {:?}", ids(&s));
    assert!(!ids(&s).contains(&ASK.to_owned()), "{name}");
}

/// The delta leaves out what the merged trunk brought, so over it nothing can be ruled untouched:
/// here the trunk changed what the findings' code uses, in another file.
#[test]
fn a_round_across_a_merged_trunk_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    round_one(d, runs.path());
    git(d, &["checkout", "-q", "--detach", "origin/main"]);
    commit(d, "src/other.rs", "pub fn g() -> bool { true }\n");
    git(d, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(d, &["checkout", "-q", "main"]);
    git(d, &["merge", "-q", "--no-ff", "-m", "merge", "origin/main"]);
    std::fs::write(d.join("src/third.rs"), ELSEWHERE).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "fix"]);
    judges_both(d, runs.path(), "r2");
}

/// What the prior round read is not its commit, so the file standing as the commit has it says
/// nothing of the code the finding was found in.
#[test]
fn a_round_after_one_over_uncommitted_edits_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let d = repo.path();
    std::fs::write(d.join("src/lib.rs"), "pub fn f() -> u8 { 9 }\n").unwrap();
    round_one(d, runs.path());
    git(d, &["checkout", "-q", "--", "src/lib.rs"]);
    commit(d, "src/other.rs", ELSEWHERE);
    judges_both(d, runs.path(), "r2");
}

#[test]
fn a_round_after_one_that_does_not_say_what_it_covered_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    let mut link = link_of(&runs.path().join("r1"));
    assert!(link.as_object_mut().unwrap().remove("covered").is_some());
    std::fs::write(runs.path().join("r1/round.json"), link.to_string()).unwrap();
    commit(repo.path(), "src/other.rs", ELSEWHERE);
    judges_both(repo.path(), runs.path(), "r2");
}

/// The delta names no file git does not track: neither one there now, nor one the prior round read
/// beside its commit.
#[test]
fn an_untracked_file_at_either_round_judges_every_finding() {
    for (what, before, now) in [
        ("new", false, true),
        ("gone", true, false),
        ("both", true, true),
    ] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let (d, new) = (repo.path(), repo.path().join("src/new.rs"));
        if before {
            std::fs::write(&new, ELSEWHERE).unwrap();
        }
        round_one(d, runs.path());
        if now && !before {
            std::fs::write(&new, ELSEWHERE).unwrap();
        } else if !now {
            std::fs::remove_file(&new).unwrap();
        }
        commit(d, "src/other.rs", ELSEWHERE);
        judges_both(d, runs.path(), what);
    }
}

/// A run started below the repository's top tells its agents to name files from there, so a row's
/// path may be another file's than the one it names from the top.
#[test]
fn a_run_below_the_top_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/other.rs", ELSEWHERE);
    judges_both(&repo.path().join("src"), runs.path(), "r2");
}

/// After an INCOMPLETE round the lenses it finished start at its head, and the findings do not: one
/// may have gone without its judge there, so each is judged, whatever changed since that head
/// (realm @nick/craft, nodes #1058, #1067). The round after that one is spared judges again.
#[test]
fn a_round_that_narrows_its_lenses_after_an_incomplete_one_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let (r2, r3) = (runs.path().join("r2"), runs.path().join("r3"));
    after_fix(repo.path(), runs.path(), "src/other.rs");
    let both = said(&[(0, "untouched"), (1, "untouched")]);
    let s = submit(
        &r2,
        json!({"scout-rust": scout("small", &["errors"]), ASK: both}),
    );
    let done = after_incomplete::drive(&r2, s, &["lens-rust-errors"], &[]);
    assert!(
        done["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{done}"
    );
    assert_eq!(done["reReview"]["untouched"].as_array().unwrap().len(), 2);
    let head = done["head"].as_str().unwrap();
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 8 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    let s = submit(
        &r3,
        json!({"scout-rust": scout("small", &["errors"]), "adjudicate-0": stands(), "adjudicate-1": stands()}),
    );
    only(&prompt(&s, "correctness"), head, "src/other.rs");
    let done = after_incomplete::drive(&r3, s, &[], &[]);
    assert_eq!(done["reReview"].get("untouched"), None, "{done}");
    assert_contains_all(
        &report(&done),
        &[
            "Read only what changed since",
            "round 2 ended INCOMPLETE",
            "each open one a verifier had checked judged again, touched by a commit since or not",
        ],
    );
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 9 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", ASK]);
    assert_contains_all(
        &prompt_of(&s["tasks"][1]),
        &["-pub fn g() -> u8 { 8 }", "+pub fn g() -> u8 { 9 }"],
    );
}

#[test]
fn a_whole_diff_round_judges_every_finding() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/other.rs", ELSEWHERE);
    for full_every in [1, 2] {
        let s = step::start(&StartOptions {
            full_every,
            ..at(repo.path(), runs.path(), &format!("whole-{full_every}"))
        })
        .unwrap();
        assert_eq!(adjudicators(&s), 2, "{full_every}: {:?}", ids(&s));
        assert!(!ids(&s).contains(&ASK.to_owned()), "{full_every}");
    }
}

#[test]
fn one_quiet_finding_goes_straight_to_its_judge() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    let path = runs.path().join("r1/round.json");
    let mut link = link_of(&runs.path().join("r1"));
    link["ledger"].as_array_mut().unwrap().remove(1);
    std::fs::write(&path, link.to_string()).unwrap();
    commit(repo.path(), "src/other.rs", ELSEWHERE);
    let s = step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0"]);
}

#[test]
fn a_selection_that_gives_no_answer_leaves_every_finding_to_its_judge() {
    let off_schema = json!({"findings": [{"id": 0, "verdict": "no idea", "why": "w"}]});
    for bad in [off_schema, Value::Null] {
        let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
        let r2 = runs.path().join("r2");
        after_fix(repo.path(), runs.path(), "src/other.rs");
        let mut s = submit(
            &r2,
            json!({"scout-rust": scout("small", &["errors"]), ASK: bad}),
        );
        while ids(&s) == [ASK] {
            s = submit(&r2, json!({ASK: bad}));
        }
        assert_eq!(ids(&s), ["adjudicate-0", "adjudicate-1"], "{bad}");
        let done = drive(&r2, s, &[]);
        assert_contains_all(
            &report(&done),
            &[
                "which open findings the fixes could have touched gave no valid answer",
                "each of the 2 was sent to its own adjudicator",
            ],
        );
        assert_eq!(done["reReview"].get("untouched"), None);
    }
}

#[test]
fn a_stop_during_the_selection_keeps_both_open_and_resumes() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r2 = runs.path().join("r2");
    after_fix(repo.path(), runs.path(), "src/other.rs");
    let limit = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    let given = json!({"scout-rust": scout("small", &["errors"])});
    let s = step::submit_with(&r2, given.as_object(), &limit).unwrap();
    assert_eq!(s["stopped"]["cause"], json!("limit"), "{s}");
    let link = link_of(&r2);
    for title in ["X: f returns 1", "Y: f has no error path"] {
        assert_eq!(row(&link, title)["disposition"], json!("open"), "{link}");
    }
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&r2, None, &resume).unwrap();
    assert_eq!(ids(&s), [ASK], "handed out again");
    let s = submit(&r2, json!({ASK: said(&[(0, "untouched"), (1, "unsure")])}));
    assert_eq!(ids(&s), ["adjudicate-1"]);
    let done = drive(&r2, s, &[]);
    assert_eq!(done["reReview"]["stillOpen"], json!(2), "{done}");
    assert_eq!(done["verdict"], json!("Block"));
}

/// A red gate ends the run before any lens, with no scout: the selection and the judges it leaves
/// still run.
#[test]
fn a_red_gate_round_still_selects() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    let r2 = runs.path().join("r2");
    after_fix(repo.path(), runs.path(), "src/other.rs");
    let mut state = craft_review::state::load(&r2).unwrap();
    state.gate.tracks.push(craft_review::gate::Track {
        profile: "rust".into(),
        status: craft_review::gate::Status::Fail,
        failed_checks: vec!["clippy".into()],
        ..craft_review::gate::Track::default()
    });
    state.exit = state.gate.exit();
    state.tasks.retain(|t| t.id == ASK);
    craft_review::state::save(&r2, &state).unwrap();
    let s = submit(&r2, json!({ASK: said(&[(0, "untouched"), (1, "touched")])}));
    assert_eq!(ids(&s), ["adjudicate-1"]);
    let done = submit(&r2, json!({"adjudicate-1": stands()}));
    assert_eq!(done["done"], json!(true), "{done}");
    assert_eq!(done["reReview"]["stillOpen"], json!(2), "{done}");
}

/// `roundsOpen: 2` persisted in round 2's `round.json` survives load into round 3 and triggers
/// stagnation reporting only for Medium+ gating priors — a confirmed Low prior (here downgraded
/// via `residualSeverity` and confirmed by red-team) never triggers stagnation.
#[test]
fn rounds_open_survives_load_into_round_three_stagnation_reporting_for_medium_plus_only() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());

    // Round 2: touch src/lib.rs so both High priors are adjudicated. Keep prior 0 at High,
    // downgrade prior 1 to Low (confirmed by red-team returning defeated=false).
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.path().join("r2");
    step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let lower_to_low = json!({
        "status": "still-open",
        "currentLine": 1,
        "note": "core fixed",
        "invariant": "inv",
        "attack": "minor edge",
        "residualSeverity": "Low"
    });
    let s = submit(
        &r2,
        json!({
            "scout-rust": scout("small", &["errors"]),
            "adjudicate-0": stands(),
            "adjudicate-1": lower_to_low,
        }),
    );
    assert_eq!(ids(&s), ["red-team-1"]);
    let s = submit(
        &r2,
        json!({"red-team-1": {"defeated": false, "attack": ""}}),
    );
    let done2 = drive(&r2, s, &[]);
    assert!(!report(&done2).contains("Stagnation warning"));
    let link2 = link_of(&r2);
    assert_eq!(row(&link2, "X: f returns 1")["roundsOpen"], json!(2));
    assert_eq!(
        row(&link2, "Y: f has no error path")["roundsOpen"],
        json!(2)
    );
    assert_eq!(
        row(&link2, "Y: f has no error path")["severity"],
        json!("Low")
    );

    // Round 3: both priors loaded from round 2's round.json stay open -> roundsOpen becomes 3.
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 3 }\n");
    let r3 = runs.path().join("r3");
    step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    let s = submit(
        &r3,
        json!({
            "scout-rust": scout("small", &["errors"]),
            "adjudicate-0": stands(),
            "adjudicate-1": stands(),
        }),
    );
    let done3 = drive(&r3, s, &[]);
    let r3_report = report(&done3);
    assert_contains_all(
        &r3_report,
        &[
            "Stagnation warning: 1 gating prior finding has stayed open for 3+ rounds",
            "- Still open: **High** `src/lib.rs:1` — X: f returns 1 (open for 3 rounds)",
            "- Still open: **Low** `src/lib.rs:1` — Y: f has no error path\n",
        ],
    );
    assert!(
        !r3_report.contains("Y: f has no error path (open for"),
        "Low prior must not carry stagnation tag: {r3_report}"
    );
    let link3 = link_of(&r3);
    assert_eq!(row(&link3, "X: f returns 1")["roundsOpen"], json!(3));
    assert_eq!(
        row(&link3, "Y: f has no error path")["roundsOpen"],
        json!(3)
    );
}

/// A red team that died, or answered with nothing to hold it, leaves its prior High with what is
/// still broken; the next round reads that from the ledger and judges the prior again whatever its
/// fixes touched, and a prior once judged is asked about again.
#[test]
fn a_prior_whose_red_team_settled_nothing_is_judged_again_not_asked_about() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.path().join("r2");
    step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let lower = |status: &str| {
        json!({
            "status": status, "currentLine": 1, "note": "", "invariant": "i",
            "attack": "empty input still slips", "residualSeverity": "Low"
        })
    };
    let mut s = submit(
        &r2,
        json!({
            "scout-rust": scout("small", &["errors"]),
            "adjudicate-0": lower("still-open"),
            "adjudicate-1": lower("regressed"),
        }),
    );
    assert_eq!(ids(&s), ["red-team-0", "red-team-1"]);
    s = submit(
        &r2,
        json!({"red-team-0": Value::Null, "red-team-1": {"defeated": true, "attack": ""}}),
    );
    while ids(&s) == ["red-team-0"] {
        s = submit(&r2, json!({"red-team-0": Value::Null}));
    }
    let done = drive(&r2, s, &[]);
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    let link = link_of(&r2);
    for (title, why) in [
        (
            "X: f returns 1",
            "wrong — fix incomplete (severity lowering UNVERIFIED: its red team died): empty input still slips",
        ),
        (
            "Y: f has no error path",
            "wrong — REGRESSED after fix (severity lowering UNVERIFIED: its red team's answer was invalid): empty input still slips",
        ),
    ] {
        let row = row(&link, title);
        assert_eq!(
            (&row["severity"], &row["why"]),
            (&json!("High"), &json!(why))
        );
        assert_contains_all(&report(&done), &[&format!("  - Why: {why}\n")]);
    }

    // A fix elsewhere: both are judged at once, told what was still broken.
    commit(repo.path(), "src/other.rs", ELSEWHERE);
    let r3 = runs.path().join("r3");
    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", "adjudicate-0", "adjudicate-1"]);
    for task in s["tasks"].as_array().unwrap().iter().skip(1) {
        assert_contains_all(
            &prompt_of(task),
            &["severity lowering UNVERIFIED", "empty input still slips"],
        );
    }
    drive(&r3, s, &[]);
    let link = link_of(&r3);
    assert_eq!(
        row(&link, "X: f returns 1")["why"],
        json!("wrong — fix incomplete: empty input still slips")
    );

    // Judged, they are asked about again.
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 8 }\n");
    let s = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    assert_eq!(ids(&s), ["scout-rust", ASK]);
}

/// Run again on the same commit, a round does not take over the verdict of one that left a severity
/// lowering unverified: the check that died is asked for again. Judged, the verdict stands.
#[test]
fn a_repeat_on_the_same_commit_judges_a_prior_whose_red_team_died() {
    let (repo, runs) = (repo(), tempfile::tempdir().unwrap());
    round_one(repo.path(), runs.path());
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let r2 = runs.path().join("r2");
    step::start(&at(repo.path(), runs.path(), "r2")).unwrap();
    let mut lower = stands();
    lower["attack"] = json!("empty input still slips");
    lower["residualSeverity"] = json!("Low");
    let mut s = submit(
        &r2,
        json!({"scout-rust": scout("small", &["errors"]), "adjudicate-0": lower, "adjudicate-1": stands()}),
    );
    while ids(&s) == ["red-team-0"] {
        s = submit(&r2, json!({"red-team-0": Value::Null}));
    }
    assert_eq!(drive(&r2, s, &[])["verdict"], json!("Block"));

    let s = step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(s["done"], json!(false), "{s}");
    assert_eq!(adjudicators(&s), 2, "{s}");
    let done = drive(&runs.path().join("r3"), s, &[]);
    assert_contains_all(
        &report(&done),
        &[
            "round 2 left an open finding with no judgement that stands: no red team verified the lower severity its adjudicator gave, so the whole diff is read again",
        ],
    );

    let s = step::start(&at(repo.path(), runs.path(), "r4")).unwrap();
    assert_eq!(s["done"], json!(true), "{s}");
}
