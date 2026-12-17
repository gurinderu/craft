//! A test's tool that never answers ends once the test that started it is killed from outside, a
//! kill that skips the test's own cleanup (realm @nick/craft, node #1043). The gate runs in a child
//! of this test binary, killed with SIGKILL while its semgrep hangs.

use std::process::{Command, Stdio};
use std::time::Duration;

use nix::sys::signal::{Signal, killpg};
use nix::unistd::Pid;

use super::tests::HANGS;
use super::unanswered_tests::rust_gate;
use crate::gone::{gone, pid_written};

/// What [`a_hanging_tool_ends_once_its_test_is_killed`] runs this binary again with: the file the
/// child's semgrep writes its pid into.
const CHILD: &str = "CRAFT_HANG_CHILD_PID";

#[test]
fn the_gate_with_a_semgrep_that_hangs() {
    let Some(file) = std::env::var_os(CHILD) else {
        return;
    };
    let file = std::path::Path::new(&file).display();
    let semgrep = format!("echo $$ > '{file}.tmp'; /bin/mv '{file}.tmp' '{file}'; {HANGS}");
    rust_gate(Some(&semgrep), Duration::from_secs(120));
}

#[test]
fn a_hanging_tool_ends_once_its_test_is_killed() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("semgrep.pid");
    // The child's own temporary directories, which its kill leaves behind, go with this one.
    let mut test = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "gate::hang_tests::the_gate_with_a_semgrep_that_hangs",
            "--test-threads=1",
        ])
        .env(CHILD, &file)
        .env("TMPDIR", d.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let tool = pid_written(&file, Duration::from_secs(60));
    test.kill().unwrap();
    test.wait().unwrap();
    let tool = tool.expect("the gate started semgrep");
    if !gone(tool) {
        killpg(Pid::from_raw(tool), Signal::SIGKILL).unwrap_or(());
        panic!("semgrep ({tool}) outlived its killed test");
    }
}
