use std::path::{Path, PathBuf};

use super::{add_dir_args, read_rule, strip_windows_verbatim, valid_read_dir};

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
