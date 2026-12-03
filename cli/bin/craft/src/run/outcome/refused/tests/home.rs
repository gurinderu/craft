//! A refusal of the task's own file spelled from `~` is judged with the process's own home: the
//! test binary runs this test again in a child whose `HOME` it chooses, so no other test sees it.

use std::path::Path;

use super::super::super::tests::host;
use super::*;
use crate::run::HostKind;

/// Set in the child: the home it runs with.
const CHILD: &str = "CRAFT_TEST_REFUSED_HOME";
/// This test's name.
const TEST: &str = "a_refusal_of_the_tasks_own_file_from_home_could_not_look";

/// This test's full name as the test binary lists it — its module's path past the crate's name — for
/// the child to run it alone wherever the test moves.
fn full_name() -> String {
    let module = module_path!();
    let path = module.split_once("::").map_or(module, |(_, rest)| rest);
    format!("{path}::{TEST}")
}

#[test]
fn a_refusal_of_the_tasks_own_file_from_home_could_not_look() {
    if let Some(home) = std::env::var_os(CHILD) {
        judged_under(Path::new(&home));
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &full_name(), "--nocapture", "--test-threads=1"])
        .env(CHILD, home.path())
        .env("HOME", home.path())
        .output()
        .unwrap();
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.status.success(), "{said}");
    assert!(said.contains("1 passed"), "the child ran no test: {said}");
}

/// In the child, whose `HOME` is `home`: `~/…` names the task's prompt there, and another file
/// there is incidental.
fn judged_under(home: &Path) {
    let task = task_in(home, &blockable());
    let repo = home.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let own = outcome_of(
        &task,
        Err(denied_in(&["~/run/tasks/t.md"], true, &repo)),
        &host(HostKind::OpenCode),
    );
    assert!(matches!(own, Outcome::Blocked(_)), "{own:?}");
    let other = outcome_of(
        &task,
        Err(denied_in(&["~/run/consumers.json"], true, &repo)),
        &host(HostKind::OpenCode),
    );
    assert!(matches!(other, Outcome::Unanswered { .. }), "{other:?}");
}
