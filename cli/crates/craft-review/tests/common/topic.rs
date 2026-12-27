//! A Rust run whose scout picks the lenses that load a topic rubric file, and where a lens prompt's
//! SKILL FILES block points (realm @nick/craft, node #931).
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

use std::path::{Path, PathBuf};

use craft_review::step;
use serde_json::{Value, json};

use super::{ids, opts, prompt_of, scout, submit};

/// The checkout's Claude Code delivery, the plugin root the fixture runs name.
pub fn delivery() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../integrations/claude-code")
}

/// Starts a run over a Rust change with plugin root `root` and answers its scout picking `lenses`,
/// at most two as a small plan takes. Returns the run directory and the lens step.
pub fn picked(repo: &Path, out: &Path, root: &Path, lenses: &[&str]) -> (PathBuf, Value) {
    let mut o = opts(repo, out);
    o.craft_root = Some(root.display().to_string());
    step::start(&o).unwrap();
    let run = out.join("run");
    let s = submit(&run, json!({"scout-rust": scout("small", lenses)}));
    (run, s)
}

/// The prompt of the task of step `s` whose id holds `lens`.
pub fn prompt(s: &Value, lens: &str) -> String {
    let task = s["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["id"].as_str().unwrap().contains(lens))
        .unwrap_or_else(|| panic!("no {lens} task in {:?}", ids(s)));
    prompt_of(task)
}

/// The path the SKILL FILES block of `prompt` gives `skill`, a skill or a rubric file of one.
pub fn path_of(prompt: &str, skill: &str) -> Option<PathBuf> {
    let (_, block) = prompt.split_once("SKILL FILES")?;
    let line = block
        .lines()
        .find(|l| l.starts_with(&format!("- `{skill}`: `")))?;
    line.split('`').nth(3).map(PathBuf::from)
}
