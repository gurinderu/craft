//! How a record's history line says what git showed.

use crate::memory::PriorDecision;
use crate::memory::apply::Scope;

/// How many of the release tags holding a merge the line names.
const TAGS_NAMED: usize = 3;

/// The release tags `listed` (one a line, oldest first), as the line says them.
pub(super) fn tagged(listed: &str) -> String {
    let tags: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .collect();
    match tags.as_slice() {
        [] => "in no release tag".into(),
        [first, ..] if tags.len() > TAGS_NAMED => format!(
            "first in release tag {first} ({} tags hold it: {} …)",
            tags.len(),
            tags.iter()
                .take(TAGS_NAMED)
                .copied()
                .collect::<Vec<_>>()
                .join(", ")
        ),
        [first, ..] => format!("first in release tag {first} (held by {})", tags.join(", ")),
    }
}

/// Whether `d`'s scope changed, as its scope check observed it, since `base`.
pub(super) fn changed(d: &PriorDecision, scope: &Scope, base: &str) -> String {
    if scope.unchanged.contains(&d.id) {
        format!("scope unchanged since {base}")
    } else if scope.between.contains(&d.id) {
        "scope changed on the trunk outside the pull request before its merge".into()
    } else if scope.missing.contains(&d.id) {
        "whether the scope changed could not be checked".into()
    } else {
        format!("scope changed since {base}")
    }
}
