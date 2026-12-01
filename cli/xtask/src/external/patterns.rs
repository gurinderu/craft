//! The fixed patterns the matcher reads GitHub's text with, written for the `regex` crate with JavaScript's
//! meanings kept: `\w`, `\d` and `\b` are ASCII, `.` stops at any line terminator, and the one lookahead of the
//! reply pattern is a check on what it captured.

use regex::{Regex, RegexBuilder};

/// Any reviewer's severity words: must-fix/should-fix/optional anywhere in the comment.
pub const DEFAULT_SEVERITY: &str = r"(?i)(?-u:\b)(must-fix|should-fix|optional)(?-u:\b)";
/// fluence-review's format adds its own `Critical:`/`Important:`/`Nit:` (and `Pre-existing:`, no tier) opening a
/// line with its `:` delimiter — only there: a human's "Important to note…" or "Pre-existing callers…" is no
/// severity. The first capture group that matched is the word.
pub const FLUENCE_SEVERITY: &str = r"(?im)^[ \t]*(critical|important|nit|pre-existing):|(?-u:\b)(must-fix|should-fix|optional)(?-u:\b)";
/// What JavaScript's `.` matches: anything but a line terminator.
const DOT: &str = r"[^\n\r\x{2028}\x{2029}]";

pub struct Patterns {
    /// CI and service accounts are never "the reviewer" by default.
    pub bot: Regex,
    /// fluence-review's own marks: its hidden snitch, review-request and feedback markers. Not its visible header
    /// or a bold FR- id — anyone quoting them would be promoted to the reviewer.
    fluence: Regex,
    /// The reviewer's own follow-up on a thread: "Fixed at `abc1234`", "Still present at `…`" (the SHA in
    /// backticks, anywhere after the status), or fluence-review's "Fixed in 3800674e796d." — unquoted, right after
    /// "in"/"at", and holding a letter, so "Not reproduced after 10000000 runs" names no commit.
    reply: Regex,
    pub heading: Regex,
    pub bullet: Regex,
    pub location: Regex,
    bare: Regex,
    /// A `path:line(-line)` a finding's body cites.
    pub anchor: Regex,
    pub token: Regex,
    pub default_severity: Regex,
    pub fluence_severity: Regex,
}

impl Patterns {
    pub fn new() -> Result<Self, regex::Error> {
        let space = crate::js::SPACE;
        Ok(Self {
            bot: Regex::new(
                r"(?i)(?-u:\b)(ci|github-actions|dependabot|codecov|sonar)(?-u:\b)|\[bot\]$",
            )?,
            fluence: Regex::new(r"<!-- (?:snitch:|review:request-|review:feedback)")?,
            reply: Regex::new(
                r"(?i)^(Fixed|Still present|Risk accepted|Not reproduced|Superseded)(?-u:\b)(?:[^`]*`([0-9a-f]{7,40})`|[ \t]+(?:in|at)[ \t]+([0-9a-f]{7,40})(?-u:\b))",
            )?,
            heading: Regex::new(&format!(r"^#{{2,4}}{space}+({DOT}*)"))?,
            bullet: Regex::new(&format!(r"^{space}*[-*]{space}+\*\*{DOT}+?\*\*"))?,
            location: Regex::new(r"(?i)`([^`:]+\.[a-z]+):([0-9]+)")?,
            bare: Regex::new(r"(?i)must|should|optional")?,
            anchor: Regex::new(r"`([A-Za-z0-9_./-]+\.[A-Za-z0-9_]+):([0-9]+)(?:-([0-9]+))?`")?,
            token: Regex::new(r"[a-z_][a-z0-9_]{3,}")?,
            default_severity: Regex::new(DEFAULT_SEVERITY)?,
            fluence_severity: Regex::new(FLUENCE_SEVERITY)?,
        })
    }

    /// A comment or review fluence-review posted, by its own marks — whichever account posted it.
    pub fn is_fluence(&self, body: &str) -> bool {
        self.fluence.is_match(body) && !super::parse::is_craft(body)
    }

    /// A reply's status (lower-cased) and the commit it names; `None` when it is no status reply.
    pub fn reply_status(&self, body: &str) -> Option<(String, String)> {
        let c = self.reply.captures(body)?;
        let status = c.get(1)?.as_str().to_lowercase();
        if let Some(sha) = c.get(2) {
            return Some((status, sha.as_str().to_owned()));
        }
        // The unquoted form holds a letter: `(?=\d*[a-f])` before it, in JavaScript's pattern.
        let sha = c.get(3)?.as_str();
        sha.bytes()
            .any(|b| b.is_ascii_alphabetic())
            .then(|| (status, sha.to_owned()))
    }

    /// A review-body heading's severity: the severity words, else a bare must/should/optional.
    pub fn heading_severity(&self, heading: &str, sev_re: &Regex) -> Option<String> {
        severity_in(heading, sev_re).or_else(|| {
            let word = self.bare.find(heading)?.as_str().to_lowercase();
            let tier = match word.as_str() {
                "must" => "must-fix",
                "should" => "should-fix",
                "optional" => "optional",
                _ => return None,
            };
            Some(tier.to_owned())
        })
    }
}

/// The severity word `sev_re` finds in `text`: its first capture group that matched, lower-cased.
pub fn severity_in(text: &str, sev_re: &Regex) -> Option<String> {
    let c = sev_re.captures(text)?;
    c.iter()
        .skip(1)
        .flatten()
        .find(|m| !m.as_str().is_empty())
        .map(|m| m.as_str().to_lowercase())
}

/// A severity word → its tier; a word not here has none.
pub fn tier_of(sev: Option<&str>) -> Option<String> {
    let tier = match sev? {
        "critical" | "must-fix" => "must-fix",
        "important" | "should-fix" => "should-fix",
        "nit" | "optional" => "optional",
        _ => return None,
    };
    Some(tier.to_owned())
}

/// An operator's pattern from the command line (`--id-regex`, `--exclude-regex`, `--sev-regex`), in the `regex`
/// crate's syntax: no lookaround and no backreference.
pub fn operator(source: &str, case_insensitive: bool) -> Result<Regex, String> {
    RegexBuilder::new(source)
        .case_insensitive(case_insensitive)
        .build()
        .map_err(|e| format!("{source}: {e}"))
}
