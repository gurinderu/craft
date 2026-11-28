//! `cargo xtask check-workflow-size`: every workflow script stays under the size the Claude Code harness registers.
//! Over it, the harness drops the script from the Workflow tool's list without a word: `craft:review` vanished from
//! a consumer's list on craft 0.23.0 (review.js at 573336 bytes), and `craft:rust-review` failed on its nested call
//! to it. The check fails at [`CEILING`], below the harness limit, so a growing engine turns this red before a
//! consumer sees it gone. It attests form only: whether the harness registers a script is observed in a consumer
//! (REALITY.md).

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};

pub const NAME: &str = "check-workflow-size";

/// The harness does not register a workflow script larger than this (512 KiB): the Workflow tool's `script` schema
/// carries `maxLength: 524288` — characters — on Claude Code 2.1.286 (realm @nick/craft, node #198). This check
/// counts bytes, the stricter measure: a script is never longer in characters than in UTF-8 bytes.
pub const HARNESS_LIMIT: u64 = 524_288;

/// The gate's ceiling (500 KiB): 12 KiB of headroom under the harness limit; the engines are bundled without comments
/// to stay under it (realm @nick/craft, node #213). What relieves review.js next as it nears the ceiling is open
/// (realm @nick/craft, node #200).
pub const CEILING: u64 = 512_000;

const DIR: &str = "integrations/claude-code/workflows";

/// One problem line per script over `ceiling`.
pub fn size_problems(scripts: &[(String, u64)], ceiling: u64) -> Vec<String> {
    scripts
        .iter()
        .filter(|(_, bytes)| *bytes > ceiling)
        .map(|(name, bytes)| {
            format!(
                "{DIR}/{name} is {bytes} bytes, over the {ceiling}-byte ceiling (the harness does not register a workflow script over {HARNESS_LIMIT} bytes)"
            )
        })
        .collect()
}

/// Each `.js` script in `dir` with its size, by name.
fn scripts(dir: &Path) -> io::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if name.ends_with(".js") {
            let bytes = fs::metadata(dir.join(&name))?.len();
            out.push((name, bytes));
        }
    }
    out.sort();
    Ok(out)
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let scripts = match scripts(&root.join(DIR)) {
        Ok(scripts) => scripts,
        Err(e) => {
            writeln!(err, "FAIL  {DIR}/ :: cannot be read: {e}")?;
            return Ok(FAILED);
        }
    };
    if scripts.is_empty() {
        writeln!(
            err,
            "FAIL  {DIR}/ :: no .js scripts found — nothing was checked"
        )?;
        return Ok(FAILED);
    }
    for (name, bytes) in scripts.iter().filter(|(_, b)| *b <= CEILING) {
        writeln!(
            out,
            "ok    {DIR}/{name} {bytes} bytes ({} under the ceiling)",
            CEILING - bytes
        )?;
    }
    let problems = size_problems(&scripts, CEILING);
    for p in &problems {
        writeln!(err, "FAIL  {p}")?;
    }
    Ok(if problems.is_empty() { PASSED } else { FAILED })
}

#[cfg(test)]
mod tests;
