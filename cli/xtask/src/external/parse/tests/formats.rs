//! fluence-review's severity words count only with their `:` delimiter (issue #592).

use super::{Knobs, fluence, parsed};
use crate::external::fixtures::pr;

#[test]
fn prose_opening_with_pre_existing_is_kept_and_a_pre_existing_finding_set_aside() {
    let comments = [
        fluence(
            1,
            "Pre-existing callers keep the old guard, so the race stays",
        ),
        fluence(2, "Pre-existing: the base has it too"),
        fluence(3, "Important note on the fence, should-fix"),
        fluence(4, "Nit: a name is vague"),
    ];
    let got = parsed(
        &pr(&[]),
        &comments,
        &["pr-author"],
        false,
        Knobs {
            fluence: true,
            marked: true,
            aside: true,
            ex: None,
        },
    );
    let read: Vec<(&str, Option<&str>)> = got
        .findings
        .iter()
        .map(|f| (f.id.as_str(), f.sev.as_deref()))
        .collect();
    assert_eq!(
        read,
        [
            ("r1", None),
            ("r3", Some("should-fix")),
            ("r4", Some("nit"))
        ]
    );
    assert_eq!(got.pre_existing, 1);
}
