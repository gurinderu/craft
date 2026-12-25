//! After an INCOMPLETE round, a lens it finished reads only what changed since, and one it did not
//! reads the whole range as ever (realm @nick/craft, node #1058).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::after_incomplete::{
    LENSES, branch, drive, incomplete, lenses, names, only, past_scout, prompt, round, whole,
};
use common::rounds::{at, commit, found, link_of, report};
use common::{ids, lens, sized, submit};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

const FIXED: &str = "pub fn g() -> u8 { 2 }\n";
const AGAIN: &str = "pub fn g() -> u8 { 3 }\n";

fn head(done: &Value) -> String {
    done["head"].as_str().unwrap().to_owned()
}

#[test]
fn a_lost_lens_reads_the_whole_range_and_the_finished_ones_the_fix_commit() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    commit(repo.path(), "src/other.rs", FIXED);
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert_eq!(names(&s), LENSES, "{s}");
    whole(&prompt(&s, "errors"));
    for name in ["correctness", "intent", "tests"] {
        let p = prompt(&s, name);
        only(&p, &r1, "src/other.rs");
        assert!(
            !p.contains("src/lib.rs"),
            "{name} is told of a file it need not read: {p}"
        );
    }
    let done = drive(&asked.run_dir, s, &[], &[]);
    let said = report(&done);
    let short = r1.get(..12).unwrap();
    for line in [
        format!(
            "Read only what changed since `{short}`, the rest already read in round 1: correctness, intent, tests."
        ),
        "Read the whole range, as round 1 left no complete read of it: errors.".to_owned(),
    ] {
        assert!(said.contains(&line), "{line}: {said}");
    }
}

#[test]
fn with_no_new_commit_only_the_lost_lens_is_sent() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert_eq!(names(&s), ["errors"], "{s}");
    whole(&prompt(&s, "errors"));
    let done = drive(&asked.run_dir, s, &[], &[]);
    let said = report(&done);
    let line = "Not sent, already read in round 1, nothing of theirs changed since: correctness, intent, tests.";
    assert!(said.contains(line), "{said}");
}

#[test]
fn a_lens_lost_twice_reads_the_whole_range_in_the_third_round() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    commit(repo.path(), "src/other.rs", FIXED);
    let r2 = round(
        &at(repo.path(), runs.path(), "r2"),
        &["lens-rust-errors"],
        &[],
    );
    assert_eq!(r2["verdict"], json!("INCOMPLETE"), "{r2}");
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let s = past_scout(&at(repo.path(), runs.path(), "r3"));
    assert_eq!(names(&s), LENSES, "{s}");
    whole(&prompt(&s, "errors"));
    for name in ["correctness", "intent", "tests"] {
        only(&prompt(&s, name), &head(&r2), "src/lib.rs");
    }
}

#[test]
fn a_narrowed_lens_that_is_lost_keeps_its_earlier_start() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    commit(repo.path(), "src/other.rs", FIXED);
    let r2 = round(
        &at(repo.path(), runs.path(), "r2"),
        &["lens-rust-intent"],
        &[],
    );
    assert_eq!(r2["verdict"], json!("INCOMPLETE"), "{r2}");
    let s = past_scout(&at(repo.path(), runs.path(), "r3"));
    assert_eq!(
        names(&s),
        ["intent"],
        "the others read it all by round 2: {s}"
    );
    only(&prompt(&s, "intent"), &r1, "src/other.rs");
}

/// A lens not sent, as nothing of its part changed, is still read through the later head.
#[test]
fn a_lens_not_sent_is_not_sent_again_after_a_second_incomplete_round() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let lost = ["lens-rust-errors", "lens-rust-tests"];
    round(&at(repo.path(), runs.path(), "r1"), &lost, &[]);
    round(&at(repo.path(), runs.path(), "r2"), &lost[..1], &[]);
    let asked = at(repo.path(), runs.path(), "r3");
    let s = past_scout(&asked);
    assert_eq!(names(&s), ["errors"], "{s}");
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    for line in [
        "already read in round 1, nothing of theirs changed since: correctness, intent.",
        "already read in round 2, nothing of theirs changed since: tests.",
    ] {
        assert!(said.contains(line), "{line}: {said}");
    }
}

/// A round whose every lens task died stopped, to be resumed: its link says nothing of its lenses.
#[test]
fn a_stopped_round_is_followed_by_one_that_reads_the_whole_range() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    let stopped = drive(&asked.run_dir, s, &["lens-rust-errors"], &[]);
    assert!(
        stopped.get("stopped").is_some_and(|v| !v.is_null()),
        "{stopped}"
    );
    let s = past_scout(&at(repo.path(), runs.path(), "r3"));
    assert_eq!(names(&s), LENSES, "{s}");
}

/// The ledger and the read of a lens that started later hold what it was sent, not its whole part.
#[test]
fn a_narrowed_lens_is_recorded_by_what_it_was_sent() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    let text = "pub fn g() -> u8 { 1 }\npub fn h() {}\n";
    commit(repo.path(), "src/other.rs", text);
    let asked = at(repo.path(), runs.path(), "r2");
    round(&asked, &[], &[]);
    let ledger = std::fs::read_to_string(asked.run_dir.join("tasks.jsonl")).unwrap();
    let size = |id: &str| {
        let lines = ledger.lines().map(|l| serde_json::from_str(l).unwrap());
        let mut sizes = lines.filter(|l: &Value| l["id"] == json!(id) && l["size"].is_object());
        sizes.next().unwrap()["size"].clone()
    };
    assert_eq!(size("lens-rust-tests-r1"), json!({"files": 1, "lines": 1}));
    assert_eq!(size("lens-rust-errors-r1")["files"], json!(2));
    let link = link_of(&asked.run_dir);
    let mut entries = link["read"]["entries"].as_array().unwrap().iter();
    let e = entries.find(|e| e["lens"] == json!("tests")).unwrap();
    assert_eq!(e["since"], json!(r1), "{e}");
    let files = e["files"].as_array().unwrap();
    let paths: Vec<&Value> = files.iter().map(|f| &f["path"]).collect();
    assert_eq!(paths, ["src/other.rs"]);
}

#[test]
fn a_lost_verifier_is_asked_again_and_no_lens_is() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let high = [
        found("High", "RS-X", "X: f returns 1"),
        found("High", "RS-Y", "Y: f has no error path"),
    ];
    let r1 = round(&at(repo.path(), runs.path(), "r1"), &["verify-0-"], &high);
    assert_eq!(r1["verdict"], json!("Block (INCOMPLETE)"), "{r1}");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    assert!(lenses(&s).is_empty(), "{s}");
    let sent = ids(&s);
    assert!(
        !sent.is_empty() && sent.iter().all(|id| id.starts_with("verify-")),
        "{sent:?}"
    );
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["verdict"], json!("Block"), "{done}");
    assert_eq!(done["findings"].as_array().unwrap().len(), 1, "{done}");
    let said = report(&done);
    assert!(
        said.contains("1 finding(s) the INCOMPLETE round before left with no verifier's verdict"),
        "{said}"
    );
    assert!(
        said.contains("Never judged by the verifiers of the INCOMPLETE round that found it"),
        "{said}"
    );
    let link = link_of(&asked.run_dir);
    let rows = link["ledger"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{link}");
    assert!(
        rows.iter().all(|r| r["tier"] == json!("confirmed")),
        "{link}"
    );
}

/// A finding no verifier judged is taken up again by the depth this round reads at: a Low on a
/// failure path is verified at full depth, never on a light pass.
#[test]
fn an_unjudged_finding_is_asked_again_only_when_this_depth_verifies_it() {
    for light in [false, true] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        let asked = |name: &str| StartOptions {
            light,
            ..at(repo.path(), runs.path(), name)
        };
        let both = [
            found("Low", "ERR-009", "X: f swallows the error"),
            found("High", "RS-Y", "Y: f has no error path"),
        ];
        let lost = ["lens-rust-errors", "verify-batch-"];
        let r1 = round(&asked("r1"), &lost, &both);
        assert_eq!(r1["verdict"], json!("Block (INCOMPLETE)"), "{r1}");
        let done = round(&asked("r2"), &[], &[]);
        let said = report(&done);
        let again = said.contains("1 finding(s) the INCOMPLETE round before left");
        assert_eq!(again, !light, "{said}");
        let unjudged = &done["reReview"]["unverified"];
        assert_eq!(*unjudged, json!(u8::from(light)), "{done}");
    }
}

/// When every lens reads the whole range again, the one that found it finds it again: it stays
/// carried unverified, and is sent to no verifier as a finding of its own.
#[test]
fn an_unjudged_finding_is_left_to_its_lens_when_no_lens_is_narrowed() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let high = [
        found("High", "RS-X", "X: f returns 1"),
        found("High", "RS-Y", "Y: f has no error path"),
    ];
    let lost = ["lens-rust-errors", "verify-0-"];
    let r1 = round(&at(repo.path(), runs.path(), "r1"), &lost, &high);
    assert_eq!(r1["verdict"], json!("Block (INCOMPLETE)"), "{r1}");
    let asked = StartOptions {
        craft_version: Some("9.9.10".into()),
        ..at(repo.path(), runs.path(), "r2")
    };
    let s = past_scout(&asked);
    assert_eq!(names(&s), LENSES, "{s}");
    let done = drive(&asked.run_dir, s, &[], &[]);
    assert_eq!(done["reReview"]["unverified"], json!(1), "{done}");
    let said = report(&done);
    assert!(!said.contains("the INCOMPLETE round before left"), "{said}");
}

/// A narrowed lens that found something is sent again in the next lens round, over the same files.
#[test]
fn a_narrowed_lens_stays_narrowed_in_a_later_lens_round() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    sized(repo.path(), "medium");
    let r1 = head(&incomplete(repo.path(), runs.path(), |_| ()));
    commit(repo.path(), "src/other.rs", FIXED);
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    only(&prompt(&s, "correctness"), &r1, "src/other.rs");
    let answers = ids(&s).into_iter().map(|id| {
        let mine = id == "lens-rust-correctness-r1";
        let high = [found("High", "RS-X", "X: g returns 2")];
        let a = lens(&id, if mine { &high } else { &[] });
        (id, a)
    });
    let s = submit(&asked.run_dir, Value::Object(answers.collect()));
    assert_eq!(ids(&s), ["lens-rust-correctness-r2"], "{s}");
    only(&prompt(&s, "correctness"), &r1, "src/other.rs");
}

/// An INCOMPLETE round of fix commits is leaned on over its own range: the lost lens reads the fixes
/// since the round before it, the others what came after its head.
#[test]
fn after_an_incomplete_round_of_fix_commits_only_the_lost_lens_reads_them_again() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = head(&round(&at(repo.path(), runs.path(), "r1"), &[], &[]));
    commit(repo.path(), "src/other.rs", FIXED);
    let lost = ["lens-rust-errors"];
    let r2 = round(&at(repo.path(), runs.path(), "r2"), &lost, &[]);
    assert_eq!(r2["verdict"], json!("INCOMPLETE"), "{r2}");
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let asked = at(repo.path(), runs.path(), "r3");
    let s = past_scout(&asked);
    assert_eq!(names(&s), LENSES, "{s}");
    let errors = prompt(&s, "errors");
    assert!(errors.contains(&format!("--merge-base '{r1}'")), "{errors}");
    for name in ["correctness", "intent", "tests"] {
        only(&prompt(&s, name), &head(&r2), "src/lib.rs");
    }
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let line = format!(
        "its lenses were sent over the fix commits since `{}`, or only over what changed",
        r1.get(..12).unwrap()
    );
    assert!(said.contains(&line), "{said}");
}

#[test]
fn a_narrowed_round_never_approves() {
    for light in [false, true] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), |o| o.light = light);
        let mut asked = at(repo.path(), runs.path(), "r2");
        asked.light = light;
        let done = round(&asked, &[], &[]);
        assert_eq!(done["verdict"], json!("Warning"), "{done}");
        let line = done["line"].as_str().unwrap();
        assert!(
            line.contains("some of whose lenses were not sent over what that round had read"),
            "{line}"
        );
        assert_eq!(line.contains("(`fresh`, `depth=full`)"), light, "{line}");
    }
}

#[test]
fn a_narrowed_round_still_blocks_and_still_ends_incomplete() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    commit(repo.path(), "src/other.rs", FIXED);
    let mut high = found("High", "RS-X", "X: g returns 2");
    high["file"] = json!("src/other.rs");
    let done = round(
        &at(repo.path(), runs.path(), "r2"),
        &["lens-rust-errors"],
        &[high],
    );
    assert_eq!(done["verdict"], json!("Block (INCOMPLETE)"), "{done}");
}

#[test]
fn the_round_after_a_narrowed_one_builds_on_it() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), |_| ());
    commit(repo.path(), "src/other.rs", FIXED);
    let r2 = round(&at(repo.path(), runs.path(), "r2"), &[], &[]);
    // Nothing new: the verdict stands and no lens runs.
    let same = craft_review::step::start(&at(repo.path(), runs.path(), "r3")).unwrap();
    assert_eq!(
        (&same["done"], &same["verdict"]),
        (&json!(true), &json!("Warning")),
        "{same}"
    );
    commit(repo.path(), "src/other.rs", AGAIN);
    let s = past_scout(&at(repo.path(), runs.path(), "r4"));
    assert_eq!(names(&s), LENSES, "{s}");
    for (name, p) in lenses(&s) {
        assert!(
            p.contains(&format!("--merge-base '{}'", head(&r2))),
            "{name}: {p}"
        );
        assert!(
            !p.contains(":(literal)"),
            "an ordinary round over fix commits: {p}"
        );
    }
}
