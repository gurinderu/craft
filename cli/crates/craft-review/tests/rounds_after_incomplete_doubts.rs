//! After an INCOMPLETE round every lens reads the whole range, and the report says why, whenever it
//! is not certain that a lens it finished would leave nothing unread (realm @nick/craft, node
//! #1058).
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::Path;

use common::after_incomplete::{
    LENSES, branch, drive, incomplete, lenses, names, past_scout, whole,
};
use common::git;
use common::rounds::{at, commit, found, link_of, report};
use craft_review::composition::State;
use craft_review::gate::GateSetup;
use craft_review::gate::mutants::{BUDGET, MutantsSetup};
use craft_review::step::{self, Said, StartOptions};
use serde_json::{Value, json};

/// Asserts the round `asked` sends every lens over the whole branch, and says it does for `why`.
#[track_caller]
fn reads_whole(asked: &StartOptions, why: &str) {
    let s = past_scout(asked);
    let sent = names(&s);
    assert!(
        LENSES.iter().all(|l| sent.iter().any(|n| n == l)),
        "{why}: {sent:?}"
    );
    for (_, p) in lenses(&s) {
        whole(&p);
    }
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let line = said
        .lines()
        .find(|l| l.contains("every lens read the whole range again"));
    assert!(
        line.is_some_and(|l| l.contains(why)),
        "{why}: {line:?} {said}"
    );
}

type Ask = fn(&mut StartOptions);

fn plain(_: &mut StartOptions) {}

#[test]
fn a_round_asked_more_or_otherwise_reads_the_whole_range() {
    let asks: [(Ask, Ask, &str); 9] = [
        (|o| o.light = true, plain, "at light depth"),
        (plain, |o| o.strict = true, "without strict mode"),
        (plain, |o| o.all_lenses = true, "without every lens"),
        (
            plain,
            |o| o.lenses = vec![("rust:concurrency".into(), State::Off)],
            "another choice of lenses",
        ),
        (
            plain,
            |o| o.craft_version = Some("9.9.10".into()),
            "another version",
        ),
        (
            plain,
            |o| o.project.controllers = true,
            "other project properties",
        ),
        (
            plain,
            |o| {
                o.prior_decisions = Some(Ok(
                    json!([{"id": "D1", "title": "t", "reason": "r", "scope": "src"}]),
                ));
            },
            "a memory record",
        ),
        (plain, |o| o.full_every = 1, "fullEvery=1"),
        (plain, |o| o.full_every = 2, "fullEvery=2"),
    ];
    for (before, after, why) in asks {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), before);
        commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 2 }\n");
        let mut asked = at(repo.path(), runs.path(), "r2");
        after(&mut asked);
        reads_whole(&asked, why);
    }
}

/// What runs whole in every round — the gate, the extra lenses — is no reason to read again.
#[test]
fn what_runs_whole_asked_anew_does_not_send_the_finished_lenses_again() {
    let extra: Ask = |o| o.extra_lenses = Some("reviewer".into());
    let gated: Ask = |o| {
        o.gate = Some(GateSetup {
            path: Some("/nowhere".into()),
            ..GateSetup::default()
        });
    };
    let mutated: Ask = |o| {
        o.mutants = Some(MutantsSetup {
            exe: "/nowhere/craft".into(),
            budget: BUDGET,
            off: false,
            cargo: "/nowhere/cargo".into(),
            nix: "/nowhere/nix".into(),
            note: String::new(),
            scratch: None,
        });
    };
    for (before, after) in [(plain as Ask, extra), (plain, gated), (gated, mutated)] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), before);
        let mut asked = at(repo.path(), runs.path(), "r2");
        before(&mut asked);
        after(&mut asked);
        assert_eq!(names(&past_scout(&asked)), ["errors"]);
    }
}

#[test]
fn a_tree_the_lenses_read_uncommitted_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    std::fs::write(repo.path().join("src/other.rs"), "pub fn g() -> u8 { 9 }\n").unwrap();
    incomplete(repo.path(), runs.path(), plain);
    git(repo.path(), &["checkout", "-q", "--", "."]);
    reads_whole(
        &at(repo.path(), runs.path(), "r2"),
        "read uncommitted changes",
    );
}

/// The tree is not the one the round started on once it ends: a lens may have read either.
#[test]
fn a_tree_that_moved_under_the_round_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let asked = at(repo.path(), runs.path(), "r1");
    let s = step::start(&asked).unwrap();
    std::fs::write(repo.path().join("src/other.rs"), "pub fn g() -> u8 { 9 }\n").unwrap();
    drive(&asked.run_dir, s, &["lens-rust-errors"], &[]);
    git(repo.path(), &["checkout", "-q", "--", "."]);
    reads_whole(
        &at(repo.path(), runs.path(), "r2"),
        "its tree moved while it ran",
    );
}

/// One that comes while the round runs is there for some of its lenses alone.
#[test]
fn other_untracked_files_are_read_beside_whole() {
    for during in [false, true] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        let come = || std::fs::write(repo.path().join("notes.txt"), "n\n").unwrap();
        let asked = at(repo.path(), runs.path(), "r1");
        let s = step::start(&asked).unwrap();
        if during {
            come();
        }
        drive(&asked.run_dir, s, &["lens-rust-errors"], &[]);
        if !during {
            come();
        }
        reads_whole(&at(repo.path(), runs.path(), "r2"), "the untracked files");
    }
}

/// A round stopped, resumed and then INCOMPLETE says so of its lenses' reads: another host may have
/// made some.
#[test]
fn a_resumed_incomplete_round_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let asked = at(repo.path(), runs.path(), "r1");
    past_scout(&asked);
    let limit = Said {
        limit: Some("You've hit your limit"),
        ..Said::default()
    };
    step::submit_with(&asked.run_dir, None, &limit).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let s = step::submit_with(&asked.run_dir, None, &resume).unwrap();
    let done = drive(&asked.run_dir, s, &["lens-rust-errors"], &[]);
    assert_eq!(done["verdict"], json!("INCOMPLETE"), "{done}");
    reads_whole(&at(repo.path(), runs.path(), "r2"), "stopped and resumed");
}

/// A `fresh` delta from the incomplete round's head joins its chain and reads everything again.
#[test]
fn a_fresh_delta_reads_the_whole_range() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let r1 = incomplete(repo.path(), runs.path(), plain);
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 2 }\n");
    let asked = StartOptions {
        fresh: true,
        delta: true,
        base: Some(r1["head"].as_str().unwrap().to_owned()),
        ..at(repo.path(), runs.path(), "r2")
    };
    reads_whole(&asked, "`fresh` was asked");
}

/// Rewrites the round link in `run` as `edit` leaves it.
fn edit_link(run: &Path, edit: impl Fn(&mut serde_json::Map<String, Value>)) {
    let mut link = link_of(run);
    edit(link.as_object_mut().unwrap());
    std::fs::write(run.join("round.json"), link.to_string()).unwrap();
}

/// A link written before the lenses' reads were kept, as a stopped run's, says nothing of them.
#[test]
fn a_link_without_lens_reads_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), plain);
    edit_link(&runs.path().join("r1"), |l| {
        assert!(
            l.remove("lensReads").is_some(),
            "the link says what each lens read"
        );
    });
    reads_whole(
        &at(repo.path(), runs.path(), "r2"),
        "does not say what each lens read",
    );
}

/// Beside the lost lens, one whose read is not known to reach this range or this history, or to hold
/// every file of its part, reads whole too; each names its own reason.
#[test]
fn a_read_that_does_not_fit_this_range_is_read_whole() {
    let cases: [(&str, Value, &str); 3] = [
        (
            "from",
            json!("HEAD"),
            "not read from as far back as this round's range",
        ),
        (
            "through",
            json!("0123456789012345678901234567890123456789"),
            "not on HEAD's history",
        ),
        (
            "files",
            json!(["src/lib.rs"]),
            "`src/other.rs` was in the range but not in what it read",
        ),
    ];
    for (field, value, why) in cases {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        incomplete(repo.path(), runs.path(), plain);
        edit_link(&runs.path().join("r1"), |l| {
            for r in l["lensReads"]["reads"].as_array_mut().unwrap() {
                if r["lens"] == json!("tests") {
                    r[field] = value.clone();
                }
            }
        });
        let asked = at(repo.path(), runs.path(), "r2");
        let s = past_scout(&asked);
        assert_eq!(names(&s), ["errors", "tests"], "{why}");
        for (_, p) in lenses(&s) {
            whole(&p);
        }
        let said = report(&drive(&asked.run_dir, s, &[], &[]));
        assert!(
            said.lines()
                .any(|l| l.contains(why) && l.ends_with(": tests.")),
            "{why}: {said}"
        );
    }
}

/// The scout of these rounds names `AGENTS.md` as the repository's rules.
#[test]
fn changed_repository_rules_are_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    std::fs::write(repo.path().join("AGENTS.md"), "one\n").unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-qm", "docs: rules"]);
    incomplete(repo.path(), runs.path(), plain);
    commit(repo.path(), "AGENTS.md", "two\n");
    let asked = at(repo.path(), runs.path(), "r2");
    let s = past_scout(&asked);
    for (_, p) in lenses(&s) {
        whole(&p);
    }
    assert_eq!(names(&s), LENSES);
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let why = "Read the whole range (rust), as it was not judged by the repository's rules `AGENTS.md` as they stand: correctness, intent, tests.";
    assert!(said.contains(why), "{said}");
}

/// The files changed since are looked up once the scout has answered, long after the head was taken.
#[test]
fn a_tree_that_moved_before_the_plans_were_in_is_read_whole() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    incomplete(repo.path(), runs.path(), plain);
    let asked = at(repo.path(), runs.path(), "r2");
    let s = step::start(&asked).unwrap();
    commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 2 }\n");
    let s = scouted(&asked, &s, &["errors"]);
    assert_eq!(names(&s), LENSES, "{s}");
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let why = "every lens read the whole range again: the tree moved after this run started";
    assert!(said.contains(why), "{said}");
}

/// From below the top git reads a literal path from there, and finds nothing; the profile's globs
/// find only what is below it.
#[test]
fn a_round_run_from_below_the_top_neither_leans_nor_is_leaned_on() {
    for (first, second) in [("", "src"), ("src", "")] {
        let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
        let below = |sub: &str| repo.path().join(sub);
        let r1 = incomplete(&below(first), runs.path(), plain);
        commit(repo.path(), "src/other.rs", "pub fn g() -> u8 { 2 }\n");
        let shown = |from: &str| {
            let mut diff = std::process::Command::new("git");
            diff.arg("-C").arg(below(from));
            let range = ["diff", "--merge-base", r1["head"].as_str().unwrap(), "--"];
            let out = diff.args(range).arg(":(literal)src/other.rs").output();
            !out.unwrap().stdout.is_empty()
        };
        assert_eq!((shown(""), shown("src")), (true, false));
        reads_whole(
            &at(&below(second), runs.path(), "r2"),
            "below the repository's top",
        );
    }
}

/// The security lens and the profile's safety lens read the whole change in every round.
#[test]
fn the_security_floor_is_never_narrowed() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let floor = ["errors", "security", "safety"];
    let r1 = at(repo.path(), runs.path(), "r1");
    let s = scouted(&r1, &step::start(&r1).unwrap(), &floor);
    drive(&r1.run_dir, s, &["lens-rust-errors"], &[]);
    let asked = at(repo.path(), runs.path(), "r2");
    let s = scouted(&asked, &step::start(&asked).unwrap(), &floor);
    let mut sent = names(&s);
    sent.sort();
    assert_eq!(sent, ["errors", "safety", "security"], "{s}");
    for (_, p) in lenses(&s) {
        whole(&p);
    }
    let said = report(&drive(&asked.run_dir, s, &[], &[]));
    let line = said
        .lines()
        .find(|l| l.contains("as a security lens is never narrowed: "));
    assert!(
        line.is_some_and(|l| l.contains("security") && l.contains("safety")),
        "{said}"
    );
}

/// The step of `asked` after its first, `s`, whose scout names `lenses`.
fn scouted(asked: &StartOptions, s: &Value, lenses: &[&str]) -> Value {
    let answers = common::ids(s)
        .into_iter()
        .map(|id| (id, common::scout("small", lenses)))
        .collect();
    common::submit(&asked.run_dir, Value::Object(answers))
}

/// A finding refuted on a panel that lost a vote is in no ledger: only its lens finds it again.
#[test]
fn a_thinned_refutation_sends_every_lens_again() {
    let (repo, runs) = (branch(), tempfile::tempdir().unwrap());
    let asked = at(repo.path(), runs.path(), "r1");
    let high = [found("High", "RS-X", "X: f returns 1")];
    let done = thinned(&asked, &high);
    assert!(
        done["verdict"].as_str().unwrap().contains("INCOMPLETE"),
        "{done}"
    );
    reads_whole(
        &at(repo.path(), runs.path(), "r2"),
        "refuted a finding on a panel",
    );
}

/// Runs `asked`, its verifiers refuting but one whose every answer is off its schema.
fn thinned(asked: &StartOptions, first: &[Value]) -> Value {
    let mut s = past_scout(asked);
    while s["done"] == json!(false) {
        let mut answers = serde_json::Map::new();
        for id in common::ids(&s) {
            let a = if let Some(rest) = id.strip_prefix("lens-rust-") {
                let mine = rest == "correctness-r1";
                common::lens(
                    rest.split('-').next().unwrap(),
                    if mine { first } else { &[] },
                )
            } else if id.ends_with("-v0") {
                json!({"refuted": "perhaps"})
            } else {
                common::verdict(true)
            };
            answers.insert(id, a);
        }
        s = common::submit(&asked.run_dir, Value::Object(answers));
    }
    s
}
