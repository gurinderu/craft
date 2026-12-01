//! What a record files, as its run names it (`filingId`; realm @nick/craft, nodes #684, #757): the
//! identity of a run, or of one pass of a run, that the run kept from its start. The record and its
//! index row carry it, so a filing of the same thing again — a retry hours later, one whose record
//! was built anew, one made after the working copy is gone — finds the record already filed in the
//! index and files no second one. A proof (`proof.rs`) is keyed on the record's content, its run
//! directory and its project, and lives an hour; this identity is none of those.

use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::js::{Obj, parse};
use crate::record::filename;

/// The field a record and its index row carry the identity in.
pub const FIELD: &str = "filingId";

/// A new run's identity, for the run in `dir` to keep from its start: unique to this start, so a
/// directory used again by a later run never names the earlier one's records.
#[must_use]
pub fn new_run_id(dir: &Path) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let seed = format!("{}\0{nanos}\0{}", dir.display(), std::process::id());
    let digest = Sha256::digest(seed.as_bytes());
    digest.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

/// The identity of the run in `dir` that kept `kept` from its start; a run that kept none, from
/// before runs did, is named by its directory, resolved, so another spelling of it (`.`, a
/// symlink) names the same run — as it is given when it cannot be resolved.
#[must_use]
pub fn run_identity(kept: &str, dir: &Path) -> String {
    if kept.is_empty() {
        std::fs::canonicalize(dir)
            .unwrap_or_else(|_| dir.to_path_buf())
            .display()
            .to_string()
    } else {
        kept.to_owned()
    }
}

/// What the INCOMPLETE record of the run `run`, stopped where its state `state` stands, files: one
/// stop of it, so a stop filed again before the run moves on files no second record, and a later
/// stop, its state moved on, files its own.
#[must_use]
pub fn stop_identity(run: &str, state: &[u8]) -> String {
    let digest = Sha256::digest(state);
    let hex: String = digest.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{run}#unfinished-{hex}")
}

/// The identity `record` files, `None` when it carries none.
#[must_use]
pub fn of(record: &Obj) -> Option<&str> {
    record.text(FIELD).ok().filter(|id| !id.is_empty())
}

/// The record in `store` its index names as filing `id`, when that record is still there. An index
/// that cannot be read proves nothing, and a line that is not a JSON object is passed over.
#[must_use]
pub fn filed(store: &Path, id: &str) -> Option<PathBuf> {
    let bytes = std::fs::read(store.join("index.jsonl")).ok()?;
    bytes
        .split(|b| *b == b'\n')
        .filter_map(|l| std::str::from_utf8(l).ok())
        .filter_map(|l| parse(l).ok())
        .filter_map(|row| row.as_obj().cloned())
        .filter(|row| of(row) == Some(id))
        .map(|row| store.join(filename(&row)))
        .find(|file| file.is_file())
}

/// Whether `store` holds a record filing `id`: one its index names, or one a pending filing intent
/// carries — a writer killed after it published the intent and before its index row, whose record
/// the next write replays. Read only: no lock taken, nothing replayed.
#[must_use]
pub fn held(store: &Path, id: &str) -> bool {
    filed(store, id).is_some() || pending(store, id)
}

/// Whether a filing intent in `store` carries a record filing `id`; one that cannot be read proves
/// nothing.
fn pending(store: &Path, id: &str) -> bool {
    let Ok(entries) = std::fs::read_dir(store.join(INTENTS)) else {
        return false;
    };
    entries
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|text| {
            let intent = parse(&text).ok()?;
            parse(intent.as_obj()?.text("record").ok()?).ok()
        })
        .any(|record| record.as_obj().is_some_and(|r| of(r) == Some(id)))
}

/// Where a write keeps its intents until it lands (`write::filing`).
pub(crate) const INTENTS: &str = ".filing-intents";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_starts_in_one_directory_are_two_runs() {
        let dir = Path::new("/runs/a");
        let (one, two) = (new_run_id(dir), new_run_id(dir));
        assert_ne!(one, two);
        assert_eq!(one.len(), 32);
    }

    #[test]
    fn the_index_names_the_record_its_identity_filed_while_that_record_is_there() {
        let d = tempfile::tempdir().unwrap();
        let row =
            r#"{"ts":"2026-11-29T10-00-00Z","kind":"workflow","name":"audit","filingId":"run#2"}"#;
        let other =
            r#"{"ts":"2026-11-29T11-00-00Z","kind":"workflow","name":"audit","filingId":"run#1"}"#;
        std::fs::write(
            d.path().join("index.jsonl"),
            format!("not json\n{other}\n{row}\n"),
        )
        .unwrap();
        assert_eq!(filed(d.path(), "run#2"), None, "its record is gone");
        let file = d.path().join("2026-11-29T10-00-00Z-workflow-audit.json");
        std::fs::write(&file, "{}").unwrap();
        assert_eq!(filed(d.path(), "run#2"), Some(file));
        assert_eq!(filed(d.path(), "run#3"), None);
        assert_eq!(filed(&d.path().join("none"), "run#2"), None);
    }

    #[test]
    fn the_store_holds_a_record_its_index_names_or_a_pending_intent_carries() {
        let d = tempfile::tempdir().unwrap();
        assert!(!held(d.path(), "run#2"), "an empty store holds nothing");
        let intents = d.path().join(INTENTS);
        std::fs::create_dir(&intents).unwrap();
        let carrying = |id: &str| {
            let record = format!("{{\n  \"kind\": \"workflow\",\n  \"filingId\": \"{id}\"\n}}");
            crate::js::Js::Obj(
                Obj::new()
                    .with("file", crate::js::Js::str("x.json"))
                    .with("record", crate::js::Js::str(record)),
            )
            .compact()
        };
        std::fs::write(intents.join("a.json"), carrying("run#1")).unwrap();
        std::fs::write(intents.join("b.json"), "{\"record\": \"torn").unwrap();
        std::fs::write(intents.join("c.tmp"), carrying("run#2")).unwrap();
        assert!(
            !held(d.path(), "run#2"),
            "another identity, a torn intent, not an intent"
        );
        std::fs::write(intents.join("d.json"), carrying("run#2")).unwrap();
        assert!(held(d.path(), "run#2"));
        assert_eq!(filed(d.path(), "run#2"), None, "pending, not in the index");
    }

    #[test]
    fn a_stop_is_named_by_its_run_and_where_the_run_stands() {
        let one = stop_identity("r", b"{\"phase\":\"lens\"}");
        assert!(one.starts_with("r#unfinished-") && one.len() == 29, "{one}");
        assert_eq!(one, stop_identity("r", b"{\"phase\":\"lens\"}"));
        assert_ne!(one, stop_identity("r", b"{\"phase\":\"verify\"}"));
        assert_ne!(one, stop_identity("s", b"{\"phase\":\"lens\"}"));
        assert_eq!(run_identity("", Path::new("/runs/a")), "/runs/a");
        assert_eq!(run_identity("k", Path::new("/runs/a")), "k");
    }

    #[test]
    fn a_run_that_kept_no_identity_is_named_by_its_directory_however_spelled() {
        let d = tempfile::tempdir().unwrap();
        let run = d.path().join("run");
        std::fs::create_dir(&run).unwrap();
        let named = run_identity("", &run);
        assert_eq!(named, run_identity("", &d.path().join(".").join("run")));
        #[cfg(unix)]
        {
            let link = d.path().join("link");
            std::os::unix::fs::symlink(&run, &link).unwrap();
            assert_eq!(named, run_identity("", &link));
        }
        assert_eq!(
            named,
            std::fs::canonicalize(&run).unwrap().display().to_string()
        );
    }

    #[test]
    fn a_record_with_an_empty_identity_carries_none() {
        let rec = parse(r#"{"filingId":""}"#).unwrap();
        assert_eq!(of(rec.as_obj().unwrap()), None);
        let rec = parse(r#"{"filingId":"x"}"#).unwrap();
        assert_eq!(of(rec.as_obj().unwrap()), Some("x"));
    }
}
