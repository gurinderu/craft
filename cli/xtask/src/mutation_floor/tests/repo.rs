//! The check over a scratch repository: the floor file and the Stryker config in its working tree, the base a commit.

use std::fs;
use std::path::Path;
use std::time::Duration;

use serde_json::json;
use tempfile::TempDir;

use super::super::check;
use super::super::config::{CONFIG, load_within};
use super::super::floor::FILE;
use super::MUTATE;
use crate::scratch::{commit_all, dir, put};

/// A config that takes both values from the floor file, as the committed one does.
pub const DERIVED: &str = "import fs from 'node:fs'
const f = JSON.parse(fs.readFileSync(new URL('../mutation-floor.json', import.meta.url), 'utf8'))
export default { mutate: f.mutate, thresholds: { high: Math.max(80, f.break), low: f.break, break: f.break } }
";

pub fn floor_text(score: f64, mutate: &[&str]) -> String {
    json!({ "break": score, "mutate": mutate }).to_string()
}

/// A repository whose one commit holds `base` (each `(path, text)`), its working tree then `head` written over it.
pub fn repo(base: &[(&str, &str)], head: &[(&str, &str)]) -> (TempDir, String) {
    let root = dir();
    fs::create_dir_all(root.path().join("integrations/shared/config")).unwrap();
    for (rel, text) in base {
        put(root.path(), rel, text);
    }
    let sha = commit_all(root.path());
    for (rel, text) in head {
        put(root.path(), rel, text);
    }
    (root, sha)
}

/// The floor `base_score` (none when `None`) committed, `head_score` in the working tree, the derived config in both.
pub fn scored(base_score: Option<f64>, head_score: f64) -> (TempDir, String) {
    let base = base_score.map(|s| floor_text(s, &MUTATE));
    let mut committed = vec![(CONFIG, DERIVED)];
    if let Some(b) = &base {
        committed.push((FILE, b));
    }
    repo(&committed, &[(FILE, &floor_text(head_score, &MUTATE))])
}

fn floor_of(root: &Path, base: Option<&str>) -> Vec<String> {
    check(root, base)
}

#[test]
fn against_a_base_in_git_lower_fails_and_equal_and_higher_pass() {
    for (head, failures) in [(65.0, 1), (70.0, 0), (75.0, 0)] {
        let (root, base) = scored(Some(70.0), head);
        assert_eq!(
            floor_of(root.path(), Some(&base)).len(),
            failures,
            "head {head}"
        );
    }
}

#[test]
fn a_base_without_the_file_passes() {
    let (root, base) = scored(None, 70.0);
    assert!(floor_of(root.path(), Some(&base)).is_empty());
}

#[test]
fn a_base_that_is_no_commit_here_fails_loudly_instead_of_passing() {
    let (root, _) = scored(Some(70.0), 70.0);
    assert_eq!(
        floor_of(root.path(), Some("no-such-ref")),
        ["the base no-such-ref is not a commit in this repository — fetch it first"]
    );
    let outside = dir();
    put(outside.path(), FILE, &floor_text(70.0, &MUTATE));
    put(outside.path(), CONFIG, DERIVED);
    assert_eq!(floor_of(outside.path(), Some("HEAD")).len(), 1);
}

#[test]
fn without_a_base_only_the_file_and_the_config_are_checked() {
    let (root, _) = scored(Some(70.0), 70.0);
    assert!(floor_of(root.path(), None).is_empty());
    put(root.path(), FILE, "{}");
    assert_eq!(floor_of(root.path(), None).len(), 1);
}

#[test]
fn a_config_that_cannot_be_imported_fails() {
    let (root, _) = scored(Some(70.0), 70.0);
    fs::remove_file(root.path().join(CONFIG)).unwrap();
    let found = floor_of(root.path(), None);
    assert_eq!(found.len(), 1);
    assert!(
        found[0]
            .starts_with("integrations/shared/config/stryker.config.mjs could not be imported: "),
        "{found:?}"
    );
    put(root.path(), CONFIG, "throw new Error('boom')\n");
    assert_eq!(
        floor_of(root.path(), None),
        ["integrations/shared/config/stryker.config.mjs could not be imported: boom"]
    );
}

/// What the shim hands over: every value a config can give that JSON would lose or blur still fails.
#[test]
fn a_config_is_read_as_node_evaluates_it() {
    let m = json!(MUTATE).to_string();
    for (config, failures) in [
        (
            format!("export default {{ mutate: {m}, thresholds: {{ break: 70 }} }}\n"),
            0,
        ),
        (
            format!("export const x = {{ mutate: {m}, thresholds: {{ break: 70 }} }}\n"),
            2,
        ),
        ("export default null\n".to_owned(), 2),
        ("export default 5\n".to_owned(), 2),
        (
            format!("export default {{ mutate: {m}, thresholds: {{ break: NaN }} }}\n"),
            1,
        ),
        (
            format!("export default {{ mutate: {m}, thresholds: {{ break: 70n }} }}\n"),
            1,
        ),
        (
            format!("export default {{ mutate: {m}, thresholds: 5 }}\n"),
            1,
        ),
        (
            format!("export default {{ mutate: () => {m}, thresholds: {{ break: 70 }} }}\n"),
            1,
        ),
        (
            format!(
                "export default {{ mutate: {m}, thresholds: {{ break: 70 }}, files: () => [] }}\n"
            ),
            1,
        ),
        (
            format!(
                "export default {{ mutate: {m}, thresholds: {{ break: 70 }}, files: undefined, ignorePatterns: [] }}\n"
            ),
            0,
        ),
        (
            format!(
                "export default {{ mutate: {m}, thresholds: {{ break: 70 }}, ignorePatterns: [Symbol()] }}\n"
            ),
            1,
        ),
    ] {
        let (root, _) = repo(
            &[],
            &[(FILE, &floor_text(70.0, &MUTATE)), (CONFIG, &config)],
        );
        let found = floor_of(root.path(), None);
        assert_eq!(found.len(), failures, "{config}: {found:?}");
    }
}

/// What the config prints itself never reaches the values read, and node printing none is said as such.
#[test]
fn a_config_that_prints_to_stdout_is_still_read_and_no_values_printed_is_said() {
    let floor = floor_text(70.0, &MUTATE);
    let derived = DERIVED.replace("import fs from 'node:fs'\n", "");
    for prelude in [
        "console.log('hello from the config')\n",
        "process.stdout.write('no newline {')\n",
        "console.log('craft-xtask-stryker-config: {\"config\": {}}')\n",
    ] {
        let config = format!("import fs from 'node:fs'\n{prelude}{derived}");
        let (root, _) = repo(&[], &[(FILE, &floor), (CONFIG, &config)]);
        assert!(check(root.path(), None).is_empty(), "{prelude}");
    }
    let (root, _) = repo(&[], &[(FILE, &floor), (CONFIG, "process.exit(0)\n")]);
    assert_eq!(
        check(root.path(), None),
        [
            "integrations/shared/config/stryker.config.mjs's values could not be read: node printed no `craft-xtask-stryker-config:` line"
        ]
    );
    let (root, _) = repo(&[], &[(FILE, &floor), (CONFIG, "process.exit(3)\n")]);
    let found = check(root.path(), None);
    assert_eq!(found.len(), 1);
    assert!(
        found[0].starts_with("integrations/shared/config/stryker.config.mjs could not be imported: node exit status: 3"),
        "{found:?}"
    );
}

/// A config that keeps node alive is stopped at the bound and said as such, not waited for, and node is gone after.
#[cfg(unix)]
#[test]
fn a_config_that_never_lets_node_exit_is_stopped_at_the_bound() {
    let floor = floor_text(70.0, &MUTATE);
    let alive = "fs.writeFileSync(new URL('../../../node.pid', import.meta.url), String(process.pid))\nsetInterval(() => {}, 1000)\n";
    let config = DERIVED.replacen('\n', &format!("\n{alive}"), 1);
    let (root, _) = repo(&[], &[(FILE, &floor), (CONFIG, &config)]);
    let started = std::time::Instant::now();
    let found = load_within(root.path(), Duration::from_millis(500));
    assert_eq!(
        found,
        Err("integrations/shared/config/stryker.config.mjs could not be imported: node did not finish within 500ms and was stopped".to_owned())
    );
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    let pid = fs::read_to_string(root.path().join("node.pid")).unwrap();
    let alive = std::process::Command::new("kill")
        .args(["-0", pid.trim()])
        .status()
        .unwrap();
    assert!(!alive.success(), "node {pid} still runs after the bound");
    let (root, _) = repo(&[], &[(FILE, &floor), (CONFIG, DERIVED)]);
    let values = load_within(root.path(), Duration::from_secs(30)).unwrap();
    assert_eq!(values["break"], 70.0);
}

#[test]
fn the_historical_floor_is_read_from_lib_and_still_refuses_a_lower_floor_missing_pi_or_a_new_exclusion()
 {
    let old = floor_text(70.0, &["lib/**/*.mjs", "!lib/**/*.test.mjs"]);
    let current = [
        "integrations/shared/**/*.mjs",
        "integrations/pi/pi-extension.mjs",
        "!integrations/shared/config/**",
        "!integrations/shared/fixtures/**",
        "!integrations/shared/**/*.test.mjs",
    ];
    let head = |score: f64, mutate: &[&str]| {
        let (root, base) = repo(
            &[("lib/mutation-floor.json", &old)],
            &[(FILE, &floor_text(score, mutate)), (CONFIG, DERIVED)],
        );
        floor_of(root.path(), Some(&base))
    };
    assert!(head(70.0, &current).is_empty());
    assert_eq!(head(69.0, &current).len(), 1);
    let no_pi: Vec<&str> = current
        .iter()
        .copied()
        .filter(|g| !g.contains("pi-extension"))
        .collect();
    assert_eq!(head(70.0, &no_pi).len(), 1);
    let excluded = [&current[..], &["!integrations/shared/review-*.mjs"]].concat();
    assert_eq!(head(70.0, &excluded).len(), 1);
}
