//! The digests a read entry carries: what its lens was briefed by, and the memory records over each
//! file it read.

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::profile::Profile;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest of what `lens` of `profile` is briefed by: the template its prompt is rendered from,
/// its brief with its refinements, its rubric skill and craft's version. Empty when the lens is not
/// the profile's or a content file is missing.
#[must_use]
pub fn brief_digest(profile: &Profile, lens: &str, craft_version: &str) -> String {
    let Some(spec) = profile.lens(lens) else {
        return String::new();
    };
    let template = if spec.metrics {
        Ok(spec.brief.clone())
    } else if lens == "negative-space" {
        crate::content::text("lens-negative-space")
    } else {
        crate::content::text("lens")
    };
    let (Ok(template), Ok(brief)) = (template, spec.brief_text()) else {
        return String::new();
    };
    let briefed = json!([template, brief, profile.rubric_of(lens), craft_version]);
    hex(&Sha256::digest(briefed.to_string().as_bytes()))
}

/// The digest of the memory records over `file` among those the lenses were handed; empty when
/// none holds it.
#[must_use]
pub fn memory_digest(slot: &crate::memory::Slot, file: &str) -> String {
    let mut held: Vec<_> = slot
        .records
        .iter()
        .filter(|r| r.files.iter().any(|f| f == file))
        .map(|r| {
            json!([
                r.id, r.kind, r.title, r.reason, r.scope, r.link, r.when, r.lens
            ])
        })
        .collect();
    if held.is_empty() {
        return String::new();
    }
    held.sort_by_key(ToString::to_string);
    hex(&Sha256::digest(json!(held).to_string().as_bytes()))
}
