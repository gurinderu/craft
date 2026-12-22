//! A round nothing changed before inherits the last verdict only when the branch's rounds read as
//! closely as it asks: a full review is not answered by a light one, a gated one by one without a
//! gate (realm @nick/craft, node #1054).

mod common;

use std::path::{Path, PathBuf};

use common::git;
use common::rounds::{at, clean_round, commit, drive, ended_at_once, read_again, repo};
use craft_review::composition::State;
use craft_review::gate::GateSetup;
use craft_review::gate::mutants::{BUDGET, MutantsSetup};
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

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

/// A gate whose tools are not installed: it runs, and stays unknown.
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

fn given_unread(o: &mut StartOptions) {
    o.prior_decisions = Some(Err("not JSON".into()));
}

/// Each ask a finished round did not meet reads the whole diff again and names what was missing;
/// that round finished, the same ask is met.
#[test]
fn a_run_asking_more_than_the_last_round_did_reads_it_all_once() {
    let cases: [(&str, Ask, Ask, &str); 13] = [
        ("full", light, plain, "light depth"),
        ("strict", plain, strict, "without strict mode"),
        ("all", plain, all_lenses, "without every lens"),
        ("unit", plain, unit, "outside unit mode"),
        ("extra", plain, extra, "without the extra lens `reviewer`"),
        ("optional", plain, optional, "without the optional lens"),
        ("composed", composed, plain, "another choice of lenses"),
        ("gate", plain, gated, "without the mechanical gate"),
        ("mutants", gated, mutated, "without the mutants"),
        ("record", plain, given, "`d-1`"),
        ("more", given, given_more, "`d-2`"),
        ("edited", given, given_edited, "`d-1`"),
        ("unread", plain, given_unread, "could not be read"),
    ];
    for (name, first, then, why) in cases {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        clean_round(&asking(repo.path(), runs.path(), "r1", first));
        let again = asking(repo.path(), runs.path(), "r2", then);
        let s = read_again(&again, why);
        if name == "unread" {
            continue;
        }
        drive(&again.run_dir, s, &[]);
        let met = step::start(&asking(repo.path(), runs.path(), "r3", then)).unwrap();
        ended_at_once(&met);
    }
}

/// What a run does not ask for never costs a reading.
#[test]
fn a_run_asking_less_than_the_last_round_did_keeps_its_verdict() {
    let more: [Ask; 7] = [plain, strict, all_lenses, extra, mutated, given, given_more];
    for first in more {
        let repo = repo();
        let runs = tempfile::tempdir().unwrap();
        let one = clean_round(&asking(repo.path(), runs.path(), "r1", first));
        for (name, then) in [("r2", plain as Ask), ("r3", light)] {
            let done = step::start(&asking(repo.path(), runs.path(), name, then)).unwrap();
            ended_at_once(&done);
            assert_eq!(done["verdict"], one["verdict"]);
        }
    }
}

/// A round over fix commits reads them alone, so the chain is no deeper than its shallowest round.
#[test]
fn a_fix_round_carries_the_weakest_depth_of_its_chain() {
    let cases: [(Ask, Ask, Ask, &str); 6] = [
        (light, plain, plain, "light depth"),
        (plain, light, plain, "light depth"),
        (plain, strict, strict, "without strict mode"),
        (plain, extra, extra, "without the extra lens"),
        (plain, gated, gated, "without the mechanical gate"),
        (plain, given, given, "`d-1`"),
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

/// Mutants of a crate that never started answered nothing of this commit; ones that answered for
/// the whole change meet any budget, as a change of no crate, which has none, does.
#[test]
fn only_mutants_that_answered_meet_a_run_asking_for_them() {
    let repo = repo();
    let runs = tempfile::tempdir().unwrap();
    let manifest = "[package]\nname = \"f\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    std::fs::write(repo.path().join("Cargo.toml"), manifest).unwrap();
    git(repo.path(), &["add", "."]);
    commit(repo.path(), "src/lib.rs", "pub fn f() -> u8 { 2 }\n");
    let asked = |name: &str| asking(repo.path(), runs.path(), name, mutated);
    clean_round(&asked("r1"));
    let link = runs.path().join("r1/round.json");
    let mut raw: Value = serde_json::from_str(&std::fs::read_to_string(&link).unwrap()).unwrap();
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
