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
    #[cfg(unix)]
    assert_eq!(
        read_rule(Path::new("/tmp/.craft/.tmp123/run/consumers.json")),
        Some("read_file(/tmp/.craft/.tmp123/run/consumers.json)".to_owned())
    );

    for rejected in [
        "",
        "consumers.json",
        "relative/consumers.json",
        "./consumers.json",
        "../consumers.json",
        "/tmp/run/../consumers.json",
        "/tmp/run/./consumers.json",
        "/tmp/run/.",
        "/tmp/run/..",
        "/tmp/bad(path/consumers.json",
        "/tmp/bad)path/consumers.json",
        "/tmp/bad*path/consumers.json",
        "/tmp/bad?path/consumers.json",
        "/tmp/bad[path/consumers.json",
        "/tmp/bad]path/consumers.json",
        "/tmp/bad{path/consumers.json",
        "/tmp/bad}path/consumers.json",
        "/tmp/bad\npath/consumers.json",
        "/tmp/bad\rpath/consumers.json",
        "/tmp/bad\0path/consumers.json",
        "/tmp/bad\tpath/consumers.json",
        "/tmp/bad\x1bpath/consumers.json",
    ] {
        assert_eq!(
            read_rule(Path::new(rejected)),
            None,
            "path must be rejected by read_rule: {rejected:?}"
        );
    }

    #[cfg(not(windows))]
    assert_eq!(
        read_rule(Path::new(r"/tmp/bad\path/consumers.json")),
        None,
        "backslash glob escape must be rejected on non-Windows"
    );
}
