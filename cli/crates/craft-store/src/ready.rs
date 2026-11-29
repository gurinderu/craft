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
        ..Asked::default()
    };
    let mut said = Said::default();
    let done = finalize(&record, &w, asked, &mut said);
    Ok(outcome(done, &said))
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
            ..env.clone()
        };
        let again = record(&named(&at, "Warning", "run-1#1"), &later);
        assert_eq!(again.get("ok"), Some(&Js::Bool(true)), "{again:?}");
        assert_eq!(again.text("file").unwrap(), filed, "the record filed first");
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
}
