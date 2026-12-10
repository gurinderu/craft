//! A child a test stops with SIGINT, started with SIGINT at its default action whatever the test
//! process inherited: a test runner started as a background job (`&`) has SIGINT ignored, every
//! child inherits that across exec, and a SIGINT sent to it then does nothing. A shell wrapper
//! cannot undo it: a non-interactive shell may not reset a signal ignored on its entry.

use std::process::Command;

/// Has `cmd`'s child take SIGINT at its default action.
#[expect(
    unsafe_code,
    reason = "a hook between fork and exec is unsafe; std has no way to reset a signal's action"
)]
pub fn default_sigint(cmd: &mut Command) -> &mut Command {
    use nix::sys::signal::{SigHandler, Signal, signal};
    use std::os::unix::process::CommandExt;
    let hook = || {
        // SAFETY: SIG_DFL installs no handler, so no handler's safety is at stake.
        unsafe { signal(Signal::SIGINT, SigHandler::SigDfl) }
            .map(drop)
            .map_err(std::io::Error::from)
    };
    // SAFETY: the hook runs in the forked child before exec and only calls signal(2) — sigaction(2)
    // underneath on Linux —, which POSIX lists as async-signal-safe: it allocates nothing and
    // touches no lock.
    unsafe { cmd.pre_exec(hook) }
}
