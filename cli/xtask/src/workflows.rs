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
mod syntax;
mod version;

pub const NAME: &str = "check-workflows";

const DIR: &str = "integrations/claude-code/workflows";
const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";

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

/// What the run said, each line to its stream, and how many checks failed.
#[derive(Default)]
struct Said {
    out: Vec<String>,
    err: Vec<String>,
    failed: usize,
}

impl Said {
    fn fail(&mut self, line: impl std::fmt::Display) {
        self.err.push(format!("FAIL  {line}"));
        self.failed += 1;
    }
}

fn parse(engines: &[(String, String)], said: &mut Said) {
    let sources: Vec<String> = engines.iter().map(|(_, s)| s.clone()).collect();
    let compiled = syntax::check(&sources).unwrap_or_else(|why| {
        said.fail(format!(
            "{DIR}/ :: the scripts could not be compiled: {why}"
        ));
        Vec::new()
    });
    let mut ok = 0;
    for ((f, _), result) in engines.iter().zip(&compiled) {
        match result {
            None => {
                ok += 1;
                said.out.push(format!("ok    {f}"));
            }
            Some(why) => said.fail(format!("{f} :: {why}")),
        }
    }
    said.out
        .push(format!("\n{ok}/{} workflow scripts parse", engines.len()));
    if engines.is_empty() {
        said.fail(format!("{DIR}/ :: no .js scripts found — nothing was checked (this is a misconfiguration, not a pass)"));
    }
}

fn stamps(root: &Path, engines: &[(String, String)], said: &mut Said) {
    let manifest = js::read(&root.join(MANIFEST))
        .map_err(|e| e.to_string())
        .and_then(|m| serde_json::from_str::<serde_json::Value>(&m).map_err(|e| e.to_string()));
    let version =
        match manifest.map(|m| m.get("version").and_then(|v| v.as_str()).map(str::to_owned)) {
            Ok(Some(version)) => version,
            Ok(None) => {
                return said.fail(format!(
                    "{MANIFEST} :: has no version — the CRAFT_VERSION stamps cannot be checked"
                ));
            }
            Err(e) => return said.fail(format!("{MANIFEST} :: {e}")),
        };
    match version::check(engines, &version) {
        Ok(stamps) => {
            said.out
                .extend(stamps.oks.into_iter().map(|l| format!("ok    {l}")));
            for l in stamps.failures {
                said.fail(l);
            }
        }
        Err(e) => said.fail(format!("{NAME}: {e}")),
    }
}

fn launches(root: &Path, engines: &[(String, String)], said: &mut Said) {
    let known = match launch::known(root) {
        Ok(known) => known,
        Err(e) => {
            return said.fail(format!(
                "{DIR}/ :: cannot be read for the launch names: {e}"
            ));
        }
    };
    let (seen, problems) = launch::problems(engines, &known);
    if problems.is_empty() {
        said.out.push(format!(
            "ok    {seen} launch site(s) name the harness's prefixed id"
        ));
    }
    for p in problems {
        said.fail(p);
    }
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
    let mut said = Said::default();
    match engines(root) {
        Ok(engines) => {
            parse(&engines, &mut said);
            stamps(root, &engines, &mut said);
            launches(root, &engines, &mut said);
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
