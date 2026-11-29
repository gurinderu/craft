//! Whether each shipped script compiles inside the Workflow sandbox's wrapper. A script cannot be `node --check`ed
//! as it is: it combines a top-level `export`, `await` and `return`, legal only inside the wrapper, so the wrapper is
//! reproduced and V8 compiles it with `new Function`, through Node — the sandbox's own engine, whose early errors a
//! parser of another engine would not repeat. Nothing is run: the sandbox globals stay free names.

use std::ffi::OsStr;
use std::io::Write;
use std::process::{Command, Stdio};

/// What opens the line [`SHIM`] prints its JSON on.
const MARK: &str = "craft-xtask-workflow-syntax: ";

/// Reads a JSON array of sources on stdin, compiles each with `new Function`, and prints, on a line of its own
/// opening with the mark it is given, a JSON array: `null` for each that compiles, the error's message for each that
/// does not.
const SHIM: &str = r"
let input = ''
for await (const chunk of process.stdin) input += chunk
const said = JSON.parse(input).map(src => {
  try {
    new Function(src)
    return null
  } catch (e) {
    return e instanceof Error ? e.message : String(e)
  }
})
process.stdout.write('\n' + process.argv[1] + JSON.stringify(said) + '\n')
";

/// `src` inside the sandbox's wrapper, its `export const meta` made a plain `const`.
pub fn wrapped(src: &str) -> String {
    format!(
        "async function __wf(){{\n{}\n}}",
        super::unexport_meta(src, "const meta")
    )
}

/// For each source, `None` when it compiles in the wrapper and V8's message when it does not; `Err` when Node could
/// not say.
pub fn check(sources: &[String]) -> Result<Vec<Option<String>>, String> {
    check_with(OsStr::new("node"), sources)
}

/// [`check`] through the program `node`.
pub fn check_with(node: &OsStr, sources: &[String]) -> Result<Vec<Option<String>>, String> {
    let input = serde_json::to_string(&sources.iter().map(|s| wrapped(s)).collect::<Vec<_>>())
        .map_err(|e| e.to_string())?;
    let mut child = Command::new(node)
        .args(["--input-type=module", "-e", SHIM, MARK])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("node did not start: {e}"))?;
    let written = child
        .stdin
        .take()
        .map(|mut stdin| stdin.write_all(input.as_bytes()));
    let ran = child.wait_with_output().map_err(|e| format!("node: {e}"))?;
    if !ran.status.success() {
        return Err(format!(
            "node {}: {}",
            ran.status,
            String::from_utf8_lossy(&ran.stderr).trim()
        ));
    }
    written
        .transpose()
        .map_err(|e| format!("node's stdin: {e}"))?;
    let stdout = String::from_utf8_lossy(&ran.stdout);
    let said = stdout
        .lines()
        .filter_map(|l| l.strip_prefix(MARK))
        .next_back()
        .ok_or_else(|| format!("node printed no `{}` line", MARK.trim_end()))?;
    let said: Vec<Option<String>> =
        serde_json::from_str(said).map_err(|e| format!("node's line is not the answer: {e}"))?;
    if said.len() != sources.len() {
        return Err(format!(
            "node answered for {} of {} scripts",
            said.len(),
            sources.len()
        ));
    }
    Ok(said)
}
