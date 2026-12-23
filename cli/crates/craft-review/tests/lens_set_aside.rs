//! A lens handed a record with `Links:` to a merged pull request sets the finding it answers aside
//! on a ground it checked, its intent checked against the record's history (realm @nick/craft,
//! node #874): a flag that ships off until a release that has not come yet. Without `Links:` the
//! same intent sets nothing aside and asks the owner.

mod common;

use common::flag::run::{run, run_in};
use common::flag::{CLAIM, merged_flag};
use serde_json::json;

#[test]
fn a_merged_flag_still_off_in_no_tag_is_set_aside_on_its_checked_ground() {
    let (done, asked, prompt) = run(true);
    assert!(
        prompt.contains(
            "History: PR #5 merged 2026-05-02, in no tag; scope unchanged since the merge"
        ),
        "{prompt}"
    );
    assert!(
        !asked.verifiers.contains("the flag is never turned on"),
        "{}",
        asked.verifiers
    );
    let row = done["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "the flag is never turned on")
        .unwrap();
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("rejected"), &json!("skipped"))
    );
    assert!(
        row["verifySkipped"]
            .as_str()
            .unwrap()
            .starts_with("set aside by the errors lens on record "),
        "{row}"
    );
    let section = "## Set aside by a lens on a checked ground (not in the verdict)\n- Medium · `src/lib.rs:1` · the flag is never turned on · record ";
    assert!(asked.report.contains(section), "{}", asked.report);
    assert!(
        asked.report.contains(&format!(
            "· intent: {CLAIM} — checked against: History: PR #5 merged"
        )),
        "{}",
        asked.report
    );
    assert!(
        !asked.report.contains("## Questions for the owner"),
        "{}",
        asked.report
    );
}

#[test]
fn without_links_the_same_intent_goes_to_verification_and_asks_the_owner() {
    let (_, asked, prompt) = run(false);
    assert!(
        prompt.contains("History: unknown — the record has no `Links:`"),
        "{prompt}"
    );
    assert!(
        asked.verifiers.contains("the flag is never turned on"),
        "{}",
        asked.verifiers
    );
    assert!(
        asked.report.contains("## Questions for the owner\n- record ") && asked.report.contains("rests on an intent the history cannot show — owner: confirm, or re-record with `Links:`"),
        "{}",
        asked.report
    );
}

#[test]
fn the_next_round_of_the_branch_carries_the_set_aside_row() {
    let (repo, base) = merged_flag();
    let out = tempfile::tempdir().unwrap();
    let (one, _, _) = run_in(repo.path(), &base, &out.path().join("r1"), true, true);
    assert_eq!(one["ledger"][0]["tier"], json!("skipped"), "{one}");
    // A commit beside the flag: a round with nothing changed since round 1 would judge nothing
    // again (realm @nick/craft, node #1054).
    std::fs::write(repo.path().join("src/other.rs"), "pub fn g() {}\n").unwrap();
    common::git(repo.path(), &["add", "."]);
    common::git(repo.path(), &["commit", "-qm", "feat: g"]);
    let (two, asked, _) = run_in(repo.path(), &base, &out.path().join("r2"), true, false);
    let row = two["ledger"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["title"] == "the flag is never turned on")
        .unwrap_or_else(|| panic!("{}", asked.report));
    // Carried as the memory carries any dismissal its carry-check finds unchanged: a tombstone
    // keeping why no verifier was spent, so the finding is not raised again.
    assert_eq!(
        (&row["disposition"], &row["tier"]),
        (&json!("closed"), &json!("skipped")),
        "{row}"
    );
    assert!(
        row["verifySkipped"]
            .as_str()
            .unwrap()
            .starts_with("set aside by the errors lens"),
        "{row}"
    );
    assert!(
        asked.ids.iter().any(|id| id.starts_with("carry-")),
        "{:?}",
        asked.ids
    );
    assert!(
        !asked.verifiers.contains("the flag is never turned on"),
        "{}",
        asked.verifiers
    );
}
