//! `craft engine-map <engine> workflow.js:<line>:<column>`: a position in a built engine, read back to where it was
//! written (realm @nick/craft, #210, #348). The Workflow tool reports a failure as `at workflow.js:<line>:<column>` —
//! a column of the bundled file, but a line counted with meta cut out, and not naming the engine — so the engine is
//! named apart: `workflow.js:<line>:<column>` is read in the harness's numbering, a bare `<line>:<column>` in the
//! file's own. It prints the integrations/claude-code/src/ or integrations/shared/ file, line and column with the
//! source line — for an engine that ships no map, the shipped file's own line and its text. Columns and the cut of a
//! long line count UTF-16 code units, as the harness and the map do.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;

mod harness;
mod place;
mod vlq;

#[cfg(test)]
use place::locate;
use place::report;

const USAGE: &str = "usage: craft engine-map <engine> workflow.js:<line>:<column>   (as the Workflow tool reports it; a bare <line>:<column> is a line of workflows/<engine>.js itself)";

#[derive(Debug, clap::Args)]
pub struct EngineMapArgs {
    /// The engine: `review`, `craft:review` or `review.js`.
    pub engine: Option<String>,
    /// `workflow.js:<line>:<column>` as the Workflow tool reports it, or a bare `<line>:<column>` of the shipped file.
    #[arg(value_name = "POSITION")]
    pub at: Option<String>,
    /// The plugin root whose engines are read: `workflows/` in an installed copy, the delivery's in a checkout.
    #[arg(long, env = "CRAFT_ROOT")]
    pub root: Option<PathBuf>,
}

/// `<line>:<column>` and whether it was given as `workflow.js:…`; `None` when it is neither form.
fn position(at: &str) -> Option<(bool, usize, usize)> {
    let (harness, rest) = at
        .strip_prefix("workflow.js:")
        .map_or((false, at), |r| (true, r));
    let (line, column) = rest.split_once(':')?;
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().unwrap_or(usize::MAX))
    };
    Some((harness, number(line)?, number(column)?))
}

/// The command: 2 on a bad command line, 1 when the position reads back to nothing, 0 with the place printed.
pub fn engine_map(args: &EngineMapArgs) -> Result<ExitCode> {
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    let parsed = args.at.as_deref().and_then(position);
    let (Some(engine), Some((harness, line, column))) =
        (args.engine.as_deref().filter(|e| !e.is_empty()), parsed)
    else {
        writeln!(err, "{USAGE}")?;
        return Ok(ExitCode::from(2));
    };
    let Some(root) = &args.root else {
        writeln!(
            err,
            "craft engine-map: no plugin root: run it as `sh <plugin root>/integrations/shared/craft-cli.sh engine-map …`, or name it with --root or CRAFT_ROOT"
        )?;
        return Ok(ExitCode::from(2));
    };
    match report(root, engine, harness, line, column) {
        Ok(lines) => {
            for l in lines {
                writeln!(out, "{l}")?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(why) => {
            writeln!(err, "{why}")?;
            Ok(ExitCode::FAILURE)
        }
    }
}

#[cfg(test)]
mod tests;
