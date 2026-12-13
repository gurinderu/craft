//! `cargo metadata` over the copy reads the copy's own cargo config, as cargo-mutants' own builds
//! in it do: cargo finds its config from the directory it starts in, not from `--manifest-path`.

use std::path::Path;

use super::super::worker::Request;

fn request(top: &Path) -> Request {
    Request {
        exact: false,
        top: top.to_owned(),
        workspace: "ws".into(),
        base: "main".into(),
        inside: false,
        budget_secs: 30,
        cargo: std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()),
        nix: "nix".into(),
        scratch: None,
    }
}

/// A copy whose workspace `ws/` depends on a crate of the registry `private`, named only in the
/// workspace's own cargo config: cargo started at the copy's top, or beside it, finds no such
/// registry, so only a cargo started in the workspace reads it.
fn copy(at: &Path) -> std::path::PathBuf {
    let tree = at.join("copy-1/tree");
    std::fs::create_dir_all(tree.join("ws/.cargo")).unwrap();
    std::fs::create_dir_all(tree.join("ws/src")).unwrap();
    std::fs::write(
        tree.join("ws/.cargo/config.toml"),
        "[registries.private]\nindex = \"sparse+https://registry.invalid/api/v1/crates/\"\n",
    )
    .unwrap();
    std::fs::write(
        tree.join("ws/Cargo.toml"),
        "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nhidden = { version = \"1\", registry = \"private\" }\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(tree.join("ws/src/lib.rs"), "pub fn f() {}\n").unwrap();
    tree
}

#[test]
fn the_workspace_s_metadata_reads_the_registry_the_copy_s_cargo_config_names() {
    let tmp = tempfile::tempdir().unwrap();
    let tree = copy(tmp.path());
    let (_, mut cmd) = super::metadata(&request(tmp.path()), &tree);
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("\"name\":\"fx\""),
        "{out:?}"
    );
}

#[test]
fn the_metadata_starts_in_the_copy_s_workspace_still_bounded_and_cargo_mutants_beside_it() {
    let tree = Path::new("/scratch/copy-1/tree");
    let req = request(Path::new("/checkout"));
    let (_, cmd) = super::metadata(&req, tree);
    assert_eq!(cmd.get_current_dir(), Some(tree.join("ws").as_path()));
    let ceiling = cmd
        .get_envs()
        .find(|(k, _)| *k == "GIT_CEILING_DIRECTORIES")
        .and_then(|(_, v)| v);
    assert_eq!(
        ceiling,
        Some(std::ffi::OsStr::new("/scratch/copy-1:/scratch")),
        "git started in the copy looks for no repository above it"
    );
    let (_, cmd) = super::list(&req, Path::new("run/mutants"), tree);
    assert_eq!(
        cmd.get_current_dir(),
        Some(Path::new("/scratch/copy-1")),
        "cargo-mutants itself still beside the copy: an alias the copy's config names cannot \
         stand in for it"
    );
}

/// A dev shell whose hook, as git-hooks.nix's does, installs itself in the repository it starts in
/// and says so on stdout, then runs its command.
fn hooked_shell(at: &Path) -> String {
    let nix = at.join("nix");
    crate::gate::tests::exe::write_executable(
        &nix,
        "#!/bin/sh\nwhile [ \"$#\" -gt 0 ] && [ \"$1\" != -c ]; do shift; done\nshift\nif top=$(git rev-parse --show-toplevel 2>/dev/null); then\n  echo \"pre-commit installed at $top/.git/hooks/pre-commit\"\n  : > \"$top/hooked\"\nfi\nexec \"$@\"\n",
    )
    .unwrap();
    nix.display().to_string()
}

#[test]
fn in_the_dev_shell_the_hook_starts_beside_the_copy_and_cargo_in_its_workspace() {
    let tmp = tempfile::tempdir().unwrap();
    // A path the script would break on, were it spelled into it.
    let tree = copy(&tmp.path().join("it's a \"dir\" $HOME `x`"));
    crate::gate::tests::git(&tree, &["init", "-q"]);
    let mut req = request(tmp.path());
    req.inside = true;
    req.nix = hooked_shell(tmp.path());
    let (program, mut cmd) = super::metadata(&req, &tree);
    assert_eq!(program, req.nix);
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        serde_json::from_slice::<serde_json::Value>(&out.stdout).is_ok(),
        "the hook said nothing before the metadata: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        !tree.join("hooked").exists(),
        "the hook wrote nothing in the copy"
    );
}
