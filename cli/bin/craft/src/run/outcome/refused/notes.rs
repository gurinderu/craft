//! The degraded notes of a round's tasks that answered though the host refused them tool uses:
//! one per refused tool use, every task it was refused to named on it (realm @nick/craft, node
//! #857).

use craft_agent::opencode::stream::each_once;

use super::{LISTED, kept};

/// What a run answered despite refusals was refused, each refusal once and [`kept`].
pub(crate) fn refused_once(denials: &[String]) -> Vec<String> {
    each_once(denials.iter().map(|d| kept(d)))
}

/// The degraded notes of a round's tasks answered though the host refused them tool uses, each
/// task's label with what it was refused ([`refused_once`]): one note per refused tool use, naming
/// every task it was refused to, the first [`LISTED`] of them, and one for the rest.
pub(crate) fn refused_notes(host: &str, answered: &[(&str, &[String])]) -> Vec<String> {
    let mut by: Vec<(&str, Vec<&str>)> = Vec::new();
    for &(label, refused) in answered {
        for r in refused {
            match by.iter_mut().find(|(t, _)| t == r) {
                Some((_, labels)) => labels.push(label),
                None => by.push((r, vec![label])),
            }
        }
    }
    let mut notes: Vec<String> = by
        .iter()
        .take(LISTED)
        .map(|(target, labels)| note(host, target, labels))
        .collect();
    let rest = by.get(LISTED..).unwrap_or_default();
    if !rest.is_empty() {
        let labels = each_once(rest.iter().flat_map(|(_, ls)| ls.iter().copied()));
        notes.push(format!(
            "{host} refused {} more tool uses to tasks that answered anyway: {}.",
            rest.len(),
            labels.join(", ")
        ));
    }
    notes
}

/// The note of one tool use refused to the tasks `labels`, which answered anyway.
fn note(host: &str, target: &str, labels: &[&str]) -> String {
    let (count, whose) = match labels {
        [_] => (
            "1 task".to_owned(),
            "it answered anyway, and its answer may rest on less than its task asked it to read",
        ),
        _ => (
            format!("{} tasks", labels.len()),
            "they answered anyway, and their answers may rest on less than their tasks asked them to read",
        ),
    };
    format!(
        "{host} refused {target} to {count}: {} — {whose}.",
        labels.join(", ")
    )
}
