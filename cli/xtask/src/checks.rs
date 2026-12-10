//! The repository checks moved from `integrations/shared/check-*.mjs`, each run as `cargo xtask <name>` over the
//! repository root: its lines on `out` and `err`, its exit code returned.

use std::io::{self, Write};
use std::path::Path;

use crate::cli::USAGE;
use crate::{
    delivery_parity, evals, js_boundary, js_scope, mutation_floor, skill_examples, skills,
    workflow_size, workflows,
};

/// One check: the root, the arguments after its name, where its lines go; its exit code.
pub type Run = fn(&Path, &[String], &mut dyn Write, &mut dyn Write) -> io::Result<u8>;

pub const CHECKS: &[(&str, Run)] = &[
    (js_boundary::NAME, js_boundary::run),
    (js_scope::NAME, js_scope::run),
    (workflow_size::NAME, workflow_size::run),
    (evals::NAME, evals::run),
    (mutation_floor::NAME, mutation_floor::run),
    (skills::NAME, skills::run),
    (skill_examples::NAME, skill_examples::run),
    (delivery_parity::NAME, delivery_parity::run),
    (workflows::NAME, workflows::run),
];

/// The check named `name`.
pub fn find(name: &str) -> Option<Run> {
    CHECKS.iter().find(|(n, _)| *n == name).map(|(_, run)| *run)
}

/// For a check that takes no arguments: `Some(USAGE)`, said on `err`, when it was given some.
pub fn no_arguments(name: &str, args: &[String], err: &mut dyn Write) -> io::Result<Option<u8>> {
    if args.is_empty() {
        return Ok(None);
    }
    writeln!(
        err,
        "{name}: takes no arguments, given {}; usage: cargo xtask {name}",
        args.join(" ")
    )?;
    Ok(Some(USAGE))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{CHECKS, no_arguments};
    use crate::allowlist::forms::XTASK_CHECKS;
    use crate::cli::USAGE;

    #[test]
    fn every_check_is_one_a_gate_step_may_run_and_back() {
        let run: BTreeSet<&str> = CHECKS.iter().map(|(n, _)| *n).collect();
        let allowed: BTreeSet<&str> = XTASK_CHECKS
            .iter()
            .copied()
            .filter(|c| *c != "gate-steps")
            .collect();
        assert_eq!(run, allowed);
    }

    /// Each name runs its own check: every check names itself when it refuses arguments it does not take, so a
    /// table pairing a name with another check's run says the other name.
    #[test]
    fn each_name_dispatches_to_the_check_of_that_name() {
        let root = tempfile::tempdir().unwrap();
        let args = ["--no-such".to_owned(), "x".to_owned(), "y".to_owned()];
        for (name, _) in CHECKS {
            let run = super::find(name).unwrap();
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = run(root.path(), &args, &mut out, &mut err).unwrap();
            let said = String::from_utf8(err).unwrap();
            assert_eq!(code, USAGE, "{name}: {said}");
            assert!(
                said.starts_with(&format!("{name}: ")),
                "{name} ran another check: {said}"
            );
        }
    }

    #[test]
    fn a_check_is_found_by_its_name_and_only_a_check() {
        assert!(super::find("check-skills").is_some());
        assert!(super::find("gate-steps").is_none());
        assert!(super::find("check").is_none());
    }

    #[test]
    fn a_check_without_arguments_refuses_some() {
        let mut err = Vec::new();
        assert_eq!(no_arguments("c", &[], &mut err).unwrap(), None);
        assert!(err.is_empty());
        let given = ["x".to_owned()];
        assert_eq!(no_arguments("c", &given, &mut err).unwrap(), Some(USAGE));
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "c: takes no arguments, given x; usage: cargo xtask c\n"
        );
    }
}
