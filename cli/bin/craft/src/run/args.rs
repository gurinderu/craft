//! What `craft review run` runs with, read from its arguments and the host's environment
//! variables, or why it cannot run: a refusal is answered before anything ran.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use craft_review::prompts::{holds_skills, plugin_root_at};
use regex::Regex;

use super::host::Host;
use super::models::ThinkingTable;
use super::{HostArgs, HostKind, models};
use crate::review::find_craft_root;

/// The host's own environment variable for `what`.
fn host_env(kind: HostKind, what: &str) -> Option<String> {
    let host = match kind {
        HostKind::Codex => "CODEX",
        HostKind::Agy => "AGY",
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
        HostKind::Agy => (super::agy::MODEL_RE, "agy"),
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
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    })
}

/// The raw `--models` value, else `CRAFT_<HOST>_MODELS`, when it names one bare model slug
/// (no `tier=model` pairs) and is non-empty.
pub(super) fn bare_model_spec(args: &HostArgs) -> Option<String> {
    bare_model_spec_with(args, &|what| host_env(args.backend, what))
}

pub(super) fn bare_model_spec_with(
    args: &HostArgs,
    env: &dyn Fn(&str) -> Option<String>,
) -> Option<String> {
    let raw = args.models.clone().or_else(|| env("MODELS"))?;
    let trimmed = raw.trim();
    (!trimmed.is_empty() && !trimmed.contains('=')).then(|| trimmed.to_owned())
}

/// What finds the host's own copy, each copy it passes over said in the log it is given.
pub(super) type FindPackage<'a> = dyn Fn(&dyn Fn(&str)) -> Option<PathBuf> + 'a;

/// What finds a root when none is given or saved, in the order a run asks them: the one above the
/// executable, the host's own copy of this version, and Claude Code's.
#[derive(Clone, Copy)]
pub(super) struct Finders<'a> {
    pub(super) above: &'a dyn Fn() -> Option<PathBuf>,
    /// The host's own copy, each copy it passes over said in the log it is given.
    pub(super) package: &'a FindPackage<'a>,
    pub(super) installed: &'a dyn Fn() -> Option<PathBuf>,
}

/// The finders a run uses: the root above this executable, OpenCode's cached package of this
/// version, and this version's copy Claude Code installed.
pub(super) const FOUND: Finders<'static> = Finders {
    above: &find_craft_root,
    package: &opencode_package,
    installed: &installed,
};

/// The plugin root the tasks read craft's agents and skills from, and the run is filed through:
/// the one `given` (`--craft-root`, `CRAFT_ROOT`); else, on a resume, the one the run `saved` at
/// its start, so a resume needs no flag its start was given; else the one above the executable;
/// else, for an OpenCode run (`opencode`, the log a copy passed over is said in), OpenCode's own
/// copy of this version, which its own agents may read (node #953); else this version's copy Claude Code installed — a binary run by
/// hand from craft's cache has no plugin above it (realm @nick/craft, nodes #524, #855). One craft
/// finds by itself is passed over when it holds none of the review's skills ([`holds_skills`]); the
/// one given is taken by its manifest alone.
pub(super) fn root_among(
    given: Option<&Path>,
    saved: Option<&Path>,
    opencode: Option<&dyn Fn(&str)>,
    found: Finders<'_>,
) -> Result<PathBuf, String> {
    let near = match given.map(std::path::absolute) {
        Some(Ok(p)) => plugin_root_at(&p),
        Some(Err(e)) => return Err(format!("--craft-root cannot be resolved: {e}")),
        None => saved
            .and_then(plugin_root_at)
            .filter(|r| holds_skills(r))
            .or_else(|| (found.above)().filter(|r| holds_skills(r)))
            .or_else(|| {
                let log = opencode?;
                let package = (found.package)(log)?;
                if holds_skills(&package) {
                    return Some(package);
                }
                log(&format!(
                    "⚠️ OpenCode's cached craft package in {} is not taken as the plugin root: it holds none of the review's skills",
                    craft_review::plain::visible(&package.display().to_string())
                ));
                None
            })
            .or_else(found.installed),
    };
    near.ok_or_else(|| "no craft plugin root is known: pass --craft-root <the plugin's directory or a craft checkout>, or set CRAFT_ROOT".into())
}

/// The directory the environment variable `k` names, `None` when unset or empty.
fn env_dir(k: &str) -> Option<PathBuf> {
    dir_in(std::env::var_os(k))
}

/// A directory a variable's `value` names: `None` when unset or empty.
fn dir_in(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// OpenCode's cached copy of craft's package of this version, when this user may trust it.
fn opencode_package(log: &dyn Fn(&str)) -> Option<PathBuf> {
    package_in(&env_dir, log)
}

/// [`opencode_package`] with the environment's directories read by `env`.
fn package_in(env: &dyn Fn(&str) -> Option<PathBuf>, log: &dyn Fn(&str)) -> Option<PathBuf> {
    super::package::cached(
        env("XDG_CACHE_HOME"),
        env("HOME"),
        env!("CARGO_PKG_VERSION"),
        log,
    )
}

/// This version's copy Claude Code installed, when it is a plugin root.
fn installed() -> Option<PathBuf> {
    crate::steps::installed_copy(env_dir("CLAUDE_CONFIG_DIR"), env_dir("HOME"))
        .as_deref()
        .and_then(plugin_root_at)
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
