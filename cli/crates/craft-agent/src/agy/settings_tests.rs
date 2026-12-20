use std::path::{Path, PathBuf};

#[cfg(not(windows))]
use super::paths::is_sensitive_dir_with_case_and_sources;
use super::paths::{
    CASE_INSENSITIVE_PATHS, CraftRule, ambient_home_from, ambient_sources_dir_from,
    is_sensitive_cache_root_with_case, is_sensitive_dir_with_case, is_sensitive_dot_craft_path,
    path_starts_with, paths_equal_with_case,
};
#[cfg(unix)]
use super::paths::{ambient_home, is_sensitive_system_dir_with_custom_roots, passwd_home};
use super::{
    add_dir_args, add_dir_args_with, is_sensitive_cache_root, is_sensitive_dir, paths_equal,
    read_rule, strip_windows_verbatim, valid_read_dir, valid_read_dir_with_home,
    valid_read_dir_with_home_and_sources,
};

#[test]
fn strip_windows_verbatim_handles_drive_unc_and_regular_paths() {
    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\C:\Users\a\consumers.json")),
        PathBuf::from(r"C:\Users\a\consumers.json")
    );
    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\c:\Users\a\consumers.json")),
        PathBuf::from(r"c:\Users\a\consumers.json")
    );
    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\C:\")),
        PathBuf::from(r"C:\")
    );
    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\UNC\srv\share\consumers.json")),
        PathBuf::from(r"\\srv\share\consumers.json")
    );
    assert_eq!(
        strip_windows_verbatim(Path::new(r"\\?\unc\srv\share\consumers.json")),
        PathBuf::from(r"\\srv\share\consumers.json")
    );

    for unchanged in [
        "/tmp/run/consumers.json",
        r"C:\Users\a\consumers.json",
        r"\\srv\share\consumers.json",
        r"\\?\Volume{1234}\consumers.json",
        r"\\?\C:relative\consumers.json",
        r"\\?\",
    ] {
        assert_eq!(
            strip_windows_verbatim(Path::new(unchanged)),
            PathBuf::from(unchanged),
            "path should remain unchanged: {unchanged}"
        );
    }
}

#[test]
fn read_rule_accepts_clean_absolute_paths_and_rejects_traversal_and_unsafe_chars() {
    #[cfg(not(windows))]
    {
        assert_eq!(
            read_rule(Path::new("/tmp/.craft/.tmp123/run/consumers.json")),
            Some("read_file(/tmp/.craft/.tmp123/run/consumers.json)".to_owned())
        );
    }

    #[cfg(windows)]
    {
        assert_eq!(
            read_rule(Path::new(r"C:\tmp\.craft\.tmp123\run\consumers.json")),
            Some(r"read_file(C:\tmp\.craft\.tmp123\run\consumers.json)".to_owned())
        );
        assert_eq!(
            read_rule(Path::new(r"\\srv\share\.craft\run\consumers.json")),
            Some(r"read_file(\\srv\share\.craft\run\consumers.json)".to_owned())
        );
    }

    for relative in [
        "",
        "consumers.json",
        "relative/consumers.json",
        "./consumers.json",
        "../consumers.json",
    ] {
        assert_eq!(
            read_rule(Path::new(relative)),
            None,
            "relative path must be rejected by read_rule: {relative:?}"
        );
    }

    #[cfg(windows)]
    let base = Path::new(r"C:\tmp");
    #[cfg(not(windows))]
    let base = Path::new("/tmp");

    for suffix in [
        "run/../consumers.json",
        "run/./consumers.json",
        "run/.",
        "run/..",
        "bad(path/consumers.json",
        "bad)path/consumers.json",
        "bad*path/consumers.json",
        "bad?path/consumers.json",
        "bad[path/consumers.json",
        "bad]path/consumers.json",
        "bad{path/consumers.json",
        "bad}path/consumers.json",
        "bad\npath/consumers.json",
        "bad\rpath/consumers.json",
        "bad\0path/consumers.json",
        "bad\tpath/consumers.json",
        "bad\x1bpath/consumers.json",
    ] {
        let rejected = base.join(suffix);
        assert!(
            rejected.is_absolute(),
            "test path must be absolute on this platform: {rejected:?}"
        );
        assert_eq!(
            read_rule(&rejected),
            None,
            "path must be rejected by read_rule: {rejected:?}"
        );
    }

    #[cfg(windows)]
    for win_traversal in [
        r"C:\tmp\run\..\consumers.json",
        r"C:\tmp\run\.\consumers.json",
        r"C:\tmp\run\.",
        r"C:\tmp\run\..",
    ] {
        assert_eq!(
            read_rule(Path::new(win_traversal)),
            None,
            "Windows traversal path must be rejected by read_rule: {win_traversal:?}"
        );
    }

    #[cfg(not(windows))]
    assert_eq!(
        read_rule(Path::new(r"/tmp/bad\path/consumers.json")),
        None,
        "backslash glob escape must be rejected on non-Windows"
    );
}

#[test]
fn valid_read_dir_accepts_regular_dir_and_rejects_roots_symlinks_relative_traversal_and_non_utf8() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let real = base.join("repo");
    let sub = base.join("sub");
    std::fs::create_dir_all(&real).unwrap();
    std::fs::create_dir_all(&sub).unwrap();
    let file = base.join("file.txt");
    std::fs::write(&file, "hello").unwrap();

    let expected = real.to_str().unwrap().to_owned();
    assert_eq!(valid_read_dir(&real), Some(expected.clone()));
    let with_slash = PathBuf::from(format!("{expected}/"));
    assert_eq!(valid_read_dir(&with_slash), Some(expected));

    // Filesystem roots must be rejected.
    #[cfg(not(windows))]
    for root in ["/", "///"] {
        assert_eq!(
            valid_read_dir(Path::new(root)),
            None,
            "root must be rejected: {root:?}"
        );
    }
    #[cfg(windows)]
    for root in [r"C:\", r"\\server\share\"] {
        assert_eq!(
            valid_read_dir(Path::new(root)),
            None,
            "root must be rejected: {root:?}"
        );
    }

    // Existing relative directory without `.`/`..` segments must be rejected.
    let existing_rel = Path::new("src");
    assert!(
        existing_rel.is_dir() && !existing_rel.is_absolute(),
        "test requires an existing relative directory without traversal segments"
    );
    assert_eq!(valid_read_dir(existing_rel), None);
    assert_eq!(valid_read_dir(Path::new(".")), None);

    // Regular file, missing path, and traversal segments must be rejected.
    for rejected in [
        file,
        base.join("missing"),
        base.join(".").join("repo"),
        sub.join("..").join("repo"),
        real.join("."),
        real.join(".."),
    ] {
        assert_eq!(
            valid_read_dir(&rejected),
            None,
            "path must be rejected: {rejected:?}"
        );
    }

    // Symlink (with and without trailing `/`) and non-UTF-8 existing directory must be rejected.
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;

        let link = base.join("repo-link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        let link_with_slash = PathBuf::from(format!("{}/", link.display()));
        assert_eq!(valid_read_dir(&link), None);
        assert_eq!(valid_read_dir(&link_with_slash), None);

        let non_utf8 = base.join(OsStr::from_bytes(b"bad-\xff-dir"));
        if cfg!(target_os = "linux") {
            std::fs::create_dir(&non_utf8).unwrap();
            assert!(std::fs::symlink_metadata(&non_utf8).is_ok_and(|m| m.is_dir()));
        } else {
            drop(std::fs::create_dir(&non_utf8));
        }
        assert_eq!(valid_read_dir(&non_utf8), None);
    }
}

#[test]
fn add_dir_args_deduplicates_against_skills_and_preserves_order() {
    let tmp = tempfile::tempdir().unwrap();
    let skills = tmp.path().join("skills");
    let dir1 = tmp.path().join("dir1");
    let dir2 = tmp.path().join("dir2");
    std::fs::create_dir_all(&skills).unwrap();
    std::fs::create_dir_all(&dir1).unwrap();
    std::fs::create_dir_all(&dir2).unwrap();

    let skills_slash = PathBuf::from(format!("{}/", skills.display()));
    let dir1_slash = PathBuf::from(format!("{}/", dir1.display()));
    let extras = vec![
        skills_slash,
        dir1_slash,
        dir1.clone(),
        tmp.path().join("missing"),
        dir2.clone(),
    ];

    assert_eq!(
        add_dir_args(&skills, true, &extras),
        vec![
            skills.display().to_string(),
            dir1.display().to_string(),
            dir2.display().to_string(),
        ]
    );
    assert_eq!(
        add_dir_args(&skills, false, &extras),
        vec![
            skills.display().to_string(),
            dir1.display().to_string(),
            dir2.display().to_string(),
        ]
    );
}

fn assert_blocked_dir(path: &Path, home: Option<&Path>, label: &str) {
    let canon = strip_windows_verbatim(&std::fs::canonicalize(path).unwrap());
    assert!(
        is_sensitive_dir(path, &canon, home),
        "{label}: must be sensitive: {path:?}"
    );
    assert_eq!(
        valid_read_dir_with_home(path, home),
        None,
        "{label}: must be rejected: {path:?}"
    );
}

#[test]
fn is_sensitive_dir_and_valid_read_dir_block_home_dot_craft_and_sensitive_subdirs() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dot_craft = home.join(".craft");
    let runs = dot_craft.join("runs");
    let run_one = runs.join("r1");
    let projects = dot_craft.join("projects");
    let worktrees = dot_craft.join("worktrees");
    let bin_dir = dot_craft.join("bin");
    let said_dir = dot_craft.join("said");
    let sources_root = dot_craft.join("sources");
    let sources_host = sources_root.join("github.com");
    let sources_org = sources_host.join("org");
    let sources_repo = sources_org.join("repo.0123456789ab@v1");
    let ssh = home.join(".ssh");
    let ssh_keys = ssh.join("keys");
    let aws = home.join(".aws");
    let gnupg = home.join(".gnupg");
    let kube = home.join(".kube");
    let config = home.join(".config");
    let custom_repo = tmp
        .path()
        .join("custom-sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for d in [
        &run_one,
        &projects,
        &worktrees,
        &bin_dir,
        &said_dir,
        &sources_repo,
        &ssh_keys,
        &aws,
        &gnupg,
        &kube,
        &config,
        &custom_repo,
    ] {
        std::fs::create_dir_all(d).unwrap();
    }

    for blocked in [
        tmp.path(),
        &home,
        &dot_craft,
        &runs,
        &run_one,
        &projects,
        &worktrees,
        &bin_dir,
        &said_dir,
        &sources_root,
        &sources_host,
        &sources_org,
        &ssh,
        &ssh_keys,
        &aws,
        &gnupg,
        &kube,
        &config,
    ] {
        assert_blocked_dir(blocked, Some(&home), "explicit home");
    }

    for allowed in [&sources_repo, &custom_repo] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(allowed).unwrap());
        assert!(!is_sensitive_dir(allowed, &canon, Some(&home)));
        assert_eq!(
            valid_read_dir_with_home(allowed, Some(&home)),
            Some(allowed.to_str().unwrap().to_owned())
        );
    }

    let sources_canon = strip_windows_verbatim(&std::fs::canonicalize(&sources_root).unwrap());
    assert!(!is_sensitive_cache_root(
        &sources_root,
        &sources_canon,
        Some(&home)
    ));
    for bad_root in [&home, &dot_craft, &runs, &projects, &worktrees, &ssh] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(bad_root).unwrap());
        assert!(
            is_sensitive_cache_root(bad_root, &canon, Some(&home)),
            "cache root must be rejected: {bad_root:?}"
        );
    }
}

#[test]
fn valid_read_dir_requires_prepared_source_leaf_under_dot_craft_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let sources_host = home.join(".craft").join("sources").join("github.com");
    let sources_org = sources_host.join("org");
    let sources_repo = sources_org.join("repo.0123456789ab@v1");
    let sources_solo_repo = sources_host.join("repo.0123456789ab@v1");
    let sources_slash_rev = sources_org.join("repo.0123456789ab@release~1.0");
    let bad_leaf_upper_hex = sources_org.join("repo.0123456789AB@v1");
    let bad_leaf_no_hash = sources_org.join("repo@v1");
    let bad_leaf_lock = sources_org.join("repo.0123456789ab@v1.lock");
    for d in [
        &sources_repo,
        &sources_solo_repo,
        &sources_slash_rev,
        &bad_leaf_upper_hex,
        &bad_leaf_no_hash,
        &bad_leaf_lock,
    ] {
        std::fs::create_dir_all(d).unwrap();
    }

    for blocked in [
        &sources_host,
        &sources_org,
        &bad_leaf_upper_hex,
        &bad_leaf_no_hash,
        &bad_leaf_lock,
    ] {
        assert_blocked_dir(blocked, Some(&home), "non-leaf under .craft/sources");
    }

    for allowed in [&sources_repo, &sources_solo_repo, &sources_slash_rev] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(allowed).unwrap());
        assert!(!is_sensitive_dir(allowed, &canon, Some(&home)));
        assert_eq!(
            valid_read_dir_with_home(allowed, Some(&home)),
            Some(allowed.to_str().unwrap().to_owned())
        );
    }
}

#[test]
fn is_sensitive_dir_blocks_system_roots_and_standalone_dot_craft_with_home_none() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dot_craft = home.join(".craft");
    let runs = dot_craft.join("runs");
    let run_one = runs.join("r1");
    let projects = dot_craft.join("projects");
    let worktrees = dot_craft.join("worktrees");
    let sources_root = dot_craft.join("sources");
    let sources_host = sources_root.join("github.com");
    let sources_org = sources_host.join("org");
    let sources_repo = sources_org.join("repo.0123456789ab@v1");
    for d in [&run_one, &projects, &worktrees, &sources_repo] {
        std::fs::create_dir_all(d).unwrap();
    }

    for sys in [
        "/etc",
        "/etc/ssl",
        "/private",
        "/private/etc",
        "/private/etc/ssl",
        "/proc",
        "/proc/self",
        "/sys",
        "/sys/kernel",
        "/dev",
        "/dev/shm",
    ] {
        let p = Path::new(sys);
        assert!(
            is_sensitive_dir(p, p, Some(&home)),
            "system root must be sensitive: {sys}"
        );
        assert!(
            is_sensitive_dir(p, p, None),
            "system root must be sensitive with home=None: {sys}"
        );
        assert!(
            is_sensitive_cache_root(p, p, Some(&home)),
            "system root must be sensitive cache root: {sys}"
        );
    }
    #[cfg(unix)]
    if Path::new("/etc").is_dir() {
        assert_eq!(
            valid_read_dir_with_home(Path::new("/etc"), Some(&home)),
            None
        );
    }

    for blocked in [
        &dot_craft,
        &runs,
        &run_one,
        &projects,
        &worktrees,
        &sources_root,
        &sources_host,
        &sources_org,
    ] {
        assert_blocked_dir(blocked, None, "home=None");
    }
    let repo_canon = strip_windows_verbatim(&std::fs::canonicalize(&sources_repo).unwrap());
    assert!(!is_sensitive_dir(&sources_repo, &repo_canon, None));
    assert_eq!(
        valid_read_dir_with_home(&sources_repo, None),
        Some(sources_repo.to_str().unwrap().to_owned())
    );
}

#[cfg(not(windows))]
#[test]
fn is_sensitive_dir_and_cache_root_block_private_parent_without_blocking_private_tmp() {
    let macos_home = Path::new("/Users/alice");
    let private_dir = Path::new("/private");
    assert!(is_sensitive_dir(private_dir, private_dir, Some(macos_home)));
    assert!(is_sensitive_cache_root(
        private_dir,
        private_dir,
        Some(macos_home)
    ));
    let private_tmp_repo = Path::new("/private/tmp/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_dir(
        private_tmp_repo,
        private_tmp_repo,
        Some(macos_home)
    ));
    assert!(!is_sensitive_cache_root(
        Path::new("/private/tmp/sources"),
        Path::new("/private/tmp/sources"),
        Some(macos_home)
    ));
    let private_var_repo =
        Path::new("/private/var/folders/xx/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_dir(
        private_var_repo,
        private_var_repo,
        Some(macos_home)
    ));
}

#[test]
fn valid_read_dir_fails_closed_on_bad_home_and_canonicalizes_traversal_home() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let sub = tmp.path().join("sub");
    let runs = home.join(".craft").join("runs");
    let run_one = runs.join("r1");
    let sources_repo = home
        .join(".craft")
        .join("sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for d in [&sub, &run_one, &sources_repo] {
        std::fs::create_dir_all(d).unwrap();
    }
    let repo_canon = strip_windows_verbatim(&std::fs::canonicalize(&sources_repo).unwrap());

    let unresolvable = tmp.path().join("missing").join("..").join("home");
    for bad_home in [Path::new("relative/home"), unresolvable.as_path()] {
        assert!(is_sensitive_dir(&sources_repo, &repo_canon, Some(bad_home)));
        assert_eq!(
            valid_read_dir_with_home(&sources_repo, Some(bad_home)),
            None
        );
    }

    let traversal_home = sub.join("..").join("home");
    for blocked in [tmp.path(), &home, &runs, &run_one] {
        assert_eq!(
            valid_read_dir_with_home(blocked, Some(&traversal_home)),
            None
        );
    }
    assert_eq!(
        valid_read_dir_with_home(&sources_repo, Some(&traversal_home)),
        Some(sources_repo.to_str().unwrap().to_owned())
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_rejects_symlinked_craft_runs_and_home_aliases() {
    let tmp = tempfile::tempdir().unwrap();

    // Symlinked `~/.craft/runs -> <other>/real_runs` rejects `<other>/real_runs` and children.
    let home_runs = tmp.path().join("home-runs");
    std::fs::create_dir_all(home_runs.join(".craft")).unwrap();
    let real_runs = tmp.path().join("other").join("real_runs");
    let real_runs_child = real_runs.join("r1");
    std::fs::create_dir_all(&real_runs_child).unwrap();
    std::os::unix::fs::symlink(&real_runs, home_runs.join(".craft").join("runs")).unwrap();
    assert_eq!(valid_read_dir_with_home(&real_runs, Some(&home_runs)), None);
    assert_eq!(
        valid_read_dir_with_home(&real_runs_child, Some(&home_runs)),
        None
    );

    // Symlinked `~/.craft -> <other>/real_craft` (with NO `runs/` yet) rejects `<other>/real_craft`,
    // `<other>/real_craft/projects`, and `<other>/real_craft/sources`, while permitting
    // `<other>/real_craft/sources/github.com/org/repo.0123456789ab@v1`.
    let home_craft = tmp.path().join("home-craft");
    std::fs::create_dir_all(&home_craft).unwrap();
    let real_craft = tmp.path().join("real_craft");
    let real_craft_projects = real_craft.join("projects");
    let real_craft_sources = real_craft.join("sources");
    let real_craft_sources_org = real_craft_sources.join("github.com").join("org");
    let real_craft_repo = real_craft_sources_org.join("repo.0123456789ab@v1");
    std::fs::create_dir_all(&real_craft_projects).unwrap();
    std::fs::create_dir_all(&real_craft_repo).unwrap();
    std::os::unix::fs::symlink(&real_craft, home_craft.join(".craft")).unwrap();
    for blocked in [
        &real_craft,
        &real_craft_projects,
        &real_craft_sources,
        &real_craft_sources_org,
    ] {
        assert_eq!(
            valid_read_dir_with_home(blocked, Some(&home_craft)),
            None,
            "symlinked ~/.craft must reject {blocked:?}"
        );
    }
    assert_eq!(
        valid_read_dir_with_home(&real_craft_repo, Some(&home_craft)),
        Some(real_craft_repo.to_str().unwrap().to_owned())
    );

    // Regular leaf reached through a symlinked ancestor that canonicalizes to `$HOME` is rejected.
    let parent_alias = tmp.path().join("parent-alias");
    std::os::unix::fs::symlink(tmp.path(), &parent_alias).unwrap();
    let aliased_home = parent_alias.join("home-craft");
    assert!(std::fs::symlink_metadata(&aliased_home).is_ok_and(|m| m.is_dir()));
    assert_eq!(
        valid_read_dir_with_home(&aliased_home, Some(&home_craft)),
        None
    );

    // Symlinked ancestor hiding `.craft`: `norm` has no `.craft` segment while `canon` does,
    // pinning `is_sensitive_dot_craft_path(canon, ...)` independently of `home`.
    let other_dot_craft = tmp.path().join("other-dot-craft").join(".craft");
    let other_run_one = other_dot_craft.join("runs").join("r1");
    std::fs::create_dir_all(&other_run_one).unwrap();
    let craft_alias = tmp.path().join("craft-alias");
    std::os::unix::fs::symlink(&other_dot_craft, &craft_alias).unwrap();
    let aliased_run = craft_alias.join("runs").join("r1");
    let aliased_run_canon = strip_windows_verbatim(&std::fs::canonicalize(&aliased_run).unwrap());
    assert!(
        !aliased_run.to_string_lossy().contains(".craft"),
        "norm path must not contain .craft so the canon check is exercised"
    );
    assert!(is_sensitive_dir(&aliased_run, &aliased_run_canon, None));
    assert!(is_sensitive_cache_root(
        &aliased_run,
        &aliased_run_canon,
        None
    ));
    assert_eq!(valid_read_dir_with_home(&aliased_run, None), None);
}

#[cfg(unix)]
#[test]
fn valid_read_dir_traversal_symlink_home_blocks_both_lexical_and_canonical_parents() {
    let tmp = tempfile::tempdir().unwrap();
    let mnt_homes = tmp.path().join("mnt").join("homes");
    let mnt_sub = mnt_homes.join("sub");
    let real_root = tmp.path().join("real");
    let real_users = real_root.join("users");
    let real_alice = real_users.join("alice");
    let real_runs = real_alice.join(".craft").join("runs");
    let real_run_one = real_runs.join("r1");
    let real_sources_repo = real_alice
        .join(".craft")
        .join("sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    let real_nested = real_alice.join("nested");
    for d in [&mnt_sub, &real_run_one, &real_sources_repo, &real_nested] {
        std::fs::create_dir_all(d).unwrap();
    }
    let sym_alice = mnt_sub.join("alice");
    std::os::unix::fs::symlink(&real_alice, &sym_alice).unwrap();

    for traversal_home in [sym_alice.join("."), sym_alice.join("nested").join("..")] {
        for blocked in [
            &mnt_sub,
            &real_users,
            &real_alice,
            &real_runs,
            &real_run_one,
        ] {
            let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
            assert!(
                is_sensitive_dir(blocked, &canon, Some(&traversal_home)),
                "must be sensitive for traversal symlink HOME {traversal_home:?}: {blocked:?}"
            );
            assert_eq!(
                valid_read_dir_with_home(blocked, Some(&traversal_home)),
                None,
                "must be rejected for traversal symlink HOME {traversal_home:?}: {blocked:?}"
            );
        }

        assert_eq!(
            valid_read_dir_with_home(&real_sources_repo, Some(&traversal_home)),
            Some(real_sources_repo.to_str().unwrap().to_owned())
        );
    }

    // `..` directly after a symlink: lexical collapse yields `mnt_sub`, while canonical resolution
    // follows `sym_alice -> real_users/alice` then `..` -> `real_users`. Dropping canonical from
    // `normalize_home` would fail to reject `real_users` and `real_root`.
    let sym_parent_traversal = sym_alice.join("..");
    for blocked in [
        &mnt_homes,
        &mnt_sub,
        &real_root,
        &real_users,
        &real_runs,
        &real_run_one,
    ] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
        assert!(
            is_sensitive_dir(blocked, &canon, Some(&sym_parent_traversal)),
            "must be sensitive for sym_alice/.. HOME: {blocked:?}"
        );
        assert_eq!(
            valid_read_dir_with_home(blocked, Some(&sym_parent_traversal)),
            None,
            "must be rejected for sym_alice/.. HOME: {blocked:?}"
        );
    }
    assert_eq!(
        valid_read_dir_with_home(&real_sources_repo, Some(&sym_parent_traversal)),
        Some(real_sources_repo.to_str().unwrap().to_owned())
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_symlink_home_rejects_canonical_home_and_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let sym_parent = tmp.path().join("sym-parent");
    let real_parent = tmp.path().join("real-parent");
    let real_home = real_parent.join("alice");
    let real_sources_repo = real_home
        .join(".craft")
        .join("sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    let external_runs = tmp.path().join("external-store");
    let external_run_one = external_runs.join("r1");
    for d in [&sym_parent, &real_sources_repo, &external_run_one] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::os::unix::fs::symlink(&external_runs, real_home.join(".craft").join("runs")).unwrap();
    let sym_home = sym_parent.join("alice");
    std::os::unix::fs::symlink(&real_home, &sym_home).unwrap();

    for blocked in [
        &sym_parent,
        &real_parent,
        &real_home,
        &external_runs,
        &external_run_one,
    ] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
        assert!(
            is_sensitive_dir(blocked, &canon, Some(&sym_home)),
            "must be sensitive for symlinked HOME: {blocked:?}"
        );
        assert_eq!(
            valid_read_dir_with_home(blocked, Some(&sym_home)),
            None,
            "must be rejected for symlinked HOME: {blocked:?}"
        );
    }

    assert_eq!(
        valid_read_dir_with_home(&real_sources_repo, Some(&sym_home)),
        Some(real_sources_repo.to_str().unwrap().to_owned())
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_symlink_home_without_dot_craft_rejects_canonical_home_and_parent() {
    let tmp = tempfile::tempdir().unwrap();
    let sym_parent = tmp.path().join("sym-parent");
    let real_parent = tmp.path().join("real-parent");
    let real_home = real_parent.join("alice");
    let sibling_cache_repo = tmp
        .path()
        .join("custom-sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for d in [&sym_parent, &real_home, &sibling_cache_repo] {
        std::fs::create_dir_all(d).unwrap();
    }
    assert!(
        !real_home.join(".craft").exists(),
        "real_home/.craft must be absent to exercise canonical home arm independently"
    );
    let sym_home = sym_parent.join("alice");
    std::os::unix::fs::symlink(&real_home, &sym_home).unwrap();

    for blocked in [&sym_parent, &real_parent, &real_home] {
        let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
        assert!(
            is_sensitive_dir(blocked, &canon, Some(&sym_home)),
            "must be sensitive without real_home/.craft: {blocked:?}"
        );
        assert_eq!(
            valid_read_dir_with_home(blocked, Some(&sym_home)),
            None,
            "must be rejected without real_home/.craft: {blocked:?}"
        );
    }

    assert_eq!(
        valid_read_dir_with_home(&sibling_cache_repo, Some(&sym_home)),
        Some(sibling_cache_repo.to_str().unwrap().to_owned())
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_blocks_canonical_ancestors_of_double_symlinked_home() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    // State 1 (all paths exist):
    // `<base>/mnt -> <base>/real-root`
    // `<base>/real-root/users/alice -> <base>/real-homes/alice`
    // `HOME = <base>/mnt/users/alice`
    let real_root = base.join("real-root");
    let real_users = real_root.join("users");
    let real_homes = base.join("real-homes");
    let real_alice = real_homes.join("alice");
    let alice_sources_repo = real_alice
        .join(".craft")
        .join("sources")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    let custom_repo = base
        .join("custom-cache")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for d in [&real_users, &alice_sources_repo, &custom_repo] {
        std::fs::create_dir_all(d).unwrap();
    }
    let mnt = base.join("mnt");
    std::os::unix::fs::symlink(&real_root, &mnt).unwrap();
    std::os::unix::fs::symlink(&real_alice, real_users.join("alice")).unwrap();
    let double_sym_home = mnt.join("users").join("alice");

    for blocked in [
        base,
        &real_root,
        &real_users,
        &real_homes,
        &real_alice,
        &mnt.join("users"),
    ] {
        assert_blocked_dir(blocked, Some(&double_sym_home), "State 1");
    }
    for allowed in [&alice_sources_repo, &custom_repo] {
        assert_eq!(
            valid_read_dir_with_home(allowed, Some(&double_sym_home)),
            Some(allowed.to_str().unwrap().to_owned())
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_read_dir_blocks_canonical_ancestors_when_home_does_not_exist_under_symlink() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    // State 2 (non-existent `$HOME` beneath a symlinked parent):
    // `<base>/mnt -> <base>/real-root`, `HOME = <base>/mnt/users/bob` (does not exist).
    let real_root = base.join("real-root");
    let real_users = real_root.join("users");
    let custom_repo = base
        .join("custom-cache")
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for d in [&real_users, &custom_repo] {
        std::fs::create_dir_all(d).unwrap();
    }
    let mnt = base.join("mnt");
    std::os::unix::fs::symlink(&real_root, &mnt).unwrap();

    let missing_home = mnt.join("users").join("bob");
    assert!(!missing_home.exists());
    for blocked in [base, &real_root, &real_users, &mnt.join("users")] {
        assert_blocked_dir(blocked, Some(&missing_home), "State 2");
    }
    let reconstructed_bob = real_users.join("bob");
    for lexical_blocked in [
        reconstructed_bob.clone(),
        reconstructed_bob.join(".ssh"),
        reconstructed_bob.join(".craft").join("projects"),
    ] {
        assert!(
            is_sensitive_dir(&lexical_blocked, &lexical_blocked, Some(&missing_home)),
            "State 2 must protect reconstructed home path: {lexical_blocked:?}"
        );
    }
    // Even when intermediate `users/` also does not exist yet beneath symlinked `mnt/`.
    let deeper_missing_home = mnt.join("nonexistent-users").join("bob");
    let reconstructed_mid = real_root.join("nonexistent-users");
    assert!(is_sensitive_dir(
        &reconstructed_mid,
        &reconstructed_mid,
        Some(&deeper_missing_home)
    ));
    assert_eq!(
        valid_read_dir_with_home(&real_root, Some(&deeper_missing_home)),
        None
    );
    assert_eq!(
        valid_read_dir_with_home(&custom_repo, Some(&missing_home)),
        Some(custom_repo.to_str().unwrap().to_owned())
    );
}

#[test]
fn case_insensitive_dot_craft_and_path_starts_with_wiring() {
    assert_eq!(
        CASE_INSENSITIVE_PATHS,
        cfg!(any(windows, target_os = "macos"))
    );

    for sensitive in [
        "/tmp/.CRAFT",
        "/tmp/.Craft/Runs",
        "/tmp/.CRAFT/RUNS/r1",
        "/tmp/.CRAFT/Projects",
        "/tmp/.CRAFT/Sources",
        "/tmp/.CRAFT/Sources/github.com",
    ] {
        let p = Path::new(sensitive);
        assert!(is_sensitive_dot_craft_path(p, true, CraftRule::ReadDir));
        assert!(is_sensitive_dir_with_case(p, p, None, true));
        assert!(!is_sensitive_dot_craft_path(p, false, CraftRule::ReadDir));
        assert!(!is_sensitive_dir_with_case(p, p, None, false));
    }
    assert!(is_sensitive_dir_with_case(
        Path::new("/tmp/.craft/RUNS"),
        Path::new("/tmp/.craft/RUNS"),
        None,
        true
    ));
    let valid_mixed_sources = Path::new("/tmp/.CRAFT/SOURCES/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_dir_with_case(
        valid_mixed_sources,
        valid_mixed_sources,
        None,
        true
    ));

    assert!(path_starts_with(
        Path::new("/users/ephemeral"),
        Path::new("/Users"),
        true
    ));
    assert!(!path_starts_with(
        Path::new("/users/ephemeral"),
        Path::new("/Users"),
        false
    ));
    assert!(!path_starts_with(
        Path::new("/Users"),
        Path::new("/users/ephemeral"),
        true
    ));
    assert!(!path_starts_with(
        Path::new("/users2/ephemeral"),
        Path::new("/Users"),
        true
    ));
    assert!(path_starts_with(
        Path::new("/Users/ephemeral/.CRAFT/RUNS/r1"),
        Path::new("/users/ephemeral/.craft/runs"),
        true
    ));
}

#[test]
fn case_insensitive_is_sensitive_dir_home_and_system_roots_wiring() {
    #[cfg(not(windows))]
    {
        let home = Path::new("/homes/alice");
        for mixed in [
            "/HOMES",
            "/Homes/Alice",
            "/Homes/Alice/.SSH",
            "/Homes/Alice/.AWS",
            "/Homes/Alice/.CRAFT/PROJECTS",
            "/Homes/Alice/.CRAFT/SOURCES",
            "/Homes/Alice/.CRAFT/SOURCES/github.com",
            "/Homes/Alice/.CRAFT/SOURCES/github.com/org",
            "/USERS",
            "/USERS/Bob",
            "/USERS/Bob/.SSH",
            "/HOME",
            "/HOME/Bob",
            "/VAR/HOME/Bob",
            "/ETC",
            "/Private",
            "/Private/Etc",
            "/PROC",
            "/SYS",
            "/DEV",
            "/RUN",
            "/PRIVATE/VAR/RUN",
            "/VAR/LOG",
            "/PRIVATE/VAR/LOG",
            "/BOOT",
            "/SYSTEM",
            "/LIBRARY",
            "/PRIVATE/VAR/DB",
            "/ROOT",
        ] {
            let p = Path::new(mixed);
            assert!(
                is_sensitive_dir_with_case(p, p, Some(home), true),
                "case-insensitive is_sensitive_dir must reject: {mixed}"
            );
            assert!(
                !is_sensitive_dir_with_case(p, p, Some(home), false),
                "case-sensitive is_sensitive_dir must not reject mixed-case: {mixed}"
            );
        }
        let valid_home_repo =
            Path::new("/Homes/Alice/.CRAFT/SOURCES/github.com/org/repo.0123456789ab@v1");
        assert!(!is_sensitive_dir_with_case(
            valid_home_repo,
            valid_home_repo,
            Some(home),
            true
        ));
    }

    #[cfg(windows)]
    {
        let home = Path::new(r"c:\users\alice");
        for blocked in [r"C:\Users", r"C:\Users\Alice", r"C:\Users\Alice\.SSH"] {
            let p = Path::new(blocked);
            assert!(is_sensitive_dir_with_case(p, p, Some(home), true));
        }
        assert!(is_sensitive_dir_with_case(
            Path::new(r"C:\Users\Alice\.CRAFT\RUNS\r1"),
            Path::new(r"C:\Users\Alice\.CRAFT\RUNS\r1"),
            Some(home),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            Path::new(r"C:\Users\Alice\.CRAFT\RUNS\r1"),
            Path::new(r"C:\Users\Alice\.CRAFT\RUNS\r1"),
            Some(home),
            false
        ));
        let custom_home = Path::new(r"c:\homes\alice");
        for mixed in [
            r"C:\Homes",
            r"C:\Homes\Alice",
            r"C:\Homes\Alice\.SSH",
            r"C:\Homes\Alice\.CRAFT\RUNS\r1",
        ] {
            let p = Path::new(mixed);
            assert!(is_sensitive_dir_with_case(p, p, Some(custom_home), true));
            assert!(!is_sensitive_dir_with_case(p, p, Some(custom_home), false));
        }
    }
}

#[test]
fn case_insensitive_wiring_exercises_canonicalize_and_cache_root() {
    let tmp = tempfile::tempdir().unwrap();
    let real_root = tmp.path().join("real_root");
    let real_users = real_root.join("users");
    let real_alice = real_users.join("alice");
    let real_runs = real_alice.join(".craft").join("runs");
    let real_sources = real_alice.join(".craft").join("sources");
    let real_repo = real_sources
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    let real_ssh = real_alice.join(".ssh");
    for d in [&real_runs, &real_repo, &real_ssh] {
        std::fs::create_dir_all(d).unwrap();
    }

    let canon_root = strip_windows_verbatim(&std::fs::canonicalize(&real_root).unwrap());
    let mixed_users = canon_root.join("USERS");
    let mixed_alice = mixed_users.join("ALICE");
    let mixed_ssh = mixed_alice.join(".SSH");
    let mixed_runs = mixed_alice.join(".CRAFT").join("RUNS");
    let mixed_sources = mixed_alice.join(".CRAFT").join("SOURCES");
    let mixed_sources_org = mixed_sources.join("github.com").join("org");
    let mixed_sources_repo = mixed_sources_org.join("repo.0123456789ab@v1");

    for blocked in [&mixed_users, &mixed_alice, &mixed_ssh, &mixed_runs] {
        assert!(
            is_sensitive_dir_with_case(blocked, blocked, Some(&real_alice), true),
            "case-insensitive read dir must reject on-disk home path: {blocked:?}"
        );
        assert!(
            !is_sensitive_dir_with_case(blocked, blocked, Some(&real_alice), false),
            "case-sensitive read dir must not reject mixed-case path: {blocked:?}"
        );
        assert!(
            is_sensitive_cache_root_with_case(blocked, blocked, Some(&real_alice), true),
            "case-insensitive cache root must reject on-disk home path: {blocked:?}"
        );
        assert!(
            !is_sensitive_cache_root_with_case(blocked, blocked, Some(&real_alice), false),
            "case-sensitive cache root must not reject mixed-case path: {blocked:?}"
        );
    }

    // `CraftRule::CacheRoot` permits `.CRAFT/SOURCES` (and subdirs), while `CraftRule::ReadDir`
    // rejects `.CRAFT/SOURCES` and intermediate `org/` and allows only prepared repo leaves.
    for cache_ok in [&mixed_sources, &mixed_sources_org] {
        assert!(is_sensitive_dir_with_case(
            cache_ok,
            cache_ok,
            Some(&real_alice),
            true
        ));
        assert!(!is_sensitive_cache_root_with_case(
            cache_ok,
            cache_ok,
            Some(&real_alice),
            true
        ));
    }
    assert!(!is_sensitive_dir_with_case(
        &mixed_sources_repo,
        &mixed_sources_repo,
        Some(&real_alice),
        true
    ));
    assert!(!is_sensitive_cache_root_with_case(
        &mixed_sources_repo,
        &mixed_sources_repo,
        Some(&real_alice),
        true
    ));

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    {
        for blocked in [&mixed_users, &mixed_alice, &mixed_ssh, &mixed_runs] {
            assert!(is_sensitive_dir(blocked, blocked, Some(&real_alice)));
            assert!(is_sensitive_cache_root(blocked, blocked, Some(&real_alice)));
            assert_eq!(valid_read_dir_with_home(blocked, Some(&real_alice)), None);
        }
        assert!(is_sensitive_dir(
            &mixed_sources,
            &mixed_sources,
            Some(&real_alice)
        ));
        assert!(!is_sensitive_cache_root(
            &mixed_sources,
            &mixed_sources,
            Some(&real_alice)
        ));
        assert!(!is_sensitive_dir(
            &mixed_sources_repo,
            &mixed_sources_repo,
            Some(&real_alice)
        ));
        if mixed_sources_repo.is_dir() {
            assert_eq!(
                valid_read_dir_with_home(&mixed_sources_repo, Some(&real_alice)),
                Some(mixed_sources_repo.to_str().unwrap().to_owned())
            );
        }
    }
}

#[cfg(unix)]
#[test]
fn case_insensitive_wiring_exercises_symlinked_runs_and_craft_canonical_overlap() {
    let tmp = tempfile::tempdir().unwrap();

    // Symlinked `~/.craft/runs -> other_runs/real_runs` has no `.craft` in its canonical target,
    // pinning `paths_overlap` and `overlaps_canonical_dir` with `canonicalize()` succeeding.
    let sym_home = tmp.path().join("sym_home");
    std::fs::create_dir_all(sym_home.join(".craft")).unwrap();
    let other_runs = tmp.path().join("other_runs");
    let real_ext_runs = other_runs.join("real_runs");
    std::fs::create_dir_all(real_ext_runs.join("r1")).unwrap();
    std::os::unix::fs::symlink(&real_ext_runs, sym_home.join(".craft").join("runs")).unwrap();
    let canon_other_runs = strip_windows_verbatim(&std::fs::canonicalize(&other_runs).unwrap());
    let mixed_other_runs = canon_other_runs.parent().unwrap().join("OTHER_RUNS");
    let mixed_ext_runs = canon_other_runs.join("REAL_RUNS");
    let mixed_ext_runs_child = mixed_ext_runs.join("r1");
    for blocked in [&mixed_other_runs, &mixed_ext_runs, &mixed_ext_runs_child] {
        assert!(is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&sym_home),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&sym_home),
            false
        ));
        assert!(is_sensitive_cache_root_with_case(
            blocked,
            blocked,
            Some(&sym_home),
            true
        ));
    }

    // Symlinked `~/.craft -> other_craft/real_craft` pins `overlaps_home_craft` and
    // `overlaps_dot_craft_root` with `case_insensitive = true` for both `ReadDir` and `CacheRoot`.
    let sym_craft_home = tmp.path().join("sym_craft_home");
    std::fs::create_dir_all(&sym_craft_home).unwrap();
    let other_craft = tmp.path().join("other_craft");
    let real_ext_craft = other_craft.join("real_craft");
    std::fs::create_dir_all(real_ext_craft.join("runs")).unwrap();
    std::fs::create_dir_all(real_ext_craft.join("sources/github.com/org/repo.0123456789ab@v1"))
        .unwrap();
    std::os::unix::fs::symlink(&real_ext_craft, sym_craft_home.join(".craft")).unwrap();
    let canon_other_craft = strip_windows_verbatim(&std::fs::canonicalize(&other_craft).unwrap());
    let mixed_ext_craft = canon_other_craft.join("REAL_CRAFT");
    let mixed_ext_craft_runs = mixed_ext_craft.join("RUNS");
    let mixed_ext_craft_sources = mixed_ext_craft.join("SOURCES");
    let mixed_ext_craft_repo = mixed_ext_craft_sources
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    for blocked in [&mixed_ext_craft, &mixed_ext_craft_runs] {
        assert!(is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&sym_craft_home),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&sym_craft_home),
            false
        ));
        assert!(is_sensitive_cache_root_with_case(
            blocked,
            blocked,
            Some(&sym_craft_home),
            true
        ));
    }
    assert!(is_sensitive_dir_with_case(
        &mixed_ext_craft_sources,
        &mixed_ext_craft_sources,
        Some(&sym_craft_home),
        true
    ));
    assert!(!is_sensitive_cache_root_with_case(
        &mixed_ext_craft_sources,
        &mixed_ext_craft_sources,
        Some(&sym_craft_home),
        true
    ));
    assert!(!is_sensitive_dir_with_case(
        &mixed_ext_craft_repo,
        &mixed_ext_craft_repo,
        Some(&sym_craft_home),
        true
    ));
}

#[test]
fn ambient_home_from_handles_home_userprofile_and_passwd_fallback() {
    let never_called = || -> Option<PathBuf> {
        panic!("passwd fallback must not be invoked when env or windows branch resolves")
    };

    assert_eq!(
        ambient_home_from(
            Some("/home/a".into()),
            Some(r"C:\Users\b".into()),
            true,
            never_called,
        ),
        Some(PathBuf::from("/home/a"))
    );
    assert_eq!(
        ambient_home_from(None, Some(r"C:\Users\b".into()), true, never_called,),
        Some(PathBuf::from(r"C:\Users\b"))
    );
    assert_eq!(
        ambient_home_from(
            Some("".into()),
            Some(r"C:\Users\b".into()),
            true,
            never_called,
        ),
        Some(PathBuf::from(r"C:\Users\b"))
    );
    assert_eq!(
        ambient_home_from(None, Some("".into()), true, never_called),
        None
    );
    assert_eq!(ambient_home_from(None, None, true, never_called), None);

    assert_eq!(
        ambient_home_from(
            Some("/home/a".into()),
            Some(r"C:\Users\b".into()),
            false,
            never_called,
        ),
        Some(PathBuf::from("/home/a"))
    );
    assert_eq!(
        ambient_home_from(None, Some(r"C:\Users\b".into()), false, || {
            Some(PathBuf::from("/home/from-passwd"))
        }),
        Some(PathBuf::from("/home/from-passwd"))
    );
    assert_eq!(
        ambient_home_from(Some("".into()), Some(r"C:\Users\b".into()), false, || {
            Some(PathBuf::from("/from-passwd"))
        }),
        Some(PathBuf::from("/from-passwd"))
    );
    assert_eq!(
        ambient_home_from(None, Some(r"C:\Users\b".into()), false, || None),
        None
    );

    #[cfg(unix)]
    {
        let pw = passwd_home();
        assert!(
            pw.as_deref()
                .is_some_and(|p| p.is_absolute() && !p.as_os_str().is_empty()),
            "Unix passwd_home must resolve an absolute directory, got {pw:?}"
        );
        let amb = ambient_home();
        assert!(
            amb.as_deref()
                .is_some_and(|p| p.is_absolute() && !p.as_os_str().is_empty()),
            "Unix ambient_home must resolve an absolute directory, got {amb:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_read_dir_and_cache_root_handle_symlinked_dot_craft_sources() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(home.join(".craft")).unwrap();

    let other = tmp.path().join("srv");
    let shared_sources = other.join("shared-sources");
    let shared_host = shared_sources.join("github.com");
    let shared_org = shared_host.join("org");
    let shared_repo = shared_org.join("repo.0123456789ab@v1");
    std::fs::create_dir_all(&shared_repo).unwrap();
    std::os::unix::fs::symlink(&shared_sources, home.join(".craft").join("sources")).unwrap();

    for blocked in [&other, &shared_sources, &shared_host, &shared_org] {
        assert_blocked_dir(blocked, Some(&home), "symlinked ~/.craft/sources");
    }

    let repo_canon = strip_windows_verbatim(&std::fs::canonicalize(&shared_repo).unwrap());
    assert!(!is_sensitive_dir(&shared_repo, &repo_canon, Some(&home)));
    assert_eq!(
        valid_read_dir_with_home(&shared_repo, Some(&home)),
        Some(shared_repo.to_str().unwrap().to_owned())
    );

    let other_canon = strip_windows_verbatim(&std::fs::canonicalize(&other).unwrap());
    assert!(is_sensitive_cache_root(&other, &other_canon, Some(&home)));
    let shared_canon = strip_windows_verbatim(&std::fs::canonicalize(&shared_sources).unwrap());
    assert!(!is_sensitive_cache_root(
        &shared_sources,
        &shared_canon,
        Some(&home)
    ));

    // Case-insensitive wiring on symlinked `$HOME/.craft/sources`.
    let mixed_other = other_canon.parent().unwrap().join("SRV");
    let mixed_shared = other_canon.join("SHARED-SOURCES");
    let mixed_repo = mixed_shared
        .join("github.com")
        .join("org")
        .join("repo.0123456789ab@v1");
    assert!(is_sensitive_dir_with_case(
        &mixed_other,
        &mixed_other,
        Some(&home),
        true
    ));
    assert!(is_sensitive_cache_root_with_case(
        &mixed_other,
        &mixed_other,
        Some(&home),
        true
    ));
    assert!(is_sensitive_dir_with_case(
        &mixed_shared,
        &mixed_shared,
        Some(&home),
        true
    ));
    assert!(!is_sensitive_cache_root_with_case(
        &mixed_shared,
        &mixed_shared,
        Some(&home),
        true
    ));
    assert!(!is_sensitive_dir_with_case(
        &mixed_repo,
        &mixed_repo,
        Some(&home),
        true
    ));
}

#[cfg(not(windows))]
#[test]
fn is_sensitive_dir_and_cache_root_block_expanded_unix_system_roots_and_allow_siblings() {
    let workspace_home = Path::new("/workspace");
    for blocked in [
        "/root",
        "/root/.ssh",
        "/run",
        "/run/secrets",
        "/var",
        "/var/log",
        "/var/log/syslog",
        "/boot",
        "/home",
        "/System",
        "/System/Library",
        "/Library",
        "/Library/Keychains",
        "/private",
        "/private/var",
        "/private/var/root",
        "/private/var/root/.ssh",
        "/private/var/db",
        "/private/var/db/dslocal",
        "/private/var/log",
        "/private/var/log/system.log",
        "/private/var/run",
        "/private/var/run/daemon",
        "/Users",
        "/var/home",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(workspace_home)),
            "must block system/container root with HOME=/workspace: {blocked}"
        );
        assert!(
            is_sensitive_dir(p, p, None),
            "must block system/container root with HOME=None: {blocked}"
        );
        assert!(
            is_sensitive_cache_root(p, p, Some(workspace_home)),
            "must block cache root with HOME=/workspace: {blocked}"
        );
    }

    for allowed in [
        "/home/alice/.craft/sources/github.com/org/repo.0123456789ab@v1",
        "/Users/alice/.craft/sources/github.com/org/repo.0123456789ab@v1",
        "/var/home/alice/.craft/sources/github.com/org/repo.0123456789ab@v1",
        "/var/tmp/sources/github.com/org/repo.0123456789ab@v1",
        "/var/cache/sources/github.com/org/repo.0123456789ab@v1",
        "/private/tmp/sources/github.com/org/repo.0123456789ab@v1",
        "/private/var/folders/xx/sources/github.com/org/repo.0123456789ab@v1",
    ] {
        let p = Path::new(allowed);
        assert!(
            !is_sensitive_dir(p, p, Some(workspace_home)),
            "sibling/descendant must stay allowed: {allowed}"
        );
    }
}

#[cfg(not(windows))]
#[test]
fn is_sensitive_dir_allows_root_home_sources_only_when_home_is_under_root_home() {
    // Running as root in a container (`HOME=/root`): `/root`, `/root/.ssh`, and `/root/.craft/*`
    // stay blocked by `$HOME` scope, while `/root/.craft/sources/<host>/<org>/<leaf>` is allowed.
    let root_home = Path::new("/root");
    for blocked in [
        "/root",
        "/root/.ssh",
        "/root/.craft",
        "/root/.craft/runs",
        "/root/.craft/sources",
        "/private/var/root",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(root_home)),
            "HOME=/root must still block {blocked}"
        );
    }
    let root_sources = Path::new("/root/.craft/sources");
    let root_repo = Path::new("/root/.craft/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_cache_root(
        root_sources,
        root_sources,
        Some(root_home)
    ));
    assert!(!is_sensitive_dir(root_repo, root_repo, Some(root_home)));

    // Same exception for macOS `/private/var/root` when `HOME=/private/var/root`.
    let macos_root_home = Path::new("/private/var/root");
    for blocked in [
        "/private/var/root",
        "/private/var/root/.ssh",
        "/private/var",
        "/private",
        "/root",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(macos_root_home)),
            "HOME=/private/var/root must still block {blocked}"
        );
    }
    let macos_root_sources = Path::new("/private/var/root/.craft/sources");
    let macos_root_repo =
        Path::new("/private/var/root/.craft/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_cache_root(
        macos_root_sources,
        macos_root_sources,
        Some(macos_root_home)
    ));
    assert!(!is_sensitive_dir(
        macos_root_repo,
        macos_root_repo,
        Some(macos_root_home)
    ));
}

#[cfg(not(windows))]
#[test]
fn is_sensitive_dir_blocks_root_siblings_when_home_is_root_subdir() {
    let root_ci_home = Path::new("/root/ci");
    for blocked in [
        "/root",
        "/root/.ssh",
        "/root/.aws",
        "/root/.gnupg",
        "/root/.kube",
        "/root/.config",
        "/root/secrets",
        "/root/ci",
        "/root/ci/.ssh",
        "/root/ci/.craft/runs",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(root_ci_home)),
            "HOME=/root/ci must block {blocked}"
        );
        assert!(
            is_sensitive_cache_root(p, p, Some(root_ci_home)),
            "HOME=/root/ci must block cache root {blocked}"
        );
    }
    let root_ci_sources = Path::new("/root/ci/.craft/sources");
    let root_ci_repo = Path::new("/root/ci/.craft/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_cache_root(
        root_ci_sources,
        root_ci_sources,
        Some(root_ci_home)
    ));
    assert!(!is_sensitive_dir(
        root_ci_repo,
        root_ci_repo,
        Some(root_ci_home)
    ));

    let macos_ci_home = Path::new("/private/var/root/ci");
    for blocked in [
        "/private/var/root",
        "/private/var/root/.ssh",
        "/private/var/root/.aws",
        "/private/var/root/.gnupg",
        "/private/var/root/.kube",
        "/private/var/root/.config",
        "/private/var/root/secrets",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(macos_ci_home)),
            "HOME=/private/var/root/ci must block {blocked}"
        );
        assert!(
            is_sensitive_cache_root(p, p, Some(macos_ci_home)),
            "HOME=/private/var/root/ci must block cache root {blocked}"
        );
    }
    let macos_ci_sources = Path::new("/private/var/root/ci/.craft/sources");
    let macos_ci_repo =
        Path::new("/private/var/root/ci/.craft/sources/github.com/org/repo.0123456789ab@v1");
    assert!(!is_sensitive_cache_root(
        macos_ci_sources,
        macos_ci_sources,
        Some(macos_ci_home)
    ));
    assert!(!is_sensitive_dir(
        macos_ci_repo,
        macos_ci_repo,
        Some(macos_ci_home)
    ));
}

#[test]
fn is_sensitive_dir_and_cache_root_block_windows_system_and_users_roots() {
    for blocked in [
        r"C:\",
        r"C:\Windows",
        r"C:\Windows\System32",
        r"C:\Windows\System32\config",
        r"D:\windows",
        r"c:\WINDOWS\Temp",
        r"C:\ProgramData",
        r"C:\ProgramData\ssh",
        r"d:\programdata",
        r"C:\Users",
        r"D:\users",
        r"C:\Users\bob",
        r"D:\users\alice",
        r"\\?\C:\Users\bob",
        "C:/Users/bob",
        r"C:\Users\bob\.ssh",
        r"C:\Users\bob\.SSH\keys",
        r"C:\Users\bob\.aws",
        r"C:\Users\bob\.gnupg",
        r"C:\Users\bob\.kube",
        r"C:\Users\bob\.config",
        r"\\?\C:\Users\bob\.ssh",
        "C:/Users/bob/.ssh",
        r"\\?\C:\Windows\System32",
        "C:/Windows/System32",
        r"\\localhost\C$\",
        r"\\localhost\C$\Windows",
        r"\\localhost\C$\Windows\System32",
        r"\\localhost\C$\ProgramData",
        r"\\localhost\C$\ProgramData\ssh",
        r"\\localhost\C$\Users",
        r"\\localhost\C$\Users\bob",
        r"\\localhost\C$\Users\bob\.ssh",
        r"\\?\UNC\localhost\C$\Windows",
        r"\\?\UNC\localhost\C$\Users\bob",
        r"\\?\unc\localhost\C$\ProgramData",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, None),
            "Windows system/users/UNC root must be sensitive: {blocked}"
        );
        assert!(
            is_sensitive_cache_root(p, p, None),
            "Windows system/users/UNC root must be sensitive cache root: {blocked}"
        );
    }

    for allowed in [
        r"C:\Users\alice\.craft\sources\github.com\org\repo.0123456789ab@v1",
        r"C:\Temp\sources\github.com\org\repo.0123456789ab@v1",
        r"C:\Users\alice\custom-sources\github.com\org\repo.0123456789ab@v1",
        r"C:\Users\bob\work\github.com\org\repo.0123456789ab@v1",
        r"\\localhost\C$\Users\bob\work\github.com\org\repo.0123456789ab@v1",
        r"\\server\share\projects\github.com\org\repo.0123456789ab@v1",
    ] {
        let p = Path::new(allowed);
        assert!(
            !is_sensitive_dir(p, p, None),
            "Windows user/temp repo path must remain allowed: {allowed}"
        );
        assert!(
            !is_sensitive_cache_root(p, p, None),
            "Windows user/temp cache path must remain allowed: {allowed}"
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_read_dir_rejects_etc_alias_symlinked_ssh_and_external_craft_ancestor() {
    let tmp = tempfile::tempdir().unwrap();

    // 1. Symlinked ancestor hiding `/etc` (`<tmp>/etc-alias/<real-subdir>` where
    // `<tmp>/etc-alias -> /etc`), pinning `is_sensitive_system_dir(canon, ...)`.
    if let Ok(entries) = std::fs::read_dir("/etc")
        && let Some(subdir_name) = entries.flatten().find_map(|entry| {
            std::fs::symlink_metadata(entry.path())
                .is_ok_and(|m| m.is_dir())
                .then(|| entry.file_name())
        })
    {
        let etc_alias = tmp.path().join("etc-alias");
        std::os::unix::fs::symlink("/etc", &etc_alias).unwrap();
        let aliased = etc_alias.join(subdir_name);
        assert!(std::fs::symlink_metadata(&aliased).is_ok_and(|m| m.is_dir()));
        assert!(
            !aliased.to_string_lossy().contains("/etc/"),
            "norm path must not contain /etc/ so the canon system-dir check is exercised"
        );
        let canon = strip_windows_verbatim(&std::fs::canonicalize(&aliased).unwrap());
        assert!(is_sensitive_dir(&aliased, &canon, None));
        assert!(is_sensitive_cache_root(&aliased, &canon, None));
        assert_eq!(valid_read_dir_with_home(&aliased, None), None);
    }

    // 2. Symlinked `~/.ssh -> <external>/real_ssh` rejects `<external>`, `real_ssh`, and children.
    let home_ssh = tmp.path().join("home-ssh");
    std::fs::create_dir_all(&home_ssh).unwrap();
    let external_ssh_parent = tmp.path().join("external-ssh-parent");
    let real_ssh = external_ssh_parent.join("real_ssh");
    let real_ssh_keys = real_ssh.join("keys");
    std::fs::create_dir_all(&real_ssh_keys).unwrap();
    std::os::unix::fs::symlink(&real_ssh, home_ssh.join(".ssh")).unwrap();
    for blocked in [&external_ssh_parent, &real_ssh, &real_ssh_keys] {
        assert_blocked_dir(blocked, Some(&home_ssh), "symlinked ~/.ssh");
        let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
        assert!(is_sensitive_cache_root(blocked, &canon, Some(&home_ssh)));
    }

    // 3. External ancestor of symlinked `~/.craft` when NO `runs`/`projects`/`worktrees` exist.
    let home_craft = tmp.path().join("home-craft-empty");
    std::fs::create_dir_all(&home_craft).unwrap();
    let external_craft_parent = tmp.path().join("external-craft-parent");
    let real_craft = external_craft_parent.join("real_craft");
    std::fs::create_dir_all(&real_craft).unwrap();
    assert!(!real_craft.join("runs").exists());
    assert!(!real_craft.join("projects").exists());
    assert!(!real_craft.join("worktrees").exists());
    std::os::unix::fs::symlink(&real_craft, home_craft.join(".craft")).unwrap();
    for blocked in [&external_craft_parent, &real_craft] {
        assert_blocked_dir(blocked, Some(&home_craft), "external ancestor of ~/.craft");
        let canon = strip_windows_verbatim(&std::fs::canonicalize(blocked).unwrap());
        assert!(is_sensitive_cache_root(blocked, &canon, Some(&home_craft)));
    }
}

#[cfg(not(windows))]
#[test]
fn is_sensitive_dir_blocks_other_users_sensitive_subdirs_under_home_containers() {
    let alice_home = Path::new("/home/alice");
    for blocked in [
        "/home/bob",
        "/Users/bob",
        "/var/home/bob",
        "/home/bob/.ssh",
        "/home/bob/.ssh/keys",
        "/home/bob/.aws",
        "/home/bob/.gnupg",
        "/home/bob/.kube",
        "/home/bob/.config",
        "/home/bob/.config/gcloud",
        "/Users/bob/.aws",
        "/Users/bob/.ssh",
        "/var/home/bob/.kube",
        "/var/home/bob/.gnupg",
    ] {
        let p = Path::new(blocked);
        assert!(
            is_sensitive_dir(p, p, Some(alice_home)),
            "other user's sensitive subdir must be blocked with HOME=/home/alice: {blocked}"
        );
        assert!(
            is_sensitive_dir(p, p, None),
            "other user's sensitive subdir must be blocked with HOME=None: {blocked}"
        );
        assert!(
            is_sensitive_cache_root(p, p, Some(alice_home)),
            "other user's sensitive subdir must be blocked as cache root: {blocked}"
        );
    }

    for allowed in [
        "/home/bob/work/github.com/org/repo.0123456789ab@v1",
        "/Users/bob/work/github.com/org/repo.0123456789ab@v1",
        "/var/home/bob/work/github.com/org/repo.0123456789ab@v1",
    ] {
        let p = Path::new(allowed);
        assert!(
            !is_sensitive_dir(p, p, Some(alice_home)),
            "other user's non-sensitive work path must stay allowed: {allowed}"
        );
    }
}

#[cfg(unix)]
#[test]
fn is_sensitive_system_dir_follows_canonicalized_system_home_and_root_home_symlinks() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let canon = |p: &Path| strip_windows_verbatim(&std::fs::canonicalize(p).unwrap());

    let mnt = base.join("mnt");
    let mnt_logs = mnt.join("logs");
    let mnt_logs_app = mnt_logs.join("app");
    let mnt_homes = mnt.join("homes");
    let mnt_homes_bob_ssh = mnt_homes.join("bob/.ssh");
    let mnt_homes_bob_work = mnt_homes.join("bob/work/github.com/org/repo.0123456789ab@v1");
    let var_roothome = base.join("var/roothome");
    let var_roothome_ssh = var_roothome.join(".ssh");
    let var_roothome_secrets = var_roothome.join("secrets");
    let var_roothome_ci_repo =
        var_roothome.join("ci/.craft/sources/github.com/org/repo.0123456789ab@v1");
    let workspace = base.join("workspace");
    for d in [
        &mnt_logs_app,
        &mnt_homes_bob_ssh,
        &mnt_homes_bob_work,
        &var_roothome_ssh,
        &var_roothome_secrets,
        &var_roothome_ci_repo,
        &workspace,
    ] {
        std::fs::create_dir_all(d).unwrap();
    }

    let fake_var_log = base.join("fake-var-log");
    let fake_home = base.join("fake-home");
    let fake_root = base.join("fake-root");
    std::os::unix::fs::symlink(&mnt_logs, &fake_var_log).unwrap();
    std::os::unix::fs::symlink(&mnt_homes, &fake_home).unwrap();
    std::os::unix::fs::symlink(&var_roothome, &fake_root).unwrap();

    let sys_roots = [fake_var_log.as_path()];
    let home_containers = [fake_home.as_path()];
    let root_homes = [fake_root.as_path()];
    let check = |p: &Path, home: &Path| {
        is_sensitive_system_dir_with_custom_roots(
            &canon(p),
            Some(home),
            false,
            &sys_roots,
            &home_containers,
            &root_homes,
        )
    };

    for blocked in [
        &mnt,
        &mnt_logs,
        &mnt_logs_app,
        &mnt_homes,
        &mnt_homes_bob_ssh,
        &var_roothome,
        &var_roothome_ssh,
        &var_roothome_secrets,
    ] {
        assert!(
            check(blocked, &workspace),
            "canonical root target must be sensitive: {blocked:?}"
        );
    }
    assert!(!check(&mnt_homes_bob_work, &workspace));

    let fake_root_ci = fake_root.join("ci");
    for blocked in [&var_roothome_ssh, &var_roothome_secrets] {
        assert!(
            check(blocked, &fake_root_ci),
            "HOME=fake-root/ci must still block sibling under canonical root home: {blocked:?}"
        );
    }
    assert!(!check(&var_roothome_ci_repo, &fake_root_ci));
}

#[test]
fn valid_read_dir_and_add_dir_args_guard_custom_sources_dir() {
    assert_eq!(ambient_sources_dir_from(None), None);
    assert_eq!(ambient_sources_dir_from(Some("".into())), None);
    assert_eq!(
        ambient_sources_dir_from(Some("/srv/shared-sources".into())),
        Some(PathBuf::from("/srv/shared-sources"))
    );

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let srv = tmp.path().join("srv");
    let shared_sources = srv.join("shared-sources");
    let shared_host = shared_sources.join("github.com");
    let shared_org = shared_host.join("org");
    let shared_repo = shared_org.join("repo.0123456789ab@v1");
    let skills = tmp.path().join("skills");
    for d in [&home, &shared_repo, &skills] {
        std::fs::create_dir_all(d).unwrap();
    }

    for blocked in [&srv, &shared_sources, &shared_host, &shared_org] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(blocked, Some(&home), Some(&shared_sources)),
            None,
            "custom CRAFT_SOURCES_DIR must reject ancestor/container: {blocked:?}"
        );
    }
    let expected_repo = shared_repo.to_str().unwrap().to_owned();
    assert_eq!(
        valid_read_dir_with_home_and_sources(&shared_repo, Some(&home), Some(&shared_sources)),
        Some(expected_repo.clone())
    );
    assert_eq!(
        add_dir_args_with(
            &skills,
            true,
            &[
                srv.clone(),
                shared_sources.clone(),
                shared_host.clone(),
                shared_org.clone(),
                shared_repo.clone(),
            ],
            Some(&home),
            Some(&shared_sources),
        ),
        vec![skills.display().to_string(), expected_repo.clone()]
    );

    // `is_sensitive_cache_root` MUST still permit `shared_sources` itself as the cache root.
    let shared_canon = strip_windows_verbatim(&std::fs::canonicalize(&shared_sources).unwrap());
    assert!(!is_sensitive_cache_root(
        &shared_sources,
        &shared_canon,
        Some(&home)
    ));

    #[cfg(unix)]
    {
        let link_sources = tmp.path().join("link-sources");
        std::os::unix::fs::symlink(&shared_sources, &link_sources).unwrap();
        for blocked in [&srv, &shared_sources, &shared_host, &shared_org] {
            assert_eq!(
                valid_read_dir_with_home_and_sources(blocked, Some(&home), Some(&link_sources)),
                None,
                "symlinked CRAFT_SOURCES_DIR must reject canonical target/containers: {blocked:?}"
            );
        }
        assert_eq!(
            valid_read_dir_with_home_and_sources(&shared_repo, Some(&home), Some(&link_sources)),
            Some(expected_repo)
        );
    }
}

#[test]
fn paths_equal_respects_case_sensitivity() {
    assert!(paths_equal_with_case(
        Path::new("github.com/Org/repo.0123456789ab@v1"),
        Path::new("github.com/org/repo.0123456789ab@v1"),
        true
    ));
    assert!(!paths_equal_with_case(
        Path::new("github.com/Org/repo.0123456789ab@v1"),
        Path::new("github.com/org/repo.0123456789ab@v1"),
        false
    ));
    assert!(!paths_equal_with_case(
        Path::new("github.com/public-org/repo.0123456789ab@v1"),
        Path::new("github.com/private-org/repo.0123456789ab@v1"),
        true
    ));
    assert!(!paths_equal_with_case(
        Path::new("github.com/org"),
        Path::new("github.com/org/repo.0123456789ab@v1"),
        true
    ));
    assert!(paths_equal(
        Path::new("github.com/org/repo.0123456789ab@v1"),
        Path::new("github.com/org/repo.0123456789ab@v1"),
    ));
    assert!(!paths_equal(Path::new("a/b"), Path::new("a/c")));
    assert!(!paths_equal(Path::new("a"), Path::new("a/b")));
    assert_eq!(
        paths_equal(Path::new("a/B"), Path::new("a/b")),
        cfg!(any(target_os = "macos", target_os = "windows"))
    );
}

#[cfg(not(windows))]
#[test]
fn case_insensitive_distinct_norm_canon_pairs_pin_all_arms() {
    let safe = Path::new("/tmp/safe-dir");
    let opt_home = Path::new("/opt/users/alice");
    let custom_sources = Path::new("/srv/shared-sources");

    // Distinct `(norm, canon)` pairs across all 6 `is_sensitive_path` arms plus custom
    // `sources_root`, so hardcoding `false` on either `norm` or `canon` of any arm fails.
    for (mixed, home, sources) in [
        (Path::new("/ETC/sub"), None, None),
        (Path::new("/tmp/.CRAFT/RUNS"), None, None),
        (Path::new("/OPT/USERS/ALICE"), Some(opt_home), None),
        (Path::new("/SRV/SHARED-SOURCES"), None, Some(custom_sources)),
    ] {
        assert!(is_sensitive_dir_with_case_and_sources(
            mixed, safe, home, sources, true
        ));
        assert!(!is_sensitive_dir_with_case_and_sources(
            mixed, safe, home, sources, false
        ));
        assert!(is_sensitive_dir_with_case_and_sources(
            safe, mixed, home, sources, true
        ));
        assert!(!is_sensitive_dir_with_case_and_sources(
            safe, mixed, home, sources, false
        ));
    }
}

#[cfg(not(windows))]
#[test]
fn case_insensitive_pins_root_home_exemption_and_other_user_sensitive_subdirs() {
    // Mixed-case `/ROOT` pins `path_is_under_home_within` with `case_insensitive`.
    let upper_root_home = Path::new("/ROOT");
    let lower_root_work = Path::new("/root/work/repo.0123456789ab@v1");
    assert!(!is_sensitive_dir_with_case(
        lower_root_work,
        lower_root_work,
        Some(upper_root_home),
        true
    ));
    assert!(is_sensitive_dir_with_case(
        lower_root_work,
        lower_root_work,
        Some(upper_root_home),
        false
    ));

    let lower_root_ci = Path::new("/root/ci");
    let upper_root_ci_work = Path::new("/ROOT/CI/work/repo.0123456789ab@v1");
    let upper_root_ssh = Path::new("/ROOT/.ssh");
    assert!(!is_sensitive_dir_with_case(
        upper_root_ci_work,
        upper_root_ci_work,
        Some(lower_root_ci),
        true
    ));
    assert!(is_sensitive_dir_with_case(
        upper_root_ssh,
        upper_root_ssh,
        Some(lower_root_ci),
        true
    ));
    assert!(!is_sensitive_dir_with_case(
        upper_root_ssh,
        upper_root_ssh,
        Some(lower_root_ci),
        false
    ));

    // Mixed-case other user's sensitive subdir under home container.
    let mixed_other_ssh = Path::new("/HOME/BOB/.SSH");
    assert!(is_sensitive_dir_with_case(
        mixed_other_ssh,
        mixed_other_ssh,
        Some(Path::new("/home/alice")),
        true
    ));
    assert!(!is_sensitive_dir_with_case(
        mixed_other_ssh,
        mixed_other_ssh,
        Some(Path::new("/home/alice")),
        false
    ));
}

#[cfg(unix)]
#[test]
fn case_insensitive_wiring_exercises_strict_craft_ancestor_symlink_ssh_and_double_symlink_ancestors()
 {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    // 1. Mixed-case strict ancestor of symlinked `~/.craft` with NO `runs`/`projects`/`worktrees`
    // pins `overlaps_dot_craft_root`'s `path_starts_with(dot_craft, candidate, case_insensitive)`.
    let home_craft = base.join("home-craft-ci");
    std::fs::create_dir_all(&home_craft).unwrap();
    let ext_craft_parent = base.join("ext_craft_parent");
    let ext_craft_sub = ext_craft_parent.join("sub");
    let real_craft = ext_craft_sub.join("real_craft");
    std::fs::create_dir_all(&real_craft).unwrap();
    std::os::unix::fs::symlink(&real_craft, home_craft.join(".craft")).unwrap();
    let canon_ext_parent =
        strip_windows_verbatim(&std::fs::canonicalize(&ext_craft_parent).unwrap());
    let mixed_ext_parent = canon_ext_parent.parent().unwrap().join("EXT_CRAFT_PARENT");
    let mixed_ext_sub = canon_ext_parent.join("SUB");
    for strict_anc in [&mixed_ext_parent, &mixed_ext_sub] {
        assert!(is_sensitive_dir_with_case(
            strict_anc,
            strict_anc,
            Some(&home_craft),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            strict_anc,
            strict_anc,
            Some(&home_craft),
            false
        ));
        assert!(is_sensitive_cache_root_with_case(
            strict_anc,
            strict_anc,
            Some(&home_craft),
            true
        ));
        assert!(!is_sensitive_cache_root_with_case(
            strict_anc,
            strict_anc,
            Some(&home_craft),
            false
        ));
    }

    // 2. Mixed-case symlinked `~/.ssh` pins `overlaps_home_sensitive_subdirs` canonical overlap.
    let home_ssh = base.join("home-ssh-ci");
    std::fs::create_dir_all(&home_ssh).unwrap();
    let ext_ssh_parent = base.join("ext_ssh_parent");
    let real_ssh = ext_ssh_parent.join("real_ssh");
    std::fs::create_dir_all(real_ssh.join("keys")).unwrap();
    std::os::unix::fs::symlink(&real_ssh, home_ssh.join(".ssh")).unwrap();
    let canon_ssh_parent = strip_windows_verbatim(&std::fs::canonicalize(&ext_ssh_parent).unwrap());
    let mixed_ssh_parent = canon_ssh_parent.parent().unwrap().join("EXT_SSH_PARENT");
    let mixed_real_ssh = canon_ssh_parent.join("REAL_SSH");
    let mixed_real_ssh_keys = mixed_real_ssh.join("KEYS");
    for blocked in [&mixed_ssh_parent, &mixed_real_ssh, &mixed_real_ssh_keys] {
        assert!(is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&home_ssh),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&home_ssh),
            false
        ));
    }

    // 3. Mixed-case double-symlinked `scope.ancestors` pins `overlaps_home_scope` ancestors arm.
    let real_root = base.join("ci_real_root");
    let real_users = real_root.join("users");
    let real_homes = base.join("ci_real_homes");
    let real_alice = real_homes.join("alice");
    std::fs::create_dir_all(&real_users).unwrap();
    std::fs::create_dir_all(&real_alice).unwrap();
    let mnt = base.join("ci_mnt");
    std::os::unix::fs::symlink(&real_root, &mnt).unwrap();
    std::os::unix::fs::symlink(&real_alice, real_users.join("alice")).unwrap();
    let double_sym_home = mnt.join("users").join("alice");
    let canon_real_root = strip_windows_verbatim(&std::fs::canonicalize(&real_root).unwrap());
    let mixed_real_root = canon_real_root.parent().unwrap().join("CI_REAL_ROOT");
    let mixed_real_users = canon_real_root.join("USERS");
    for blocked in [&mixed_real_root, &mixed_real_users] {
        assert!(is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&double_sym_home),
            true
        ));
        assert!(!is_sensitive_dir_with_case(
            blocked,
            blocked,
            Some(&double_sym_home),
            false
        ));
    }
}

#[cfg(unix)]
#[test]
fn traversal_symlink_home_does_not_exempt_root_home_secrets() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let canon = |p: &Path| strip_windows_verbatim(&std::fs::canonicalize(p).unwrap());

    // Simulate `HOME=/root/link/..` where `/root/link -> <tmp>/outside/dir`:
    // lexical collapse is `<fake-root>`, canonical `$HOME` is `<outside>`.
    // `<fake-root>` must stay in `deny_homes` ONLY — never in `allow_homes` — so
    // `<fake-root>/secrets` remains blocked by `root_homes`.
    let fake_root = base.join("fake-root");
    let fake_root_secrets = fake_root.join("secrets");
    let outside = base.join("outside");
    let outside_dir = outside.join("dir");
    for d in [&fake_root_secrets, &outside_dir] {
        std::fs::create_dir_all(d).unwrap();
    }
    let link = fake_root.join("link");
    std::os::unix::fs::symlink(&outside_dir, &link).unwrap();
    let traversal_home = link.join("..");

    let root_homes = [fake_root.as_path()];
    assert!(
        is_sensitive_system_dir_with_custom_roots(
            &canon(&fake_root_secrets),
            Some(&traversal_home),
            false,
            &[],
            &[],
            &root_homes,
        ),
        "traversal symlink HOME must NOT exempt sibling secrets under root home"
    );
    assert!(
        is_sensitive_system_dir_with_custom_roots(
            &fake_root_secrets,
            Some(&traversal_home),
            false,
            &[],
            &[],
            &root_homes,
        ),
        "lexical path under root home must remain blocked for traversal symlink HOME"
    );
    // Conservative deny still blocks both lexical `<fake-root>` and canonical `<outside>`.
    for blocked in [&fake_root, &outside] {
        assert_blocked_dir(blocked, Some(&traversal_home), "traversal symlink HOME");
    }
}

#[cfg(unix)]
#[test]
fn is_sensitive_system_dir_handles_chained_symlinks_and_nonexistent_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let canon = |p: &Path| strip_windows_verbatim(&std::fs::canonicalize(p).unwrap());

    // Chained symlinks: `<base>/fake-var -> <base>/mnt/var` and
    // `<base>/mnt/var/log -> <base>/logs/system`; system root is `<base>/fake-var/log`.
    let mnt = base.join("mnt");
    let mnt_var = mnt.join("var");
    let mnt_var_tmp_repo = mnt_var.join("tmp/github.com/org/repo.0123456789ab@v1");
    let logs = base.join("logs");
    let logs_system = logs.join("system");
    let logs_system_app = logs_system.join("app");
    for d in [&mnt_var_tmp_repo, &logs_system_app] {
        std::fs::create_dir_all(d).unwrap();
    }
    let fake_var = base.join("fake-var");
    std::os::unix::fs::symlink(&mnt_var, &fake_var).unwrap();
    std::os::unix::fs::symlink(&logs_system, mnt_var.join("log")).unwrap();
    let chained_root = fake_var.join("log");
    for blocked in [
        canon(&mnt),
        canon(&mnt_var),
        canon(&mnt_var).join("log"),
        canon(&logs),
        canon(&logs_system),
        canon(&logs_system_app),
    ] {
        assert!(
            is_sensitive_system_dir_with_custom_roots(
                &blocked,
                None,
                false,
                &[chained_root.as_path()],
                &[],
                &[],
            ),
            "chained symlink system root must block {blocked:?}"
        );
    }
    assert!(!is_sensitive_system_dir_with_custom_roots(
        &canon(&mnt_var_tmp_repo),
        None,
        false,
        &[chained_root.as_path()],
        &[],
        &[],
    ));

    // Nonexistent system root and home container under symlinked parent:
    // `<base>/missing-var -> <base>/vol/var`, where `log/` and `home/` do not exist yet.
    let vol = base.join("vol");
    let vol_var = vol.join("var");
    let vol_var_tmp_repo = vol_var.join("tmp/github.com/org/repo.0123456789ab@v1");
    std::fs::create_dir_all(&vol_var_tmp_repo).unwrap();
    let missing_var = base.join("missing-var");
    std::os::unix::fs::symlink(&vol_var, &missing_var).unwrap();
    let missing_log = missing_var.join("log");
    let missing_home_container = missing_var.join("home");
    assert!(!missing_log.exists());
    assert!(!missing_home_container.exists());
    let canon_vol_var = canon(&vol_var);
    for blocked in [
        canon(&vol),
        canon_vol_var.clone(),
        canon_vol_var.join("log"),
        canon_vol_var.join("log/syslog"),
        canon_vol_var.join("home"),
        canon_vol_var.join("home/bob"),
        canon_vol_var.join("home/bob/.ssh"),
    ] {
        assert!(
            is_sensitive_system_dir_with_custom_roots(
                &blocked,
                None,
                false,
                &[missing_log.as_path()],
                &[missing_home_container.as_path()],
                &[],
            ),
            "nonexistent root under symlinked parent must block {blocked:?}"
        );
    }
    for allowed in [
        canon(&vol_var_tmp_repo),
        canon_vol_var.join("home/bob/work/github.com/org/repo.0123456789ab@v1"),
    ] {
        assert!(!is_sensitive_system_dir_with_custom_roots(
            &allowed,
            None,
            false,
            &[missing_log.as_path()],
            &[missing_home_container.as_path()],
            &[],
        ));
    }
}

#[cfg(unix)]
#[test]
fn is_sensitive_system_dir_walks_past_eacces_parent() {
    use std::os::unix::fs::PermissionsExt;

    if nix::unistd::geteuid().is_root() {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let canon = |p: &Path| strip_windows_verbatim(&std::fs::canonicalize(p).unwrap());

    let real_restricted = base.join("real-restricted");
    let real_secret = real_restricted.join("secret");
    let unrelated = base.join("unrelated/repo");
    std::fs::create_dir_all(&real_secret).unwrap();
    std::fs::create_dir_all(&unrelated).unwrap();
    let sym_restricted = base.join("sym-restricted");
    std::os::unix::fs::symlink(&real_restricted, &sym_restricted).unwrap();
    let canon_restricted = canon(&real_restricted);
    let restricted_root = sym_restricted.join("secret");

    std::fs::set_permissions(&real_restricted, std::fs::Permissions::from_mode(0o000)).unwrap();
    let blocked_parent = is_sensitive_system_dir_with_custom_roots(
        &canon_restricted,
        None,
        false,
        &[restricted_root.as_path()],
        &[],
        &[],
    );
    let blocked_target = is_sensitive_system_dir_with_custom_roots(
        &canon_restricted.join("secret"),
        None,
        false,
        &[restricted_root.as_path()],
        &[],
        &[],
    );
    let allowed_sibling = !is_sensitive_system_dir_with_custom_roots(
        &canon(&unrelated),
        None,
        false,
        &[restricted_root.as_path()],
        &[],
        &[],
    );
    std::fs::set_permissions(&real_restricted, std::fs::Permissions::from_mode(0o700)).unwrap();

    assert!(blocked_parent, "EACCES ancestor must still be blocked");
    assert!(
        blocked_target,
        "reconstructed target beneath EACCES ancestor must be blocked"
    );
    assert!(allowed_sibling, "unrelated sibling must remain allowed");
}

#[cfg(unix)]
#[test]
fn valid_read_dir_handles_custom_sources_dir_traversal_and_fail_closed() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let home = base.join("home");
    let srv = base.join("srv");
    let sub = srv.join("sub");
    let shared_sources = srv.join("shared-sources");
    let shared_org = shared_sources.join("github.com/org");
    let shared_repo = shared_org.join("repo.0123456789ab@v1");
    let unrelated = base.join("unrelated/repo");
    for d in [&home, &sub, &shared_repo, &unrelated] {
        std::fs::create_dir_all(d).unwrap();
    }
    let expected_repo = shared_repo.to_str().unwrap().to_owned();
    let expected_unrelated = unrelated.to_str().unwrap().to_owned();

    // Relative or unresolvable traversal `CRAFT_SOURCES_DIR` fails closed; empty does not.
    let unresolvable_traversal = base.join("missing/../shared-sources");
    for bad_sources in [
        Path::new("relative/sources"),
        unresolvable_traversal.as_path(),
    ] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(&unrelated, Some(&home), Some(bad_sources)),
            None,
            "bad CRAFT_SOURCES_DIR must fail closed: {bad_sources:?}"
        );
    }
    assert_eq!(
        valid_read_dir_with_home_and_sources(&unrelated, Some(&home), Some(Path::new(""))),
        Some(expected_unrelated)
    );

    // Existing traversal `CRAFT_SOURCES_DIR` blocks ancestors/containers and allows prepared leaves.
    let existing_traversal = sub.join("../shared-sources");
    for blocked in [&srv, &shared_sources, &shared_org] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(blocked, Some(&home), Some(&existing_traversal)),
            None,
            "existing traversal CRAFT_SOURCES_DIR must block {blocked:?}"
        );
    }
    assert_eq!(
        valid_read_dir_with_home_and_sources(&shared_repo, Some(&home), Some(&existing_traversal)),
        Some(expected_repo)
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_handles_custom_sources_dir_symlinks_and_nonexistent_parents() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let home = base.join("home");
    let srv = base.join("srv");
    let shared_sources = srv.join("shared-sources");
    let shared_org = shared_sources.join("github.com/org");
    let shared_repo = shared_org.join("repo.0123456789ab@v1");
    let unrelated = base.join("unrelated/repo");
    for d in [&home, &shared_repo, &unrelated] {
        std::fs::create_dir_all(d).unwrap();
    }

    // 1. Lexical ancestor of symlinked `CRAFT_SOURCES_DIR` (`link-dir/sources -> srv/shared-sources`).
    let link_dir = base.join("link-dir");
    std::fs::create_dir_all(&link_dir).unwrap();
    let link_sources = link_dir.join("sources");
    std::os::unix::fs::symlink(&shared_sources, &link_sources).unwrap();
    for blocked in [&link_dir, &srv, &shared_sources, &shared_org] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(blocked, Some(&home), Some(&link_sources)),
            None,
            "symlinked CRAFT_SOURCES_DIR must block lexical and canonical ancestors: {blocked:?}"
        );
    }
    assert_eq!(
        valid_read_dir_with_home_and_sources(&shared_repo, Some(&home), Some(&link_sources)),
        Some(shared_repo.to_str().unwrap().to_owned())
    );

    // 2. Nonexistent `CRAFT_SOURCES_DIR` under symlinked parent (`mnt -> real-mnt`).
    let real_mnt = base.join("real-mnt");
    std::fs::create_dir_all(&real_mnt).unwrap();
    let mnt = base.join("mnt");
    std::os::unix::fs::symlink(&real_mnt, &mnt).unwrap();
    let missing_sources = mnt.join("nonexistent/sources");
    assert!(!missing_sources.exists());
    assert_eq!(
        valid_read_dir_with_home_and_sources(&real_mnt, Some(&home), Some(&missing_sources)),
        None,
        "nonexistent CRAFT_SOURCES_DIR under symlinked parent must block canonical parent"
    );
    let canon_real_mnt = strip_windows_verbatim(&std::fs::canonicalize(&real_mnt).unwrap());
    for lexical_blocked in [
        canon_real_mnt.join("nonexistent"),
        canon_real_mnt.join("nonexistent/sources"),
    ] {
        assert!(is_sensitive_dir_with_case_and_sources(
            &lexical_blocked,
            &lexical_blocked,
            Some(&home),
            Some(&missing_sources),
            false,
        ));
    }
    assert_eq!(
        valid_read_dir_with_home_and_sources(&unrelated, Some(&home), Some(&missing_sources)),
        Some(unrelated.to_str().unwrap().to_owned())
    );
}

#[cfg(unix)]
#[test]
fn valid_read_dir_blocks_double_symlinked_custom_sources_dir_ancestors() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let home = base.join("home");
    let dbl_real_root = base.join("dbl-real-root");
    let dbl_real_cache = dbl_real_root.join("cache");
    let dbl_real_other = dbl_real_root.join("other");
    let dbl_real_sources = base.join("dbl-real-sources");
    let dbl_real_org = dbl_real_sources.join("github.com/org");
    let dbl_real_repo = dbl_real_org.join("repo.0123456789ab@v1");
    for d in [&home, &dbl_real_cache, &dbl_real_other, &dbl_real_repo] {
        std::fs::create_dir_all(d).unwrap();
    }
    let dbl_mnt = base.join("dbl-mnt");
    std::os::unix::fs::symlink(&dbl_real_root, &dbl_mnt).unwrap();
    std::os::unix::fs::symlink(&dbl_real_sources, dbl_real_cache.join("sources")).unwrap();
    let double_sym_sources = dbl_mnt.join("cache/sources");

    for blocked in [
        &dbl_real_root,
        &dbl_real_cache,
        &dbl_mnt.join("cache"),
        &dbl_real_sources,
        &dbl_real_org,
    ] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(blocked, Some(&home), Some(&double_sym_sources)),
            None,
            "double-symlinked CRAFT_SOURCES_DIR must block intermediate ancestor: {blocked:?}"
        );
    }
    for allowed in [&dbl_real_repo, &dbl_real_other] {
        assert_eq!(
            valid_read_dir_with_home_and_sources(allowed, Some(&home), Some(&double_sym_sources)),
            Some(allowed.to_str().unwrap().to_owned())
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_read_dir_rejects_intermediate_cache_symlinks_under_sources_roots() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let home = base.join("home");
    let outside = base.join("outside");
    let outside_repo = outside.join("repo.0123456789ab@v1");
    std::fs::create_dir_all(&outside_repo).unwrap();

    // 1. Custom `CRAFT_SOURCES_DIR`: intermediate symlink `public-org -> private-org` AND escape.
    let custom_sources = base.join("custom-sources");
    let custom_private = custom_sources.join("github.com/private-org");
    let custom_secret = custom_private.join("secret.0123456789ab@v1");
    std::fs::create_dir_all(&custom_secret).unwrap();
    let custom_public = custom_sources.join("github.com/public-org");
    std::os::unix::fs::symlink(&custom_private, &custom_public).unwrap();
    let custom_via_public = custom_public.join("secret.0123456789ab@v1");
    let custom_esc = custom_sources.join("github.com/esc");
    std::os::unix::fs::symlink(&outside, &custom_esc).unwrap();
    let custom_via_esc = custom_esc.join("repo.0123456789ab@v1");

    assert_eq!(
        valid_read_dir_with_home_and_sources(
            &custom_via_public,
            Some(&home),
            Some(&custom_sources)
        ),
        None,
        "valid_read_dir must directly reject cross-org intermediate symlink under CRAFT_SOURCES_DIR"
    );
    assert_eq!(
        valid_read_dir_with_home_and_sources(&custom_via_esc, Some(&home), Some(&custom_sources)),
        None,
        "valid_read_dir must directly reject escaping intermediate symlink under CRAFT_SOURCES_DIR"
    );
    assert_eq!(
        valid_read_dir_with_home_and_sources(&custom_secret, Some(&home), Some(&custom_sources)),
        Some(custom_secret.to_str().unwrap().to_owned())
    );

    // 2. `$HOME/.craft/sources` (and standalone `.craft/sources` with `home = None`).
    let home_sources = home.join(".craft/sources");
    let home_private = home_sources.join("github.com/private-org");
    let home_secret = home_private.join("secret.0123456789ab@v1");
    std::fs::create_dir_all(&home_secret).unwrap();
    let home_public = home_sources.join("github.com/public-org");
    std::os::unix::fs::symlink(&home_private, &home_public).unwrap();
    let home_via_public = home_public.join("secret.0123456789ab@v1");
    let home_esc = home_sources.join("github.com/esc");
    std::os::unix::fs::symlink(&outside, &home_esc).unwrap();
    let home_via_esc = home_esc.join("repo.0123456789ab@v1");

    assert_eq!(
        valid_read_dir_with_home(&home_via_public, Some(&home)),
        None,
        "valid_read_dir must reject cross-org intermediate symlink under $HOME/.craft/sources"
    );
    assert_eq!(
        valid_read_dir_with_home(&home_via_esc, Some(&home)),
        None,
        "valid_read_dir must reject escaping intermediate symlink under $HOME/.craft/sources"
    );
    assert_eq!(
        valid_read_dir_with_home(&home_via_public, None),
        None,
        "valid_read_dir must reject cross-org intermediate symlink under standalone .craft/sources"
    );
    assert_eq!(
        valid_read_dir_with_home(&home_secret, Some(&home)),
        Some(home_secret.to_str().unwrap().to_owned())
    );
}
