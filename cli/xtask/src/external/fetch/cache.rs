//! The PR cache: an answer of `gh` kept as compact JSON, read back when it reads and published whole.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use craft_store::js::Js;

/// The cached answer; `None` when there is none, and a note when it does not read — an interrupted or concurrent
/// fill — so that it is fetched again rather than failing every later run.
fn cached<T>(
    f: &Path,
    decode: impl FnOnce(&Js) -> Result<T, &'static str>,
    notes: &mut Vec<String>,
) -> Result<Option<T>, String> {
    let text = match fs::read_to_string(f) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) if e.kind() != ErrorKind::InvalidData => {
            return Err(format!("{}: {e}", f.display()));
        }
        Err(e) => {
            notes.push(format!("{}: {e}; fetched again", f.display()));
            return Ok(None);
        }
    };
    let read = craft_store::js::parse(&text)
        .map_err(|e| e.to_string())
        .and_then(|v| decode(&v).map_err(str::to_owned));
    Ok(read
        .map_err(|why| notes.push(format!("{}: {why}; fetched again", f.display())))
        .ok())
}

/// One answer, from the cache when it holds one that reads and is `current`, else from `fetch` and published there
/// whole. `current` names what an entry written by an older matcher lacks, so that it is fetched again.
pub fn load<T>(
    file: Option<&Path>,
    source: &str,
    fetch: impl FnOnce() -> Result<Js, String>,
    decode: impl Fn(&Js) -> Result<T, &'static str>,
    current: impl Fn(&Js) -> Result<(), &'static str>,
    notes: &mut Vec<String>,
) -> Result<T, String> {
    if let Some(f) = file
        && let Some(hit) = cached(f, |v| current(v).and_then(|()| decode(v)), notes)?
    {
        return Ok(hit);
    }
    let got = fetch()?;
    let decoded = decode(&got).map_err(|e| format!("{source}: {e}"))?;
    if let Some(f) = file {
        if let Some(dir) = f.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        publish(f, &got.compact())?;
    }
    Ok(decoded)
}

/// `text` written to a temporary file beside `file` and renamed over it: a reader sees the old file or the new one,
/// never a part, and a write that fails leaves the old one. The error names `file`.
pub fn publish(file: &Path, text: &str) -> Result<(), String> {
    craft_store::write::write_atomically(file, text).map_err(|e| {
        let why = match e {
            craft_store::StoreError::Io { why, .. } => why,
            other @ (craft_store::StoreError::Locked(_) | craft_store::StoreError::Refused(_)) => {
                other.to_string()
            }
        };
        format!("{}: {why}", file.display())
    })
}
