#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};

use super::*;

/// A copy of craft's package of `version` as OpenCode 2.4.3 caches it under `cache`: the Claude
/// Code manifest under `integrations/claude-code`, the skills at its top.
fn lay(cache: &Path, hash: &str, stamp: &str, version: &str) -> PathBuf {
    let package = cache
        .join("opencode/npm")
        .join(format!("git-craft-{hash}"))
        .join(stamp)
        .join("node_modules/craft-opencode");
    let manifest = package.join("integrations/claude-code/.claude-plugin");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("plugin.json"),
        format!(r#"{{"name": "craft", "version": "{version}"}}"#),
    )
    .unwrap();
    std::fs::create_dir_all(package.join("skills/review-rules")).unwrap();
    package
}

fn chmod(p: &Path, mode: u32) {
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn root(package: &Path) -> PathBuf {
    package
        .canonicalize()
        .unwrap()
        .join("integrations/claude-code")
}

#[test]
fn the_newest_copy_of_this_release_in_opencode_s_cache_is_taken() {
    let d = tempfile::tempdir().unwrap();
    let cache = d.path().join("xdg");
    lay(&cache, "a", "100", "1.2.3");
    let newest = lay(&cache, "b", "200", "1.2.3");
    lay(&cache, "c", "300", "1.2.4");
    // Another package in the cache is not craft's.
    let other = lay(&cache, "d", "400", "1.2.3");
    std::fs::rename(&other, other.with_file_name("other")).unwrap();
    let not_craft = lay(&cache, "e", "500", "1.2.3");
    let npm = cache.join("opencode/npm");
    std::fs::rename(npm.join("git-craft-e"), npm.join("git-other-e")).unwrap();
    assert!(!not_craft.exists());
    assert_eq!(
        cached(Some(cache.clone()), None, "1.2.3"),
        Some(root(&newest))
    );
    assert_eq!(cached(Some(cache), None, "9.9.9"), None);
    // Without XDG_CACHE_HOME, the home's `.cache`.
    let home = d.path().join("home");
    let there = lay(&home.join(".cache"), "e", "1", "1.2.3");
    assert_eq!(cached(None, Some(home), "1.2.3"), Some(root(&there)));
    assert_eq!(cached(None, None, "1.2.3"), None);
}

#[test]
fn a_copy_another_user_owns_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let package = lay(&d.path().join("xdg"), "a", "1", "1.2.3");
    let me = nix::unistd::geteuid().as_raw();
    assert_eq!(trusted_by(&package, me), Some(root(&package)));
    assert_eq!(trusted_by(&package, me + 1), None);
}

#[test]
fn a_part_is_the_user_s_alone_and_a_directory_above_it_theirs_or_root_s_unwritable_by_others() {
    for (owner, mode, want) in [
        (7, 0o40755, true),
        (7, 0o100_644, true),
        (8, 0o40755, false),
        (0, 0o40755, false),
        (7, 0o40775, false),
        (7, 0o40757, false),
    ] {
        assert_eq!(mine(owner, mode, 7), want, "{owner} {mode:o}");
    }
    for (owner, mode, want) in [
        (7, 0o40755, true),
        (0, 0o40755, true),
        (0, 0o41777, true),
        (8, 0o40755, false),
        (7, 0o41777, false),
        (0, 0o40777, false),
        (0, 0o40775, false),
    ] {
        assert_eq!(safe_above(owner, mode, 7), want, "{owner} {mode:o}");
    }
}

#[test]
fn a_copy_others_may_write_is_refused() {
    for (part, mode) in [
        ("", 0o775),
        ("", 0o757),
        ("skills", 0o777),
        ("skills/review-rules", 0o777),
        ("integrations/claude-code", 0o775),
        ("integrations/claude-code/.claude-plugin/plugin.json", 0o666),
        ("../..", 0o777),
    ] {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let package = lay(&cache, "a", "1", "1.2.3");
        assert_eq!(
            cached(Some(cache.clone()), None, "1.2.3"),
            Some(root(&package))
        );
        chmod(&package.join(part), mode);
        assert_eq!(
            cached(Some(cache), None, "1.2.3"),
            None,
            "{part} at {mode:o}"
        );
    }
}

#[test]
fn a_part_linked_out_of_the_copy_is_refused() {
    for part in ["skills", "integrations/claude-code", "skills/review-rules"] {
        let d = tempfile::tempdir().unwrap();
        let cache = d.path().join("xdg");
        let package = lay(&cache, "a", "1", "1.2.3");
        // A checkout elsewhere, laid as the copy would be.
        let checkout = lay(&d.path().join("checkout"), "z", "1", "1.2.3");
        std::fs::remove_dir_all(package.join(part)).unwrap();
        symlink(checkout.join(part), package.join(part)).unwrap();
        assert_eq!(cached(Some(cache), None, "1.2.3"), None, "{part}");
    }
}
