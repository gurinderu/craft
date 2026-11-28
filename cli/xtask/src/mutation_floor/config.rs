//! Whether integrations/shared/config/stryker.config.mjs applies the floor file. The config is imported by Node, not
//! parsed: it computes what Stryker reads (`floor.mutate`, `floor.break` through integrations/shared/mutation-floor.mjs),
//! so only its evaluated export says what is compared. [`SHIM`] imports it and prints the four values the check
//! reads as JSON; every judgement on them is here.

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

use super::floor::{FILE, Floor};

pub const CONFIG: &str = "integrations/shared/config/stryker.config.mjs";

/// Imports the config named by its one argument and prints `{"config": {mutate, break, ignorePatterns, files}}`, a
/// key left out where the config leaves it undefined, a function, symbol or bigint written as `"[<type>]"` so that it
/// is not dropped as JSON would drop it; or `{"problem": <the import's error>}`.
const SHIM: &str = r"
import { pathToFileURL } from 'node:url'
const keep = (_k, v) => (['function', 'symbol', 'bigint'].includes(typeof v) ? `[${typeof v}]` : v)
let mod
try {
  mod = await import(pathToFileURL(process.argv[1]).href)
} catch (e) {
  process.stdout.write(JSON.stringify({ problem: e instanceof Error ? e.message : String(e) }))
  process.exit(0)
}
const c = mod && typeof mod === 'object' && 'default' in mod ? mod.default : undefined
const o = c ?? {}
const t = o.thresholds == null ? undefined : o.thresholds.break
process.stdout.write(JSON.stringify({ config: { mutate: o.mutate, break: t, ignorePatterns: o.ignorePatterns, files: o.files } }, keep))
";

/// The config's values as [`SHIM`] prints them, or why they could not be read.
pub fn load(root: &Path) -> Result<Value, String> {
    let failed = |why: String| format!("{CONFIG} could not be imported: {why}");
    let ran = Command::new("node")
        .args(["--input-type=module", "-e", SHIM])
        .arg(root.join(CONFIG))
        .current_dir(root)
        .output()
        .map_err(|e| failed(format!("node did not start: {e}")))?;
    let said: Value = serde_json::from_slice(&ran.stdout)
        .ok()
        .filter(|_| ran.status.success())
        .ok_or_else(|| {
            failed(format!(
                "node {}: {}",
                ran.status,
                String::from_utf8_lossy(&ran.stderr).trim()
            ))
        })?;
    if let Some(problem) = said.get("problem") {
        return Err(failed(problem.as_str().unwrap_or_default().to_owned()));
    }
    said.get("config")
        .cloned()
        .ok_or_else(|| failed("no config read".to_owned()))
}

/// Whether the config applies `floor`: its `mutate` and `thresholds.break` are the file's, and it drops no file
/// before `mutate` applies — Stryker 10 drops the files `ignorePatterns` match first, and rewrites the deprecated
/// `files` into `ignorePatterns`, so either narrows the measured set with `mutate` unchanged. The floor file declares
/// no ignore pattern, so the config may carry none.
pub fn problems(config: &Value, floor: &Floor) -> Vec<String> {
    let mut out = Vec::new();
    if config.get("mutate") != Some(&json!(floor.mutate)) {
        out.push(format!("{CONFIG}'s `mutate` is not {FILE}'s `mutate`"));
    }
    if config.get("break").and_then(Value::as_f64) != Some(floor.score) {
        out.push(format!(
            "{CONFIG}'s `thresholds.break` is not {FILE}'s `break`"
        ));
    }
    let ignores = config
        .get("ignorePatterns")
        .is_some_and(|p| *p != json!([]));
    if config.get("files").is_some() || ignores {
        out.push(format!(
            "{CONFIG} sets `ignorePatterns` or `files`, which drop files before `mutate` applies — {FILE} declares none"
        ));
    }
    out
}
