//! The report the session reads is plain whatever part carried an escape: its writer is the
//! backstop of every section (realm @nick/craft, node #858).
use super::{Fake, args, clean, next, open, scratch};
use crate::step::{Said, report_path};

/// A store's refusal leads the report, a part no field-level cleaning reaches: the report the
/// pass writes holds no escape of it.
#[test]
fn what_the_store_said_reaches_the_report_plain() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    *w.refuse.borrow_mut() = true;
    *w.refusal.borrow_mut() =
        Some("\u{1b}]52;c;cHduZWQ=\u{7}the store \u{1b}[31mis full\u{1b}[0m\u{1b}[2J".into());
    let step = open(&s, args(None), &w);
    clean(&s.run, &step);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["filing"]["record"], "failed", "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(
        report.contains("> **Not filed**: the run record — the store is full"),
        "{report}"
    );
    assert!(
        !report.contains('\u{1b}') && !report.contains('\u{7}'),
        "{report:?}"
    );
}
