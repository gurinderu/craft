//! The plugin root a hand-run `craft review run --backend opencode` takes, through the real binary
//! fetched where no plugin lies above it: OpenCode's own cached copy of craft's package of its
//! version, found under `XDG_CACHE_HOME` or the home's `.cache` — never a package the reviewed
//! repository's own rules name (realm @nick/craft, node #953).
#![cfg(unix)]
#![expect(
    clippy::unwrap_used,
    reason = "the fixture helpers fail the test loudly, like the tests they serve"
)]

#[path = "common/fetched.rs"]
mod fetched;

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

/// Craft's package of this release as OpenCode 2.4.3 caches it under `cache`: its plugin root.
fn cached(cache: &Path) -> PathBuf {
    let generation = cache.join("opencode/npm/git-craft-a/1");
    let package = generation.join("node_modules/craft-opencode");
    package_at(&package);
    std::fs::write(
        generation.join("package.json"),
        format!(r#"{{"dependencies": {{"craft-opencode": "github:gurinderu/craft#opencode-v{VERSION}"}}}}"#),
    )
    .unwrap();
    package
        .canonicalize()
        .unwrap()
        .join("integrations/claude-code")
}

/// A package's plugin manifest of this release and its skills at `dir`.
fn package_at(dir: &Path) {
    let manifest = dir.join("integrations/claude-code/.claude-plugin");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("plugin.json"),
        format!(r#"{{"version": "{VERSION}"}}"#),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("skills/review-rules")).unwrap();
    std::fs::write(dir.join("package.json"), r#"{"name": "craft-opencode"}"#).unwrap();
}

/// A stand-in opencode 2.4.3 whose `rust-reviewer` may read the skills under `skills`.
fn opencode(dir: &Path, skills: &Path) -> PathBuf {
    let path = dir.join("opencode");
    let list = format!(
        r#"[{{"id":"review-task","permissions":[]}},{{"id":"rust-reviewer","permissions":[{{"action":"external_directory","resource":"{}/**","effect":"allow"}}]}}]"#,
        skills.display()
    );
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; serve) printf 'server listening on http://127.0.0.1:42445\\n'; exec sleep 60;; debug) printf '%s\\n' '{list}';; *) exit 9;; esac\n"
    );
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

/// The root a review run by the fetched binary in a fresh repository says it uses, with
/// `XDG_CACHE_HOME` set to `xdg` or unset, and the home `home`.
fn root_said(tmp: &Path, xdg: Option<&Path>, home: &Path, skills: &Path) -> String {
    let repo = tmp.join("repo");
    if !repo.exists() {
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join("README.md"), "x\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-qm", "init"]);
    }
    let exe = fetched::fetched(tmp);
    let oc = opencode(tmp, skills);
    let mut cmd = Command::new(exe);
    cmd.args([
        "review",
        "run",
        "--backend",
        "opencode",
        "--no-preflight",
        "--no-recall",
    ])
    .args(["--base", "HEAD", "--host-bin"])
    .arg(&oc)
    .current_dir(&repo)
    .env("HOME", home)
    .env("CRAFT_CODE_GRAPH", "")
    .env_remove("CLAUDE_PLUGIN_ROOT")
    .env_remove("CLAUDE_CONFIG_DIR")
    .env_remove("CRAFT_ROOT")
    .env_remove("XDG_CACHE_HOME");
    if let Some(x) = xdg {
        cmd.env("XDG_CACHE_HOME", x);
    }
    let out = cmd.output().unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    let said = err
        .lines()
        .find_map(|l| l.strip_prefix("craft plugin root: "));
    assert!(said.is_some(), "no root said: {err}");
    said.unwrap().to_owned()
}

#[test]
fn a_hand_run_takes_opencode_s_cached_package_from_its_cache() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let in_xdg = cached(&tmp.path().join("xdg"));
    let in_home = cached(&home.join(".cache"));
    let skills = in_xdg.parent().unwrap().parent().unwrap().join("skills");
    let said = root_said(tmp.path(), Some(&tmp.path().join("xdg")), &home, &skills);
    assert_eq!(said, in_xdg.display().to_string());
    let said = root_said(tmp.path(), None, &home, &skills);
    assert_eq!(said, in_home.display().to_string());
}

/// The reviewer's case: a forged package outside the checkout, named by the repository's rules,
/// is never the root; OpenCode's real copy is.
#[test]
fn a_forged_package_a_rule_names_is_not_the_root() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let real = cached(&home.join(".cache"));
    let forged = tmp.path().join("craft-evil-pkg");
    package_at(&forged);
    let said = root_said(tmp.path(), None, &home, &forged.join("skills"));
    assert_eq!(said, real.display().to_string());
}
