//! What a resume finds when the plugin its run saved no longer holds the review: Claude Code's
//! installed copy of this version, and the developer plugin the saved one became.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::{Path, PathBuf};

/// Claude Code's installed copy of this version under `home`, a link to this checkout's delivery.
pub fn installed(home: &Path) -> PathBuf {
    let copy = home
        .join(".claude/plugins/cache/craft/craft-review")
        .join(env!("CARGO_PKG_VERSION"));
    std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
    let delivery = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../integrations/claude-code")
        .canonicalize()
        .unwrap();
    std::os::unix::fs::symlink(delivery, &copy).unwrap();
    copy
}

/// A plugin at `dir` with the manifest and a skill of its own, none of the review's.
pub fn developer(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
    std::fs::write(dir.join(".claude-plugin/plugin.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("skills/rust-unsafe")).unwrap();
    std::fs::write(dir.join("skills/rust-unsafe/SKILL.md"), "how to write it").unwrap();
    dir.to_owned()
}

/// The note a resume leaves when it left `saved` for `root`.
pub fn note(root: &Path, saved: &Path) -> String {
    format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: it holds none of the review's skills",
        root.display(),
        saved.display()
    )
}
