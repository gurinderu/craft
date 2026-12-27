//! The arguments a body launches an engine with (realm @nick/craft, #945): a launch a skill tells the model to make
//! must name only arguments the binary's reading of that engine takes, or the run is refused before it starts. The
//! keys are the binary's own lists (`craft_step::claude::args::taken`).
//!
//! An engine is named for a launch as `` `craft:<id>` workflow ``, or as one code span with its arguments,
//! `` `craft:review run=<dir>` ``, under any of the plugins' prefixes (`crate::plugins`); one of another id than
//! `review`, `triage-findings` or `audit` names none. Each form below is read in a paragraph (lines up to a blank
//! one) and held to the nearest `craft:<id>` span before it there — one that names no launch (`` the `craft:audit`
//! skill ``) holds it to none:
//! - a code span holding an object, `` `{ base: <ref>, fresh: true }` ``, its top-level keys (a shorthand `{ pr }`
//!   too) — a span with no `key:` is no object (`{0}`, `{:?}`);
//! - a code span opening with `key=`, `` `path=` `` — never `key: ` alone, which names a record's field as often;
//! - bare names listed after "add" or "pass", `` Add `repo` and `run` `` (spans joined by commas, "and" or "or", or both), each
//!   span a bare name — elsewhere a bare span names a value or a word as often as an argument;
//! - the `key=` words of the name's own span;
//! - a table whose header is `| Argument | What it does |`, each code span of its first column, held to the last
//!   engine named for a launch in the paragraph before the table.

use regex::Regex;

use crate::plugins;
use text::paragraphs;

mod forms;
pub(super) mod text;

const TABLE_HEADER: &str = "| Argument | What it does |";

pub struct Args {
    engine: Regex,
    object: Regex,
    assign: Regex,
    listed: Regex,
    word: Regex,
    key: Regex,
    span: Regex,
}

/// A key a body names for one engine, where.
#[derive(Debug, PartialEq, Eq)]
struct Named {
    at: usize,
    /// As written, its prefix included.
    engine: String,
    key: String,
}

/// The arguments the binary takes for the engine `name`, written with its prefix; `None` when it is none.
fn taken(name: &str) -> Option<Vec<&'static str>> {
    craft_step::claude::args::taken(plugins::unprefixed(name))
}

/// What one body's launches name: how many arguments were read, and the problems among them.
pub struct Read {
    pub named: usize,
    pub problems: Vec<String>,
}

impl Args {
    pub fn new() -> Result<Self, regex::Error> {
        Ok(Self {
            engine: Regex::new(&format!(
                r"`((?:{}):[a-z][a-z0-9-]*)((?:[ \t][^`\n]*)?)`([ \t\n]+workflow(?-u:\b))?",
                plugins::alternatives()
            ))?,
            object: Regex::new(r"`\{([^`]*)\}`")?,
            assign: Regex::new(r"`(_?[A-Za-z][A-Za-z0-9]*)=[^`]*`")?,
            listed: Regex::new(
                r"(?i:(?-u:\b)(?:add|pass)[ \t\n]+)((?:`[^`\n]+`(?:[ \t\n]*,[ \t\n]*(?:(?:and|or)[ \t\n]+)?|[ \t\n]+(?:and|or)[ \t\n]+)?)+)",
            )?,
            word: Regex::new(r"(?:^|[ \t])(_?[A-Za-z][A-Za-z0-9]*)=")?,
            key: Regex::new(r"\A(_?[A-Za-z][A-Za-z0-9_]*)[ \t\n]*(:)?")?,
            span: Regex::new(r"`([^`\n]+)`")?,
        })
    }

    /// The arguments `text` names for an engine: how many, and as `line N: …` each that the engine does not take.
    pub fn read(&self, text: &str) -> Read {
        let named = self.named(text);
        let count = named.len();
        let problems = named
            .into_iter()
            .filter_map(|n| {
                let taken = taken(&n.engine)?;
                (!taken.contains(&n.key.as_str())).then(|| {
                    let line = text.get(..n.at).unwrap_or_default().matches('\n').count() + 1;
                    format!(
                        "line {line}: `{}` is not an argument the `{}` workflow takes — the binary refuses the launch (it takes {})",
                        n.key,
                        n.engine,
                        taken.join(", ")
                    )
                })
            })
            .collect();
        Read {
            named: count,
            problems,
        }
    }

    fn named(&self, text: &str) -> Vec<Named> {
        let mut out = Vec::new();
        let mut before: Option<String> = None;
        for (start, para) in paragraphs(text) {
            if para.trim_start().starts_with(TABLE_HEADER)
                && let Some(engine) = &before
            {
                out.extend(self.table(para, start, engine));
            }
            let mentions = self.mentions(para, start, &mut out);
            let mut sites = self.sites(para, start);
            sites.sort_by_key(|(at, _)| *at);
            for (at, key) in sites {
                let engine = mentions.iter().rev().find(|(m, _)| *m < at);
                if let Some((_, Some(engine))) = engine {
                    out.push(Named {
                        at,
                        engine: engine.clone(),
                        key,
                    });
                }
            }
            before = mentions.iter().rev().find_map(|(_, e)| e.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests;
