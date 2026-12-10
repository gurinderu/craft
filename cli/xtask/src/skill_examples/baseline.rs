//! The reviewed baseline: SUSPECT signatures known not to be a wrong example, each with its reason. One that no
//! longer occurs fails the check as one not in the baseline does, so the file only shrinks honestly.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

/// Beside the example crate.
pub const FILE: &str = "cli/xtask/skill-examples/baseline.json";

/// A SUSPECT error, as it stays put while the file around it moves: the file, the error's code (or message, when
/// it has none) and the text of the line it stands at, trimmed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub struct Signature {
    pub file: String,
    pub code: String,
    pub line: String,
}

impl std::fmt::Display for Signature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {} at `{}`", self.file, self.code, self.line)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    file: String,
    code: String,
    line: String,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    suspects: Vec<Entry>,
}

/// The baseline's signatures, from its text; an entry with no reason is refused.
pub fn parse(text: &str) -> Result<BTreeSet<Signature>, String> {
    let file: File = serde_json::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    let mut out = BTreeSet::new();
    for Entry {
        file,
        code,
        line,
        reason,
    } in file.suspects
    {
        let signature = Signature { file, code, line };
        if reason.trim().is_empty() {
            return Err(format!("{FILE}: {signature} has no reason"));
        }
        if out.contains(&signature) {
            return Err(format!("{FILE}: {signature} is listed twice"));
        }
        out.insert(signature);
    }
    Ok(out)
}

/// The baseline under `root`.
pub fn load(root: &Path) -> Result<BTreeSet<Signature>, String> {
    let text = std::fs::read_to_string(root.join(FILE)).map_err(|e| format!("{FILE}: {e}"))?;
    parse(&text)
}

/// One line per SUSPECT seen and not in the baseline, and per baseline entry not seen.
pub fn compare(seen: &BTreeSet<Signature>, baseline: &BTreeSet<Signature>) -> Vec<String> {
    let new = seen
        .difference(baseline)
        .map(|s| format!("SUSPECT not in the baseline: {s}"));
    let gone = baseline
        .difference(seen)
        .map(|s| format!("baseline entry no longer occurs, drop it from {FILE}: {s}"));
    new.chain(gone).collect()
}
