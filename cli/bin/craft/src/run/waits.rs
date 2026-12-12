//! A review's submit that waits on the change's mutants (realm @nick/craft, node #948): the join
//! waits until they end or their budget is spent, minutes a human would otherwise watch with no
//! word, so the loop says it waits as soon as the join does, and a stopping signal meanwhile
//! reaches the worker, which stops cargo-mutants, so the submit returns soon after.

use std::path::Path;
use std::time::Duration;

use craft_review::gate::mutants::{stop_waiting, waiting};

/// How often the submit's waits are looked at.
const POLL: Duration = Duration::from_millis(100);

/// What the loop hears of a submit while it runs.
pub(crate) struct Watch<'a> {
    /// The exit status of a stopping signal once one arrived.
    pub(crate) stop: &'a tokio::sync::watch::Receiver<Option<u8>>,
    /// Where the line the join says when it starts waiting goes, once.
    pub(crate) said: &'a dyn Fn(&str),
}

/// Runs `submit` of the run in `run` on a thread of its own while this one says what it waits on
/// and hands a stopping signal on to the mutants it waits for.
pub(crate) fn watched<T: Send>(
    run: &Path,
    watch: &Watch<'_>,
    submit: impl FnOnce() -> T + Send,
) -> T {
    std::thread::scope(|s| {
        let step = s.spawn(submit);
        let (mut heard, mut asked) = (false, false);
        while !step.is_finished() {
            if !heard && let Some(line) = waiting(run) {
                (watch.said)(&line);
                heard = true;
            }
            if !asked && let Some(code) = *watch.stop.borrow() {
                asked = stop_waiting(
                    run,
                    &format!("stopped with the run by a signal (exit {code})"),
                );
            }
            std::thread::sleep(POLL);
        }
        step.join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    })
}

#[cfg(test)]
#[path = "waits_tests.rs"]
mod tests;
