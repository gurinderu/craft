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
