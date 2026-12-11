//! The forms a body names an engine's arguments in, read from one paragraph (the module's doc).

use super::text::top_level;
use super::{Args, Named};

impl Args {
    /// Each `craft:<id>` span, with its engine — `None` for an id that is none or a span that names no launch —, and
    /// the `key=` words of a launch's own span pushed to `out`.
    pub(super) fn mentions(
        &self,
        para: &str,
        start: usize,
        out: &mut Vec<Named>,
    ) -> Vec<(usize, Option<String>)> {
        let mut mentions = Vec::new();
        for m in self.engine.captures_iter(para) {
            let (Some(whole), Some(id)) = (m.get(0), m.get(1)) else {
                continue;
            };
            let tail = m.get(2).filter(|t| !t.as_str().trim().is_empty());
            let at = start + whole.start();
            // Any other `craft:<id>` names no launch, and ends the attribution of the one before it.
            if tail.is_none() && m.get(3).is_none() {
                mentions.push((at, None));
                continue;
            }
            let engine =
                craft_step::claude::args::taken(id.as_str()).map(|_| id.as_str().to_owned());
            if let (Some(engine), Some(tail)) = (&engine, tail) {
                out.extend(self.word.captures_iter(tail.as_str()).filter_map(|w| {
                    let key = w.get(1)?.as_str().to_owned();
                    Some(Named {
                        at,
                        engine: engine.clone(),
                        key,
                    })
                }));
            }
            mentions.push((at, engine));
        }
        mentions
    }

    /// Every object key, `key=` span and name listed after "add" or "pass" in `para`, at its place in the body.
    pub(super) fn sites(&self, para: &str, start: usize) -> Vec<(usize, String)> {
        let mut sites = Vec::new();
        for m in self.object.captures_iter(para) {
            let (Some(whole), Some(inner)) = (m.get(0), m.get(1)) else {
                continue;
            };
            let keys = self.object_keys(inner.as_str()).unwrap_or_default();
            sites.extend(keys.into_iter().map(|k| (start + whole.start(), k)));
        }
        for m in self.assign.captures_iter(para) {
            if let (Some(whole), Some(key)) = (m.get(0), m.get(1)) {
                sites.push((start + whole.start(), key.as_str().to_owned()));
            }
        }
        for list in self.listed.captures_iter(para).filter_map(|m| m.get(1)) {
            let names = self
                .span
                .captures_iter(list.as_str())
                .filter_map(|s| s.get(1));
            let names = names.filter(|n| bare(n.as_str()));
            sites.extend(names.map(|n| (start + list.start() + n.start(), n.as_str().to_owned())));
        }
        sites
    }

    /// The top-level keys of an object's inside, `None` when it holds no `key:` or a part no key opens.
    fn object_keys(&self, inner: &str) -> Option<Vec<String>> {
        let mut keys = Vec::new();
        let mut keyed = false;
        for part in top_level(inner) {
            let part = part.trim();
            if part.is_empty() || part == "…" || part == "..." {
                continue;
            }
            let m = self.key.captures(part)?;
            let key = m.get(1)?.as_str();
            let colon = m.get(2).is_some();
            if !colon && key.len() != part.len() {
                return None;
            }
            keyed |= colon;
            keys.push(key.to_owned());
        }
        keyed.then_some(keys)
    }

    /// The code spans of a table's first column, after its header and separator rows.
    pub(super) fn table(&self, para: &str, start: usize, engine: &str) -> Vec<Named> {
        let mut out = Vec::new();
        let mut offset = 0;
        for (i, row) in para.split('\n').enumerate() {
            let at = start + offset;
            offset += row.len() + 1;
            if i < 2 {
                continue;
            }
            let first = row
                .trim_start()
                .trim_start_matches('|')
                .split('|')
                .next()
                .unwrap_or("");
            out.extend(self.span.captures_iter(first).filter_map(|m| {
                let key = m.get(1)?.as_str().to_owned();
                Some(Named {
                    at,
                    engine: engine.to_owned(),
                    key,
                })
            }));
        }
        out
    }
}

/// Whether `s` is a bare name: a letter or `_`, then letters and digits.
fn bare(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric())
}
