//! A record filed as its run built it — the one write of a run that keeps no checkpoints (a
//! triage, an audit's pass; realm @nick/craft, nodes #616, #588): the fields the writer owns stamped
//! over it, the identity the run names it by (`identity`, kept as its `filingId`), its index line
//! and its proof. A filing of an identity the index already names is answered `already filed`,
//! however late and whatever its record now holds (#684, #757); one with no identity, only an
//! identical `retry` within the proof's hour.

use crate::adapter::{Env, outcome, writing};
use crate::finalize::{Asked, Said, finalize};
use crate::js::{Js, Obj, Utf16Error};

/// The record `req.record` filed for the repository `req.repo`: `{ ok, reason, file }`.
#[must_use]
pub fn record(req: &Obj, env: &Env) -> Obj {
    filed(req, env).unwrap_or_else(|e| {
        Obj::new()
            .with("ok", Js::Bool(false))
            .with("reason", Js::str(e.to_string()))
    })
}

fn filed(req: &Obj, env: &Env) -> Result<Obj, Utf16Error> {
    req.try_text("repo")?;
    req.try_text("session")?;
    let identity = req.try_text("identity")?;
    let unless = req.try_text("unless")?;
    let Some(record) = req.get("record").and_then(Js::as_obj) else {
        return Ok(Obj::new()
            .with("ok", Js::Bool(false))
            .with("reason", Js::str("no record was sent"))
            .with("file", Js::str("")));
    };
    let mut record = record.clone();
    if !identity.is_empty() {
        record.set(crate::identity::FIELD, Js::str(identity));
    }
    let w = writing(req, env, None)?;
    let asked = Asked {
        retry: req.get("retry") == Some(&Js::Bool(true)),
        unless: (!unless.is_empty()).then_some(unless),
        ..Asked::default()
    };
    let mut said = Said::default();
    let done = finalize(&record, &w, asked, &mut said);
    let mut answer = outcome(done, &said);
    if said.held {
        answer.set("held", Js::Bool(true));
    }
    // A filing under an identity is told whether it found its record filed rather than filed it,
    // as `finalize`'s is (realm @nick/craft, node #946).
    if !identity.is_empty() && said.found && answer.get("ok") == Some(&Js::Bool(true)) {
        answer.set("already", Js::Bool(true));
    }
    if let Some((intent, conflict)) = &said.pending {
        // The record waits in an intent retained over a conflict: neither landed nor lost.
        answer.set("file", Js::str(intent.display().to_string()));
        answer.set("pending", Js::str(intent.display().to_string()));
        answer.set("conflict", Js::str(conflict));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::record;
    use crate::adapter::Env;
    use crate::js::{Js, parse};

    #[test]
    fn an_identical_retry_is_answered_already_filed_and_indexed_once() {
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let git = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(repo.path())
            .status()
            .unwrap();
        assert!(git.success());
        let env = Env {
            store: store.path().into(),
            craft_commit: None,
            now: 1_700_000_000_000,
        };
        let req = |retry: bool| {
            let text = format!(
                r#"{{"repo":{repo:?},"session":"s-1","retry":{retry},"record":{{"name":"triage-findings","verdict":"plan"}}}}"#,
                repo = repo.path().display().to_string(),
            );
            parse(&text).unwrap().as_obj().unwrap().clone()
        };
        let first = record(&req(false), &env);
        assert_eq!(first.get("ok"), Some(&Js::Bool(true)), "{first:?}");
        let again = record(&req(true), &env);
        assert_eq!(again.get("ok"), Some(&Js::Bool(true)), "{again:?}");
        let index = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
        assert_eq!(index.lines().count(), 1, "indexed once: {index}");
        let filed = first.get("file").and_then(Js::as_str);
        assert!(filed.is_some_and(|f| !f.is_empty()), "{first:?}");
        assert_eq!(
            first.get("file"),
            again.get("file"),
            "the retry names the record filed"
        );
    }

    /// A filing request for `repo` of a record holding `verdict`, under `identity`.
    fn named(repo: &str, verdict: &str, identity: &str) -> crate::js::Obj {
        let text = format!(
            r#"{{"repo":{repo:?},"session":"s-1","retry":true,"identity":{identity:?},"record":{{"name":"audit","verdict":{verdict:?}}}}}"#
        );
        parse(&text).unwrap().as_obj().unwrap().clone()
    }

    #[test]
    fn a_filing_of_an_identity_the_index_names_is_already_filed_however_late_and_whatever_it_holds()
    {
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let env = Env {
            store: store.path().into(),
            craft_commit: None,
            now: 1_700_000_000_000,
        };
        let at = repo.path().display().to_string();
        let first = record(&named(&at, "Approve", "run-1#1"), &env);
        assert_eq!(first.get("ok"), Some(&Js::Bool(true)), "{first:?}");
        let filed = first.text("file").unwrap().to_owned();
        let landed = std::fs::read_to_string(&filed).unwrap();
        assert!(landed.contains(r#""filingId": "run-1#1""#), "{landed}");
        // Every proof gone, as an hour's age leaves them, and the working copy gone.
        std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
        drop(repo);
        let later = Env {
            now: env.now + 3 * 3_600_000,
            ..env
        };
        let again = record(&named(&at, "Warning", "run-1#1"), &later);
        assert_eq!(again.get("ok"), Some(&Js::Bool(true)), "{again:?}");
        assert_eq!(again.text("file").unwrap(), filed, "the record filed first");
        assert_eq!(first.get("already"), None, "{first:?}");
        assert_eq!(again.get("already"), Some(&Js::Bool(true)), "{again:?}");
        let other = record(&named(&at, "Warning", "run-1#2"), &later);
        assert_ne!(
            other.text("file").unwrap(),
            filed,
            "another pass is its own"
        );
        let index = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
        assert_eq!(index.lines().count(), 2, "{index}");
        assert!(index.contains(r#""filingId":"run-1#1""#), "{index}");
    }

    #[test]
    fn a_filing_unless_an_identity_is_held_by_its_record_files_nothing() {
        let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let env = Env {
            store: store.path().into(),
            craft_commit: None,
            now: 1_700_000_000_000,
        };
        let at = repo.path().display().to_string();
        let unless =
            |id: &str| named(&at, "INCOMPLETE", "run-1#unfinished").with("unless", Js::str(id));
        let elsewhere = tempfile::tempdir().unwrap();
        let free = record(
            &unless("run-1"),
            &Env {
                store: elsewhere.path().into(),
                ..env.clone()
            },
        );
        assert_eq!(free.get("held"), None, "nothing to stand beside: {free:?}");
        assert!(free.text("file").unwrap().ends_with(".json"), "{free:?}");
        let first = record(&named(&at, "Approve", "run-1"), &env);
        let held = record(&unless("run-1"), &env);
        assert_eq!(held.get("held"), Some(&Js::Bool(true)), "{held:?}");
        assert_eq!(held.get("ok"), Some(&Js::Bool(true)), "{held:?}");
        assert_eq!(held.get("file"), first.get("file"), "the run's own record");
        let index = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
        assert_eq!(index.lines().count(), 1, "{index}");
    }
}
