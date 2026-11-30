//! Native callers of writer admission, retained after JS retirement (#557 in @nick/craft).
#![expect(clippy::unwrap_used, reason = "integration fixtures fail loudly")]
use craft_store::lock::{LOCK, with_index_lock};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, SystemTime};

struct Worker(Child);
impl Drop for Worker {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

fn old_lock(store: &Path) {
    std::fs::File::options()
        .write(true)
        .open(store.join(LOCK))
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(60))
        .unwrap();
}

#[test]
fn child_holds_lock_until_stdin_closes() {
    let Some(store) = std::env::var_os("CRAFT_LOCK_CHILD") else {
        return;
    };
    with_index_lock(Path::new(&store), || {
        old_lock(Path::new(&store));
        writeln!(std::io::stdout(), "ready").unwrap();
        std::io::stdout().flush().unwrap();
        drop(std::io::stdin().read_to_end(&mut Vec::new()));
        Ok(())
    })
    .unwrap();
}

fn holder(store: &Path) -> Worker {
    let mut worker = Worker(
        Command::new(std::env::current_exe().unwrap())
            .args([
                "child_holds_lock_until_stdin_closes",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("CRAFT_LOCK_CHILD", store)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut ready = false;
    for line in BufReader::new(worker.0.stdout.take().unwrap()).lines() {
        if line.unwrap().ends_with("ready") {
            ready = true;
            break;
        }
    }
    assert!(ready, "child never acquired the lock");
    worker
}

#[test]
fn a_killed_owner_does_not_block_recovery() {
    let dir = tempfile::tempdir().unwrap();
    let mut child = holder(dir.path());
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    with_index_lock(dir.path(), || Ok(())).unwrap();
}

#[cfg(unix)]
#[test]
fn a_stopped_owner_excludes_contenders_until_killed() {
    use nix::{
        sys::signal::{Signal, kill},
        unistd::Pid,
    };
    use std::sync::atomic::{AtomicBool, Ordering};
    let dir = tempfile::tempdir().unwrap();
    let mut child = holder(dir.path());
    let pid = Pid::from_raw(i32::try_from(child.0.id()).unwrap());
    kill(pid, Signal::SIGSTOP).unwrap();
    let killed = AtomicBool::new(false);
    std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(150));
            killed.store(true, Ordering::SeqCst);
            kill(pid, Signal::SIGKILL).unwrap();
            child.0.wait().unwrap();
        });
        with_index_lock(dir.path(), || {
            assert!(killed.load(Ordering::SeqCst));
            Ok(())
        })
        .unwrap();
    });
}

#[test]
fn three_contenders_do_not_overlap_while_the_legacy_lock_looks_stale() {
    use std::sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    };
    let dir = tempfile::tempdir().unwrap();
    let barrier = Barrier::new(3);
    let active = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..3 {
            scope.spawn(|| {
                barrier.wait();
                for _ in 0..5 {
                    with_index_lock(dir.path(), || {
                        assert_eq!(active.fetch_add(1, Ordering::SeqCst), 0);
                        old_lock(dir.path());
                        std::thread::sleep(Duration::from_millis(5));
                        assert_eq!(active.fetch_sub(1, Ordering::SeqCst), 1);
                        Ok(())
                    })
                    .unwrap();
                }
            });
        }
    });
}
