//! What `craft review run` runs with, read from its arguments and the host's environment
//! variables, or why it cannot run: a refusal is answered before anything ran.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use craft_review::prompts::plugin_root_at;
use craft_step::stop::Driven;
use regex::Regex;

use super::host::Host;
use super::models::ThinkingTable;
use super::{HostArgs, HostKind, models};
use crate::review::find_craft_root;

/// The host's own environment variable for `what`.
fn host_env(kind: HostKind, what: &str) -> Option<String> {
    let host = match kind {
        HostKind::Codex => "CODEX",
        HostKind::Pi => "PI",
        HostKind::OpenCode => "OPENCODE",
    };
    std::env::var(format!("CRAFT_{host}_{what}")).ok()
}

/// The concurrency asked for, or why it cannot be used.
pub(super) fn concurrency_of(args: &HostArgs) -> Result<NonZeroUsize, String> {
    let given = match (args.concurrency, host_env(args.backend, "CONCURRENCY")) {
        (Some(n), _) => Some(n),
        (None, Some(t)) => Some(
            t.trim()
                .parse::<u8>()
                .ok()
                .filter(|n| (1..=16).contains(n))
                .ok_or_else(|| format!("concurrency {t:?} is not a whole number from 1 to 16"))?,
        ),
        (None, None) => None,
    };
    Ok(NonZeroUsize::new(usize::from(given.unwrap_or(4))).unwrap_or(NonZeroUsize::MIN))
}

/// The host from the arguments and its environment variables, or why it cannot be used.
pub(super) fn host_of(args: &HostArgs) -> Result<Host, String> {
    host_with(args, &|what| host_env(args.backend, what))
}

/// pi's thinking level for each tier from `--thinking`, else `CRAFT_PI_THINKING` (realm
/// `@nick/craft`, node #518); another host takes none, and is refused one.
fn thinking_of(
    args: &HostArgs,
    env: &dyn Fn(&str) -> Option<String>,
) -> Result<ThinkingTable, String> {
    match (args.backend, &args.thinking) {
        (HostKind::Pi, Some(flag)) => models::thinking_table(flag, "--thinking"),
        (HostKind::Pi, None) => {
            models::thinking_table(&env("THINKING").unwrap_or_default(), "CRAFT_PI_THINKING")
        }
        (_, Some(_)) => {
            Err("--thinking is pi's alone: this backend takes no thinking level".into())
        }
        (_, None) => Ok(ThinkingTable::new()),
    }
}

/// The host from the arguments and `env`, the host's variable for a name, or why it cannot be
/// used.
fn host_with(args: &HostArgs, env: &dyn Fn(&str) -> Option<String>) -> Result<Host, String> {
    let (name, command) = match args.backend {
        HostKind::Codex => (r"^[\w.:/-]{1,80}$", "codex"),
        HostKind::Pi => (r"^[\w.:/@*-]{1,120}$", "pi"),
        // `provider/model`, a `#variant` allowed (opencode 2.x).
        HostKind::OpenCode => (r"^[\w.@-]{1,60}/[\w.:/@#-]{1,120}$", "opencode"),
    };
    let name = Regex::new(name).map_err(|e| e.to_string())?;
    let spec = args
        .models
        .clone()
        .or_else(|| env("MODELS"))
        .unwrap_or_default();
    let command = args
        .host_bin
        .clone()
        .or_else(|| env("BIN").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(command));
    Ok(Host {
        kind: args.backend,
        models: models::model_table(&spec, &name)?,
        thinking: thinking_of(args, env)?,
        command,
        agents: None,
        archived: true,
        delegate: None,
    })
}

/// The plugin root the tasks read craft's agents and skills from, and the run is filed through:
/// the one `given` (`--craft-root`, `CRAFT_ROOT`); else, on a resume, the one the run `saved` at
/// its start, so a resume needs no flag its start was given; else the one above the executable;
/// else this version's copy Claude Code installed — a binary run by hand from craft's cache has no
/// plugin above it (realm @nick/craft, nodes #524, #855).
pub(super) fn root_of(given: Option<&Path>, saved: Option<&Path>) -> Result<PathBuf, String> {
    let near = match given.map(std::path::absolute) {
        Some(Ok(p)) => plugin_root_at(&p),
        Some(Err(e)) => return Err(format!("--craft-root cannot be resolved: {e}")),
        None => saved
            .and_then(plugin_root_at)
            .or_else(find_craft_root)
            .or_else(installed),
    };
    near.ok_or_else(|| "no craft plugin root is known: pass --craft-root <the plugin's directory or a craft checkout>, or set CRAFT_ROOT".into())
}

/// This version's copy Claude Code installed, when it is a plugin root.
fn installed() -> Option<PathBuf> {
    let env = |k| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    crate::steps::installed_copy(env("CLAUDE_CONFIG_DIR"), env("HOME"))
        .as_deref()
        .and_then(plugin_root_at)
}

/// How a run this command drives is resumed: its backend and each flag shaping how its tasks run
/// that the resume reads from its arguments alone, as given (realm @nick/craft, nodes #855, #856).
/// A delegated run's resume is its host tool's, which gives its own.
pub(super) fn driven(args: &HostArgs) -> Driven {
    let backend = args
        .backend
        .to_possible_value()
        .map(|v| v.get_name().to_owned())
        .unwrap_or_default();
    if args.delegate {
        return Driven {
            backend,
            flags: Vec::new(),
        };
    }
    let flags = [
        ("--models", args.models.clone()),
        ("--thinking", args.thinking.clone()),
        (
            "--host-bin",
            args.host_bin.as_ref().map(|p| p.display().to_string()),
        ),
        ("--concurrency", args.concurrency.map(|n| n.to_string())),
    ]
    .into_iter()
    .filter_map(|(flag, value)| Some((flag.to_owned(), value?)))
    .collect();
    Driven { backend, flags }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
