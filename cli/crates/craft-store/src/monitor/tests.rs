use super::*;
use std::path::Path;

fn snapshot() -> Snapshot {
    let s = Snapshot::new("/repo".into(), "review".into(), "pi".into()).unwrap();
    let wall = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    assert!(u128::from(s.started_ms) <= wall && wall - u128::from(s.started_ms) < 10_000);
    s
}

fn saved(store: &Path, snapshot: &Snapshot) -> Observed {
    publish(store, snapshot).unwrap();
    let (mut found, warnings) = read(store).unwrap();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn late_attachment_keeps_a_quiet_live_owner_and_history_after_run_removal() {
    let dir = tempfile::tempdir().unwrap();
    let run = tempfile::tempdir().unwrap();
    let mut s = snapshot();
    s.run = Some(run.path().canonicalize().unwrap().display().to_string());
    s.updated_ms = 1; // A quiet gate is not evidence of death.
    assert_eq!(saved(dir.path(), &s).status, "running");
    s.finish(true);
    let want = s.clone();
    publish(dir.path(), &s).unwrap();
    drop(run);
    let (found, warnings) = read(dir.path()).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(found[0].snapshot, want);
    assert_eq!(found[0].status, "finished");
    assert!(s.finished_ms.unwrap() >= s.started_ms);
}

#[test]
fn missing_identity_is_unknown_and_reused_pid_is_interrupted() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = snapshot();
    s.process_identity = None;
    assert_eq!(saved(dir.path(), &s).status, "unknown");
    s.process_identity = Some("another process birth".into());
    assert_eq!(saved(dir.path(), &s).status, "interrupted");
    s.pid = 0;
    assert_eq!(saved(dir.path(), &s).status, "unknown");
    s.finish(false);
    assert_eq!(saved(dir.path(), &s).status, "interrupted");
}

#[test]
fn parallel_invocations_and_resumes_never_replace_one_another() {
    let dir = tempfile::tempdir().unwrap();
    std::thread::scope(|scope| {
        for _ in 0..8 {
            let store = dir.path();
            scope.spawn(move || {
                let mut s = snapshot();
                s.run = Some("/same/canonical/run".into());
                publish(store, &s).unwrap();
                s.finish(true);
                publish(store, &s).unwrap();
            });
        }
    });
    let (found, warnings) = read(dir.path()).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(found.len(), 8);
    assert!(found.iter().all(|r| r.status == "finished"));
    let ids: std::collections::HashSet<_> = found.iter().map(|r| &r.snapshot.id).collect();
    assert_eq!(ids.len(), found.len());
    assert!(
        found
            .iter()
            .all(|r| r.snapshot.run.as_deref() == Some("/same/canonical/run"))
    );
}

#[test]
fn corrupt_and_unknown_files_warn_missing_registry_is_empty_and_io_failure_errors() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(read(dir.path()).unwrap(), (Vec::new(), Vec::new()));
    let s = snapshot();
    publish(dir.path(), &s).unwrap();
    let executions = dir.path().join("executions");
    std::fs::write(executions.join("bad.json"), b"\xffbroken").unwrap();
    let mut newer = s.clone();
    newer.schema_version = 17;
    newer.id = "newer".into();
    publish(dir.path(), &newer).unwrap();
    std::fs::write(executions.join(".pending.tmp"), b"not json").unwrap();
    std::fs::create_dir(executions.join("not-a-file.json")).unwrap();
    let (found, warnings) = read(dir.path()).unwrap();
    assert_eq!(found[0].snapshot, s);
    assert_eq!(found.len(), 1);
    assert_eq!(warnings.len(), 3);
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("unsupported snapshot schema 17"))
    );
    std::fs::remove_dir_all(&executions).unwrap();
    std::fs::write(&executions, "refused").unwrap();
    read(dir.path()).unwrap_err();
    assert!(publish(dir.path(), &s).is_err());
}

#[test]
fn publication_refusal_preserves_the_previous_snapshot_and_refuses_path_escape() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = snapshot();
    publish(dir.path(), &s).unwrap();
    let old = read(dir.path()).unwrap();
    s.id = "../outside".into();
    assert!(publish(dir.path(), &s).is_err());
    assert_eq!(read(dir.path()).unwrap(), old);
    s.id.clear();
    assert!(publish(dir.path(), &s).is_err());
    s.id = "execution-id_with-separators".into();
    publish(dir.path(), &s).unwrap();
    assert_eq!(read(dir.path()).unwrap().0.len(), 2);
}

#[test]
fn atomic_replacement_never_exposes_partial_json() {
    let dir = tempfile::tempdir().unwrap();
    let s = snapshot();
    publish(dir.path(), &s).unwrap();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let mut s = s.clone();
            for n in 0..80 {
                s.phase = format!("phase {n} {}", "x".repeat(4000));
                publish(dir.path(), &s).unwrap();
            }
        });
        for _ in 0..80 {
            let (found, warnings) = read(dir.path()).unwrap();
            assert!(warnings.is_empty(), "{warnings:?}");
            assert_eq!(found.len(), 1);
        }
    });
}

#[cfg(unix)]
#[test]
fn a_run_path_is_named_by_its_canonical_target_even_before_it_exists() {
    let d = tempfile::tempdir().unwrap();
    let real = d.path().canonicalize().unwrap().join("real");
    std::fs::create_dir(&real).unwrap();
    let alias = d.path().join("alias");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    assert_eq!(path_name(&alias), real.display().to_string());
    assert_eq!(
        path_name(&alias.join("missing/run")),
        real.join("missing/run").display().to_string(),
        "a missing run keeps its existing parent's canonical name"
    );
    assert_eq!(
        path_name(&alias.join("gone/../missing/run")),
        real.join("gone/../missing/run").display().to_string(),
        "a `..` after a missing directory is kept as written: the system cannot apply it either"
    );
}

/// `..` after a symbolic link leaves the link's target, not the link: `x/lnk/../1-1` with `lnk`
/// leading to `real/sub` is `real/1-1`, never the `x/1-1` beside it (realm @nick/craft, node #984).
#[cfg(unix)]
#[test]
fn a_parent_step_after_a_symbolic_link_is_taken_from_the_link_s_target() {
    let d = tempfile::tempdir().unwrap();
    let (via, real, beside, _) = crate::linked_run::lay(d.path()).unwrap();
    assert_eq!(path_name(&via), real.display().to_string());
    assert_eq!(
        path_name(&via.join("missing")),
        real.join("missing").display().to_string()
    );
    assert_eq!(path_name(&beside), beside.display().to_string());
}

/// A name read from a stored record may hold any number of components: it is resolved without a
/// stack frame per component.
#[test]
fn a_name_of_very_many_components_resolves_without_overflowing_the_stack() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let rest = "a/".repeat(20_000);
    let long = base.join(&rest);
    let got = std::thread::Builder::new()
        .stack_size(128 * 1024)
        .spawn(move || resolved(&long))
        .unwrap()
        .join()
        .unwrap();
    assert_eq!(got, base.join(rest.trim_end_matches('/')));
}

/// Rust's path components drop a trailing slash before `resolved` resolves the name, though the
/// system itself refuses `<file>/` (ENOTDIR): `lnk/`, `lnk` leading to a file, names that file as
/// `lnk` does, never the link itself, and `<file>/` names the file; a name under it keeps its rest
/// as written.
#[cfg(unix)]
#[test]
fn a_trailing_slash_after_a_link_to_a_file_names_the_file_it_leads_to() {
    let d = tempfile::tempdir().unwrap();
    let base = d.path().canonicalize().unwrap();
    let file = base.join("file");
    std::fs::write(&file, "").unwrap();
    std::os::unix::fs::symlink(&file, base.join("lnk")).unwrap();
    for name in ["lnk", "lnk/", "lnk/.", "file/"] {
        assert_eq!(resolved(&base.join(name)), file, "{name}");
    }
    assert_eq!(resolved(&base.join("lnk/x/")), file.join("x"));
}
