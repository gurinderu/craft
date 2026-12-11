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
/// cargo config at the copy's top, above the workspace.
fn copy(at: &Path) -> std::path::PathBuf {
    let tree = at.join("copy-1/tree");
    std::fs::create_dir_all(tree.join(".cargo")).unwrap();
    std::fs::create_dir_all(tree.join("ws/src")).unwrap();
    std::fs::write(
        tree.join(".cargo/config.toml"),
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
