//! A process a test started, told apart from whatever process holds its pid later. A pid alone may
//! name another process once its own was reaped — on a shared machine, someone else's —, so a test
//! starts its scripts with a mark of its own in their environment ([`marked`]) and signals a pid
//! only while `/proc` shows that mark on it ([`stop_if_ours`]); a `/proc` it cannot read is
//! unknown, never gone. Linux only: the mark is read in `/proc`.

use std::io::Read;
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
/// inside its exec, whose environment reads empty, is read again, and an exec that lands on the
/// read cuts nothing off it ([`whole`]).
///
/// # Errors
/// When `/proc` could not be read for a reason other than the process being gone: unknown.
pub fn seen(pid: i32, mark: &str) -> std::io::Result<Seen> {
    seen_through(pid, mark, |environ| environ)
}

/// [`seen`], the process's environment read through what `through` makes of its open file: a test
/// puts an exec amid the reading there.
fn seen_through<R: Read>(
    pid: i32,
    mark: &str,
    through: impl Fn(std::fs::File) -> R,
) -> std::io::Result<Seen> {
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
        match whole(|| std::fs::File::open(format!("/proc/{pid}/environ")).map(&through)) {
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
    Ok(if carries(&environ, mark) {
        Seen::Ours
    } else {
        Seen::Other
    })
}

/// An environment in one read of what `open` gives. The descriptor is of the memory the process had
/// when it was opened, and once an exec replaces that memory it reads as ended: taken by several
/// reads, as `std::fs::read` takes it, an environment an exec lands amid comes back cut, its mark
/// gone, and the test's process would pass for another's (realm @nick/craft, node #1125). One read
/// keeps that memory until it is done, so it gives all of it or nothing; one that fills the buffer
/// may have left some, and is made again on a fresh open with a larger buffer, which the kernel's
/// own limit on an environment bounds.
fn whole<R: Read>(open: impl Fn() -> std::io::Result<R>) -> std::io::Result<Vec<u8>> {
    let mut size = ONE_READ;
    loop {
        let mut environ = vec![0; size];
        let given = open()?.read(&mut environ)?;
        if given < size {
            environ.truncate(given);
            return Ok(environ);
        }
        size *= 4;
    }
}

/// What [`whole`] asks for at first: more than most environments hold.
const ONE_READ: usize = 256 * 1024;

/// Whether `environ` has the variable with this very mark, its closing NUL included: another mark
/// this one only begins is not it, wherever the bytes end. A bash that is starting writes NUL over
/// the `=` of each variable while it takes it in, so the mark after a NUL counts as well (realm
/// @nick/craft, node #1127): known at once, where reading again would need the same shape told
/// apart first. The mark itself is compared whole either way.
fn carries(environ: &[u8], mark: &str) -> bool {
    let want = format!("{MARK}={mark}\0");
    let (name, value) = (format!("{MARK}\0"), format!("{mark}\0"));
    let vars: Vec<&[u8]> = environ.split_inclusive(|b| *b == 0).collect();
    vars.contains(&want.as_bytes())
        || vars
            .windows(2)
            .any(|v| v == [name.as_bytes(), value.as_bytes()])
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

/// [`outliving`], each of the test's processes `pids` names first given up to `bound` to go — a
/// loaded host may take that long to run a dying process's exit; a pid that reads gone, another's
/// or unknown is not waited on.
#[must_use]
pub fn outliving_after(pids: &[i32], mark: &str, bound: std::time::Duration) -> Vec<String> {
    let until = std::time::Instant::now() + bound;
    for &pid in pids {
        while matches!(seen(pid, mark), Ok(Seen::Ours)) && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }
    outliving(pids, mark)
}

/// A process of the test's that ends within the bound is not outliving, nor is another's, which
/// is never signalled however long it runs; one of the test's still running past it is killed.
#[test]
fn only_the_test_s_process_still_running_past_the_bound_is_outliving() {
    let mark = fresh();
    let mut ending = Command::new("sleep")
        .arg("0.3")
        .env(MARK, &mark)
        .spawn()
        .expect("sh starts");
    let mut other = Command::new("sleep")
        .arg("30")
        .spawn()
        .expect("sleep starts");
    let mut staying = Command::new("sleep")
        .arg("30")
        .env(MARK, &mark)
        .spawn()
        .expect("sleep starts");
    let (e, o, s) = (
        ending.id().cast_signed(),
        other.id().cast_signed(),
        staying.id().cast_signed(),
    );
    let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let execed = |pid: i32, name: &str| {
        std::fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|c| c.trim() == name)
    };
    while !(execed(e, "sleep") && execed(o, "sleep") && execed(s, "sleep"))
        && std::time::Instant::now() < until
    {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    // The ending one is reaped as it ends, as a host's parent reaps it.
    let reaper = std::thread::spawn(move || ending.wait());
    let outlived = outliving_after(&[e, o], &mark, std::time::Duration::from_secs(10));
    let late = outliving_after(&[s], &mark, std::time::Duration::from_millis(200));
    let other_ran = other.try_wait().expect("waitable").is_none();
    let _killed = other.kill();
    let _reaped = (other.wait(), reaper.join());
    let staying_ended = staying.wait().expect("reaped");
    assert!(outlived.is_empty(), "{outlived:?}");
    assert!(other_ran, "a process without the mark was signalled");
    assert_eq!(late, [format!("{s} still ran (killed)")]);
    assert!(!staying_ended.success(), "the marked process was killed");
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

/// The environment of a process that execs as soon as the first read of it is done.
struct ExecsAfterARead<'a> {
    environ: std::fs::File,
    child: &'a std::cell::RefCell<std::process::Child>,
}

impl Read for ExecsAfterARead<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        let given = self.environ.read(into)?;
        let mut child = self.child.borrow_mut();
        // Its stdin closed, the shell goes on to its exec.
        if child.stdin.take().is_some() {
            let comm = format!("/proc/{}/comm", child.id());
            let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
            while std::fs::read_to_string(&comm)?.trim() != "sleep" {
                if std::time::Instant::now() > until {
                    return Err(std::io::Error::other("the shell never execed"));
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        Ok(given)
    }
}

/// An exec that lands amid the reading of an environment takes nothing off it: the test's process
/// still reads as its own, and one under another mark as another's (realm @nick/craft, node #1125).
/// The process is given an environment of its own, whatever the tests run in, so that one read takes
/// all of it.
#[test]
fn an_exec_amid_the_reading_leaves_each_process_what_it_is() {
    let (mark, others) = (fresh(), fresh());
    for (carried, expected) in [(&mark, Seen::Ours), (&others, Seen::Other)] {
        let mut child = Command::new("sh")
            .args(["-c", "echo ready; read -r _; exec sleep 30"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            // Before the mark, as the environment is laid in name order: a first short read ends
            // inside it.
            .env("A", "a".repeat(64 * 1024))
            .env(MARK, carried)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("sh starts");
        let pid = child.id().cast_signed();
        let mut ready = [0; 6];
        let said = child.stdout.take().expect("piped").read_exact(&mut ready);
        let child = std::cell::RefCell::new(child);
        let amid = seen_through(pid, &mark, |environ| ExecsAfterARead {
            environ,
            child: &child,
        });
        let mut child = child.into_inner();
        let execed = child.stdin.is_none();
        let after = seen(pid, &mark);
        let _ended = (child.kill(), child.wait());
        said.expect("the shell says it runs");
        assert!(execed, "no exec landed amid the reading");
        assert_eq!(amid.expect("readable"), expected, "read amid the exec");
        assert_eq!(after.expect("readable"), expected, "read after it");
    }
}

/// An environment past the first read's size is read whole: the mark at its end is found.
#[test]
fn an_environment_larger_than_one_read_is_read_whole() {
    let mark = fresh();
    let environ = format!("A={}\0{MARK}={mark}\0", "a".repeat(ONE_READ * 5));
    let read = whole(|| Ok(environ.as_bytes())).expect("readable");
    assert_eq!(read.len(), environ.len());
    assert!(carries(&read, &mark));
}

/// Another's mark that this one begins or ends is not taken for it, whole or with its end missing,
/// nor is the mark in a variable whose name only ends in the mark's: so too where a starting bash
/// has the `=` hidden.
#[test]
fn a_mark_or_a_name_only_partly_the_same_is_not_carried() {
    for sign in ['=', '\0'] {
        let environ = format!("A=1\0{MARK}{sign}7-9-12\0B=2\0");
        assert!(carries(environ.as_bytes(), "7-9-12"), "{environ:?}");
        assert!(!carries(environ.as_bytes(), "7-9-1"), "{environ:?}");
        assert!(!carries(environ.as_bytes(), "9-12"), "{environ:?}");
        let cut = environ.find("2\0B").expect("the mark's last digit");
        assert!(!carries(&environ.as_bytes()[..cut], "7-9-1"), "{environ:?}");
        let longer = format!("A=1\0X{MARK}{sign}7-9-12\0B=2\0");
        assert!(!carries(longer.as_bytes(), "7-9-12"), "{longer:?}");
    }
}

/// A process whose mark a starting bash has hidden is still told by it: the test's as its own, one
/// under another mark as another's (realm @nick/craft, node #1127).
#[test]
fn a_mark_hidden_by_a_starting_bash_still_tells_whose_the_process_is() {
    let (mark, others) = (fresh(), fresh());
    for (carried, expected) in [(&mark, Seen::Ours), (&others, Seen::Other)] {
        let environ = format!("A=1\0{MARK}\0{carried}\0B=2\0");
        // Any live process: what is read of it is the text above.
        let pid = std::process::id().cast_signed();
        let now = seen_through(pid, &mark, |_| environ.as_bytes());
        assert_eq!(now.expect("readable"), expected);
    }
}
