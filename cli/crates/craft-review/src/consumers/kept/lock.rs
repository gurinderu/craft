//! A key's lock while a run asks the graph of it (realm @nick/craft, node #89): the system's own
//! lock on a file of the key's name, held until dropped and let go by the system when its run
//! ends however it ends, so no run ever takes it over from one standing still.

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::cancel::Cancel;

/// How often a lock another run holds is tried again.
const POLL: Duration = Duration::from_millis(100);

/// The lock of the file `name` under `locks`, waited for until `wait` has passed or `cancel` is;
/// `None` when it is not had by then or cannot be made.
pub(super) fn locked(locks: &Path, name: &str, wait: Duration, cancel: &Cancel) -> Option<File> {
    if cancel.is_cancelled() {
        return None;
    }
    craft_store::home_dir::create_dir_all(locks).ok()?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(locks.join(format!("{name}.lock")))
        .ok()?;
    let until = Instant::now() + wait;
    loop {
        if cancel.is_cancelled() {
            return None;
        }
        match file.try_lock() {
            Ok(()) => return Some(file),
            Err(TryLockError::WouldBlock) if Instant::now() < until => {
                std::thread::sleep(POLL);
            }
            Err(_) => return None,
        }
    }
}

#[cfg(test)]
#[path = "lock_tests.rs"]
mod tests;
