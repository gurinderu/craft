//! The change's mutants as `cargo mutants --list --json` names them before any is tested (realm
//! @nick/craft, node #902): each with its package and file, so the run can test each package's
//! own against its own unit tests and, when they do not all fit the budget, choose a sample that
//! leaves no changed file out. 27.1.0 prints nothing at all, exiting 0, when the change holds none.

use serde::Deserialize;

/// One mutant cargo-mutants found on the change.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub(crate) struct Listed {
    /// Its name, as `-F` matches it: `src/lib.rs:2:32: replace >= with < in big`.
    pub name: String,
    pub package: String,
    /// Its file, relative to the workspace.
    pub file: String,
}

/// The mutants `text` (the list's standard output) names; none for an empty one.
///
/// # Errors
/// What was wrong with a list that does not read.
pub(crate) fn parse(text: &str) -> Result<Vec<Listed>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(text).map_err(|e| format!("the list of the change's mutants: {e}"))
}

/// The packages of `listed`, each once, in the order the list first names them.
pub(crate) fn packages(listed: &[Listed]) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for m in listed {
        if !seen.contains(&m.package) {
            seen.push(m.package.clone());
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::{packages, parse};

    #[test]
    fn a_list_reads_its_mutants_and_an_empty_one_none() {
        let text = r#"[{"name":"a/src/lib.rs:1:37: replace add -> i32 with 0","package":"a","file":"a/src/lib.rs","genre":"FnValue"},{"name":"b/src/main.rs:1:2: x","package":"b","file":"b/src/main.rs"},{"name":"a/src/x.rs:3:1: y","package":"a","file":"a/src/x.rs"}]"#;
        let listed = parse(text).unwrap();
        assert_eq!(listed.len(), 3);
        assert_eq!(
            (listed[0].package.as_str(), listed[0].file.as_str()),
            ("a", "a/src/lib.rs")
        );
        assert_eq!(packages(&listed), ["a", "b"]);
        assert!(parse("\n").unwrap().is_empty());
        assert!(parse("[]").unwrap().is_empty());
        parse("{not a list").unwrap_err();
    }
}
