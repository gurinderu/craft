//! Whether a process a test killed is gone, and the pid it is known by. A killed child whose own
//! parent died with it is reparented to init, or to a subreaper the test runner sits under, and
//! stays a zombie until that one reaps it, which may be late or never: it still answers a null
//! signal, so a zombie counts as gone. A zombie is read in `/proc`, so on Linux only; elsewhere
//! only a reaped process reads as gone.

use std::path::Path;
use std::time::{Duration, Instant};

/// How long a killed process is looked for before it reads as alive: a loaded host may take this
/// long to run a dying process's exit.
const DYING: Duration = Duration::from_secs(10);

/// The pid a process wrote into `file` — written whole by a rename into place —, waited for up to
/// `bound`; `None` when it was not there by then.
pub fn pid_written(file: &Path, bound: Duration) -> Option<i32> {
    let until = Instant::now() + bound;
    loop {
        if let Ok(said) = std::fs::read_to_string(file) {
            return Some(said.trim().parse().expect("a pid written whole"));
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether `pid` is a zombie: dead, waiting for its parent to reap it.
pub fn zombie(pid: i32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| {
        s.rsplit(')')
            .next()
            .is_some_and(|r| r.trim_start().starts_with('Z'))
    })
}

/// Whether `pid` is gone — reaped, or a zombie —, looked for up to [`DYING`].
pub fn gone(pid: i32) -> bool {
    let until = Instant::now() + DYING;
    loop {
        if zombie(pid) || nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None).is_err() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
