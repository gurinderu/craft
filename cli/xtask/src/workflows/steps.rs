//! The three checks of the shipped scripts, each saying its lines and counting its failures.

use std::path::Path;

use super::{DIR, NAME, launch, syntax, version};
use crate::js;

const MANIFEST: &str = "integrations/claude-code/.claude-plugin/plugin.json";

/// What the run said, each line to its stream, and how many checks failed.
#[derive(Default)]
pub struct Said {
    pub out: Vec<String>,
    pub err: Vec<String>,
    pub failed: usize,
}

impl Said {
    pub fn fail(&mut self, line: impl std::fmt::Display) {
        self.err.push(format!("FAIL  {line}"));
        self.failed += 1;
    }
}

pub fn parse(engines: &[(String, String)], said: &mut Said) {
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

pub fn stamps(root: &Path, engines: &[(String, String)], said: &mut Said) {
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

pub fn launches(root: &Path, engines: &[(String, String)], said: &mut Said) {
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
