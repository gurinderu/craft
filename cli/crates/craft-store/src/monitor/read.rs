use std::path::Path;

use super::{Observed, Snapshot};
use crate::{StoreError, process_identity};

/// Read retained executions without opening their run directories. Malformed or unsupported
/// snapshots are counted in warnings; a missing registry is empty.
///
/// # Errors
/// When the registry or one of its ordinary files cannot be read.
pub fn read(store: &Path) -> Result<(Vec<Observed>, Vec<String>), StoreError> {
    let dir = store.join("executions");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((Vec::new(), Vec::new())),
        Err(e) => return Err(StoreError::io(&dir, &e)),
    };
    let (mut found, mut warnings) = (Vec::new(), Vec::new());
    for entry in entries {
        let entry = entry.map_err(|e| StoreError::io(&dir, &e))?;
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        if !entry
            .file_type()
            .map_err(|e| StoreError::io(&path, &e))?
            .is_file()
        {
            warnings.push(format!("{}: not an ordinary snapshot file", path.display()));
            continue;
        }
        let bytes = std::fs::read(&path).map_err(|e| StoreError::io(&path, &e))?;
        match decode(&bytes) {
            Ok(snapshot) => found.push(Observed {
                status: status(&snapshot, process_identity::query(snapshot.pid)).into(),
                snapshot,
            }),
            Err(why) => warnings.push(format!("{}: {why}", path.display())),
        }
    }
    found.sort_by(|a, b| a.snapshot.id.cmp(&b.snapshot.id));
    warnings.sort();
    Ok((found, warnings))
}

fn decode(bytes: &[u8]) -> Result<Snapshot, String> {
    let snapshot: Snapshot = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    if snapshot.schema_version != 1 {
        return Err(format!(
            "unsupported snapshot schema {}",
            snapshot.schema_version
        ));
    }
    Ok(snapshot)
}

fn status(s: &Snapshot, owner: std::io::Result<Option<String>>) -> &str {
    if s.finished_ms.is_some() && matches!(s.status.as_str(), "finished" | "interrupted") {
        return &s.status;
    }
    match owner {
        Ok(None) => "interrupted",
        Ok(Some(now)) => match &s.process_identity {
            Some(then) if now != *then => "interrupted",
            Some(_) if s.status == "running" => "running",
            _ => "unknown",
        },
        Err(_) => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inaccessible_identity_is_unknown_not_a_pid_only_running_or_success() {
        let s = Snapshot::new("/repo".into(), "review".into(), "pi".into()).unwrap();
        for kind in [
            std::io::ErrorKind::PermissionDenied,
            std::io::ErrorKind::InvalidData,
        ] {
            assert_eq!(status(&s, Err(std::io::Error::from(kind))), "unknown");
        }
        assert_eq!(status(&s, Ok(None)), "interrupted");
    }

    #[test]
    fn terminal_state_requires_its_stamp_and_a_live_unrecognized_state_is_unknown() {
        let mut s = Snapshot::new("/repo".into(), "review".into(), "pi".into()).unwrap();
        let owner = || Ok(s.process_identity.clone());
        assert_eq!(status(&s, owner()), "running");
        s.status = "unknown".into();
        assert_eq!(status(&s, Ok(s.process_identity.clone())), "unknown");
        s.status = "finished".into();
        assert_eq!(status(&s, Ok(s.process_identity.clone())), "unknown");
        s.finished_ms = Some(s.updated_ms);
        assert_eq!(status(&s, Ok(None)), "finished");
        s.status = "unknown".into();
        assert_eq!(status(&s, Ok(s.process_identity.clone())), "unknown");
    }
}
