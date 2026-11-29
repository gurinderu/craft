//! gate-steps holds what is left in JavaScript to the listed wrappers of JavaScript tools.

use super::{JUSTFILE, repo, run};
use crate::justfile::recipes;
use crate::sources::Repo;

#[test]
fn a_check_file_that_is_no_listed_wrapper_of_javascript_tools_fails_gate_steps() {
    let mut r = repo(JUSTFILE, &[]);
    r.check_files = vec!["integrations/shared/check-a.mjs".to_owned()];
    r.scripts.insert(
        "check:a".to_owned(),
        "node integrations/shared/check-a.mjs".to_owned(),
    );
    let with_step = format!("{JUSTFILE}\n[group('gate')]\na:\n    npm run --silent check:a\n");
    let c = run(
        &Repo {
            recipes: recipes(&with_step),
            ..r
        },
        "gate lint a",
    );
    assert!(!c.passed);
    assert!(
        c.err.contains(
            "gate-steps: integrations/shared/check-a.mjs is a check written in JavaScript: "
        ),
        "{}",
        c.err
    );
}
