//! `cargo xtask check-workflows`: what ships in integrations/claude-code/workflows/ (generated from
//! integrations/claude-code/src/ by integrations/shared/build-engines.mjs) compiles in the sandbox's wrapper, carries
//! the manifest's `CRAFT_VERSION` where it files a run record, and launches every engine and agent under the plugin
//! prefix. What the TypeScript compiler says of the same scripts — every name resolving in the sandbox, and the
//! bundled integrations/shared/ modules strictly typed — is integrations/shared/check-workflows-tsc.mjs, a wrapper
//! of that tool.

use std::io::{self, Write};
use std::path::Path;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};
use crate::js;
use crate::skills::inventory;

mod launch;
mod steps;
mod syntax;
mod version;

pub const NAME: &str = "check-workflows";

const DIR: &str = "integrations/claude-code/workflows";

/// `src.replace(/^export const meta/m, with)`: the first `export const meta` at a line start loses its keyword.
fn unexport_meta(src: &str, with: &str) -> String {
    const META: &str = "export const meta";
    let line_start = |i: usize| {
        i == 0
            || src
                .get(..i)
                .and_then(|b| b.chars().next_back())
                .is_some_and(|c| matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
    };
    match src
        .match_indices(META)
        .map(|(i, _)| i)
        .find(|i| line_start(*i))
    {
        Some(i) => format!(
            "{}{with}{}",
            src.get(..i).unwrap_or_default(),
            src.get(i + META.len()..).unwrap_or_default()
        ),
        None => src.to_owned(),
    }
}

/// The scripts in `dir` (`(file, source)`, by file name), none when it is absent.
fn engines(root: &Path) -> io::Result<Vec<(String, String)>> {
    let dir = root.join(DIR);
    let files = match inventory::names(&dir, ".js", false) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
        found => found?,
    };
    files
        .into_iter()
        .map(|f| js::read(&dir.join(&f)).map(|src| (f, src)))
        .collect()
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
    let mut said = steps::Said::default();
    match engines(root) {
        Ok(engines) => {
            steps::parse(&engines, &mut said);
            steps::stamps(root, &engines, &mut said);
            steps::launches(root, &engines, &mut said);
        }
        Err(e) => said.fail(format!("{DIR}/ :: cannot be read: {e}")),
    }
    for line in &said.out {
        writeln!(out, "{line}")?;
    }
    for line in &said.err {
        writeln!(err, "{line}")?;
    }
    Ok(if said.failed == 0 { PASSED } else { FAILED })
}

#[cfg(test)]
mod tests;
