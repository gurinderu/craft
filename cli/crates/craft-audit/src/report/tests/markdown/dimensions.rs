//! A dimension NOT RUN caps an Approve at Warning; the report never says it holds a Block there.

use super::super::{settled, state};
use crate::dimensions::{Said, Status};
use crate::report::markdown;

#[test]
fn a_block_beside_a_dimension_not_run_is_not_said_to_be_held_at_warning() {
    let s = state(&["a.rs"]);
    let sum = crate::report::Summary {
        verdict: "Block".into(),
        unread: Vec::new(),
        jobs: 1,
        answered: 1,
        settled: vec![settled("High", "confirmed")],
        unjudged: Vec::new(),
        left: Vec::new(),
        gate: crate::report::GateSaid::default(),
        dimensions: vec![Said {
            name: "test-health".into(),
            status: Status::Unavailable {
                why: "it said it could not run: no test runner".into(),
            },
        }],
        gone: crate::report::gone::Gone::default(),
    };
    let md = markdown(std::path::Path::new("/r"), &s, &sum, &[], false);
    assert!(md.contains("\n**Block**\n"), "{md}");
    assert!(!md.contains("holds the verdict at Warning"), "{md}");
    assert!(
        md.contains(
            "A dimension NOT RUN keeps this audit from approving: an Approve is held at Warning."
        ),
        "{md}"
    );
}
