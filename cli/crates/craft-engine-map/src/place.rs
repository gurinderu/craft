//! Where a position of a shipped engine was written: through its map to the source, or, for an engine that ships no
//! map, the shipped file's own line.

use std::path::Path;

use craft_step::claude::plugin::unprefixed;

use crate::{LookupError, harness, vlq};

/// Where the engines ship under `root`, relative to it: workflows/ in an installed copy, the delivery's in a checkout.
fn workflows_dir(root: &Path) -> std::io::Result<&'static str> {
    if root.join("workflows").try_exists()? {
        Ok("workflows")
    } else {
        Ok("integrations/claude-code/workflows")
    }
}

/// The engine's file name: `review`, `review.js` and `craft:review`, under either of the plugin's names, are one.
fn engine_name(engine: &str) -> &str {
    let name = unprefixed(engine).unwrap_or(engine);
    name.strip_suffix(".js").unwrap_or(name)
}

/// The engine's shipped file under `root`; a name only — one that is a path is refused, so no file outside the
/// workflows is read.
fn engine_file(root: &Path, engine: &str) -> Result<String, LookupError> {
    let name = engine_name(engine);
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\']) {
        return Err(LookupError::BadEngine(engine.to_owned()));
    }
    Ok(format!("{}/{name}.js", workflows_dir(root)?))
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
pub fn locate(root: &Path, engine: &str, line: usize, column: usize) -> Result<Place, LookupError> {
    locate_file(root, &engine_file(root, engine)?, line, column)
}

fn locate_file(root: &Path, file: &str, line: usize, column: usize) -> Result<Place, LookupError> {
    let map_file = format!("{file}.map");
    let path = root.join(&map_file);
    let text = std::fs::read_to_string(&path).map_err(|source| {
        if source.kind() == std::io::ErrorKind::NotFound {
            LookupError::MissingMap {
                file: file.to_owned(),
                source,
            }
        } else {
            LookupError::ReadFile { path, source }
        }
    })?;
    let map: vlq::SourceMap = serde_json::from_str(&text).map_err(|source| LookupError::Json {
        file: map_file,
        source,
    })?;
    let at = vlq::original_position(&map, line, column)?.ok_or_else(|| LookupError::NoSource {
        file: file.to_owned(),
        line,
        column,
    })?;
    // A map's sources are relative to workflows/ in the installed layout, where the build places its outfile, so the
    // source's place under `root` is the same in an installed copy and in a checkout.
    let file = vlq::normalize(&format!(
        "workflows/{}/{}",
        map.source_root.as_deref().unwrap_or_default(),
        at.source
    ));
    let text = excerpt(root, &file, at.line);
    Ok(Place {
        file,
        line: at.line,
        column: at.column,
        text,
    })
}

/// Line `line` of the source `file` names under `root`, read only when the file it resolves to — links followed — is
/// inside `root`: a map's sources are its own say, and the plugin's diagnostics show none of a file outside it.
fn excerpt(root: &Path, file: &str, line: usize) -> Option<String> {
    let real = root.join(file).canonicalize().ok()?;
    if !real.starts_with(root.canonicalize().ok()?) {
        return None;
    }
    lines(&real).ok()?.get(line.checked_sub(1)?).cloned()
}

/// A line of a map-less engine as the place to read: the shipped file's own line and column, its text cut to a
/// window around the column when long (an engine may carry lines of hundreds of characters).
fn unmapped(
    root: &Path,
    file: &str,
    line: usize,
    column: usize,
) -> Result<Vec<String>, LookupError> {
    let all = lines(&root.join(file)).map_err(|source| LookupError::ReadFile {
        path: file.into(),
        source,
    })?;
    let Some(text) = line.checked_sub(1).and_then(|i| all.get(i)) else {
        return Err(LookupError::PastEnd {
            file: file.to_owned(),
            line,
            count: all.len(),
        });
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
        format!("{file}:{line}:{column}"),
        format!("  {cut}"),
        format!("  (no source map ships for {file}: it is not bundled, so this is its own line)"),
    ])
}

/// The line of the shipped `file` the Workflow tool calls `line`. Its numbering is read from that file, so without it
/// there is none: refused where the map stands alone; with neither, the line is left for the lookup to find no map.
fn harness_line(root: &Path, file: &str, line: usize) -> Result<usize, LookupError> {
    let shipped = root.join(file);
    if !shipped.try_exists()? {
        if root.join(format!("{file}.map")).try_exists()? {
            return Err(LookupError::MissingBundle {
                file: file.to_owned(),
            });
        }
        return Ok(line);
    }
    let all = lines(&shipped).map_err(|source| LookupError::ReadFile {
        path: file.into(),
        source,
    })?;
    harness::file_line(&all.join("\n"), line)
}

/// The lines to print for `engine` at a line and column; `harness` when the line is the Workflow tool's.
pub fn report(
    root: &Path,
    engine: &str,
    harness: bool,
    line: usize,
    column: usize,
) -> Result<Vec<String>, LookupError> {
    let file = engine_file(root, engine)?;
    let shipped = root.join(&file);
    let line = if harness {
        harness_line(root, &file, line)?
    } else {
        line
    };
    let at = match locate_file(root, &file, line, column) {
        Err(LookupError::MissingMap { .. }) if shipped.try_exists()? => {
            return unmapped(root, &file, line, column);
        }
        result => result?,
    };
    let mut out = vec![format!("{}:{}:{}", at.file, at.line, at.column)];
    out.extend(at.text.map(|t| format!("  {}", trim(&t))));
    Ok(out)
}
