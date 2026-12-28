//! A craft checkout cloned with `core.symlinks=false`: the delivery's `skills` link is a text file
//! holding its target, beside the checkout's own `skills/`. One file for the workspace, included by
//! `#[path]` where a test reads such a root.

use std::path::{Path, PathBuf};

/// Lays such a checkout at `top`, holding the review's rules when `rules`: its plugin root, the
/// delivery.
pub fn linkless(top: &Path, rules: bool) -> PathBuf {
    let delivery = top.join("integrations/claude-code");
    std::fs::create_dir_all(delivery.join(".claude-plugin")).unwrap();
    std::fs::write(delivery.join(".claude-plugin/plugin.json"), "{}").unwrap();
    std::fs::write(delivery.join("skills"), "../../skills").unwrap();
    if rules {
        let at = top.join("skills/review-rules");
        std::fs::create_dir_all(&at).unwrap();
        for file in ["SKILL", "severity", "classes", "sweeps"] {
            std::fs::write(at.join(format!("{file}.md")), "a rule").unwrap();
        }
    }
    delivery
}
