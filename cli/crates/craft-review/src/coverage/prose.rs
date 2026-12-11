//! Prose: a changed Markdown file no runbook lens takes (realm @nick/craft, node #934). It states
//! claims about the code — commands, flags, paths, install lines — so the review's general profile
//! takes it beside the code ([`super::assign_change`]); its per-file lenses leave it, as they leave
//! data ([`super::is_data`]), to the whole-diff lenses and the security lens, which read it as
//! claims to check against the code at head. Generated or vendored Markdown is no prose of the
//! change's: no one wrote it there.

/// Extensions of prose.
const PROSE_EXT: &[&str] = &["md", "markdown"];

/// Whether `f` is prose of the change: Markdown, neither generated nor vendored.
#[must_use]
pub fn is_prose(f: &str) -> bool {
    let lower = f.to_ascii_lowercase();
    let base = lower.rsplit('/').next().unwrap_or("");
    let ext = base.rsplit_once('.').map_or("", |(_, e)| e);
    PROSE_EXT.contains(&ext) && !super::is_generated(f)
}

/// Whether the general profile's per-file lenses leave `f` to its whole-diff lenses and its
/// security lens: data ([`super::is_data`]) or prose ([`is_prose`]).
#[must_use]
pub fn whole_only(f: &str) -> bool {
    super::is_data(f) || is_prose(f)
}

#[cfg(test)]
mod tests {
    use super::{is_prose, whole_only};

    #[test]
    fn markdown_is_prose_unless_generated_or_vendored() {
        for f in ["README.md", "docs/cli.MD", "guide.markdown", "a/AGENTS.md"] {
            assert!(is_prose(f) && whole_only(f), "{f}");
        }
        for f in [
            "vendor/x/README.md",
            "node_modules/p/README.md",
            "docs/a.rst",
            "src/md.rs",
            "notes.txt",
            "README",
        ] {
            assert!(!is_prose(f), "{f}");
        }
        assert!(whole_only("data/rows.csv") && !whole_only("src/main.py"));
    }
}
