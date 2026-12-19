//! Ephemeral per-run `opencode serve` lifecycle (realm @nick/craft, nodes #985, #990, #1020, #1049).
//!
//! Starts a dedicated loopback OpenCode 2.x server with project configuration disabled and a fresh
//! per-run password, hands its `--server <url>` and auth environment to every OpenCode command of
//! the run, and stops its process group cleanly on shutdown or drop.

#[path = "server/read.rs"]
mod read;

use std::path::Path;
use std::process::Stdio;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::process::{Child, Command};
use tokio::task::JoinHandle;

use crate::process_group::{self, GroupGuard};

/// OpenCode 2.x flag that disables project-level `.opencode/` and `opencode.json(c)`.
pub const CONFIG_PROJECT_DISABLE: &str = "OPENCODE_CONFIG_PROJECT_DISABLE";
/// Compatibility alias read by older OpenCode 2.x builds to disable project configuration.
pub const DISABLE_PROJECT_CONFIG: &str = "OPENCODE_DISABLE_PROJECT_CONFIG";
/// Password environment variable read by OpenCode 2.x clients (`--server <url>`).
pub const PASSWORD_ENV: &str = "OPENCODE_PASSWORD";
/// Password environment variable read by `opencode serve` and compatible 2.x clients.
pub const SERVER_PASSWORD_ENV: &str = "OPENCODE_SERVER_PASSWORD";
/// Default bound for waiting on `opencode serve` to bind and print its loopback URL.
pub const DEFAULT_STARTUP_TIMEOUT: Duration = Duration::from_secs(30);

const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);
const KILL_REAP: Duration = Duration::from_millis(200);

/// Why craft's ephemeral OpenCode server could not start.
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    #[error("could not generate ephemeral server password: {0}")]
    Random(String),
    #[error("could not start `{command} serve`: {source}")]
    Spawn {
        command: String,
        #[source]
        source: std::io::Error,
    },
    #[error(
        "`opencode serve` exited before listening (code {code:?}): {}",
        detail(stderr, stdout)
    )]
    ExitedEarly {
        code: Option<i32>,
        stderr: String,
        stdout: String,
    },
    #[error(
        "`opencode serve` did not start listening within {timeout:?}: {}",
        detail(stderr, stdout)
    )]
    TimedOut {
        timeout: Duration,
        stderr: String,
        stdout: String,
    },
}

const fn detail<'a>(stderr: &'a str, stdout: &'a str) -> &'a str {
    if !stderr.is_empty() {
        stderr
    } else if !stdout.is_empty() {
        stdout
    } else {
        "no output"
    }
}

/// Returns `env` with OpenCode server password values replaced by `"<redacted>"` for debug output.
#[must_use]
pub fn redacted_env(env: &[(String, String)]) -> Vec<(&str, &str)> {
    env.iter()
        .map(|(k, v)| {
            let shown = if k == PASSWORD_ENV || k == SERVER_PASSWORD_ENV {
                "<redacted>"
            } else {
                v.as_str()
            };
            (k.as_str(), shown)
        })
        .collect()
}

struct Running {
    // Declared before `child` so drop stops the group while `child` still owns the pid.
    group: GroupGuard,
    child: Child,
    drains: [JoinHandle<()>; 2],
}

impl Drop for Running {
    fn drop(&mut self) {
        for drain in &self.drains {
            drain.abort();
        }
        #[cfg(not(unix))]
        let _killed = self.child.start_kill();
    }
}

/// An ephemeral loopback `opencode serve` process owned by one craft run.
pub struct Server {
    url: String,
    password: String,
    inner: Mutex<Option<Running>>,
}

impl std::fmt::Debug for Server {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Server")
            .field("url", &self.url)
            .field("pid", &self.pid())
            .finish_non_exhaustive()
    }
}

impl Server {
    /// Starts an ephemeral `opencode serve --hostname 127.0.0.1 --port 0` in `cwd` with `env`,
    /// project configuration disabled, and a fresh per-run password, waiting up to
    /// `startup_timeout` for its bound loopback URL.
    ///
    /// # Errors
    /// Returns [`ServerError`] when the binary cannot spawn, exits before printing its listening
    /// URL, or exceeds `startup_timeout` (killing the process group before returning).
    pub async fn start(
        command: &Path,
        cwd: &Path,
        env: &[(String, String)],
        startup_timeout: Duration,
    ) -> Result<Self, ServerError> {
        let password = fresh_password()?;
        let mut cmd = Command::new(command);
        cmd.args(["serve", "--hostname", "127.0.0.1", "--port", "0"])
            .current_dir(cwd)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .envs(isolation_env(&password))
            .env("CRAFT_RETRO_HOOK", "0")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        process_group::isolate(&mut cmd);

        let mut child = cmd.spawn().map_err(|source| ServerError::Spawn {
            command: command.display().to_string(),
            source,
        })?;
        let mut group = GroupGuard::new(child.id());
        let Some(stdout) = child.stdout.take() else {
            return Err(ServerError::Spawn {
                command: command.display().to_string(),
                source: std::io::Error::other("missing stdout"),
            });
        };
        let Some(stderr) = child.stderr.take() else {
            return Err(ServerError::Spawn {
                command: command.display().to_string(),
                source: std::io::Error::other("missing stderr"),
            });
        };

        let mut output = read::StartupOutput::default();
        match tokio::time::timeout(
            startup_timeout,
            read::await_url(stdout, stderr, &mut output),
        )
        .await
        {
            Ok(Some(bound)) => Ok(Self {
                url: bound.url,
                password,
                inner: Mutex::new(Some(Running {
                    group,
                    child,
                    drains: bound.drains,
                })),
            }),
            Ok(None) => {
                let code = reap_or_kill(&mut child, &mut group).await;
                Err(ServerError::ExitedEarly {
                    code,
                    stderr: scrub(&output.stderr, &password),
                    stdout: scrub(&output.stdout, &password),
                })
            }
            Err(_elapsed) => {
                kill_and_reap(&mut child, &mut group).await;
                Err(ServerError::TimedOut {
                    timeout: startup_timeout,
                    stderr: scrub(&output.stderr, &password),
                    stdout: scrub(&output.stdout, &password),
                })
            }
        }
    }

    /// The bound loopback URL (`http://127.0.0.1:<port>`) passed via `--server`.
    #[must_use]
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The server process id while still running.
    #[must_use]
    pub fn pid(&self) -> Option<u32> {
        let guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        guard.as_ref().and_then(|r| r.child.id())
    }

    /// Environment pairs every client command targeting this server must carry.
    #[must_use]
    pub fn client_env(&self) -> Vec<(String, String)> {
        isolation_env(&self.password)
    }

    /// Stops the server process group gracefully (SIGTERM, then SIGKILL after a short grace) and
    /// reaps the child. Safe to call more than once.
    pub async fn shutdown(&self) {
        let taken = self
            .inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        let Some(mut running) = taken else {
            return;
        };
        for drain in &running.drains {
            drain.abort();
        }
        #[cfg(unix)]
        let signaled = running.group.send_term();
        #[cfg(not(unix))]
        let signaled = {
            let _killed = running.child.start_kill();
            true
        };
        if !signaled
            || tokio::time::timeout(SHUTDOWN_GRACE, running.child.wait())
                .await
                .is_err()
        {
            running.group.kill_now();
            #[cfg(not(unix))]
            let _killed = running.child.start_kill();
            let _reaped = tokio::time::timeout(KILL_REAP, running.child.wait()).await;
        }
        if running.group.is_gone() {
            running.group.disarm();
        }
    }
}

fn isolation_env(password: &str) -> Vec<(String, String)> {
    vec![
        (CONFIG_PROJECT_DISABLE.to_owned(), "1".to_owned()),
        (DISABLE_PROJECT_CONFIG.to_owned(), "1".to_owned()),
        (PASSWORD_ENV.to_owned(), password.to_owned()),
        (SERVER_PASSWORD_ENV.to_owned(), password.to_owned()),
    ]
}

fn fresh_password() -> Result<String, ServerError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| ServerError::Random(e.to_string()))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn scrub(text: &str, password: &str) -> String {
    if password.is_empty() {
        text.to_owned()
    } else {
        text.replace(password, "<redacted>")
    }
}

async fn reap_or_kill(child: &mut Child, group: &mut GroupGuard) -> Option<i32> {
    if let Ok(Ok(status)) = tokio::time::timeout(SHUTDOWN_GRACE, child.wait()).await {
        if group.is_gone() {
            group.disarm();
        }
        return status.code();
    }
    kill_and_reap(child, group).await;
    None
}

async fn kill_and_reap(child: &mut Child, group: &mut GroupGuard) {
    group.kill_now();
    let _killed = child.start_kill();
    let _reaped = tokio::time::timeout(KILL_REAP, child.wait()).await;
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;
