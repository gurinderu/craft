//! `craft engine-map <engine> workflow.js:<line>:<column>`: a position the Workflow tool reports in a built engine,
//! read back to where it was written (`craft-engine-map`; realm @nick/craft, #210, #348), under the plugin root
//! `integrations/shared/craft-cli.sh` names in `CRAFT_ROOT`.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;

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

/// The command: 2 on a bad command line, 1 when the position reads back to nothing, 0 with the place printed.
pub fn engine_map(args: &EngineMapArgs) -> Result<ExitCode> {
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    let (Some(engine), Some(at)) = (args.engine.as_deref(), args.at.as_deref()) else {
        writeln!(err, "{}", craft_engine_map::USAGE)?;
        return Ok(ExitCode::from(2));
    };
    let Some(root) = &args.root else {
        writeln!(
            err,
            "craft engine-map: no plugin root: run it as `sh <plugin root>/integrations/shared/craft-cli.sh engine-map …`, or name it with --root or CRAFT_ROOT"
        )?;
        return Ok(ExitCode::from(2));
    };
    match craft_engine_map::read(root, engine, at) {
        Ok(lines) => {
            for l in lines {
                writeln!(out, "{l}")?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Err(craft_engine_map::ReadError::Usage) => {
            writeln!(err, "{}", craft_engine_map::USAGE)?;
            Ok(ExitCode::from(2))
        }
        Err(craft_engine_map::ReadError::Lookup(why)) => {
            writeln!(
                err,
                "{}",
                craft_review::plain::escaped_lines(&why.to_string())
            )?;
            Ok(ExitCode::FAILURE)
        }
    }
}
