//! A part of a profile this craft does not ship, which no lens was handed: NOT RUN, its files not
//! read, an Approve held at Warning — never "nothing to audit" — and named in the record.

use serde_json::json;

use super::{answered, state, summary};
use crate::plan::jobs;
use crate::scout::profiles;

mod unread;

/// A run over `a.rs` and `b.py` whose Rust part a craft that shipped `retired` routed there,
/// every job this craft plans answered clean.
fn retired() -> crate::state::AuditState {
    let mut s = state(&["a.rs", "b.py"]);
    let rust = s.scout.parts.iter_mut().find(|p| p.profile == "rust");
    "retired".clone_into(&mut rust.unwrap().profile);
    let all = jobs(&s.scout, &profiles().unwrap());
    s.tasks = all.iter().map(|j| answered(j, &json!([]))).collect();
    s
}

#[test]
fn a_profile_none_of_whose_lenses_was_handed_is_not_run_and_holds_an_approve() {
    let s = retired();
    let sum = summary(&s, &profiles().unwrap());
    let gone = &sum.gone.lenses;
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert_eq!(gone[0].profile, "retired");
    assert_eq!(gone[0].why, "this craft has no profile `retired`");
    assert!(gone[0].lenses.is_empty());
    assert_eq!(gone[0].files, ["a.rs"]);
    // Every lens of it is named NOT RUN already: nothing is left to list.
    assert!(sum.gone.unlisted.is_empty(), "{:?}", sum.gone);
    assert!(sum.unread.is_empty(), "{:?}", sum.unread);
    assert_eq!(sum.not_read(), 1);
    assert_eq!(sum.verdict, "Warning");
    let md = crate::report::markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(md.contains("- Files: 1 of 2 read"), "{md}");
    let line = "- Lenses of retired NOT RUN (this craft has no profile `retired`, so no resume \
                runs them): every lens; 1 file(s) left unread by them.";
    assert!(md.contains(line), "{md}");
    let record = crate::record::run_record(&s, &sum);
    let not_run = record["notRun"].to_string();
    assert!(
        not_run.contains("\"audit:profile-gone:retired\""),
        "{not_run}"
    );
}

/// A part of a profile this craft does not ship, some of whose lenses ran: this craft cannot list
/// that profile's lenses, so whether the rest ever ran is unknown — an old craft's budget may have
/// cut them — and an Approve is held at Warning, though no resume can read its files.
#[test]
fn a_profile_this_craft_does_not_ship_whose_handed_lenses_answered_is_held_at_warning() {
    let mut s = retired();
    let job = crate::plan::Job {
        profile: "retired".into(),
        lens: "errors".into(),
        batch: 0,
    };
    // Answered again in a later pass: one lens that ran.
    s.tasks.push(answered(&job, &json!([])));
    s.tasks.push(answered(&job, &json!([])));
    s.scout.parts.retain(|p| p.profile == "retired");
    let sum = summary(&s, &profiles().unwrap());
    assert!(sum.gone.lenses.is_empty(), "{:?}", sum.gone);
    let unlisted = crate::report::gone::Unlisted {
        profile: "retired".into(),
        why: "this craft has no profile `retired`".into(),
        ran: vec!["errors".into()],
        files: vec!["a.rs".into()],
    };
    assert_eq!(sum.gone.unlisted, [unlisted]);
    assert!(sum.unread.is_empty(), "{:?}", sum.unread);
    assert_eq!(sum.jobs, 0);
    assert_eq!(sum.verdict, "Warning");
    let md = crate::report::markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    let line = "- Lenses of retired cannot be listed by this craft (this craft has no profile \
                `retired`), so no resume runs any it planned: ran errors; 1 file(s) of it. An \
                Approve is held at Warning.";
    assert!(md.contains(line), "{md}");
    let record = crate::record::run_record(&s, &sum);
    let not_run = record["notRun"].to_string();
    assert!(
        not_run.contains("\"audit:profile-unlisted:retired\""),
        "{not_run}"
    );
}

#[test]
fn an_unverifiable_finding_its_harm_capped_to_low_is_listed_not_held_apart() {
    let sum = crate::report::Summary {
        verdict: String::new(),
        unread: Vec::new(),
        jobs: 1,
        answered: 1,
        settled: vec![super::settled("Low", "unverified")],
        unjudged: Vec::new(),
        left: Vec::new(),
        gate: crate::report::GateSaid::default(),
        dimensions: Vec::new(),
        gone: crate::report::gone::Gone {
            unverifiable: vec![0],
            ..crate::report::gone::Gone::default()
        },
    };
    assert!(sum.held().is_empty());
    assert_eq!(sum.listed().len(), 1);
}

#[test]
fn each_reason_a_lens_cannot_run_is_its_own_line() {
    let mut s = retired();
    for lens in ["one", "two"] {
        let job = crate::plan::Job {
            profile: "general".into(),
            lens: lens.into(),
            batch: 0,
        };
        let mut t = answered(&job, &json!([]));
        t.state = craft_step::TaskState::Failed;
        s.tasks.push(t);
    }
    let sum = summary(&s, &profiles().unwrap());
    let general: Vec<_> = sum
        .gone
        .lenses
        .iter()
        .filter(|g| g.profile == "general")
        .map(|g| (g.why.as_str(), g.lenses.clone()))
        .collect();
    assert_eq!(
        general,
        [
            (
                "this craft's profile `general` has no lens `one`",
                vec!["one".to_owned()]
            ),
            (
                "this craft's profile `general` has no lens `two`",
                vec!["two".to_owned()]
            ),
        ]
    );
}

#[test]
fn only_an_answered_lens_makes_a_run_with_no_job_one_that_read_something() {
    let mut s = state(&[]);
    let mut dimension = answered(
        &crate::plan::Job {
            profile: "general".into(),
            lens: "l".into(),
            batch: 0,
        },
        &json!([]),
    );
    dimension.kind = crate::kind::AuditKind::Dimension {
        name: "architecture".into(),
    };
    s.tasks.push(dimension);
    let sum = summary(&s, &profiles().unwrap());
    assert_eq!(sum.verdict, super::NOTHING);
}
