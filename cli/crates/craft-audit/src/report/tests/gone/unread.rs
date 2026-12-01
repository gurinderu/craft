//! The record counts as unread what the report's Files line does: the files a resume can read and
//! those only a lens this craft no longer ships was to read; `unread.txt` holds only the first.

use serde_json::{Value, json};

use super::super::{answered, state, summary};
use super::retired;
use crate::plan::{Job, jobs};
use crate::scout::profiles;

/// The report's "N of M read" as not read, the record's unread count and its `notRun` line, and
/// the summary's resumable list, for `s`.
fn counts(s: &crate::state::AuditState) -> (usize, Value, String, Vec<String>) {
    let sum = summary(s, &profiles().unwrap());
    let md = crate::report::markdown(std::path::Path::new("/r"), s, &sum, &[], false);
    let audited = s.scout.audited();
    let read = (0..=audited)
        .find(|n| md.contains(&format!("- Files: {n} of {audited} read")))
        .unwrap_or_else(|| panic!("{md}"));
    let record = crate::record::run_record(s, &sum);
    (
        audited - read,
        record["audit"]["unread"].clone(),
        record["notRun"].to_string(),
        sum.unread,
    )
}

#[test]
fn a_whole_profile_gone_counts_its_files_unread_in_the_record() {
    let (not_read, unread, not_run, list) = counts(&retired());
    assert_eq!(not_read, 1);
    assert_eq!(unread, json!(not_read));
    assert!(not_run.contains("\"audit:unread-files:1\""), "{not_run}");
    assert!(list.is_empty(), "{list:?}");
}

#[test]
fn a_gone_profile_cut_mid_way_counts_its_unhanded_batch_unread_in_the_record() {
    let mut s = state(&["a.rs", "c.rs", "b.py"]);
    let rust = s.scout.parts.iter_mut().find(|p| p.profile == "rust");
    let rust = rust.unwrap();
    assert_eq!(rust.batches.len(), 2, "{rust:?}");
    "retired".clone_into(&mut rust.profile);
    let all = jobs(&s.scout, &profiles().unwrap());
    s.tasks = all.iter().map(|j| answered(j, &json!([]))).collect();
    let first = Job {
        profile: "retired".into(),
        lens: "errors".into(),
        batch: 0,
    };
    s.tasks.push(answered(&first, &json!([])));
    let (not_read, unread, not_run, list) = counts(&s);
    assert_eq!(not_read, 1);
    assert_eq!(unread, json!(not_read));
    assert!(not_run.contains("\"audit:unread-files:1\""), "{not_run}");
    assert!(list.is_empty(), "{list:?}");
}

#[test]
fn files_a_resume_reads_and_files_of_a_gone_profile_are_counted_once_together() {
    let mut s = retired();
    s.tasks.retain(
        |t| !matches!(&t.kind, crate::kind::AuditKind::Lens { lens, .. } if lens == "errors"),
    );
    let (not_read, unread, not_run, list) = counts(&s);
    assert_eq!(not_read, 2);
    assert_eq!(unread, json!(not_read));
    assert!(not_run.contains("\"audit:unread-files:2\""), "{not_run}");
    assert_eq!(list, ["b.py"]);
}
