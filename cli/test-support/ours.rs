//! A process a test started, told apart from whatever process holds its pid later. A pid alone may
//! name another process once its own was reaped — on a shared machine, someone else's —, so a test
//! starts its scripts with a mark of its own in their environment ([`marked`]) and signals a pid
//! only while `/proc` shows that mark on it ([`stop_if_ours`]); a `/proc` it cannot read is
//! unknown, never gone. Linux only: the mark is read in `/proc`.

use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// The variable a test's processes carry its mark in.
pub const MARK: &str = "CRAFT_TEST_MARK";

/// What a pid names now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// No process, or a zombie: dead.
    Gone,
    /// A live process carrying the test's mark.
    Ours,
    /// A live process without it: the pid reused by another.
    Other,
}

/// A mark no other test's processes carry: this process, the time and a count.
#[must_use]
pub fn fresh() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!(
        "{}-{nanos}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// A shell script running `body` under `mark`: it execs itself again with the mark in its
/// environment first, so the mark is in `/proc` for its own pid and every process it starts.
#[must_use]
pub fn marked(mark: &str, body: &str) -> String {
    format!(
        "#!/bin/sh\n[ \"${MARK}\" = '{mark}' ] || exec env {MARK}='{mark}' \"$0\" \"$@\"\n{body}"
    )
}

/// What `pid` names now, for a test whose processes carry `mark`. A child between its fork and its
/// exec shows its parent's environment: read a process once it ran, as a pid it wrote says; one
/// inside its exec, whose environment reads empty, is read again.
///
/// # Errors
/// When `/proc` could not be read for a reason other than the process being gone: unknown.
pub fn seen(pid: i32, mark: &str) -> std::io::Result<Seen> {
    let gone = |e: &std::io::Error| {
        e.kind() == std::io::ErrorKind::NotFound || e.raw_os_error() == Some(ESRCH)
    };
    let stat = match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s,
        Err(e) if gone(&e) => return Ok(Seen::Gone),
        Err(e) => return Err(e),
    };
    if stat
        .rsplit(')')
        .next()
        .is_some_and(|r| r.trim_start().starts_with('Z'))
    {
        return Ok(Seen::Gone);
    }
    // A process in the middle of its exec has its new name but not yet its environment, which
    // reads empty for that moment: read again, up to a bound past which it is unknown.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(2);
    let environ = loop {
        match std::fs::read(format!("/proc/{pid}/environ")) {
            Ok(e) if !e.is_empty() => break e,
            Ok(_) if std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Ok(_) => {
                return Err(std::io::Error::other(
                    "its environment stayed empty, as in the middle of an exec",
                ));
            }
            Err(e) if gone(&e) => return Ok(Seen::Gone),
            // Another user's process: never ours.
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Ok(Seen::Other),
            Err(e) => return Err(e),
        }
    };
    let want = format!("{MARK}={mark}");
    Ok(
        if environ.split(|b| *b == 0).any(|v| v == want.as_bytes()) {
            Seen::Ours
        } else {
            Seen::Other
        },
    )
}

/// `ESRCH`, which `/proc` answers for a process that went while it was read.
const ESRCH: i32 = 3;

/// What `pid` named, a process of the test's (`mark`) killed: a test leaves nothing of its own
/// running, and signals nothing else.
///
/// # Errors
/// As [`seen`]: `/proc` could not tell, and nothing was signalled.
pub fn stop_if_ours(pid: i32, mark: &str) -> std::io::Result<Seen> {
    let now = seen(pid, mark)?;
    if now == Seen::Ours {
        let _killed = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    Ok(now)
}

/// The pids of the processes `pids` names, one a line, that were the test's (`mark`) and still
/// ran — each killed — or that `/proc` could not tell; every one is looked at before the caller
/// asserts, so a failure leaves nothing of the test's running.
#[must_use]
pub fn outliving(pids: &[i32], mark: &str) -> Vec<String> {
    pids.iter()
        .filter_map(|&pid| match stop_if_ours(pid, mark) {
            Ok(Seen::Ours) => Some(format!("{pid} still ran (killed)")),
            Ok(Seen::Gone | Seen::Other) => None,
            Err(e) => Some(format!("{pid}: /proc could not tell ({e})")),
        })
        .collect()
}

/// A process without the mark is never signalled, one with it is, and one reaped reads as gone.
#[test]
fn only_a_process_carrying_the_mark_is_signalled() {
    let mark = fresh();
    let spawn = |env: Option<&str>| {
        let mut c = Command::new("sleep");
        c.arg("30");
        if let Some(m) = env {
            c.env(MARK, m);
        }
        c.spawn().expect("sleep starts")
    };
    let mut other = spawn(None);
    let mut ours = spawn(Some(&mark));
    let (o, m) = (other.id().cast_signed(), ours.id().cast_signed());
    // Between its fork and its exec a child shows its parent's environment: wait for both execs.
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let execed = |pid: i32| {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == "sleep")
    };
    while !(execed(o) && execed(m)) && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let outlived = outliving(&[o, m], &mark);
    let other_ran = other.try_wait().expect("waitable").is_none();
    let _killed = other.kill();
    let _reaped = other.wait();
    let ours_ended = ours.wait().expect("reaped");
    assert_eq!(outlived, [format!("{m} still ran (killed)")]);
    assert!(other_ran, "a process without the mark was signalled");
    assert!(!ours_ended.success(), "the marked process was killed");
    assert_eq!(seen(m, &mark).expect("readable"), Seen::Gone);
}
