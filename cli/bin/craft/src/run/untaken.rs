//! A resume the binary answered with a refusal, its step having taken nothing of the run: the
//! run's state and its filing (`filing.json`, which a review's resume re-files and opens a segment
//! in before its step may refuse) are as they were before the step, and it failed on no file it
//! read or wrote. It is no step whose response was lost, so the loop answers it as the refusal it
//! is rather than recover the run, filing nothing and marking nothing; a step that changed either
//! before it failed — an opened segment a stop must be filed under — or that could not read or
//! write a file, is recovered as a lost one.

use std::path::Path;

/// A resume's error, its step having left the run's state as it found it. Said as the error is.
#[derive(Debug)]
pub(crate) struct Untaken(pub(crate) anyhow::Error);

impl std::fmt::Display for Untaken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:#}", self.0)
    }
}

impl std::error::Error for Untaken {}

/// What a step may write before it refuses: the run's state and its filing.
const TAKEN: [&str; 2] = ["state.json", "filing.json"];

/// The run's state and filing as they stand, each `None` when there is none.
fn state_of(run: &Path) -> [Option<Vec<u8>>; 2] {
    TAKEN.map(|f| std::fs::read(run.join(f)).ok())
}

/// A resume's `step` over the run in `run`: an error it ends with, the run's state left as it
/// found it — its state and its filing — and no file failing it, made [`Untaken`]; any other
/// outcome as it is.
///
/// # Errors
/// As `step`.
pub(crate) fn resumed<T>(
    run: &Path,
    step: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    let before = state_of(run);
    step().map_err(|e| {
        let on_a_file = e.chain().any(<dyn std::error::Error>::is::<std::io::Error>);
        if state_of(run) == before && !on_a_file {
            Untaken(e).into()
        } else {
            e
        }
    })
}

/// The `T` an error is, or that the error an [`Untaken`] holds is.
pub(crate) fn as_cause<T>(e: &anyhow::Error) -> Option<&T>
where
    T: std::fmt::Display + std::fmt::Debug + Send + Sync + 'static,
{
    e.downcast_ref::<T>().or_else(|| {
        e.downcast_ref::<Untaken>()
            .and_then(|u| u.0.downcast_ref::<T>())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_that_left_the_state_as_it_was_is_untaken_and_said_as_it_was() {
        let run = tempfile::tempdir().unwrap();
        std::fs::write(run.path().join("state.json"), "{}").unwrap();
        let e = resumed::<()>(run.path(), || anyhow::bail!("refused")).unwrap_err();
        assert!(e.is::<Untaken>());
        assert_eq!(format!("{e:#}"), "refused");
        let changed = resumed::<()>(run.path(), || {
            std::fs::write(run.path().join("state.json"), "{\"a\":1}").unwrap();
            anyhow::bail!("lost")
        })
        .unwrap_err();
        assert!(!changed.is::<Untaken>(), "{changed:#}");
        let unwritten = resumed::<()>(run.path(), || {
            Err(anyhow::Error::new(std::io::Error::other("read-only"))
                .context("writing state.json.tmp"))
        })
        .unwrap_err();
        assert!(!unwritten.is::<Untaken>(), "{unwritten:#}");
        // A filing the step changed — a segment opened, a stop to be filed under it — is taken.
        let filed = resumed::<()>(run.path(), || {
            std::fs::write(run.path().join("filing.json"), "{\"segment\":\"s2\"}").unwrap();
            anyhow::bail!("refused after the filing moved on")
        })
        .unwrap_err();
        assert!(!filed.is::<Untaken>(), "{filed:#}");
        // A review step's own error, its causes kept: one that failed on a file is taken.
        let review = resumed::<()>(run.path(), || {
            Err(anyhow::Error::new(craft_review::Error::State(
                craft_review::state::StateError::Unwritable {
                    path: run.path().join("state.json.tmp"),
                    source: std::io::Error::other("read-only"),
                },
            )))
        })
        .unwrap_err();
        assert!(!review.is::<Untaken>(), "{review:#}");
        assert_eq!(resumed(run.path(), || Ok(3)).unwrap(), 3);
        let inner = Untaken(craft_triage::TriageError::Done("/r".into()).into()).into();
        assert!(as_cause::<craft_triage::TriageError>(&inner).is_some());
        assert!(as_cause::<craft_audit::AuditError>(&inner).is_none());
    }
}
