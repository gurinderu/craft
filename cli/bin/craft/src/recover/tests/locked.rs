//! What a recovery does under the run's step lock, observed from another handle on its file.

use std::cell::RefCell;
use std::path::Path;

use craft_review::filing::{Call, WriteError, Writer};
use serde_json::Value;

/// Whether another handle on `run`'s lock finds it held; false when it has no lock file.
pub(super) fn locked(run: &Path) -> bool {
    let Ok(lock) = std::fs::File::open(craft_step::claude::lock::file(run)) else {
        return false;
    };
    matches!(lock.try_lock(), Err(std::fs::TryLockError::WouldBlock))
}

/// A writer saying, for each write it passes on to `inner`, whether `run`'s lock was held then.
pub(super) struct Watched<'a> {
    pub(super) run: &'a Path,
    pub(super) inner: &'a dyn Writer,
    pub(super) held: RefCell<Vec<bool>>,
}

impl Writer for Watched<'_> {
    fn write(&self, call: &Call<'_>) -> Result<Value, WriteError> {
        self.held.borrow_mut().push(locked(self.run));
        self.inner.write(call)
    }
}
