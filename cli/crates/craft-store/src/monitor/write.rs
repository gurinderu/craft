use std::path::Path;

use super::Snapshot;
use crate::StoreError;

/// Replace this execution's snapshot atomically, retaining it after completion.
///
/// # Errors
/// On an invalid execution identifier, serialization failure or filesystem refusal.
pub fn publish(store: &Path, snapshot: &Snapshot) -> Result<(), StoreError> {
    if snapshot.id.is_empty()
        || !snapshot
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(StoreError::Refused("invalid execution identifier".into()));
    }
    let dir = store.join("executions");
    crate::home_dir::create_dir_all(&dir).map_err(|e| StoreError::io(&dir, &e))?;
    let bytes = serde_json::to_vec(snapshot).map_err(|e| StoreError::Refused(e.to_string()))?;
    crate::write::write_atomically(&dir.join(format!("{}.json", snapshot.id)), bytes)
}
