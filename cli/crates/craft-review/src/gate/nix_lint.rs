//! The Nix gate's linters on the changed `.nix` files: statix (anti-idioms) and deadnix (dead
//! bindings), each diagnostic on a line the change added a seed (`MNT-001`, Low), never a gate
//! failure. Each counts as run only on a well-formed answer (`gate/nix_answer.rs`); one that gave
//! none leaves the track unknown, with a flake as without one (realm @nick/craft, node #743).

use serde_json::Value;

use super::check::{Acc, Cx, Seed};
use super::nix_answer::{broke, deadnix_reports, exit_code, statix_report, unread};
use super::{ToolDiag, ToolScan};

/// The rule a statix or deadnix seed cites in the nix-review catalog.
const RULE_ID: &str = "MNT-001";

/// How statix is run, as provenance names it.
pub(super) const STATIX: &str = "`statix check -o json`";

/// How deadnix is run, as provenance names it.
const DEADNIX: &str = "`deadnix -o json`";

/// Seeds `s` when the change added its line.
fn seed(cx: &Cx<'_>, acc: &mut Acc, s: &Seed<'_>) {
    if cx.lines.touches(s.file, s.line) {
        acc.seed(cx, s);
    }
}

/// A line number as the linters print it, 0 when there is none.
fn line_at(v: Option<&Value>) -> u32 {
    v.and_then(Value::as_u64)
        .and_then(|n| u32::try_from(n).ok())
        .unwrap_or(0)
}

/// The items of the array at `key` of `v`.
fn items<'a>(v: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    v.get(key).and_then(Value::as_array).into_iter().flatten()
}

/// statix on `file`: one JSON report of its lints. False when it gave no well-formed answer, which
/// ends the files' loop: not installed, the budget spent, or broken.
pub(super) fn statix(cx: &Cx<'_>, acc: &mut Acc, file: &str) -> bool {
    let ran = cx
        .runner
        .run(cx.top, "statix", &["check", "-o", "json", "--", file]);
    let code = exit_code(&ran);
    let Some((_, out, err)) = acc.seed_tool(STATIX, "statix", ran) else {
        return false;
    };
    match statix_report(code, &out, &err) {
        Ok(v) => {
            let mut findings = Vec::new();
            if let Some(report) = &v {
                seed_statix(cx, acc, file, report, &mut findings);
                // A file it could not parse is no clean scan.
                if items(report, "report").any(|r| lint_code(r) == 0) {
                    return true;
                }
            }
            acc.tool_scans.push(ToolScan {
                tool: "statix".to_owned(),
                files: vec![file.to_owned()],
                findings,
            });
            true
        }
        Err(why) => {
            broke(acc, STATIX, "statix", &format!("on {file} {why}"));
            false
        }
    }
}

/// The code of a lint in statix's report: 0 for a syntax error, no lint of its own.
fn lint_code(r: &Value) -> u64 {
    r.get("code").and_then(Value::as_u64).unwrap_or(0)
}

/// statix's report `v` on `file` as seeds and raw pre-line-filter diagnostics.
fn seed_statix(cx: &Cx<'_>, acc: &mut Acc, file: &str, v: &Value, findings: &mut Vec<ToolDiag>) {
    for r in items(v, "report") {
        let code = lint_code(r);
        let kind = if r.get("severity").and_then(Value::as_str) == Some("Error") {
            'E'
        } else {
            'W'
        };
        let rule = format!("{kind}{code:02}");
        for d in items(r, "diagnostics") {
            let title = d.get("message").and_then(Value::as_str).unwrap_or("");
            let diag = ToolDiag {
                file: file.to_owned(),
                rule: crate::tool::rule_key_of(&rule),
                title: crate::tool::title_key_of(title),
            };
            if !findings.contains(&diag) {
                findings.push(diag);
            }
            let s = Seed {
                tool: "statix",
                rule: &rule,
                severity: "Low",
                title,
                file,
                line: line_at(d.pointer("/at/from/line")),
                rule_id: RULE_ID,
            };
            seed(cx, acc, &s);
        }
    }
}

/// deadnix on `files`: one JSON line per file with dead bindings. Its diagnostics name no rule:
/// the message, which names the binding, tells two of them apart. False when it gave no
/// well-formed answer, or could not parse or read a file (what it said of the others still seeds).
pub(super) fn deadnix(cx: &Cx<'_>, acc: &mut Acc, files: &[&str]) -> bool {
    // `--`: a changed file named like an option (deadnix's `-e` edits files) stays a file.
    let mut args = vec!["-o", "json", "--"];
    args.extend(files);
    let ran = cx.runner.run(cx.top, "deadnix", &args);
    let code = exit_code(&ran);
    let Some((_, out, err)) = acc.seed_tool(DEADNIX, "deadnix", ran) else {
        return false;
    };
    let reports = match deadnix_reports(code, &out, &err) {
        Ok(r) => r,
        Err(why) => {
            broke(acc, DEADNIX, "deadnix", &why);
            return false;
        }
    };
    let unread: Vec<String> = reports.iter().filter_map(unread).collect();
    let mut findings = Vec::new();
    let mut placed = true;
    for report in &reports {
        placed &= seed_deadnix(cx, acc, report, &mut findings);
    }
    if unread.is_empty() {
        acc.parts.push(format!("{DEADNIX}: local"));
        // A report on none of the files it was given leaves unsaid which of them it is about.
        if !placed {
            return true;
        }
        acc.tool_scans.push(ToolScan {
            tool: "deadnix".to_owned(),
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            findings,
        });
        return true;
    }
    broke(
        acc,
        DEADNIX,
        "deadnix",
        &format!("could not parse or read {}", unread.join("; ")),
    );
    false
}

/// deadnix's report `v` on one changed file as seeds and raw pre-line-filter diagnostics;
/// false when it names no changed file.
fn seed_deadnix(cx: &Cx<'_>, acc: &mut Acc, v: &Value, findings: &mut Vec<ToolDiag>) -> bool {
    let Some(file) = v
        .get("file")
        .and_then(Value::as_str)
        .and_then(|f| cx.exact_changed(f))
    else {
        return false;
    };
    for r in items(v, "results") {
        let title = r.get("message").and_then(Value::as_str).unwrap_or("");
        let diag = ToolDiag {
            file: file.to_owned(),
            rule: String::new(),
            title: crate::tool::title_key_of(title),
        };
        if !findings.contains(&diag) {
            findings.push(diag);
        }
        let s = Seed {
            tool: "deadnix",
            rule: "",
            severity: "Low",
            title,
            file,
            line: line_at(r.get("line")),
            rule_id: RULE_ID,
        };
        seed(cx, acc, &s);
    }
    true
}
