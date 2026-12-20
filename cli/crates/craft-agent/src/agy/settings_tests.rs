use std::path::{Path, PathBuf};

use super::paths::{ambient_home_from, relative_tails_match_with_case, resolve_sources_root_from};
use super::{add_dir_args_with, read_rule, strip_windows_verbatim, valid_prepared_source_dir};

fn canon(path: &Path) -> PathBuf {
    strip_windows_verbatim(&std::fs::canonicalize(path).unwrap())
}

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
fn resolve_sources_root_from_precedence_and_ambient_home_from() {
    assert_eq!(
        resolve_sources_root_from(
            Some("/srv/sources".into()),
            Some(PathBuf::from("/home/alice")),
        ),
        Some(PathBuf::from("/srv/sources"))
    );
    // Invalid non-empty CRAFT_SOURCES_DIR is returned as-is so validation fails closed instead of
    // falling back to `<home>/.craft/sources`.
    assert_eq!(
        resolve_sources_root_from(
            Some("relative/sources".into()),
            Some(PathBuf::from("/home/alice")),
        ),
        Some(PathBuf::from("relative/sources"))
    );
    assert_eq!(
        resolve_sources_root_from(Some("".into()), Some(PathBuf::from("/home/alice"))),
        Some(PathBuf::from("/home/alice").join(".craft").join("sources"))
    );
    assert_eq!(
        resolve_sources_root_from(None, Some(PathBuf::from("/home/alice"))),
        Some(PathBuf::from("/home/alice").join(".craft").join("sources"))
    );
    assert_eq!(resolve_sources_root_from(None, Some(PathBuf::new())), None);
    assert_eq!(resolve_sources_root_from(None, None), None);

    assert_eq!(
        ambient_home_from(
            Some("/home/a".into()),
            Some(r"C:\Users\b".into()),
            true,
            || { panic!("passwd must not run when HOME is set") }
        ),
        Some(PathBuf::from("/home/a"))
    );
    assert_eq!(
        ambient_home_from(Some("".into()), Some(r"C:\Users\b".into()), true, || None),
        Some(PathBuf::from(r"C:\Users\b"))
    );
    assert_eq!(
        ambient_home_from(None, Some("".into()), true, || None),
        None
    );
    assert_eq!(
        ambient_home_from(None, Some(r"C:\Users\b".into()), false, || {
            Some(PathBuf::from("/home/passwd"))
        }),
        Some(PathBuf::from("/home/passwd"))
    );
    assert_eq!(ambient_home_from(None, None, false, || None), None);
}

#[test]
fn valid_prepared_source_dir_accepts_home_custom_and_symlinked_ancestor_leaves() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();

    // Default `<home>/.craft/sources` layout: org/repo leaf and solo depth-2 leaf.
    let home_sources = base.join("home").join(".craft").join("sources");
    let org_repo = home_sources.join("github.com/org/repo.0123456789ab@v1");
    let solo_repo = home_sources.join("github.com/repo.0123456789ab@release~1.0");
    std::fs::create_dir_all(&org_repo).unwrap();
    std::fs::create_dir_all(&solo_repo).unwrap();

    assert_eq!(
        valid_prepared_source_dir(&org_repo, &home_sources),
        Some(canon(&org_repo))
    );
    assert_eq!(
        valid_prepared_source_dir(&solo_repo, &home_sources),
        Some(canon(&solo_repo))
    );
    let org_repo_slash = PathBuf::from(format!("{}/", org_repo.display()));
    assert_eq!(
        valid_prepared_source_dir(&org_repo_slash, &home_sources),
        Some(canon(&org_repo))
    );

    // Custom `CRAFT_SOURCES_DIR` outside `.craft`.
    let custom_sources = base.join("srv").join("custom-sources");
    let custom_repo = custom_sources.join("gitlab.example.com/team/svc.fedcba987654@v2.1.0");
    std::fs::create_dir_all(&custom_repo).unwrap();
    assert_eq!(
        valid_prepared_source_dir(&custom_repo, &custom_sources),
        Some(canon(&custom_repo))
    );

    // Ancestor symlink above `sources_root` (like macOS `/tmp -> /private/tmp` or symlinked `$HOME`):
    // both symlinked and canonical paths resolve cleanly to the canonical prepared repo directory.
    #[cfg(unix)]
    {
        let sym_home = base.join("sym-home");
        std::os::unix::fs::symlink(base.join("home"), &sym_home).unwrap();
        let sym_sources = sym_home.join(".craft").join("sources");
        let via_sym = sym_sources.join("github.com/org/repo.0123456789ab@v1");
        assert_eq!(
            valid_prepared_source_dir(&via_sym, &sym_sources),
            Some(canon(&org_repo))
        );
        assert_eq!(
            valid_prepared_source_dir(&org_repo, &sym_sources),
            Some(canon(&org_repo))
        );
    }
}

#[test]
fn valid_prepared_source_dir_rejects_outside_containers_bad_leaves_and_traversal() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let home = base.join("home");
    let dot_craft = home.join(".craft");
    let runs = dot_craft.join("runs");
    let sources = dot_craft.join("sources");
    let host_dir = sources.join("github.com");
    let org_dir = host_dir.join("org");
    let valid_repo = org_dir.join("repo.0123456789ab@v1");
    let post_leaf_sub = valid_repo.join("src");
    let nested_leaf = valid_repo.join("nested.0123456789ab@v1");
    let depth1_leaf = sources.join("repo.0123456789ab@v1");
    let other_home = base.join("bob");
    let fake_ssh = other_home.join(".ssh");
    let prefix_collision = dot_craft
        .join("sources-other")
        .join("github.com/org/repo.0123456789ab@v1");

    for d in [
        &runs,
        &post_leaf_sub,
        &nested_leaf,
        &depth1_leaf,
        &fake_ssh,
        &prefix_collision,
    ] {
        std::fs::create_dir_all(d).unwrap();
    }
    let regular_file = org_dir.join("file.0123456789ab@v1");
    std::fs::write(&regular_file, "not a dir").unwrap();

    let mut rejected = vec![
        home,
        dot_craft,
        runs,
        sources.clone(),
        host_dir,
        org_dir.clone(),
        depth1_leaf,
        post_leaf_sub,
        nested_leaf,
        other_home,
        fake_ssh,
        prefix_collision,
        regular_file,
        org_dir.join("missing.0123456789ab@v1"),
        PathBuf::from("src"),
        PathBuf::from("."),
        sources
            .join(".")
            .join("github.com/org/repo.0123456789ab@v1"),
        org_dir.join("..").join("org/repo.0123456789ab@v1"),
        valid_repo.join("."),
        valid_repo.join(".."),
    ];
    for rel in [
        "github.com/org/repo.0123456789AB@v1",
        "github.com/org/repo.01234@v1",
        "github.com/org/plain-repo",
        "github.com/org/repo.0123456789ab@",
        "github.com/org/repo.0123456789ab@bad..rev",
        "github.com/org/repo.0123456789ab@bad~~rev",
        "github.com/org/repo.0123456789ab@bad~",
        "github.com/org/repo.0123456789ab@v1.lock",
        "github.com/bad org/repo.0123456789ab@v1",
        "github.com/org@evil/repo.0123456789ab@v1",
    ] {
        let p = sources.join(rel);
        std::fs::create_dir_all(&p).unwrap();
        rejected.push(p);
    }
    #[cfg(not(windows))]
    for sys in ["/", "///", "/etc", "/root", "/root/.ssh", "/home/bob"] {
        rejected.push(PathBuf::from(sys));
    }
    #[cfg(windows)]
    for win in [r"C:\", r"\\server\share\", r"C:\Windows", r"C:\Users\bob"] {
        rejected.push(PathBuf::from(win));
    }
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let non_utf8 = org_dir.join(OsStr::from_bytes(b"bad-\xff.0123456789ab@v1"));
        drop(std::fs::create_dir(&non_utf8));
        rejected.push(non_utf8);
    }

    for candidate in &rejected {
        assert_eq!(
            valid_prepared_source_dir(candidate, &sources),
            None,
            "candidate must be rejected: {candidate:?}"
        );
    }
}

#[test]
fn relative_tails_match_with_case_covers_exact_and_case_insensitive_modes() {
    let lower = Path::new("github.com/myorg/repo-b.0123456789ab@v1");
    let mixed = Path::new("github.com/MyOrg/Repo-B.0123456789ab@V1");
    let upper_hash = Path::new("github.com/MyOrg/repo-b.0123456789AB@v1");
    let different = Path::new("github.com/other/repo-b.0123456789ab@v1");
    let shorter = Path::new("github.com/repo-b.0123456789ab@v1");
    let shallow = Path::new("repo-b.0123456789ab@v1");

    // Case-sensitive mode (Linux): exact match only.
    assert!(relative_tails_match_with_case(lower, lower, false));
    assert!(!relative_tails_match_with_case(lower, mixed, false));
    assert!(!relative_tails_match_with_case(lower, different, false));
    assert!(!relative_tails_match_with_case(lower, shorter, false));

    // Case-insensitive mode (macOS/Windows case-preserving volumes): allows ASCII case differences
    // while enforcing equal component count and valid prepared-source canonical tail (lowercase hex).
    assert!(relative_tails_match_with_case(lower, lower, true));
    assert!(relative_tails_match_with_case(lower, mixed, true));
    assert!(!relative_tails_match_with_case(lower, upper_hash, true));
    assert!(!relative_tails_match_with_case(lower, different, true));
    assert!(!relative_tails_match_with_case(lower, shorter, true));
    assert!(!relative_tails_match_with_case(shallow, shallow, true));
}

#[test]
fn valid_prepared_source_dir_enforces_case_sensitivity_boundaries() {
    let tmp = tempfile::tempdir().unwrap();
    let dot_craft = tmp.path().join("home").join(".craft");
    let sources = dot_craft.join("sources");
    let valid_repo = sources.join("github.com/org/repo.0123456789ab@v1");
    std::fs::create_dir_all(&valid_repo).unwrap();

    // Real sibling directory with different case (`SOURCES/...` beside `sources/...`) must never
    // match `sources_root` on either case-sensitive or case-insensitive filesystems.
    let upper_sources_repo = dot_craft
        .join("SOURCES")
        .join("github.com/org/repo.0123456789ab@v1");
    if !dot_craft.join("SOURCES").exists() {
        std::fs::create_dir_all(&upper_sources_repo).unwrap();
    }
    assert_eq!(
        valid_prepared_source_dir(&upper_sources_repo, &sources),
        None
    );

    // Different-case host segment (`GITHUB.COM/...` against `sources` containing `github.com/...`):
    // rejected on case-sensitive filesystems (e.g. Linux), accepted with canonical casing on
    // case-insensitive macOS/Windows volumes.
    let upper_host_repo = sources.join("GITHUB.COM/org/repo.0123456789ab@v1");
    let case_sensitive = !sources.join("GITHUB.COM").exists();
    if case_sensitive {
        assert_eq!(valid_prepared_source_dir(&upper_host_repo, &sources), None);
    } else if cfg!(any(target_os = "macos", target_os = "windows")) {
        assert_eq!(
            valid_prepared_source_dir(&upper_host_repo, &sources),
            Some(canon(&valid_repo))
        );
    }
}

#[test]
fn valid_prepared_source_dir_rejects_invalid_sources_roots_and_ambient_non_source_dirs() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let dot_craft = base.join("home").join(".craft");
    let runs = dot_craft.join("runs");
    let sources = dot_craft.join("sources");
    let valid_repo = sources.join("github.com/org/repo.0123456789ab@v1");
    std::fs::create_dir_all(&runs).unwrap();
    std::fs::create_dir_all(&valid_repo).unwrap();

    let root_file = base.join("sources-file");
    std::fs::write(&root_file, "file").unwrap();
    let mut bad_roots = vec![
        PathBuf::from("relative/sources"),
        PathBuf::from("src"),
        base.join("missing-sources"),
        root_file,
        dot_craft.join(".").join("sources"),
        runs.join("..").join("sources"),
    ];
    #[cfg(not(windows))]
    bad_roots.push(PathBuf::from("/"));
    #[cfg(windows)]
    bad_roots.extend([PathBuf::from(r"C:\"), PathBuf::from(r"\\server\share\")]);

    for bad_root in &bad_roots {
        assert_eq!(
            valid_prepared_source_dir(&valid_repo, bad_root),
            None,
            "bad sources_root must be rejected: {bad_root:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn valid_prepared_source_dir_rejects_symlinks_at_root_intermediate_or_leaf() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let sources = base.join("sources");
    let private_org = sources.join("github.com/private-org");
    let private_repo = private_org.join("secret.0123456789ab@v1");
    let shallow_leaf = sources.join("shallow.0123456789ab@v1");
    let outside = base.join("outside");
    let outside_leaf = outside.join("escaped.0123456789ab@v1");
    for d in [&private_repo, &shallow_leaf, &outside_leaf] {
        std::fs::create_dir_all(d).unwrap();
    }

    // 1. Symlinked `sources_root` (with and without trailing `/`).
    let sym_sources = base.join("sym-sources");
    std::os::unix::fs::symlink(&sources, &sym_sources).unwrap();
    let sym_sources_slash = PathBuf::from(format!("{}/", sym_sources.display()));
    assert_eq!(
        valid_prepared_source_dir(
            &sym_sources.join("github.com/private-org/secret.0123456789ab@v1"),
            &sym_sources,
        ),
        None
    );
    assert_eq!(
        valid_prepared_source_dir(&private_repo, &sym_sources_slash),
        None
    );

    // 2. Cross-org intermediate symlink (`github.com/public-org -> github.com/private-org`).
    let public_org = sources.join("github.com/public-org");
    std::os::unix::fs::symlink(&private_org, &public_org).unwrap();
    assert_eq!(
        valid_prepared_source_dir(&public_org.join("secret.0123456789ab@v1"), &sources),
        None
    );

    // 3. Escaping intermediate symlink (`github.com/esc -> outside`).
    let esc_org = sources.join("github.com/esc");
    std::os::unix::fs::symlink(&outside, &esc_org).unwrap();
    assert_eq!(
        valid_prepared_source_dir(&esc_org.join("escaped.0123456789ab@v1"), &sources),
        None
    );

    // 4. Collapse intermediate symlink (`mid -> sources` reaching shallow depth-1 leaf).
    let loop_mid = sources.join("mid");
    std::os::unix::fs::symlink(&sources, &loop_mid).unwrap();
    assert_eq!(
        valid_prepared_source_dir(&loop_mid.join("shallow.0123456789ab@v1"), &sources),
        None
    );

    // 5. Symlinked leaf dir (with and without trailing `/`), pointing inside or outside.
    let leaf_in = private_org.join("link-in.0123456789ab@v1");
    let leaf_out = private_org.join("link-out.0123456789ab@v1");
    std::os::unix::fs::symlink(&private_repo, &leaf_in).unwrap();
    std::os::unix::fs::symlink(&outside, &leaf_out).unwrap();
    let leaf_in_slash = PathBuf::from(format!("{}/", leaf_in.display()));
    for link in [&leaf_in, &leaf_in_slash, &leaf_out] {
        assert_eq!(
            valid_prepared_source_dir(link, &sources),
            None,
            "symlinked leaf must be rejected: {link:?}"
        );
    }

    // Sanity check: the real directory itself is accepted.
    assert_eq!(
        valid_prepared_source_dir(&private_repo, &sources),
        Some(canon(&private_repo))
    );
}

#[test]
fn add_dir_args_with_filters_deduplicates_preserves_order_and_fails_closed_on_none() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path();
    let skills = base.join("skills");
    let sources = base.join("sources");
    let repo_a = sources.join("github.com/org/repo-a.0123456789ab@v1");
    let repo_b = sources.join("github.com/repo-b.fedcba987654@v2");
    for d in [&skills, &repo_a, &repo_b] {
        std::fs::create_dir_all(d).unwrap();
    }

    // `sources_root == None` fails closed: allows zero `extra_read_dirs`.
    assert_eq!(
        add_dir_args_with(&skills, true, std::slice::from_ref(&repo_a), None),
        vec![skills.display().to_string()]
    );
    assert_eq!(
        add_dir_args_with(&skills, false, std::slice::from_ref(&repo_a), None),
        Vec::<String>::new()
    );

    // Valid prepared dirs are canonicalized, deduplicated, ordered, and never duplicate `skills`.
    let repo_a_slash = PathBuf::from(format!("{}/", repo_a.display()));
    let extras = vec![
        skills.clone(),
        sources.clone(),
        repo_a_slash,
        repo_a.clone(),
        base.join("missing"),
        repo_b.clone(),
        repo_b.clone(),
    ];
    let expected_a = canon(&repo_a).to_str().unwrap().to_owned();
    let expected_b = canon(&repo_b).to_str().unwrap().to_owned();
    assert_eq!(
        add_dir_args_with(&skills, true, &extras, Some(&sources)),
        vec![
            skills.display().to_string(),
            expected_a.clone(),
            expected_b.clone()
        ]
    );
    assert_eq!(
        add_dir_args_with(&skills, false, &extras, Some(&sources)),
        vec![expected_a, expected_b]
    );

    // Even if `skills` itself points at a prepared dir, `needs_skills == true` never duplicates it.
    assert_eq!(
        add_dir_args_with(&repo_a, true, std::slice::from_ref(&repo_a), Some(&sources)),
        vec![repo_a.display().to_string()]
    );
}
