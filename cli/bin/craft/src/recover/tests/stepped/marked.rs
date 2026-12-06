//! A triage's or an audit's recovery marks its stop before it files it, so no recovery that dies
//! between the two leaves a filed stop unmarked; and the mark leaves the state's bytes as an older
//! binary wrote them, so its stop is filed once however it was filed before.

use std::cell::RefCell;
use std::path::Path;

use craft_review::filing::{Call, WriteError, Writer};
use serde_json::{Value, json};

use super::super::super::stepped_run::{Steps, audit_refile, ended, triage_refile};
use super::args;
use crate::unfinished::Kind;
use crate::unfinished::tests::{kinds, rows, store_of, triage};

/// A writer saying, for each write it passes on to `inner`, whether `run`'s state was marked then.
struct Seen<'a> {
    run: &'a Path,
    inner: &'a dyn Writer,
    marked: RefCell<Vec<bool>>,
}

impl Writer for Seen<'_> {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        self.marked
            .borrow_mut()
            .push(craft_step::recovered::marked(self.run));
        self.inner.write(call)
    }
}

fn audit_again(run: &Path) -> anyhow::Result<Value> {
    audit_refile(run, None)
}

pub(super) fn steps(kind: Kind) -> Steps<'static> {
    let audit = kind == Kind::Audit;
    Steps {
        kind,
        status: if audit {
            &crate::audit::status
        } else {
            &crate::triage::status
        },
        refiles: if audit {
            crate::run::audit::refiles
        } else {
            crate::run::unfiled
        },
        refile: if audit { &audit_again } else { &triage_refile },
        hold: &|run| Ok(craft_step::claude::lock::hold(run)?),
    }
}

/// A run of `kind` in `dir`, saved in the shape an older binary left: a member this one writes,
/// with its default, missing, all else as this one writes it.
fn older(kind: Kind, dir: &Path, repo: &Path) {
    let member = if kind == Kind::Audit {
        kinds::audit(dir, repo, craft_audit::state::Phase::Lens);
        ",\n    \"noRecall\": false\n"
    } else {
        triage(dir, repo, craft_triage::run::Phase::Validate, true);
        ",\n  \"seen\": {\n    \"checked\": [],\n    \"unchanged\": [],\n    \"missing\": []\n  }\n"
    };
    let state = dir.join("state.json");
    let text = std::fs::read_to_string(&state).unwrap();
    assert!(text.contains(member), "{member:?} is written today: {text}");
    std::fs::write(&state, text.replacen(member, "\n", 1)).unwrap();
    let left: Value = serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
    assert!(left.is_object(), "{left}");
}

#[test]
fn the_stop_is_marked_before_its_record_is_filed() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        older(kind, dir.path(), repo.path());
        let inner = store_of(store.path());
        let w = Seen {
            run: dir.path(),
            inner: &inner,
            marked: RefCell::new(Vec::new()),
        };
        let got = ended(&args(dir.path(), false, None), &steps(kind), &w, None).unwrap();
        assert_eq!(got["filed"]["filed"], json!(true), "{kind:?}: {got}");
        let seen = w.marked.into_inner();
        assert!(
            !seen.is_empty() && seen.iter().all(|m| *m),
            "{kind:?}: {seen:?}"
        );
    }
}

#[test]
fn a_stop_an_older_binary_saved_is_filed_once_however_often_it_is_filed() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        older(kind, dir.path(), repo.path());
        let before = std::fs::read(dir.path().join("state.json")).unwrap();
        let w = store_of(store.path());
        // `craft <kind> unfinished` filed it first, before any mark.
        let lines = ["the step was lost".to_owned()];
        let first = crate::unfinished::run::filed(kind, dir.path(), &lines, None, &w).unwrap();
        assert_eq!(first["filed"], json!(true), "{kind:?}: {first}");
        let a = args(dir.path(), false, Some("weekly"));
        for _ in 0..2 {
            let got = ended(&a, &steps(kind), &w, None).unwrap();
            assert_eq!(got["ending"], json!("stopped"), "{kind:?}: {got}");
        }
        assert_eq!(
            rows(store.path()).len(),
            1,
            "{kind:?}: one record of one stop"
        );
        let after = std::fs::read(dir.path().join("state.json")).unwrap();
        assert!(
            craft_step::recovered::unmarked(&after) == before.as_slice(),
            "{kind:?}: the mark alone was added"
        );
    }
}
