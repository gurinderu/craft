//! `cargo xtask check-js-scope`: every tracked JS/TS module under `integrations/` is reached from a host entry — one
//! `policy` names, or a direct `integrations/shared/*.mjs` script a host's Markdown tells the model to run (`markdown`;
//! any other script name it reads there is refused: a name read from `integrations/`, not after an ASCII letter or
//! digit, to the first whitespace, quote, backtick, parenthesis, bracket or angle bracket, cut to its longest prefix
//! ending in a script extension not followed by an ASCII letter or digit; a name holding one of those delimiters is
//! read only up to it, and passes when that part ends in no script extension) —
//! through literal relative imports that load it, or is one of the exceptions `policy` names — a test, a
//! declaration file, a built engine, a tool config, a fixture or a listed development tool. A module that is
//! neither turns the gate red, so logic in JavaScript cannot grow back unseen (realm @nick/craft, #562).
//! Exceptions never seed the walk: what a test or a tool imports is not thereby in scope.

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;

use crate::cli::{FAILED, PASSED};
use crate::js::imports::reach::{self, Follow, Target};
use crate::js_boundary::{is_script, tracked};

mod markdown;
mod policy;

pub const NAME: &str = "check-js-scope";

/// Whether a module a host entry reaches may load `dep`: data, or a runtime module under `integrations/`, never
/// an exception (a test, a tool, a fixture, a built engine).
fn permitted(dep: &str, exceptions: &BTreeSet<String>) -> bool {
    !is_script(dep)
        || (dep.starts_with("integrations/") && !exceptions.contains(dep) && !policy::test(dep))
}

/// What is wrong with the tracked files (`listed`, as `git ls-files -z` prints them) under `root`: an entry or
/// exception naming no tracked file, a host's Markdown naming a script that is an exception or not there, or a name
/// `markdown::off_shape` reads there outside `integrations/shared/<name>.mjs` or joined to an underscore, a host
/// module loading an exception or what is not there, or a module neither reached nor excepted.
fn problems(root: &Path, listed: &str) -> Result<Vec<String>, String> {
    let files: BTreeSet<&str> = listed.split_terminator('\0').collect();
    let exceptions: BTreeSet<String> = policy::exceptions().collect();
    let mut roots: Vec<String> = policy::roots().collect();
    let mut wrong: Vec<String> = roots
        .iter()
        .chain(&exceptions)
        .filter(|f| !files.contains(f.as_str()))
        .map(|f| format!("{NAME}: the policy names {f}, which git does not track; drop it from cli/xtask/src/js_scope/policy.rs"))
        .collect();
    let named = markdown::named_by_markdown(root, files.iter().copied())
        .map_err(|e| format!("{NAME}: {e}"))?;
    let off_shape =
        markdown::off_shape(root, files.iter().copied()).map_err(|e| format!("{NAME}: {e}"))?;
    wrong.extend(off_shape.iter().map(|(md, script)| {
        if markdown::direct(script) {
            format!(
                "{NAME}: {md} tells a host to run {script} joined to an underscore, as `_` emphasis joins it, where the OpenCode package does not read it: set the name apart from the underscore, as in backticks"
            )
        } else {
            format!(
                "{NAME}: {md} tells a host to run {script}, which is no direct integrations/shared/*.mjs script: a host may be told to run only such a script, the only shape the OpenCode package roots from Markdown"
            )
        }
    }));
    wrong.extend(named.iter().filter_map(|(md, script)| {
        let why = if !files.contains(script.as_str()) {
            "which git does not track"
        } else if !permitted(script, &exceptions) {
            "which no host module may load: a test, a tool, a fixture, a built engine or outside integrations/"
        } else {
            return None;
        };
        Some(format!("{NAME}: {md} tells a host to run {script}, {why}"))
    }));
    if !wrong.is_empty() {
        return Ok(wrong);
    }
    roots.extend(named.into_iter().map(|(_, script)| script));
    roots.sort_unstable();
    roots.dedup();
    // The walk the OpenCode package is laid out by, over what git tracks, following what loads at run time.
    let seen = reach::reach(
        root,
        roots,
        Follow::Loads,
        &mut |rel| Ok(files.contains(rel)),
        &mut |file, edges| {
            for (_, target) in edges {
                if let Target::File(dep) = target
                    && !permitted(dep, &exceptions)
                {
                    return Err(format!(
                        "{file} imports {dep}, which no host module may load: a test, a tool, a fixture, a built engine or outside integrations/"
                    ));
                }
            }
            Ok(())
        },
    )
    .map_err(|e| format!("{NAME}: {e}"))?;
    Ok(files
        .into_iter()
        .filter(|f| {
            f.starts_with("integrations/")
                && is_script(f)
                && !policy::exempt(f)
                && !exceptions.contains(*f)
                && !seen.contains(*f)
        })
        .map(|f| format!("{NAME}: {f} is reached from no host entry and is no listed exception: import it from the module that needs it, delete it if nothing does, or list it with its reason in cli/xtask/src/js_scope/policy.rs"))
        .collect())
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = crate::checks::no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let result = tracked(root)
        .ok_or_else(|| format!("{NAME}: git cannot list the tracked files"))
        .and_then(|listed| problems(root, &listed));
    let problems = result.unwrap_or_else(|e| vec![e]);
    if problems.is_empty() {
        writeln!(
            out,
            "{NAME}: every tracked JS/TS module under integrations/ is reached from a host entry or a listed exception"
        )?;
        return Ok(PASSED);
    }
    for p in problems {
        writeln!(err, "{p}")?;
    }
    Ok(FAILED)
}

#[cfg(test)]
mod tests;
