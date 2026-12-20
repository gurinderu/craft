use std::path::{Path, PathBuf};

use super::{read_rule, strip_windows_verbatim};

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
