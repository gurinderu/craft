//! semgrep runs without the caller's Python redirections: a dev shell of another project that sets
//! `PYTHONPATH` for its own Python makes semgrep's interpreter import that project's packages and
//! die before it prints its JSON, leaving the track unknown for a cause in the environment, not
//! the code. The rest of the caller's environment still reaches it. The variables have to be in
//! the environment the gate inherits, so the gate runs in a child of this test binary given them.

use std::process::Command;

use super::unanswered_tests::{BUDGET, rust_gate};

/// What [`semgrep_sees_no_python_redirection`] runs this binary again with, to run the gate.
const CHILD: &str = "CRAFT_SEMGREP_ENV_CHILD";

/// A variable of the caller's that is no Python one: it reaches semgrep.
const KEPT: &str = "CRAFT_SEMGREP_KEPT";

/// The variables a foreign interpreter's imports are redirected by, as the caller sets them.
const REDIRECTS: [(&str, &str); 5] = [
    ("PYTHONPATH", "/nonexistent/site-packages"),
    ("PYTHONHOME", "/nonexistent"),
    ("PYTHONSTARTUP", "/nonexistent/startup.py"),
    ("PYTHONUSERBASE", "/nonexistent/user"),
    ("PYTHONNOUSERSITE", "1"),
];

/// A semgrep that dies naming any redirection it was given, or a caller's variable it was not,
/// and otherwise answers with a clean scan. Only shell builtins: the gate's PATH is the stubs'.
const SEMGREP: &str = r#"for v in PYTHONPATH PYTHONHOME PYTHONSTARTUP PYTHONUSERBASE PYTHONNOUSERSITE; do
  eval "given=\${$v+x}"
  if [ -n "$given" ]; then echo "$v reached semgrep" >&2; exit 2; fi
done
if [ "$CRAFT_SEMGREP_KEPT" != kept ]; then echo "the caller's environment did not reach semgrep" >&2; exit 2; fi
printf '%s\n' '{"results":[],"errors":[],"paths":{"scanned":["src/lib.rs"]}}'"#;

#[test]
fn the_gate_in_a_python_dev_shell() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let gate = rust_gate(Some(SEMGREP), BUDGET);
    let t = &gate.tracks[0];
    assert!(t.unanswered.is_empty(), "{:?}", t.unanswered);
}

#[test]
fn semgrep_sees_no_python_redirection() {
    let ran = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "gate::semgrep_env_tests::the_gate_in_a_python_dev_shell",
            "--test-threads=1",
        ])
        .env(CHILD, "1")
        .env(KEPT, "kept")
        .envs(REDIRECTS)
        .output()
        .unwrap();
    let (out, err) = (
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr),
    );
    assert!(ran.status.success(), "{out}\n{err}");
    // The child ran the gate, not an empty filter.
    assert!(out.contains("1 passed"), "{out}");
}
