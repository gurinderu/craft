//! The Rust gate over a whole scope lints every package it took — the members cargo lists for a
//! workspace in one run, every other package by its own manifest — and a package no run selecting
//! it finished clean leaves the track unknown, named (how many it lints: `whole_rust_cap_tests.rs`;
//! which roots: `whole_rust_roots_tests.rs`).

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::tests::{git, setup, tool};
use super::{Gate, Status, run_whole};
use crate::state::Track;

pub(super) const PACKAGES: usize = 8;

/// A cargo stand-in in `tools` that checks what it is asked, each call logged to `cargo.log`:
/// `metadata` answers from `meta/<manifest path, / as _>.json` and fails without one; a clippy run
/// refuses a `-p` that `.names` beside it does not list, as cargo refuses a package its workspace
/// does not hold, prints `artifacts`, what it built, then fails red — printing `red.json` — when its
/// manifest is listed in `red`, or with no compiler error when it is listed in `fail`. `banner` is
/// printed before the metadata's JSON, as a dev shell's `shellHook` might.
pub(super) fn cargo(tools: &Path) -> PathBuf {
    let d = tools.display();
    // The gate's PATH holds the stand-ins alone: the shell's own tools come from the test's.
    let path = std::env::var("PATH").unwrap_or_default();
    tool(
        tools,
        "cargo",
        &format!(
            r#"D='{d}'
PATH='{path}'
echo "$*" >> "$D/cargo.log"
mp=''; prev=''
for a in "$@"; do [ "$prev" = --manifest-path ] && mp="$a"; prev="$a"; done
key=$(printf '%s' "$mp" | tr / _)
if [ "$1" = metadata ]; then
  [ -f "$D/meta/$key.json" ] || {{ echo 'error: failed to parse manifest' >&2; exit 101; }}
  cat "$D/banner" 2>/dev/null; cat "$D/meta/$key.json"; exit 0
fi
prev=''
for a in "$@"; do
  if [ "$prev" = -p ] && ! grep -qx -- "$a" "$D/meta/$key.names" 2>/dev/null; then
    echo "error: package ID specification \`$a\` did not match any packages" >&2; exit 101
  fi
  prev="$a"
done
cat "$D/artifacts" 2>/dev/null
if grep -qx -- "$key" "$D/red" 2>/dev/null; then cat "$D/red.json"; exit 101; fi
if grep -qx -- "$key" "$D/fail" 2>/dev/null; then echo 'error: failed to get `dep` as a dependency' >&2; exit 101; fi
exit 0"#
        ),
    );
    tools.join("cargo.log")
}

/// What `cargo metadata --manifest-path <root>` prints for the workspace of `top` whose members are
/// `members`, each `(manifest, name)`, every path as cargo prints it, resolved.
pub(super) fn members(tools: &Path, top: &Path, root: &str, members: &[(String, String)]) {
    members_as(
        tools,
        top,
        root,
        members,
        (&|p| p.display().to_string(), false),
    );
}

/// [`members`] with each manifest path written by `path` and the JSON pretty-printed when `pretty`.
pub(super) fn members_as(
    tools: &Path,
    top: &Path,
    root: &str,
    members: &[(String, String)],
    (path, pretty): (&dyn Fn(&Path) -> String, bool),
) {
    let top = top.canonicalize().unwrap();
    let meta = tools.join("meta");
    std::fs::create_dir_all(&meta).unwrap();
    let packages: Vec<serde_json::Value> = members
        .iter()
        .map(|(m, n)| {
            serde_json::json!({"id": format!("{n} 0.1.0 (path+file://{})", top.display()),
                "name": n, "manifest_path": path(&top.join(m))})
        })
        .collect();
    let ids: Vec<&serde_json::Value> = packages.iter().map(|p| &p["id"]).collect();
    let key = root.replace('/', "_");
    let json = serde_json::json!({"packages": packages, "workspace_members": ids});
    let text = if pretty {
        serde_json::to_string_pretty(&json).unwrap()
    } else {
        json.to_string()
    };
    std::fs::write(meta.join(format!("{key}.json")), text).unwrap();
    let names: Vec<&str> = members.iter().map(|(_, n)| n.as_str()).collect();
    std::fs::write(
        meta.join(format!("{key}.names")),
        format!("{}\n", names.join("\n")),
    )
    .unwrap();
}

/// A virtual workspace whose first commit holds its root and whose second adds eight crates under
/// `crates/`, all members but those `exclude` names.
pub(super) fn workspace(exclude: &[usize]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    git(d, &["init", "-q", "-b", "main"]);
    let out: Vec<String> = exclude.iter().map(|i| format!("\"crates/c{i}\"")).collect();
    let root = format!(
        "[workspace]\nmembers = [\"crates/*\"]\nexclude = [{}]\n",
        out.join(", ")
    );
    std::fs::write(d.join("Cargo.toml"), root).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "init"]);
    for i in 0..PACKAGES {
        let c = d.join(format!("crates/c{i}"));
        std::fs::create_dir_all(c.join("src")).unwrap();
        std::fs::write(
            c.join("Cargo.toml"),
            format!("[package]\nname = \"c{i}\"\n"),
        )
        .unwrap();
        std::fs::write(c.join("src/lib.rs"), "pub fn f() {}\n").unwrap();
    }
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "feat: crates"]);
    dir
}

/// The member crates of [`workspace`] but `exclude`, as cargo lists them.
pub(super) fn crates(exclude: &[usize]) -> Vec<(String, String)> {
    (0..PACKAGES)
        .filter(|i| !exclude.contains(i))
        .map(|i| (format!("crates/c{i}/Cargo.toml"), format!("c{i}")))
        .collect()
}

/// The workspace's files: its root, and each crate's manifest and source.
pub(super) fn files() -> Vec<String> {
    let mut out = vec!["Cargo.toml".to_owned()];
    for i in 0..PACKAGES {
        out.push(format!("crates/c{i}/Cargo.toml"));
        out.push(format!("crates/c{i}/src/lib.rs"));
    }
    out
}

/// The gate's clippy runs `log` holds, the pedantic pass and `cargo metadata` aside.
pub(super) fn clippy_runs(log: &Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.starts_with("clippy") && !l.contains("clippy::pedantic"))
        .map(str::to_owned)
        .collect()
}

/// The whole-scope gate over [`workspace`] with `exclude` left out of its members, `project` as
/// given, cargo set up by `also`: the gate and its clippy runs.
fn whole(project: bool, exclude: &[usize], also: impl Fn(&Path)) -> (Gate, Vec<String>) {
    let (repo, tools, run_dir) = (
        workspace(exclude),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let log = cargo(tools.path());
    members(tools.path(), repo.path(), "Cargo.toml", &crates(exclude));
    also(tools.path());
    let tracks = [Track::new("rust", files())];
    let at = setup(tools.path(), Duration::from_secs(30));
    let (gate, _) = run_whole(repo.path(), (&tracks, project), &at, run_dir.path());
    (gate, clippy_runs(&log))
}

const JSON: &str = " --all-targets --message-format=json";

#[test]
fn a_whole_project_lints_its_whole_workspace_in_one_run_and_passes() {
    let (gate, runs) = whole(true, &[], |_| {});
    let t = &gate.tracks[0];
    assert_eq!(t.status, Status::Pass, "{t:?}");
    assert_eq!(
        runs,
        [format!(
            "clippy --manifest-path Cargo.toml --workspace{JSON}"
        )]
    );
    assert!(
        t.unanswered.is_empty() && !t.notes.iter().any(|n| n.contains("first 6")),
        "{t:?}"
    );
}

#[test]
fn a_scope_of_several_paths_names_every_member_of_the_workspace_in_one_run() {
    let (gate, runs) = whole(false, &[], |_| {});
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let named: String = (0..PACKAGES).map(|i| format!(" -p c{i}")).collect();
    assert_eq!(
        runs,
        [format!("clippy --manifest-path Cargo.toml{named}{JSON}")]
    );
}

#[test]
fn a_crate_its_workspace_excludes_is_linted_by_its_own_manifest_with_paths_given_or_not() {
    let own = format!("clippy --manifest-path crates/c7/Cargo.toml{JSON}");
    let (gate, runs) = whole(false, &[7], |_| {});
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    let named: String = (0..7).map(|i| format!(" -p c{i}")).collect();
    assert_eq!(
        runs,
        [
            format!("clippy --manifest-path Cargo.toml{named}{JSON}"),
            own.clone()
        ]
    );
    let (gate, runs) = whole(true, &[7], |_| {});
    assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
    assert!(gate.tracks[0].unanswered.is_empty(), "{gate:?}");
    assert_eq!(
        runs,
        [
            format!("clippy --manifest-path Cargo.toml --workspace{JSON}"),
            own
        ]
    );
}

#[test]
fn cargo_metadata_is_held_to_the_lockfile_only_where_the_gate_is_locked() {
    for locked in [false, true] {
        let (repo, tools, run_dir) = (
            workspace(&[]),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        std::fs::write(repo.path().join("Cargo.lock"), "pinned\n").unwrap();
        let log = cargo(tools.path());
        members(tools.path(), repo.path(), "Cargo.toml", &crates(&[]));
        let mut at = setup(tools.path(), Duration::from_secs(30));
        at.locked = locked;
        let tracks = [Track::new("rust", files())];
        let (gate, _) = run_whole(repo.path(), (&tracks, true), &at, run_dir.path());
        assert_eq!(gate.tracks[0].status, Status::Pass, "{gate:?}");
        let calls = std::fs::read_to_string(log).unwrap();
        let meta = calls.lines().find(|l| l.starts_with("metadata")).unwrap();
        assert_eq!(meta.contains("--locked"), locked, "{calls}");
    }
}
