//! `cargo xtask check-evals`: the shape of the skill-triggering eval corpus (evals/evals.json). The corpus itself is
//! run against a live model through the skill-creator skill (evals/README.md), which cannot live in CI; what CI can
//! hold is that the JSON stays well-formed and every skill it names is real — a renamed or deleted skill leaving a
//! dangling `skills: [...]` entry, an empty query or a malformed case is caught here without a model.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use serde_json::Value;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};
use crate::js;

pub const NAME: &str = "check-evals";

/// One case against the rubric's shape, `{ skills: ["<id>", …], query: "<prompt>", expected_behavior: ["…", …] }`;
/// `known` is the real skill ids, `idx` the case's place, which prefixes each problem.
pub fn lint_case(case: &Value, known: &BTreeSet<String>, idx: usize) -> Vec<String> {
    let at = format!("case[{idx}]");
    let Some(case) = case.as_object() else {
        return vec![format!("{at} is not an object")];
    };
    let mut errs = skills_problems(case.get("skills"), known, &at);
    let query = case.get("query").and_then(Value::as_str);
    if query.is_none_or(|q| js::trim(q).is_empty()) {
        errs.push(format!("{at} query must be a non-empty string"));
    }
    errs.extend(expected_problems(case.get("expected_behavior"), &at));
    errs
}

fn skills_problems(skills: Option<&Value>, known: &BTreeSet<String>, at: &str) -> Vec<String> {
    let Some(skills) = skills.and_then(Value::as_array).filter(|s| !s.is_empty()) else {
        return vec![format!("{at} skills must be a non-empty array")];
    };
    skills
        .iter()
        .filter_map(|s| match s.as_str().filter(|s| !js::trim(s).is_empty()) {
            None => Some(format!("{at} skills has a non-string/empty entry")),
            Some(s) if !known.contains(s) => Some(format!("{at} references unknown skill \"{s}\"")),
            Some(_) => None,
        })
        .collect()
}

fn expected_problems(expected: Option<&Value>, at: &str) -> Vec<String> {
    let Some(expected) = expected.and_then(Value::as_array).filter(|e| !e.is_empty()) else {
        return vec![format!("{at} expected_behavior must be a non-empty array")];
    };
    let blank = |a: &Value| a.as_str().is_none_or(|a| js::trim(a).is_empty());
    if expected.iter().any(blank) {
        return vec![format!(
            "{at} expected_behavior has a non-string/empty assertion"
        )];
    }
    Vec::new()
}

/// The whole corpus, `parsed` its JSON: each case's problems, and each query that repeats an earlier one — a
/// copy-paste slip that silently weakens coverage — compared trimmed.
pub fn lint_corpus(parsed: &Value, known: &BTreeSet<String>) -> Vec<String> {
    let Some(cases) = parsed.as_array() else {
        return vec!["corpus root must be a JSON array".to_owned()];
    };
    if cases.is_empty() {
        return vec!["corpus is empty".to_owned()];
    }
    let mut errs = Vec::new();
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, case) in cases.iter().enumerate() {
        errs.extend(lint_case(case, known, i));
        let query = case.get("query").and_then(Value::as_str).map(js::trim);
        if let Some(q) = query.filter(|q| !q.is_empty()) {
            match seen.get(q) {
                Some(first) => errs.push(format!("case[{i}] duplicate query (also case[{first}])")),
                None => {
                    seen.insert(q, i);
                }
            }
        }
    }
    errs
}

/// The real skill ids: every entry of `skills_dir` holding a SKILL.md.
pub fn known_skills(skills_dir: &Path) -> io::Result<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for entry in fs::read_dir(skills_dir)? {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if skills_dir.join(&name).join("SKILL.md").exists() {
            out.insert(name);
        }
    }
    Ok(out)
}

const FILE: &str = "evals/evals.json";

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let parsed = js::read(&root.join(FILE))
        .map_err(|e| e.to_string())
        .and_then(|text| serde_json::from_str::<Value>(&text).map_err(|e| e.to_string()));
    let parsed = match parsed {
        Ok(parsed) => parsed,
        Err(e) => {
            writeln!(err, "FAIL  {FILE} :: {e}")?;
            return Ok(FAILED);
        }
    };
    let known = match known_skills(&root.join("skills")) {
        Ok(known) => known,
        Err(e) => {
            writeln!(err, "FAIL  skills/ :: cannot be read: {e}")?;
            return Ok(FAILED);
        }
    };
    let problems = lint_corpus(&parsed, &known);
    for p in &problems {
        writeln!(err, "FAIL  {FILE} :: {p}")?;
    }
    let n = parsed.as_array().map_or(0, Vec::len);
    writeln!(
        out,
        "checked {n} eval case(s) against {} skills",
        known.len()
    )?;
    if problems.is_empty() {
        writeln!(out, "\nall clean")?;
        return Ok(PASSED);
    }
    writeln!(out, "\n{} problem(s)", problems.len())?;
    Ok(FAILED)
}

#[cfg(test)]
mod tests;
