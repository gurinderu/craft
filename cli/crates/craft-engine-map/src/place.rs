//! Where a position of a shipped engine was written: through its map to the source, or, for an engine that ships no
//! map, the shipped file's own line.

use std::path::Path;

use crate::{harness, vlq};

/// Where the engines ship under `root`, relative to it: workflows/ in an installed copy, the delivery's in a checkout.
fn workflows_dir(root: &Path) -> &'static str {
    if root.join("workflows").exists() {
        "workflows"
    } else {
        "integrations/claude-code/workflows"
    }
}

/// The engine's file name: `review`, `craft:review` and `review.js` are one.
fn engine_name(engine: &str) -> &str {
    let name = engine.strip_prefix("craft:").unwrap_or(engine);
    name.strip_suffix(".js").unwrap_or(name)
}

/// The lines a file reads as, split on `\n` alone, as `text.split('\n')` splits them.
fn lines(path: &Path) -> std::io::Result<Vec<String>> {
    let text = String::from_utf8_lossy(&std::fs::read(path)?).into_owned();
    Ok(text.split('\n').map(str::to_owned).collect())
}

/// `s.trim()`: JavaScript's whitespace.
fn trim(s: &str) -> &str {
    s.trim_matches(|c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{FEFF}')
}

/// A place in the source.
#[derive(Debug, PartialEq, Eq)]
pub struct Place {
    pub file: String,
    pub line: usize,
    pub column: usize,
    pub text: Option<String>,
}

/// A position of `workflows/<engine>.js` as a repo-relative place in integrations/claude-code/src/ or
/// integrations/shared/, with that line's text when readable; why not, when there is no map or no mapping.
///
/// # Errors
/// When the engine ships no map, the map does not read, or the position maps to no source.
pub fn locate(root: &Path, engine: &str, line: usize, column: usize) -> Result<Place, String> {
    let (name, dir) = (engine_name(engine), workflows_dir(root));
    let map_file = root.join(dir).join(format!("{name}.js.map"));
    if !map_file.exists() {
        return Err(format!(
            "{dir}/{name}.js.map is absent — {dir}/{name}.js is not bundled (or no such engine): read the position in that file itself"
        ));
    }
    let text =
        std::fs::read_to_string(&map_file).map_err(|e| format!("{}: {e}", map_file.display()))?;
    let map: vlq::SourceMap =
        serde_json::from_str(&text).map_err(|e| format!("{dir}/{name}.js.map: {e}"))?;
    let at = vlq::original_position(&map, line, column)?.ok_or_else(|| {
        format!(
            "{dir}/{name}.js:{line}:{column} maps to no source — the banner (meta, the version stamp) and the closing call of __run are not mapped"
        )
    })?;
    // A map's sources are relative to workflows/ in the installed layout, where the build places its outfile, so the
    // source's place under `root` is the same in an installed copy and in a checkout.
    let file = vlq::normalize(&format!(
        "workflows/{}/{}",
        map.source_root.as_deref().unwrap_or_default(),
        at.source
    ));
    let text = lines(&root.join(&file))
        .ok()
        .and_then(|l| l.get(at.line.checked_sub(1)?).cloned());
    Ok(Place {
        file,
        line: at.line,
        column: at.column,
        text,
    })
}

/// A line of a map-less engine as the place to read: the shipped file's own line and column, its text cut to a
/// window around the column when long (an engine may carry lines of hundreds of characters).
fn unmapped(root: &Path, name: &str, line: usize, column: usize) -> Result<Vec<String>, String> {
    let dir = workflows_dir(root);
    let all = lines(&root.join(dir).join(format!("{name}.js")))
        .map_err(|e| format!("{dir}/{name}.js: {e}"))?;
    let Some(text) = line.checked_sub(1).and_then(|i| all.get(i)) else {
        return Err(format!(
            "line {line} is past the end of {dir}/{name}.js ({} lines)",
            all.len()
        ));
    };
    let units: Vec<u16> = text.encode_utf16().collect();
    let cut = if units.len() <= 160 {
        trim(text).to_owned()
    } else {
        let from = column.saturating_sub(61);
        let to = units.len().min(column.saturating_add(99));
        let window = String::from_utf16_lossy(units.get(from..to.max(from)).unwrap_or_default());
        let (open, close) = (
            if from > 0 { "…" } else { "" },
            if to < units.len() { "…" } else { "" },
        );
        format!("{open}{}{close}", trim(&window))
    };
    Ok(vec![
        format!("{dir}/{name}.js:{line}:{column}"),
        format!("  {cut}"),
        format!(
            "  (no source map ships for {dir}/{name}.js: it is not bundled, so this is its own line)"
        ),
    ])
}

/// The lines to print for `engine` at a line and column; `harness` when the line is the Workflow tool's.
pub fn report(
    root: &Path,
    engine: &str,
    harness: bool,
    line: usize,
    column: usize,
) -> Result<Vec<String>, String> {
    let name = engine_name(engine);
    let dir = workflows_dir(root);
    let shipped = |ext: &str| root.join(dir).join(format!("{name}{ext}")).exists();
    let line = if harness && shipped(".js") {
        let text = lines(&root.join(dir).join(format!("{name}.js")))
            .map_err(|e| e.to_string())?
            .join("\n");
        harness::file_line(&text, line).ok_or_else(|| {
            format!("workflow.js:{line} is the wrapper line that stands in for meta — the harness's own line, not the engine's")
        })?
    } else {
        line
    };
    if !shipped(".js.map") && shipped(".js") {
        return unmapped(root, name, line, column);
    }
    let at = locate(root, engine, line, column)?;
    let mut out = vec![format!("{}:{}:{}", at.file, at.line, at.column)];
    out.extend(at.text.map(|t| format!("  {}", trim(&t))));
    Ok(out)
}
