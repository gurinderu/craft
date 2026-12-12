//! One finding as an entry of the report or of `unverified.md`.

use craft_review::plain::{plain, visible};
use craft_review::settle::Tier;
use serde_json::Value;

pub(super) fn field<'a>(f: &'a Value, k: &str) -> &'a str {
    f.get(k).and_then(Value::as_str).unwrap_or("")
}

/// One finding as a report entry.
#[must_use]
pub fn entry(f: &Value) -> String {
    noted(f, "")
}

/// One finding as a report entry, `note` beside its severity; what its lens wrote one plain line
/// each ([`plain`]), so no escape reaches the terminal that shows the report, and its file as the
/// repository spells it, every control shown ([`visible`], realm @nick/craft, node #884).
fn noted(f: &Value, note: &str) -> String {
    let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
    let mut e = format!(
        "- **{}**{note} `{}:{line}` — {} ({})\n  - Why: {}\n",
        plain(field(f, "severity")),
        visible(field(f, "file")),
        plain(field(f, "title")),
        plain(field(f, "source")),
        plain(field(f, "why")),
    );
    let fix = field(f, "fix");
    if !fix.is_empty() {
        e.push_str(&format!("  - Fix: {}\n", plain(fix)));
    }
    let outside = field(f, crate::scope::OUTSIDE);
    if !outside.is_empty() {
        e.push_str(&format!(
            "  - Outside the requested scope: {}\n",
            plain(outside)
        ));
    }
    e
}

/// One finding as a report entry, saying the severity its lens rated it when its harm capped it
/// below that unverified: a Low listed among the unjudged at Medium and above.
pub(super) fn capped(f: &Value) -> String {
    let lens = field(f, "lensSeverity");
    if Tier::of(f) != Tier::Unverified || lens.is_empty() || lens == field(f, "severity") {
        return entry(f);
    }
    noted(f, &format!(" (lens: {}, capped by harm)", plain(lens)))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{capped, entry};

    /// What a lens wrote of a finding — severity, title, source, why, fix — reaches the report and
    /// `unverified.md` as one plain line each (realm @nick/craft, node #858); its file with every
    /// control spelled, so the path stays told apart and still steers no terminal (node #884).
    #[test]
    fn a_finding_is_an_entry_plain() {
        let esc = |t: &str| format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}");
        let f = json!({"severity": esc("Low"), "file": esc("a.rs"), "line": 2, "title": esc("a bug"),
            "source": esc("intent"), "why": esc("it\nbreaks"), "fix": esc("mend\nit"),
            "tier": "unverified", "lensSeverity": esc("High")});
        let file = r"\u001b]52;c;cHduZWQ=\u0007a.rs\u001b[2J\u001b]0;x\u0007";
        let want = format!("`{file}:2` — a bug (intent)\n  - Why: it breaks\n  - Fix: mend it\n");
        let e = entry(&f);
        assert_eq!(e, format!("- **Low** {want}"));
        assert_eq!(
            capped(&f),
            format!("- **Low** (lens: High, capped by harm) {want}")
        );
    }
}
