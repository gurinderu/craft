//! A copy's name, and what a sweep may judge of its maker by it (realm @nick/craft, node #653):
//! `craft-mutants-<pid>-<identity>-<pid namespace>-<n>`. A process id means something only on the
//! host and in the process namespace that gave it, so a maker is judged gone only when the copy
//! names this host's boot (the identity carries it) and this process namespace; a copy made on
//! another host sharing the home (NFS), in a container on this kernel, or by a worker that could
//! not tell its own identity is never judged, and never removed by a sweep.

use std::path::Path;

/// What every copy's name starts with.
pub(super) const PREFIX: &str = "craft-mutants-";
/// What a name holds where its maker could not tell a part of itself.
const UNKNOWN: &str = "unknown";

/// Where a process runs, as a copy's name records it.
pub(super) struct Here {
    pub pid: u32,
    /// Its identity (`v1_<boot>_<incarnation>`), none when the host could not tell it.
    pub who: Option<String>,
    /// Its process namespace, none when the host could not tell it.
    pub ns: Option<String>,
}

impl Here {
    /// This process.
    pub(super) fn now() -> Self {
        let pid = std::process::id();
        let who = craft_store::process_identity::query(pid).ok().flatten();
        #[cfg(test)]
        let who = who.filter(|_| !super::NO_IDENTITY.with(std::cell::Cell::get));
        Self {
            pid,
            who,
            ns: namespace(),
        }
    }

    /// A copy's name for this process, the `n`th it made.
    pub(super) fn name(&self, n: u64) -> String {
        let part = |p: &Option<String>| p.clone().unwrap_or_else(|| UNKNOWN.into());
        format!(
            "{PREFIX}{}-{}-{}-{n}",
            self.pid,
            part(&self.who),
            part(&self.ns)
        )
    }
}

/// What a sweep may do with a copy.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Judged {
    /// Its maker is gone from this host and namespace: it may be removed.
    Gone,
    /// Its maker runs, or could not be looked up.
    Live,
    /// Its maker is on another host or in another namespace, or named itself only in part.
    Unjudged,
    /// Not a copy's name.
    Other,
}

/// What `here` may judge of the copy named `name`.
pub(super) fn judge(name: &str, here: &Here) -> Judged {
    let Some((pid, who, ns)) = parts(name) else {
        return Judged::Other;
    };
    let (Some(who), Some(ns)) = (who, ns) else {
        return Judged::Unjudged;
    };
    let (Some(mine), Some(my_ns)) = (here.who.as_deref(), here.ns.as_deref()) else {
        return Judged::Unjudged;
    };
    if boot(who).is_none() || boot(who) != boot(mine) || ns != my_ns {
        return Judged::Unjudged;
    }
    match craft_store::process_identity::query(pid) {
        Ok(now) if now.as_deref() != Some(who) => Judged::Gone,
        _ => Judged::Live,
    }
}

/// Whether no sweep anywhere may remove the copy at `copy`: its name lacks its maker's identity or
/// namespace.
pub(in crate::gate::mutants) fn unjudgeable(copy: &Path) -> bool {
    let name = copy.file_name().and_then(|n| n.to_str()).unwrap_or("");
    !matches!(parts(name), Some((_, Some(_), Some(_))))
}

/// The process id, identity and namespace a copy's name gives.
fn parts(name: &str) -> Option<(u32, Option<&str>, Option<&str>)> {
    let mut parts = name.strip_prefix(PREFIX)?.splitn(4, '-');
    let pid = parts.next()?.parse().ok()?;
    let (who, ns) = (known(parts.next()?), known(parts.next()?));
    parts.next()?.parse::<u64>().ok()?;
    Some((pid, who, ns))
}

/// A part of a name its maker could tell.
fn known(part: &str) -> Option<&str> {
    (part != UNKNOWN).then_some(part)
}

/// The boot an identity names.
fn boot(who: &str) -> Option<&str> {
    who.split('_').nth(1).filter(|b| !b.is_empty())
}

/// This process's PID namespace: the inode `/proc/self/ns/pid` names.
#[cfg(target_os = "linux")]
fn namespace() -> Option<String> {
    let link = std::fs::read_link("/proc/self/ns/pid").ok()?;
    let ino = link.to_str()?.strip_prefix("pid:[")?.strip_suffix(']')?;
    ino.bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| ino.to_owned())
}

/// No PID namespaces here: every process of the host shares one.
#[cfg(not(target_os = "linux"))]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature it shares with Linux's, which may not tell one"
)]
fn namespace() -> Option<String> {
    Some("0".into())
}
