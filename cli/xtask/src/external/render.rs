//! A matched PR as the lines the command prints, and the whole result as the JSON `--json` writes.

use craft_store::js::{Js, Obj};

use super::matching::short;
use super::pr::{Matched, PrMatch, sev_label};
use super::text::{dash, dash_num, slice16, slice16_js, to_fixed3};

/// One finding: its bucket, or its candidates.
fn finding(r: &Matched, out: &mut Vec<String>) {
    let f = &r.finding;
    let sev = if f.sev.is_none() {
        "-".to_owned()
    } else {
        sev_label(f)
    };
    let at = format!(
        "{} [{sev}] {}:{}",
        f.id,
        dash(f.path.as_deref()),
        dash_num(f.line)
    );
    if let Some(bucket) = r.bucket() {
        let note = r
            .note
            .as_ref()
            .filter(|n| n.truthy())
            .map(|n| format!(" ({})", n.to_js_text().to_utf8_lossy()));
        out.push(format!("{at} -> {bucket}{}", note.unwrap_or_default()));
        return;
    }
    out.push(format!("{at} — {} candidate(s)", r.n_cands));
    for c in &r.cands {
        out.push(format!(
            "  {} {} {} {} {}:{} {}/{}{} {}",
            to_fixed3(c.score),
            c.rec,
            dash(c.head.as_deref()),
            c.fp,
            c.file,
            dash_num(c.line),
            dash(Some(&c.sev)),
            dash(Some(&c.tier)),
            if c.before { "" } else { " (after)" },
            slice16(&c.title, 100)
        ));
    }
}

/// Which reviewer and format were chosen and what they yielded, so a zero is never silent; `None` when the reviewer
/// was named (`how` `None`) and findings were found.
fn choice_line(p: &PrMatch, how: Option<&str>) -> Option<String> {
    let n = p.results.len();
    if how.is_none() && n > 0 && p.pre_existing == 0 {
        return None;
    }
    let who = if p.reviewers.is_empty() {
        "none found".to_owned()
    } else {
        p.reviewers.join(",")
    };
    let sev = p.results.iter().filter(|r| r.finding.sev.is_some()).count();
    let aside = if p.pre_existing > 0 {
        format!(", {} pre-existing set aside", p.pre_existing)
    } else {
        String::new()
    };
    Some(format!(
        "{}reviewer: {who} ({}), format {}: {n} finding(s) parsed, {sev} with a severity{aside}",
        if n > 0 { "" } else { "WARNING: " },
        how.unwrap_or("--reviewer"),
        if p.marked {
            "fluence-review"
        } else {
            "generic"
        },
    ))
}

/// One PR's lines.
pub fn pr_lines(n: u64, p: &PrMatch, how: Option<&str>, out: &mut Vec<String>) {
    out.push(format!(
        "\n## PR {n} {} reviewers={} findings={} excluded={} skippedNoId={} runs={}",
        p.head,
        p.reviewers.join(","),
        p.results.len(),
        p.excluded,
        p.unanchored,
        p.runs.len()
    ));
    out.extend(choice_line(p, how));
    out.push(format!(
        "delta runs: {} (not counted as coverage)",
        p.delta_runs
    ));
    for r in &p.results {
        finding(r, out);
    }
    let Some(only) = &p.craft_only else { return };
    out.push(format!(
        "craft confirmed Medium+ the reviewer never raised: {}",
        only.len()
    ));
    for c in only {
        out.push(format!(
            "  {} [{}] {}:{} {} (first {})",
            c.fp,
            c.sev,
            c.file,
            dash_num(c.line),
            slice16(&c.title, 100),
            c.first_run
        ));
    }
}

fn text(v: Option<&str>) -> Js {
    v.map_or(Js::Null, Js::str)
}

fn num(v: Option<f64>) -> Js {
    v.map_or(Js::Null, Js::Num)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "counts and places within one PR"
)]
fn count(n: usize) -> Js {
    Js::Num(n as f64)
}

fn strings(v: &[String]) -> Js {
    Js::Arr(v.iter().map(Js::str).collect())
}

fn obj(fields: Vec<(&str, Js)>) -> Js {
    let mut o = Obj::new();
    for (k, v) in fields {
        o.set(k, v);
    }
    Js::Obj(o)
}

mod json;

pub use json::result;
