//! Agreement of the plugin manifests, and of craft's entries in the two marketplaces, with the name and version the
//! Claude Code manifest ships (realm @nick/craft, nodes #924, #1097, #1112). Each entry of craft's is held to
//! [`TABLE`]; of an entry with a foreign name and a foreign source only this is asked, that its name stands once.

use std::path::Path;

use serde_json::{Value, json};

use super::scan::Scan;
use super::{MANIFEST, Report};
use crate::plugins::{DEVELOPER, PLUGINS, REVIEW, WHOLE};

pub const CODEX: &str = ".codex-plugin/plugin.json";
const CLAUDE_MARKET: &str = ".claude-plugin/marketplace.json";
const CODEX_MARKET: &str = ".agents/plugins/marketplace.json";
pub const MARKETPLACES: [&str; 2] = [CLAUDE_MARKET, CODEX_MARKET];

const REPOSITORY: &str = "https://github.com/gurinderu/craft.git";

/// Where an entry takes its plugin from, each in the one JSON form its host was seen to install (#960).
enum Source {
    /// Claude Code: the tree at the root of a branch the release job writes.
    Branch(&'static str),
    /// Claude Code: a directory of the marketplace's own repository.
    Directory(&'static str),
    /// Codex: a directory of the marketplace's own repository.
    Local(&'static str),
    /// Codex: a directory of the release commit tagged `codex-v<version>`, at the repository's own version: an entry
    /// left at an older tag would install the last release without a word. So release-please has to move the ref of
    /// these two entries, and not the pinned one's, from the rename on (`extra-files` in `release-please-config.json`).
    Release(&'static str),
    /// Codex: the repository at a release tag `v<version>`, its own version's or an older one's. Whether the root still
    /// says `craft` at that tag is not read here.
    Pinned,
}
use Source::{Branch, Directory, Local, Pinned, Release};

/// While the Claude Code manifest ships `shipped`, the marketplace `file` holds one entry `name`, from one of `from`.
struct Row {
    file: &'static str,
    shipped: &'static str,
    name: &'static str,
    from: &'static [Source],
}

const fn row(
    file: &'static str,
    shipped: &'static str,
    name: &'static str,
    from: &'static [Source],
) -> Row {
    Row {
        file,
        shipped,
        name,
        from,
    }
}

/// Under `craft-review` the entry `craft` has two sources, since the switch is two merges: the old whole plugin first,
/// the left-behind one after (#1112). Once that one is retired too (no entry `craft`, and
/// `"renames": {"craft": "craft-review"}` in its place), this table must learn it.
#[rustfmt::skip]
const TABLE: [Row; 8] = [
    row(CLAUDE_MARKET, WHOLE, WHOLE, &[Branch("claude-code-plugin")]),
    row(CODEX_MARKET, WHOLE, WHOLE, &[Local(".")]),
    row(CLAUDE_MARKET, REVIEW, REVIEW, &[Branch("claude-code-review")]),
    row(CLAUDE_MARKET, REVIEW, DEVELOPER, &[Branch("claude-code-developer")]),
    row(CLAUDE_MARKET, REVIEW, WHOLE, &[Branch("claude-code-plugin"), Directory("./integrations/moved/claude-code")]),
    row(CODEX_MARKET, REVIEW, REVIEW, &[Release(REVIEW)]),
    row(CODEX_MARKET, REVIEW, DEVELOPER, &[Release(DEVELOPER)]),
    row(CODEX_MARKET, REVIEW, WHOLE, &[Pinned, Local("./integrations/moved/codex")]),
];

impl Source {
    fn form(&self, version: &str) -> Value {
        match self {
            Branch(branch) => json!({"source": "url", "url": REPOSITORY, "ref": branch}),
            Directory(path) => json!(path),
            Local(path) => json!({"source": "local", "path": path}),
            Release(path) => {
                json!({"source": "git-subdir", "url": REPOSITORY, "ref": format!("codex-v{version}"), "path": path})
            }
            Pinned => json!({"source": "url", "url": REPOSITORY, "ref": format!("v{version}")}),
        }
    }

    fn is(&self, source: &Value, version: &str) -> bool {
        let tag = source["ref"].as_str().and_then(|r| r.strip_prefix('v'));
        match (self, tag) {
            (Pinned, Some(tag)) => released_by(tag, version) && *source == self.form(tag),
            _ => *source == self.form(version),
        }
    }

    fn said(&self, version: &str) -> String {
        let older = if matches!(self, Pinned) {
            " (or an older release's tag)"
        } else {
            ""
        };
        format!("{}{older}", self.form(version))
    }
}

impl Row {
    fn takes(&self, source: &Value, version: &str) -> bool {
        self.from.iter().any(|from| from.is(source, version))
    }

    fn said(&self, version: &str) -> String {
        let from: Vec<String> = self.from.iter().map(|from| from.said(version)).collect();
        from.join(" or ")
    }
}

/// Whether the release `tag` is `version` or an older one, both being three numbers.
fn released_by(tag: &str, version: &str) -> bool {
    let numbers = |v: &str| {
        // A spelling no tag has (`+1`, `07`) is no number here.
        let number = |n: &str| {
            n.parse()
                .ok()
                .filter(|number: &u64| number.to_string() == n)
        };
        let parts = v.split('.').map(number);
        let parts: Option<Vec<u64>> = parts.collect();
        parts.filter(|parts| parts.len() == 3)
    };
    matches!((numbers(tag), numbers(version)), (Some(tag), Some(version)) if tag <= version)
}

/// Whether `source` is this repository: a path of the marketplace's own checkout, or its address in any spelling, a
/// mirror's included.
fn own(source: &Value) -> bool {
    let here = |address: &str| {
        let address = address.split(['#', '?']).next().unwrap_or(address);
        let address = address.trim_end_matches('/').to_lowercase();
        let address = address.strip_suffix(".git").unwrap_or(&address);
        address
            .strip_suffix("gurinderu/craft")
            .is_some_and(|host| host.is_empty() || host.ends_with(['/', ':']))
    };
    source.is_string()
        || source["source"] == "local"
        || source
            .as_object()
            .is_some_and(|fields| fields.values().filter_map(Value::as_str).any(here))
}

/// What the Claude Code manifest ships, which the other manifests are judged by.
#[derive(Clone, Copy)]
pub struct Shipped<'a> {
    pub name: &'a str,
    pub version: &'a str,
}

fn name(of: &Value) -> &str {
    of.get("name").and_then(Value::as_str).unwrap_or_default()
}

/// What is wrong with `entry`, whose marketplace is held to `rows`; `other` is the table's rows for it under the other
/// shipped name, which tell why a source is not taken now.
fn misplaced(entry: &Value, rows: &[&Row], other: &[&Row], shipped: Shipped<'_>) -> Option<String> {
    let (name, source) = (name(entry), &entry["source"]);
    let taking = |rows: &[&Row]| {
        let mut rows = rows.iter();
        rows.find(|row| row.takes(source, shipped.version))
            .map(|row| (row.name, row.shipped))
    };
    let named = rows.iter().find(|row| row.name == name);
    let taken = taking(rows);
    if taken.is_some_and(|(owner, _)| owner == name) || !(PLUGINS.contains(&name) || own(source)) {
        return None;
    }
    let expected = match (named, taken) {
        (Some(row), _) => row.said(shipped.version),
        (None, Some((owner, _))) => format!("that source under the name `{owner}`"),
        (None, None) => format!("no such entry while {MANIFEST} ships `{}`", shipped.name),
    };
    let why = match (taken, taking(other)) {
        (None, Some((_, REVIEW))) => format!(
            "; that source stands only once {MANIFEST} ships `{REVIEW}`, whose plugins are not published yet"
        ),
        (None, Some(_)) => format!("; what stands there is `{}` now", shipped.name),
        _ => String::new(),
    };
    Some(format!(
        "entry `{name}` takes {source}, expected {expected}{why}"
    ))
}

fn entries(rel: &str, marketplace: &Value, shipped: Shipped<'_>) -> Vec<String> {
    let (rows, other): (Vec<&Row>, Vec<&Row>) = TABLE
        .iter()
        .filter(|row| row.file == rel)
        .partition(|row| row.shipped == shipped.name);
    if rows.is_empty() {
        // A name the table has no rows for is reported by the inventory check.
        return Vec::new();
    }
    let entries = marketplace["plugins"].as_array();
    let entries = entries.map_or(&[][..], Vec::as_slice);
    let names: Vec<&str> = entries.iter().map(name).collect();
    let missing = rows.iter().filter(|row| !names.contains(&row.name));
    let missing = missing.map(|row| {
        format!(
            "no entry `{}`, expected one from {}",
            row.name,
            row.said(shipped.version)
        )
    });
    let twice = names.iter().enumerate();
    let twice =
        twice.filter(|(i, name)| !name.is_empty() && names.iter().take(*i).any(|n| n == *name));
    let twice = twice.map(|(_, name)| format!("entry `{name}` stands twice, expected once"));
    let misplaced = entries
        .iter()
        .filter_map(|entry| misplaced(entry, &rows, &other, shipped));
    missing.chain(twice).chain(misplaced).collect()
}

pub fn problems(rel: &str, src: &str, shipped: Shipped<'_>) -> Vec<String> {
    let manifest: Value = match serde_json::from_str(src) {
        Ok(manifest) => manifest,
        Err(e) => return vec![format!("not JSON: {e}")],
    };
    if rel != CODEX {
        return entries(rel, &manifest, shipped);
    }
    // An invalid Claude Code name is reported by the inventory check.
    if PLUGINS.contains(&shipped.name) && name(&manifest) != shipped.name {
        return vec![format!(
            "does not name the plugin `{}`, which {MANIFEST} ships",
            shipped.name
        )];
    }
    Vec::new()
}

pub fn check(scan: &Scan<'_>, report: &mut Report) {
    let version = super::inventory::plugin_field(scan.root, "version");
    let shipped = Shipped {
        name: &scan.launch.plugin,
        version: &version,
    };
    for rel in [CODEX].into_iter().chain(MARKETPLACES) {
        if let Some(src) = scan.read(Path::new(rel), rel, report) {
            report.fail(rel, problems(rel, &src, shipped));
        }
    }
}
