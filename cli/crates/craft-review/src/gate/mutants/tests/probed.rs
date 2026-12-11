//! What the `cargo mutants --version` probe says when it did not answer.

use super::super::launch::probed;
use crate::gate::runner::Ran;

#[test]
fn a_probe_the_budget_never_let_start_says_it_did_not_start_and_why() {
    let why = "the gate's 0s time budget was spent before it, with no run ended";
    assert_eq!(
        probed(Ran::NotStarted(why.into()), "cargo"),
        Err(format!("`cargo mutants --version` did not start: {why}"))
    );
    assert_eq!(
        probed(Ran::Missing, "/nix/bin/nix"),
        Err("/nix/bin/nix is not on the PATH the gate's cargo ran on".into())
    );
    assert_eq!(
        probed(
            Ran::Exited {
                ok: true,
                code: Some(0),
                out: String::new(),
                err: String::new()
            },
            "cargo"
        ),
        Ok(())
    );
}

/// Each other answer of the probe is said apart: cargo without the subcommand as not installed,
/// another failure by its last line, a hang by its limit, a run that could not start by its error.
#[test]
fn each_answer_of_the_probe_is_said_by_what_it_came_to() {
    let exited = |err: &str| Ran::Exited {
        ok: false,
        code: Some(101),
        out: String::new(),
        err: err.into(),
    };
    assert_eq!(
        probed(exited("error: no such command: `mutants`\n"), "cargo"),
        Err("cargo-mutants is not installed where the gate's cargo runs".into())
    );
    assert_eq!(
        probed(exited("warning: one\nerror: two\n"), "cargo"),
        Err("`cargo mutants --version` failed: error: two".into())
    );
    assert_eq!(
        probed(Ran::TimedOut(std::time::Duration::from_secs(7)), "cargo"),
        Err("`cargo mutants --version` did not answer in 7s".into())
    );
    assert_eq!(
        probed(Ran::Broken("denied".into()), "cargo"),
        Err("`cargo mutants --version` could not run: denied".into())
    );
}

/// The program the probe names as missing is the one it ran: nix when the gate's cargo ran in the
/// dev shell, cargo when it did not.
#[test]
fn a_missing_program_is_named_as_the_one_the_probe_ran() {
    let bin = crate::gate::tests::private_tmp::tempdir().unwrap();
    let absent = |name: &str| bin.path().join(name).display().to_string();
    let rust = ["src/lib.rs".to_owned()];
    let in_shell = super::MutantsSetup {
        nix: absent("absent-nix"),
        ..super::setup(absent("absent-cargo"))
    };
    let gate = super::passed(true);
    let (m, lines) = super::said(&(&rust, false, &gate, Ok(&in_shell), false, ""));
    assert!(!m.running());
    let nix = format!("{} is not on the PATH", absent("absent-nix"));
    assert!(lines.join(" ").contains(&nix), "{lines:?}");
    let gate = super::passed(false);
    let (m, lines) = super::said(&(&rust, false, &gate, Ok(&in_shell), false, ""));
    assert!(!m.running());
    let cargo = format!("{} is not on the PATH", absent("absent-cargo"));
    assert!(lines.join(" ").contains(&cargo), "{lines:?}");
}
