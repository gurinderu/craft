//! The native process identity the store's writer admission stands on, on every shipped native
//! platform (realm @nick/craft, node #563): a live process has one, stable while it lives; one that
//! exited has none; PID 0 is refused. CI's `store-native` job runs this on macOS and Windows.

use std::io::Read;
use std::process::{Child, Command, Stdio};

use craft_store::process_identity::query;

/// The test the child process runs: it blocks on its stdin until the parent closes it.
const CHILD: &str = "a_child_that_waits_on_its_stdin";
const CHILD_ENV: &str = "CRAFT_IDENTITY_CHILD";

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

#[test]
fn a_child_that_waits_on_its_stdin() {
    if std::env::var_os(CHILD_ENV).is_some() {
        let mut sink = Vec::new();
        drop(std::io::stdin().read_to_end(&mut sink));
    }
}

#[test]
fn a_live_process_has_one_stable_identity_an_exited_one_none_and_pid_zero_is_refused() {
    let own = query(std::process::id()).unwrap().unwrap();
    assert!(own.starts_with("v1_") && own.len() == 52, "{own}");
    assert_eq!(query(std::process::id()).unwrap().unwrap(), own, "stable");
    let mut child = ChildGuard(
        Command::new(std::env::current_exe().unwrap())
            .args([CHILD, "--exact", "--nocapture", "--test-threads=1"])
            .env(CHILD_ENV, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pid = child.0.id();
    let live = query(pid).unwrap().unwrap();
    assert_ne!((pid, &live), (std::process::id(), &own));
    assert_eq!(query(pid).unwrap().unwrap(), live, "stable child identity");
    assert_eq!(live.get(..35).unwrap(), own.get(..35).unwrap(), "one boot");
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    assert_eq!(query(pid).unwrap(), None, "an exited process has none");
    query(0).unwrap_err();
}
