use craft_review::filing::WriteError;
use serde_json::json;

use super::{Filed, answered, filed, keep};

fn base() -> Filed {
    Filed {
        pass: 2,
        ..Filed::default()
    }
}

#[test]
fn the_writers_answer_is_kept_filed_with_what_did_not_land_beside_it() {
    let ok = answered(
        &base(),
        Ok(json!({"ok": true, "reason": "", "file": "/s/r.json"})),
    );
    assert_eq!(
        (ok.pass, ok.record.as_str(), ok.file.as_str()),
        (2, "filed", "/s/r.json")
    );
    assert!(ok.lost.is_empty());
    let partly = answered(
        &base(),
        Ok(json!({"ok": true, "reason": "no index", "file": "/s/r.json"})),
    );
    assert_eq!(partly.record, "filed");
    assert_eq!(
        partly.lost,
        ["the run directory (the record itself landed) — no index"]
    );
}

#[test]
fn a_refusal_or_a_broken_writer_is_a_failed_filing_saying_why() {
    let refused = answered(
        &base(),
        Ok(json!({"ok": false, "reason": "full", "file": "/s/r.json"})),
    );
    assert_eq!(
        (refused.record.as_str(), refused.file.as_str()),
        ("failed", "/s/r.json")
    );
    assert_eq!(refused.lost, ["the run record — full"]);
    let no = answered(&base(), Ok(json!({"ok": false})));
    assert_eq!(no.record, "failed");
    assert_eq!(no.lost, ["the run record — the writer gave no reason"]);
    let broken = answered(&base(), Err(WriteError::Broken("gone".into())));
    assert_eq!(broken.record, "failed");
    assert!(broken.lost[0].contains("gone"), "{broken:?}");
}

#[test]
fn a_pass_is_filed_only_by_a_filing_of_its_own_that_landed() {
    let d = tempfile::tempdir().unwrap();
    assert!(!filed(d.path(), 2));
    keep(
        d.path(),
        &Filed {
            record: "filed".into(),
            ..base()
        },
    )
    .unwrap();
    assert!(filed(d.path(), 2) && !filed(d.path(), 3));
    keep(
        d.path(),
        &Filed {
            record: "attempted".into(),
            ..base()
        },
    )
    .unwrap();
    assert!(!filed(d.path(), 2));
}

#[test]
fn a_filing_is_kept_by_replacing_the_file_whole_never_by_writing_into_it() {
    let d = tempfile::tempdir().unwrap();
    keep(d.path(), &base()).unwrap();
    let before = d.path().join("before.json");
    std::fs::hard_link(super::filing_path(d.path()), &before).unwrap();
    let old = std::fs::read_to_string(&before).unwrap();
    keep(
        d.path(),
        &Filed {
            record: "filed".into(),
            ..base()
        },
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(&before).unwrap(),
        old,
        "the old file untouched"
    );
    assert!(filed(d.path(), 2), "the new one in its place");
}

mod landed;

/// Keeps each request it is asked, and answers it landed.
struct Asked(std::cell::RefCell<Vec<serde_json::Value>>);

impl craft_review::filing::Writer for Asked {
    fn write(
        &self,
        call: &craft_review::filing::Call<'_>,
    ) -> Result<serde_json::Value, WriteError> {
        self.0.borrow_mut().push(call.request.clone());
        Ok(json!({"ok": true, "reason": "", "file": "/s/r.json"}))
    }
}

/// A run reached through a link and `..` files the directory the system reaches, never the one a
/// lexical fold of `..` would (realm @nick/craft, node #984).
#[cfg(unix)]
#[test]
fn a_run_reached_through_a_link_and_dot_dot_files_where_it_leads() {
    let d = tempfile::tempdir().unwrap();
    let (via, real, _, _) = crate::linked_run::lay(d.path()).unwrap();
    let mut s = crate::report::tests::state(&[]);
    s.args.record = Some(crate::state::Recording::default());
    let w = Asked(std::cell::RefCell::new(Vec::new()));
    super::file(&via, &s, &json!({"name": "audit"}), &w).unwrap();
    assert_eq!(
        w.0.borrow()[0]["record"]["cliRun"],
        json!(real.display().to_string())
    );
}
