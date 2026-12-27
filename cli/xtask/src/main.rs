//! `cargo xtask <command>` (run from cli/): the repository's own checks.
//! - `gate [--base <ref>]` — runs the justfile's gate, every step, and exits 1 when any failed;
//! - `gate-steps` — fails when a check the repository names is neither a gate step nor excluded with its reason;
//! - `<check> [args]` — one of the repository checks in [`checks::CHECKS`];
//! - `<tool> [args]` — one of the release and maintenance tools in [`tools::TOOLS`], which no gate step runs.

mod allowlist;
mod checks;
mod cli;
mod coverage;
mod delivery_parity;
mod evals;
mod exclusions;
mod external;
// The workspace's one way to write an executable a test then runs.
#[cfg(test)]
#[path = "../../test-support/exe.rs"]
mod exe;
mod gate;
mod gate_steps;
mod js;
mod js_boundary;
mod js_scope;
mod justfile;
mod keys;
mod materialize;
mod mutation_floor;
mod plugins;
#[cfg(test)]
mod repo_justfile;
#[cfg(test)]
mod scratch;
mod skill_examples;
mod skills;
mod sources;
mod tools;
mod workflow_size;
mod workflows;
mod wrappers;

use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

/// What the command line asks for.
#[derive(Debug, PartialEq, Eq)]
enum Command<'a> {
    Gate(&'a [String]),
    GateSteps,
    Check(&'a str, &'a [String]),
    Tool(&'a str, &'a [String]),
    Usage,
}

fn command(args: &[String]) -> Command<'_> {
    match args.split_first() {
        Some((cmd, rest)) if cmd == "gate" => Command::Gate(rest),
        Some((cmd, rest)) if cmd == "gate-steps" && rest.is_empty() => Command::GateSteps,
        Some((cmd, rest)) if checks::find(cmd).is_some() => Command::Check(cmd, rest),
        Some((cmd, rest)) if tools::find(cmd).is_some() => Command::Tool(cmd, rest),
        Some(_) | None => Command::Usage,
    }
}

/// The repository root: cli/xtask's grandparent.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut out, mut err) = (io::stdout().lock(), io::stderr().lock());
    let just = OsStr::new("just");
    let ran = match command(&args) {
        Command::Gate(rest) => cli::gate(rest, &root(), just, &mut out, &mut err),
        Command::GateSteps => cli::repo_gate_steps(&root(), just, &mut out, &mut err),
        Command::Check(name, rest) => {
            checks::find(name).map_or(Ok(cli::USAGE), |run| run(&root(), rest, &mut out, &mut err))
        }
        Command::Tool(name, rest) => {
            tools::find(name).map_or(Ok(cli::USAGE), |run| run(&root(), rest, &mut out, &mut err))
        }
        Command::Usage => writeln!(
            err,
            "usage: cargo xtask gate [--base <ref>] | cargo xtask gate-steps | cargo xtask <{}>",
            checks::CHECKS
                .iter()
                .chain(tools::TOOLS)
                .map(|(n, _)| *n)
                .collect::<Vec<_>>()
                .join("|")
        )
        .map(|()| cli::USAGE),
    };
    // An error here is stdout or stderr itself failing: nothing is left to tell.
    ExitCode::from(ran.unwrap_or(cli::FAILED))
}

#[cfg(test)]
mod tests {
    use super::{Command, command, root};

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn reads_the_command() {
        let gate = args(&["gate", "--base", "x"]);
        assert_eq!(command(&gate), Command::Gate(&gate[1..]));
        assert_eq!(command(&args(&["gate-steps"])), Command::GateSteps);
        assert_eq!(command(&args(&["gate-steps", "x"])), Command::Usage);
        assert_eq!(command(&args(&["gates"])), Command::Usage);
        let check = args(&["check-evals", "x"]);
        assert_eq!(command(&check), Command::Check("check-evals", &check[1..]));
        let tool = args(&["materialize-opencode", "--lay", "x"]);
        assert_eq!(
            command(&tool),
            Command::Tool("materialize-opencode", &tool[1..])
        );
        assert_eq!(command(&args(&[])), Command::Usage);
    }

    #[test]
    fn the_root_holds_the_justfile_and_this_crate() {
        assert!(root().join("justfile").is_file());
        assert!(root().join("cli/xtask/Cargo.toml").is_file());
    }
}
