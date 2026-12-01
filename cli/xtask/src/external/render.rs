//! A matched PR as the lines the command prints, and the whole result as the JSON `--json` writes. A line holds no
//! line break of its own: the command escapes what each line carries for the terminal
//! ([`shown`](super::text::shown)), the JSON keeps it as it was.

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

/// One PR's lines.
pub fn pr_lines(n: u64, p: &PrMatch, how: Option<&str>, out: &mut Vec<String>) {
    out.push(String::new());
    out.push(format!(
        "## PR {n} {} reviewers={} findings={} excluded={} skippedNoId={} runs={}",
        p.head,
        p.reviewers.join(","),
        p.results.len(),
        p.excluded,
        p.unanchored,
        p.runs.len()
    ));
    out.extend(choice_line(p, how));
    if !p.by_branch {
        out.push(format!(
            "head branch {} is {}'s, not {}'s: runs matched by commit only",
            p.head,
            p.head_repo.as_deref().unwrap_or("an unnamed repository"),
            p.repo
        ));
    }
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

mod choice;
mod json;

use choice::choice_line;

pub use json::result;
