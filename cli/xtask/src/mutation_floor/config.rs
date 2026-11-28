//! Whether integrations/shared/config/stryker.config.mjs applies the floor file. The config is imported by Node, not
//! parsed: it computes what Stryker reads (`floor.mutate`, `floor.break` through integrations/shared/mutation-floor.mjs),
//! so only its evaluated export says what is compared. [`SHIM`] imports it and prints the four values the check
//! reads as JSON; every judgement on them is here.

use std::path::Path;
use std::process::Command;
use std::time::Duration;

use serde_json::{Value, json};

use super::floor::{FILE, Floor};
use super::node;

pub const CONFIG: &str = "integrations/shared/config/stryker.config.mjs";

/// What opens the line [`SHIM`] prints its JSON on: whatever the config itself writes to stdout stays on other lines.
const MARK: &str = "craft-xtask-stryker-config: ";

/// Imports the config named by its one argument and prints, on a line of its own opening with [`MARK`],
/// `{"config": {mutate, break, ignorePatterns, files}}`, a key left out where the config leaves it undefined, a
/// function, symbol or bigint written as `"[<type>]"` so that it is not dropped as JSON would drop it; or
/// `{"problem": <the import's error>}`.
const SHIM: &str = r"
import { pathToFileURL } from 'node:url'
const keep = (_k, v) => (['function', 'symbol', 'bigint'].includes(typeof v) ? `[${typeof v}]` : v)
let mod
try {
  mod = await import(pathToFileURL(process.argv[1]).href)
} catch (e) {
  process.stdout.write('\n' + process.argv[2] + JSON.stringify({ problem: e instanceof Error ? e.message : String(e) }) + '\n')
  process.exit(0)
}
const c = mod && typeof mod === 'object' && 'default' in mod ? mod.default : undefined
const o = c ?? {}
const t = o.thresholds == null ? undefined : o.thresholds.break
const values = { config: { mutate: o.mutate, break: t, ignorePatterns: o.ignorePatterns, files: o.files } }
process.stdout.write('\n' + process.argv[2] + JSON.stringify(values, keep) + '\n')
";

/// How long node may take to import the config and print its values: generous, since an import does no work beyond
/// reading the floor file; a config that keeps node alive is stopped once it is reached.
pub const LIMIT: Duration = Duration::from_secs(60);

/// The config's values as [`SHIM`] prints them, or why they could not be read: the import failing, node outlasting
/// [`LIMIT`], or node not printing them.
pub fn load(root: &Path) -> Result<Value, String> {
    load_within(root, LIMIT)
}

/// [`load`], node given at most `within`.
pub fn load_within(root: &Path, within: Duration) -> Result<Value, String> {
    let failed = |why: String| format!("{CONFIG} could not be imported: {why}");
    let mut cmd = Command::new("node");
    cmd.args(["--input-type=module", "-e", SHIM])
        .arg(root.join(CONFIG))
        .arg(MARK)
        .current_dir(root);
    let ran = node::run(&mut cmd, within).map_err(failed)?;
    let stderr = String::from_utf8_lossy(&ran.stderr);
    if !ran.status.success() {
        return Err(failed(format!("node {}: {}", ran.status, stderr.trim())));
    }
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let said = stdout
        .lines()
        .filter_map(|l| l.strip_prefix(MARK))
        .next_back();
    let unread = |why: String| format!("{CONFIG}'s values could not be read: {why}");
    let said: Value = serde_json::from_str(
        said.ok_or_else(|| unread(format!("node printed no `{}` line", MARK.trim_end())))?,
    )
    .map_err(|e| {
        unread(format!(
            "node's `{}` line is not JSON: {e}",
            MARK.trim_end()
        ))
    })?;
    if let Some(problem) = said.get("problem") {
        return Err(failed(problem.as_str().unwrap_or_default().to_owned()));
    }
    said.get("config")
        .cloned()
        .ok_or_else(|| unread("no config in node's line".to_owned()))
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
