//! A surviving mutant as a finding (realm @nick/craft, node #646): a TEST finding of no lens — the
//! tool established that no test fails on it — at Low, the severity a survivor holds until a
//! reader names the defect it lets through and that defect's harm.

use serde_json::{Value, json};

use super::outcomes::Survivor;
use crate::gate::lines::Lines;

/// The source a survivor's finding carries: a gate tool's, so no lens counts it as a reading
/// (`crate::tool`).
const SOURCE: &str = "tool";
/// What its `toolRule` starts with, before the mutant's genre.
pub(crate) const RULE_PREFIX: &str = "cargo-mutants::";

/// `file`, relative to the workspace at `workspace` (repository-relative, '' at the top), at its
/// repository path.
pub(crate) fn at(workspace: &str, file: &str) -> String {
    if workspace.is_empty() {
        file.to_owned()
    } else {
        format!("{}/{file}", workspace.trim_end_matches('/'))
    }
}

/// The findings of `survivors` whose function the change touched, each at its repository path
/// (`workspace` the workspace's directory, repository-relative, '' at the top), worded by whether
/// its package ran its whole suite (`whole`) or — any other, one whose package is not named among
/// them included — only its unit tests (realm @nick/craft, node #902), the weaker claim; and how
/// many were left out as neighbours the change did not touch.
pub(crate) fn of(
    survivors: &[Survivor],
    workspace: &str,
    lines: &Lines,
    whole: &[&str],
) -> (Vec<Value>, usize) {
    let mut found = Vec::new();
    let mut neighbours = 0;
    for s in survivors {
        let file = at(workspace, &s.file);
        let (first, last) = s.function;
        if !(first..=last.max(first)).any(|l| lines.touches(&file, l)) {
            neighbours += 1;
            continue;
        }
        found.push(finding(s, &file, !whole.contains(&s.package.as_str())));
    }
    (found, neighbours)
}

/// What a survivor's finding says: of a package that ran only its unit tests, that no unit test of
/// it caught the mutant — its integration tests and other packages' were not run on it, so it is
/// no proof that no test covers the line —; of one that ran its whole suite, that no test did.
fn worded(unit: bool) -> (&'static str, &'static str, &'static str) {
    if unit {
        (
            "A mutant of the change survives its package's unit tests",
            "cargo-mutants changed this line of the change and no unit test of its package caught it. Only that package's unit tests ran on it — not its integration tests, nor another package's tests — so this is not proof that no test covers the line: a test outside them may still fail on it. It stays Low until the defect the mutant lets through and its harm are named.",
            "Add or tighten a unit test that fails on this mutant, name the test outside the package's unit tests that does, or name why the mutant is equivalent to the code.",
        )
    } else {
        (
            "A mutant of the change survives the tests",
            "cargo-mutants changed this line of the change and every test of its package still passed: no test fails on that change of behaviour. It stays Low until the defect the mutant lets through and its harm are named.",
            "Add or tighten a test that fails on this mutant, or name why the mutant is equivalent to the code.",
        )
    }
}

fn finding(s: &Survivor, file: &str, unit: bool) -> Value {
    let rule = format!("{RULE_PREFIX}{}", s.genre);
    let (title, why, fix) = worded(unit);
    json!({
        "severity": "Low",
        "title": format!("{title}: {}", s.name),
        "file": file,
        "line": s.line,
        "why": why,
        "fix": fix,
        "blastRadius": "",
        "source": SOURCE,
        "toolRule": rule,
        "ruleId": "",
        "whereChecked": "",
        "profile": "rust",
        "foundInRound": 0,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn survivor(file: &str, line: u32, function: (u32, u32)) -> Survivor {
        Survivor {
            package: "p".into(),
            file: file.into(),
            line,
            function,
            name: format!("{file}:{line}:1: replace + with *"),
            genre: "BinaryOperator".into(),
        }
    }

    fn changed(file: &str, lines: (u32, u32)) -> Lines {
        Lines::of(BTreeMap::from([(file.to_owned(), vec![lines])]))
    }

    #[test]
    fn a_survivor_in_a_touched_function_is_a_low_tool_finding_at_its_repository_path() {
        let lines = changed("cli/src/a.rs", (10, 10));
        let (found, left) = of(&[survivor("src/a.rs", 12, (9, 14))], "cli", &lines, &["p"]);
        assert_eq!(left, 0);
        let f = &found[0];
        assert_eq!(f["file"], "cli/src/a.rs");
        assert_eq!(f["line"], 12);
        assert_eq!(f["severity"], "Low");
        assert_eq!(f["toolRule"], "cargo-mutants::BinaryOperator");
        assert!(
            crate::tool::is_tool_finding(f),
            "no lens may count it as a reading"
        );
    }

    #[test]
    fn a_survivor_in_a_neighbour_the_change_did_not_touch_is_left_out_and_counted() {
        let lines = changed("src/a.rs", (1, 1));
        let (found, left) = of(&[survivor("src/a.rs", 2, (2, 2))], "", &lines, &[]);
        assert!(found.is_empty());
        assert_eq!(left, 1);
    }

    /// A survivor of a package whose mutants ran only its unit tests says that no unit test of
    /// it caught the mutant, never that no test does (realm @nick/craft, node #902).
    #[test]
    fn a_survivor_of_the_unit_tests_alone_is_not_worded_as_a_missing_test() {
        let lines = changed("src/a.rs", (2, 2));
        let s = survivor("src/a.rs", 2, (2, 2));
        let (unit, _) = of(std::slice::from_ref(&s), "", &lines, &["another"]);
        let (title, why) = (
            unit[0]["title"].as_str().unwrap(),
            unit[0]["why"].as_str().unwrap(),
        );
        assert!(
            title.starts_with("A mutant of the change survives its package's unit tests: "),
            "{title}"
        );
        assert!(
            why.contains("no unit test of its package caught it"),
            "{why}"
        );
        assert!(
            why.contains("not proof that no test covers the line"),
            "{why}"
        );
        assert!(!why.contains("no test fails"), "{why}");
        let (whole, _) = of(&[s], "", &lines, &["p"]);
        assert!(
            whole[0]["why"]
                .as_str()
                .unwrap()
                .contains("no test fails on that change")
        );
        assert_eq!(
            whole[0]["title"],
            "A mutant of the change survives the tests: src/a.rs:2:1: replace + with *"
        );
    }
}
