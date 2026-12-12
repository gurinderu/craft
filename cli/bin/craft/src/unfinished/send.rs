//! A record sent to the run store's `record` write, and what the write did as the driver reads it:
//! `{filed, file?, lost, why?, pending?, already?}`, a write that did not land one line of `lost`, one held
//! back by the run's own record waiting in a conflicting intent naming that intent in `pending`.

use std::path::Path;

use craft_review::filing::{Call, WriteError, Writer};
use serde_json::{Value, json};

/// Why a run whose own record landed has no INCOMPLETE record filed beside it.
pub(crate) const FILED_ALREADY: &str =
    "the run's own record was filed already: no INCOMPLETE record goes beside it";

/// How a run whose own record waits in an intent retained over a conflict is said, before where.
pub(crate) const WAITS: &str = "the run's own record waits in a conflicting filing intent";

/// How the driver's own INCOMPLETE record waiting in an intent retained over a conflict is said.
pub(crate) const WAITS_INCOMPLETE: &str =
    "this run's INCOMPLETE record waits in a conflicting filing intent";

/// A record waiting in the intent `pending`: not filed, not lost, said by `why`.
fn waiting(pending: &str, why: &str) -> Value {
    let mut answer = said(false, pending, &[], why);
    if let Some(fields) = answer.as_object_mut() {
        fields.insert("pending".into(), json!(pending));
    }
    answer
}

/// What the filing did: `{filed, file?, lost, why?}`.
pub(crate) fn said(filed: bool, file: &str, lost: &[String], why: &str) -> Value {
    let mut o = serde_json::Map::new();
    o.insert("filed".into(), json!(filed));
    if !file.is_empty() {
        o.insert("file".into(), json!(file));
    }
    o.insert("lost".into(), json!(lost));
    if !why.is_empty() {
        o.insert("why".into(), json!(why));
    }
    Value::Object(o)
}

/// Where a record goes: the run it is of (the repository for a run with none), the repository it
/// is keyed to, the plugin root and session it is stamped with, the identity it files under.
pub(crate) struct Sending<'a> {
    pub run: &'a Path,
    pub repo: &'a Path,
    pub root: &'a str,
    pub session: &'a str,
    pub identity: &'a str,
    /// The identity of the run's own record: when the store holds it, under its lock, nothing is
    /// filed (`craft_store::finalize::Asked::unless`); `""` none.
    pub unless: &'a str,
}

/// `rec` filed through `w` as `at` says, and what that did.
pub(crate) fn sent(at: &Sending<'_>, rec: &Value, w: &dyn Writer) -> Value {
    // An empty identity is none: the store files such a record as it comes.
    let request = json!({
        "repo": at.repo.display().to_string(),
        "session": at.session,
        "record": rec,
        "retry": false,
        "identity": at.identity,
        "unless": at.unless,
    });
    answered(w.write(&Call {
        run: at.run,
        root: at.root,
        command: "record",
        request: &request,
    }))
}

/// What the store's `{ ok, reason, file }` says, or why it gave none.
fn answered(got: Result<Value, WriteError>) -> Value {
    let a = match got {
        Ok(a) => a,
        Err(e) => return said(false, "", &[format!("the run record — {e}")], ""),
    };
    let text = |k: &str| {
        a.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let (reason, file, pending) = (text("reason"), text("file"), text("pending"));
    let held = a.get("held") == Some(&Value::Bool(true));
    if held && pending.is_empty() {
        return said(false, &file, &[], FILED_ALREADY);
    }
    if !pending.is_empty() {
        // Held back by the run's own record, or this INCOMPLETE one refused: either waits in an
        // intent retained over a conflict — neither filed nor lost.
        let why = if held {
            format!("{WAITS} at {pending}; no INCOMPLETE record goes beside it")
        } else {
            format!("{WAITS_INCOMPLETE} at {pending}")
        };
        return waiting(&pending, &format!("{why} — {}", text("conflict")));
    }
    if a.get("ok") != Some(&Value::Bool(true)) {
        let why = if reason.is_empty() {
            "the writer gave no reason".to_owned()
        } else {
            reason
        };
        return said(false, &file, &[format!("the run record — {why}")], "");
    }
    let lost = if reason.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "the run directory (the record itself landed) — {reason}"
        )]
    };
    let mut filed = said(true, &file, &lost, "");
    // A record found filed already under its identity, not filed now (craft-store's `already`).
    if let (Some(true), Some(o)) = (
        a.get("already").and_then(Value::as_bool),
        filed.as_object_mut(),
    ) {
        o.insert("already".into(), json!(true));
    }
    filed
}
