//! semgrep starts without the caller's `PYTHONPATH` and `PYTHONHOME`, the rest of its environment
//! passed through (realm @nick/craft, node #744). The gate runs in a child of this test binary,
//! given the variables to inherit.

use std::process::Command;

use super::unanswered_tests::{BUDGET, rust_gate};

/// What [`semgrep_sees_no_python_redirection`] runs this binary again with, to run the gate.
const CHILD: &str = "CRAFT_SEMGREP_ENV_CHILD";

/// The caller's variables left out of semgrep's environment.
const REDIRECTS: [(&str, &str); 2] = [
    ("PYTHONPATH", "/nonexistent/site-packages"),
    ("PYTHONHOME", "/nonexistent"),
];

/// The caller's variables that reach semgrep: one of its own and a Python one that only narrows
/// its imports.
const KEPT: [(&str, &str); 2] = [("CRAFT_SEMGREP_KEPT", "kept"), ("PYTHONNOUSERSITE", "1")];

/// A semgrep that dies naming a variable it was given that it should not have been, or one it
/// was not given that it should have been, and otherwise answers with a clean scan. Only shell
/// builtins: the gate's PATH is the stubs'.
const SEMGREP: &str = r#"for v in PYTHONPATH PYTHONHOME; do
  eval "given=\${$v+x}"
  if [ -n "$given" ]; then echo "$v reached semgrep" >&2; exit 2; fi
done
if [ "$CRAFT_SEMGREP_KEPT" != kept ]; then echo "CRAFT_SEMGREP_KEPT did not reach semgrep" >&2; exit 2; fi
if [ "$PYTHONNOUSERSITE" != 1 ]; then echo "PYTHONNOUSERSITE did not reach semgrep" >&2; exit 2; fi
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
        .envs(KEPT)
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
