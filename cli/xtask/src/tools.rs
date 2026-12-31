//! The project's own release and maintenance tools moved from JavaScript, each run as `cargo xtask <name>` over the
//! repository root: not checks, so no gate step runs them — the release workflows and a maintainer do.

use crate::checks::Run;
use crate::{external, materialize};

pub const TOOLS: &[(&str, Run)] = &[
    (materialize::CLAUDE_CODE, materialize::run_claude_code),
    (materialize::CODEX, materialize::run_codex),
    (materialize::OPENCODE, materialize::run_opencode),
    (external::NAME, external::run),
];

/// The tool named `name`.
pub fn find(name: &str) -> Option<Run> {
    TOOLS.iter().find(|(n, _)| *n == name).map(|(_, run)| *run)
}

#[cfg(test)]
mod tests {
    use super::{TOOLS, find};
    use crate::checks::CHECKS;

    #[test]
    fn a_tool_is_found_by_its_name_and_is_no_check() {
        for (name, _) in TOOLS {
            assert!(find(name).is_some(), "{name}");
            assert!(crate::checks::find(name).is_none(), "{name} is a check too");
        }
        // The names the documents and the release workflows run, spelled here: the table is not its own witness.
        for name in [
            "materialize-claude-code",
            "materialize-codex",
            "materialize-opencode",
            "match-external-findings",
        ] {
            assert!(find(name).is_some(), "{name} is no tool");
        }
        assert!(find("check-skills").is_none());
        assert!(CHECKS.iter().all(|(c, _)| find(c).is_none()));
    }

    /// Each name runs its own tool: its error or usage line names it on an argument it does not take.
    #[test]
    fn each_name_dispatches_to_the_tool_of_that_name() {
        let root = tempfile::tempdir().unwrap();
        let args = ["--no-such".to_owned(), "x".to_owned()];
        for (name, run) in TOOLS {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(root.path(), &args, &mut out, &mut err).unwrap();
            let said = String::from_utf8(err).unwrap();
            assert_ne!(code, 0, "{name}: {said}");
            let named = if *name == crate::external::NAME {
                said.lines()
                    .any(|line| line.starts_with(&format!("usage: cargo xtask {name} ")))
            } else {
                said.starts_with(&format!("{name}: "))
            };
            assert!(named, "{name} ran another tool: {said}");
        }
    }
}
