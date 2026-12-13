//! Which files of a crate only a test build compiles, read from its `mod` declarations: each one a `#[cfg(test)]`
//! declaration brings in, the files in its module's directory, and each one a declaration in such a file brings in.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::test_only;

/// A `mod <name>;` declaration at a file's top level, unindented as rustfmt writes it, with the attribute lines above
/// it: one inside an inline module block is indented and not read.
static DECL: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r"(?m)((?:^#\[[^\n]*\][ \t]*\r?\n)*)^(?:pub(?:\([^)\n]*\))?[ \t]+)?mod[ \t]+([A-Za-z_][A-Za-z0-9_]*)[ \t]*;",
    )
    .ok()
});
/// A `#[path = "<file>"]` attribute.
static PATH_ATTR: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r#"#\[\s*path\s*=\s*"([^"]+)"\s*\]"#).ok());

/// The directory a file's child modules live in: its own for `lib.rs`, `main.rs` and `mod.rs`, else one named for it.
fn module_dir(file: &Path) -> PathBuf {
    let parent = file.parent().unwrap_or(file);
    match file.file_name().and_then(|n| n.to_str()) {
        Some("lib.rs" | "main.rs" | "mod.rs") => parent.to_path_buf(),
        _ => parent.join(file.file_stem().unwrap_or_default()),
    }
}

/// `path` with `.` and `..` applied, as the compiler resolves a `#[path]`.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => out.push(c),
        }
    }
    out
}

/// Each module declaration of `file`: the file it brings in and whether only a test build does.
fn decls(file: &Path, text: &str) -> Vec<(PathBuf, bool)> {
    let (Some(decl), Some(path_attr)) = (DECL.as_ref(), PATH_ATTR.as_ref()) else {
        return Vec::new();
    };
    let dir = module_dir(file);
    decl.captures_iter(text)
        .map(|c| {
            let attrs = c.get(1).map_or("", |m| m.as_str());
            let gated = attrs.lines().any(test_only);
            let target = if let Some(p) = path_attr.captures(attrs) {
                normal(&file.parent().unwrap_or(file).join(&p[1]))
            } else {
                let flat = dir.join(format!("{}.rs", &c[2]));
                if flat.exists() {
                    flat
                } else {
                    dir.join(&c[2]).join("mod.rs")
                }
            };
            (target, gated)
        })
        .collect()
}

/// The files only a test build compiles: each a `#[cfg(test)]` declaration brings in, and each a declaration in such
/// a file brings in, to a fixed point.
pub fn test_files(sources: &[(PathBuf, String)]) -> BTreeSet<PathBuf> {
    let all: Vec<(PathBuf, PathBuf, bool)> = sources
        .iter()
        .flat_map(|(f, t)| {
            decls(f, t)
                .into_iter()
                .map(move |(to, test)| (f.clone(), to, test))
        })
        .collect();
    let mut tests: BTreeSet<PathBuf> = all.iter().filter(|d| d.2).map(|d| d.1.clone()).collect();
    loop {
        let more: Vec<PathBuf> = all
            .iter()
            .filter(|(from, to, _)| !tests.contains(to) && under_any(from, &tests))
            .map(|d| d.1.clone())
            .collect();
        if more.is_empty() {
            return tests;
        }
        tests.extend(more);
    }
}

/// Whether `file` is one of `tests` or lies in the module directory of one.
pub fn under_any(file: &Path, tests: &BTreeSet<PathBuf>) -> bool {
    tests
        .iter()
        .any(|t| file == t || file.starts_with(module_dir(t)))
}
