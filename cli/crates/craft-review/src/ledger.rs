//! A run's ledger: one row per finding the next round of the same branch has to know about, in
//! the shape `toLedgerEntry` in `integrations/shared/review-ledger-entry.mjs` writes it (the fingerprint aside,
//! which the record's writer computes), and the identities a re-review matches findings by.

use craft_store::js::JsStr;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::memory::Pull;
use crate::report::Tier;
use crate::tool;

/// One ledger row. `disposition` is `open` (the next round adjudicates it), `closed` (a tombstone:
/// a resolved finding kept so its return reads as a regression), or the author's own word
/// (`rejected`, `justified`, `deferred`), which the next round carries as it stands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LedgerRow {
    pub file: String,
    pub line: i64,
    pub symbol: String,
    pub severity: String,
    pub tier: String,
    pub disposition: String,
    pub source: String,
    pub rule_id: String,
    pub title: String,
    pub why: String,
    /// A gate tool's own rule, kept so the next round still tells two of the tool's findings apart
    /// (`ledgerToolRule`; realm @nick/craft, node #238); absent when the finding names none, and in
    /// a record written before it.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tool_rule: String,
    /// Every lens and tool that reported the finding, kept when it carries them (`ledgerSources`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<Value>>,
    /// The question that set a `deferred` row's finding aside (`ledgerDeferral`; realm @nick/craft,
    /// node #204): the next round reads the deferral here, never from the mark in `why`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deferral: Option<Deferral>,
    /// The project rule that covered a `covered` row's finding, by its id, and the digest of what
    /// was judged — the finding's text and the rule's — so the next round may reuse that verdict
    /// while neither changed (realm @nick/craft, node #847); absent on any other row, and in a
    /// record written before them, whose cover is judged again.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub covered_by: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub rule_basis: String,
    /// Why no verifier judged a row the memory set aside before verification (node #847); its
    /// `tier` is then `skipped`, never `confirmed` nor `unverified`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub verify_skipped: String,
    /// The exact text the memory appended to `why` setting the row's finding aside before
    /// verification, so a later round reopening it takes that text out and nothing else (node
    /// #847); absent on any other row.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub set_aside_note: String,
    /// How many rounds this open finding has stayed open (`1` when first filed, incremented when
    /// carried still-open/regressed across finished rounds); `0` in rows written before it.
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub rounds_open: u32,
    /// Every other field of the finding the row was filed from — its harm, its test gap, any mark
    /// a later version adds — so a round reopening it reads the finding it was, the guards that
    /// hold its severity among them; none of the round's own marks ([`ROUND_MARKS`]). Absent in a
    /// row written before it, which reopens with the fields above alone; a reader that knows only
    /// those passes over them (realm @nick/craft, node #1038).
    #[serde(flatten, serialize_with = "own_free")]
    pub kept: Map<String, Value>,
}

/// Whether `n` is zero, for omitting default `rounds_open` in serialized rows.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's skip_serializing_if passes a reference"
)]
const fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

/// The keys a row files under fields of its own, which its kept fields never repeat.
const OWN_KEYS: [&str; 18] = [
    "file",
    "line",
    "symbol",
    "severity",
    "tier",
    "disposition",
    "source",
    "ruleId",
    "title",
    "why",
    "toolRule",
    "sources",
    "deferral",
    "coveredBy",
    "ruleBasis",
    "verifySkipped",
    "setAsideNote",
    "roundsOpen",
];

/// The marks a finding carries for the run that raised it, which its row does not keep: where in
/// that run it came from (`dedup::stamped`, `dedup::with_rounds`) and the line it corrected
/// (`lineFrom`, `anchor::reanchor_with`), what that run's verifiers said of it, how its memory set
/// it aside (the row's disposition says that to the next round) or what its lens said of a
/// record's ground then (`againstRecord`: how such a mark should outlive its round is a question
/// of its own, realm @nick/craft, node #1040), its place among that run's priors, the judge's mark
/// on it and a duplicate it dropped — and its `lens`, read by the matchers, so a row matches by
/// its own fields alone. A round reopening it judges each of these afresh. Its `profile` is kept,
/// so it is verified under its own (`state::own_profile_or_first`).
const ROUND_MARKS: [&str; 19] = [
    "foundBy",
    "lensRound",
    "foundInRound",
    "foundInRounds",
    "lineFrom",
    "verifierReason",
    "votesDiscarded",
    "harmVerified",
    "priorTier",
    "priorDecision",
    "priorKind",
    "priorMatch",
    "ruleTitle",
    "lensAside",
    "againstRecord",
    "priorIndex",
    "memoryContradicts",
    "ledgerDupOfUnverifiedPrior",
    "lens",
];

/// `kept` as a row files it, without a key the row writes under a field of its own: one written
/// twice would make a reader refuse the whole round record.
fn own_free<S: serde::Serializer>(kept: &Map<String, Value>, s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(kept.iter().filter(|(k, _)| !OWN_KEYS.contains(&k.as_str())))
}

/// Whether `key` of a finding rides its row as a kept field: neither the row's own nor the run's.
fn kept_key(key: &str) -> bool {
    !OWN_KEYS.contains(&key) && !ROUND_MARKS.contains(&key)
}

/// A question's deferral as a ledger row carries it (`Deferral` in `integrations/shared/ledger-deferral.mjs`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Deferral {
    pub id: String,
    pub reason: String,
    pub who: String,
    pub when: String,
    pub link: String,
    pub commit: String,
    /// The pull requests the question's links name, whose merge anchors it where it names no
    /// commit, as it anchors the question (realm @nick/craft, nodes #680, #682); absent when it
    /// links none, and in a row written before it, whose `link` alone is read for one. A malformed
    /// entry is dropped, the deferral kept (`deferralOn`).
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "lenient_pulls"
    )]
    pub pulls: Vec<Pull>,
    /// The question's own scope, which the next round checks unchanged, as the memory checks the
    /// question — wider than the row's file when the question names a folder (realm @nick/craft,
    /// node #680); absent in a row written before it, which is checked by its file. Anything but a
    /// string reads as absent.
    #[serde(
        skip_serializing_if = "String::is_empty",
        deserialize_with = "lenient_text"
    )]
    pub scope: String,
}

/// The pull requests a row's deferral names, each a repository and a positive number below 2^53;
/// the others dropped (`pullsOn`).
fn lenient_pulls<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Vec<Pull>, D::Error> {
    const SAFE: u64 = (1 << 53) - 1;
    let v = Value::deserialize(de)?;
    let pull = |p: &Value| {
        let repo = p.get("repo")?.as_str()?;
        let number = p
            .get("number")?
            .as_u64()
            .filter(|n| (1..=SAFE).contains(n))?;
        Some(Pull {
            repo: repo.to_owned(),
            number,
        })
    };
    Ok(v.as_array()
        .map_or_default(|ps| ps.iter().filter_map(pull).collect()))
}

/// A string field, '' when it is anything else.
fn lenient_text<'de, D: serde::Deserializer<'de>>(de: D) -> Result<String, D::Error> {
    Ok(Value::deserialize(de)?
        .as_str()
        .unwrap_or_default()
        .to_owned())
}

impl Deferral {
    /// The deferral a finding carries, `None` when it names no question (`deferralOn`).
    #[must_use]
    pub fn on(v: Option<&Value>) -> Option<Self> {
        let d: Self = serde_json::from_value(v?.clone()).ok()?;
        (!d.id.is_empty()).then_some(d)
    }
}

impl LedgerRow {
    /// A settled finding as an open row of its tier.
    #[must_use]
    pub fn open(f: &Value) -> Self {
        let text = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
        Self {
            file: text("file"),
            line: f.get("line").and_then(Value::as_i64).unwrap_or(0),
            symbol: text("symbol"),
            severity: text("severity"),
            tier: Tier::of(f).name().to_owned(),
            disposition: "open".into(),
            source: text("source"),
            rule_id: text("ruleId"),
            title: text("title"),
            why: text("why"),
            tool_rule: text("toolRule"),
            sources: f.get("sources").and_then(Value::as_array).cloned(),
            deferral: Deferral::on(f.get("deferral")),
            covered_by: text("coveredBy"),
            rule_basis: text("ruleBasis"),
            verify_skipped: text("verifySkipped"),
            set_aside_note: text("setAsideNote"),
            rounds_open: 1,
            kept: f
                .as_object()
                .into_iter()
                .flatten()
                .filter(|(k, _)| kept_key(k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        }
    }

    /// Whether its author set it aside: rejected, justified or deferred it. A project rule's
    /// `covered` is no word of theirs: each round applies the rules afresh.
    #[must_use]
    pub fn author_set_aside(&self) -> bool {
        matches!(
            self.disposition.as_str(),
            "rejected" | "justified" | "deferred"
        )
    }

    /// The row as a finding a report or a matcher reads.
    #[must_use]
    pub fn finding(&self) -> Value {
        let mut f = serde_json::json!({
            "file": self.file, "line": self.line, "symbol": self.symbol, "severity": self.severity,
            "tier": self.tier, "source": self.source, "ruleId": self.rule_id, "title": self.title,
            "why": self.why,
        });
        if let Some(obj) = f.as_object_mut() {
            if !self.tool_rule.is_empty() {
                obj.insert("toolRule".into(), Value::String(self.tool_rule.clone()));
            }
            if let Some(s) = &self.sources {
                obj.insert("sources".into(), Value::Array(s.clone()));
            }
            if let Some(d) = &self.deferral {
                obj.insert(
                    "deferral".into(),
                    serde_json::to_value(d).unwrap_or(Value::Null),
                );
            }
            for (k, v) in [
                ("coveredBy", &self.covered_by),
                ("ruleBasis", &self.rule_basis),
                ("verifySkipped", &self.verify_skipped),
                ("setAsideNote", &self.set_aside_note),
            ] {
                if !v.is_empty() {
                    obj.insert(k.into(), Value::String(v.clone()));
                }
            }
            for (k, v) in self.kept.iter().filter(|(k, _)| kept_key(k)) {
                obj.insert(k.clone(), v.clone());
            }
        }
        f
    }
}

fn text<'a>(f: &'a Value, k: &str) -> &'a str {
    f.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A title as a sorted bag of its lowercase alphanumeric words, as `titleShingle`.
fn shingle(title: &str) -> Vec<String> {
    let mut words: Vec<String> = title
        .to_lowercase()
        .split(|c: char| !c.is_ascii_lowercase() && !c.is_ascii_digit())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    words.sort();
    words
}

/// How much two titles share, as `shingleOverlap`: common words over the larger set.
#[must_use]
pub fn overlap(a: &str, b: &str) -> f64 {
    let (mut sa, mut sb) = (shingle(a), shingle(b));
    sa.dedup();
    sb.dedup();
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let common = sa.iter().filter(|w| sb.contains(w)).count();
    let most = sa.len().max(sb.len());
    f64::from(u32::try_from(common).unwrap_or(u32::MAX))
        / f64::from(u32::try_from(most).unwrap_or(u32::MAX))
}

/// Whether `cur` is the same defect as `prior`, as `matchesPrior`: the same file and rule, no two
/// different symbols, titles overlapping by 0.6 or more.
#[must_use]
pub fn matches_prior(cur: &Value, prior: &Value) -> bool {
    let (cs, ps) = (text(cur, "symbol"), text(prior, "symbol"));
    text(cur, "file") == text(prior, "file")
        && text(cur, "ruleId") == text(prior, "ruleId")
        && (cs.is_empty() || ps.is_empty() || cs == ps)
        && overlap(text(cur, "title"), text(prior, "title")) >= 0.6
}

/// The coarse identity a re-review absorbs a re-reported finding by, as `carriedKey`: file and
/// rule, folded; empty when either is missing.
#[must_use]
pub fn carried_key(f: &Value) -> String {
    let file = text(f, "file").js_trim().to_lowercase();
    let rule = text(f, "ruleId").js_trim().to_lowercase();
    if file.is_empty() || rule.is_empty() {
        String::new()
    } else {
        format!("{file}\u{0}{rule}")
    }
}

/// Whether `f` sits where the prior `host` does: the same folded symbol when both name one, else
/// the same line.
fn same_site(f: &Value, host: &Value) -> bool {
    let (fs, hs) = (
        fold_symbol(text(f, "symbol")),
        fold_symbol(text(host, "symbol")),
    );
    if !fs.is_empty() && !hs.is_empty() {
        return fs == hs;
    }
    let line = |v: &Value| v.get("line").and_then(Value::as_i64).unwrap_or(0);
    line(f) > 0 && line(f) == line(host)
}

/// Whether `f` is the prior `host` reported again at the site `host` holds — its folded symbol
/// when both name one, else its line — never on the file-and-rule key or the title alone: for a
/// prior whose file is unchanged since its round, so its line is still where it was found.
#[must_use]
pub fn repeats_at(f: &Value, host: &Value) -> bool {
    repeats(f, host, true) && same_site(f, host)
}

/// Whether `f` is the prior `host` reported again, as `findCarrier` matches it: never when a tool
/// tells them apart; when both carry a rule, the same file and rule; the exact matcher otherwise.
///
/// `located`: an adjudicator re-located `host` this round, so its line is where the defect is now,
/// and the CLI narrows the key to that site as well — a second defect elsewhere in the file under
/// the same rule stays a finding of its own. A prior nobody re-located (set aside by its author, or
/// its adjudicator gave no answer) still carries the line of the round that found it, which a fix
/// above it has moved; matching its line would turn its own re-report into a new finding every
/// re-scan, so it keeps the engine's file-and-rule key.
#[must_use]
pub fn repeats(f: &Value, host: &Value, located: bool) -> bool {
    if tool::distinct(f, host) {
        return false;
    }
    let (a, b) = (carried_key(f), carried_key(host));
    if a.is_empty() || b.is_empty() {
        matches_prior(f, host)
    } else {
        a == b && (!located || same_site(f, host))
    }
}

/// A symbol folded across spellings, as `normalizeSymbol`: case, the `fn`/`impl` keyword and
/// generic parameters.
fn fold_symbol(symbol: &str) -> String {
    let mut s = symbol.to_lowercase();
    for kw in ["fn ", "impl "] {
        s = s.replace(kw, "");
    }
    while let Some(open) = s.rfind('<') {
        let Some(close) = s.get(open..).and_then(|t| t.find('>')) else {
            break;
        };
        s.replace_range(open..=open + close, "");
    }
    s.js_trim().to_owned()
}

/// Whether `f` is the defect the tombstone `t` closed, as `flagReturningDefects` matches it: the
/// same fingerprint (file, folded symbol and rule; `fingerprint` in `integrations/shared/run-record.mjs` keys no
/// line, so without a symbol it is file and rule) and not told apart by a tool. A finding without a
/// rule has no stable identity and matches none. The match only labels a finding (REGRESSION, or a
/// re-raised dismissal); it neither moves it nor changes what the verdict counts.
#[must_use]
pub fn returns_as(f: &Value, t: &LedgerRow) -> bool {
    let rule = text(f, "ruleId");
    !rule.is_empty()
        && !tool::distinct(f, &t.finding())
        && rule == t.rule_id
        && text(f, "file") == t.file
        && fold_symbol(text(f, "symbol")) == fold_symbol(&t.symbol)
}

#[cfg(test)]
#[path = "ledger_kept_tests.rs"]
mod kept_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn findings_match_by_rule_site_or_by_title() {
        let moved = json!({"file": "a.rs", "ruleId": "R1", "title": "x", "line": 40});
        assert!(
            repeats(
                &json!({"file": "a.rs", "ruleId": "R1", "title": "y", "line": 52}),
                &moved,
                false
            ),
            "an unlocated prior keeps file and rule"
        );
        let host = json!({"file": "a.rs", "ruleId": "R1", "title": "x", "line": 3});
        assert!(repeats(
            &json!({"file": "A.rs ", "ruleId": "r1", "title": "other", "line": 3}),
            &host,
            true
        ));
        assert!(
            !repeats(
                &json!({"file": "a.rs", "ruleId": "R1", "title": "x", "line": 9}),
                &host,
                true
            ),
            "another site"
        );
        assert!(!repeats(
            &json!({"file": "a.rs", "ruleId": "R2", "title": "x", "line": 3}),
            &host,
            true
        ));
        let named = json!({"file": "a.rs", "ruleId": "R1", "symbol": "fn parse", "line": 3});
        assert!(repeats(
            &json!({"file": "a.rs", "ruleId": "R1", "symbol": "parse", "line": 40}),
            &named,
            true
        ));
        assert!(!repeats(
            &json!({"file": "a.rs", "ruleId": "R1", "symbol": "emit", "line": 3}),
            &named,
            true
        ));
        let tool = |r: &str| json!({"file": "a.rs", "ruleId": "R1", "line": 3, "toolRule": r, "source": "clippy"});
        assert!(
            !repeats(&tool("clippy::a"), &tool("clippy::b"), true),
            "a tool tells them apart"
        );
        let bare = json!({"file": "a.rs", "ruleId": "", "title": "f returns one, not zero"});
        assert!(repeats(
            &json!({"file": "a.rs", "ruleId": "", "title": "f returns zero not one!"}),
            &bare,
            true
        ));
        assert!(!repeats(
            &json!({"file": "a.rs", "ruleId": "", "title": "naming"}),
            &bare,
            true
        ));
    }

    #[test]
    fn a_tools_rule_survives_the_ledger_and_keeps_two_findings_apart() {
        let seed = |rule: &str| {
            json!({"file": "a.rs", "line": 3, "symbol": "f", "ruleId": "R1", "title": "t", "severity": "Low",
                   "tier": "confirmed", "source": "clippy", "sources": ["clippy", "errors"], "toolRule": rule})
        };
        let filed = serde_json::to_string(&vec![LedgerRow::open(&seed("clippy::a"))]).unwrap();
        let back: Vec<LedgerRow> = serde_json::from_str(&filed).unwrap();
        let host = back[0].finding();
        assert_eq!(
            (&host["toolRule"], &host["sources"]),
            (&json!("clippy::a"), &json!(["clippy", "errors"]))
        );
        assert!(
            !repeats(&seed("clippy::b"), &host, true),
            "another rule of the tool"
        );
        assert!(
            repeats(&seed("a"), &host, true),
            "the same rule, its prefix aside"
        );
        let old: LedgerRow = serde_json::from_str(r#"{"file":"a.rs","ruleId":"R1"}"#).unwrap();
        assert_eq!(
            (old.tool_rule.as_str(), old.sources),
            ("", None),
            "a record written before them reads"
        );
        let plain = serde_json::to_value(LedgerRow::default()).unwrap();
        assert!(plain.get("toolRule").is_none() && plain.get("sources").is_none());
    }

    #[test]
    fn a_covers_rule_its_digest_and_a_skipped_verification_ride_the_row() {
        let f = json!({"file": "a.rs", "coveredBy": "rule-1", "ruleBasis": "ab", "verifySkipped": "why",
                       "setAsideNote": " · n (rule r)"});
        let filed = serde_json::to_string(&LedgerRow::open(&f)).unwrap();
        let back: LedgerRow = serde_json::from_str(&filed).unwrap();
        assert_eq!(
            (
                &*back.covered_by,
                &*back.rule_basis,
                &*back.verify_skipped,
                &*back.set_aside_note
            ),
            ("rule-1", "ab", "why", " · n (rule r)")
        );
        let host = back.finding();
        assert_eq!(
            (
                &host["coveredBy"],
                &host["ruleBasis"],
                &host["verifySkipped"],
                &host["setAsideNote"]
            ),
            (
                &json!("rule-1"),
                &json!("ab"),
                &json!("why"),
                &json!(" · n (rule r)")
            )
        );
        let old: LedgerRow =
            serde_json::from_str(r#"{"file":"a.rs","disposition":"covered"}"#).unwrap();
        assert!(
            old.covered_by.is_empty() && old.rule_basis.is_empty() && old.set_aside_note.is_empty()
        );
        let plain = serde_json::to_value(LedgerRow::default()).unwrap();
        let finding = LedgerRow::default().finding();
        for k in ["coveredBy", "ruleBasis", "verifySkipped", "setAsideNote"] {
            assert!(plain.get(k).is_none() && finding.get(k).is_none(), "{k}");
        }
    }

    #[test]
    fn a_set_aside_note_is_filed_under_its_own_key_never_the_triages() {
        let row = LedgerRow {
            set_aside_note: " · n (rule r)".into(),
            ..LedgerRow::default()
        };
        let filed = serde_json::to_value(&row).unwrap();
        assert_eq!(filed["setAsideNote"], json!(" · n (rule r)"), "{filed}");
        assert!(filed.get("memoryNote").is_none(), "{filed}");
        let read: LedgerRow =
            serde_json::from_str(r#"{"file":"a.rs","setAsideNote":" · n (rule r)"}"#).unwrap();
        assert_eq!(read.set_aside_note, " · n (rule r)");
        let triaged = json!({"file": "a.rs", "memoryNote": " · n (rule r)"});
        assert!(
            LedgerRow::open(&triaged).set_aside_note.is_empty(),
            "the triage's memoryNote is not the review's note"
        );
    }

    #[test]
    fn a_deferrals_pull_requests_ride_its_row_and_a_row_written_before_them_reads() {
        let pulled = json!({"id": "q-1", "link": "https://x/issues/3",
                            "pulls": [{"repo": "owner/repo", "number": 7}]});
        let f = json!({"file": "a.rs", "deferral": pulled});
        let filed = serde_json::to_string(&LedgerRow::open(&f)).unwrap();
        let back: LedgerRow = serde_json::from_str(&filed).unwrap();
        let d = back.deferral.clone().unwrap();
        let pulls = [Pull {
            repo: "owner/repo".into(),
            number: 7,
        }];
        assert_eq!(d.pulls, pulls);
        assert_eq!(back.finding()["deferral"]["pulls"], json!(pulled["pulls"]));
        let old =
            r#"{"id":"q-1","reason":"r","who":"w","when":"2026-05-01","link":"l","commit":""}"#;
        let old: Deferral = serde_json::from_str(old).unwrap();
        assert!(old.pulls.is_empty() && old.when == "2026-05-01");
        let none = serde_json::to_value(&old).unwrap();
        assert!(
            none.get("pulls").is_none() && none.get("scope").is_none(),
            "{none}"
        );
    }

    #[test]
    fn a_malformed_pull_request_or_scope_drops_only_itself_and_the_row_still_reads() {
        let row = r#"{"file":"a.rs","disposition":"deferred","deferral":{"id":"q-1",
            "scope":7,"pulls":[{"repo":"owner/repo","number":7},{"repo":"o/r","number":-1},
            {"number":8},"x",{"repo":"o/r","number":1.5},{"repo":"o/r","number":9007199254740992}]}}"#;
        let row: LedgerRow = serde_json::from_str(row).unwrap();
        let d = row.deferral.unwrap();
        let pulls = [Pull {
            repo: "owner/repo".into(),
            number: 7,
        }];
        assert_eq!((d.id.as_str(), d.pulls.as_slice()), ("q-1", &pulls[..]));
        assert!(d.scope.is_empty());
        let odd: Deferral =
            serde_json::from_str(r#"{"id":"q-1","pulls":"x","scope":null}"#).unwrap();
        assert!(odd.pulls.is_empty() && odd.scope.is_empty());
        let scoped: Deferral = serde_json::from_str(r#"{"id":"q-1","scope":"src/net"}"#).unwrap();
        assert_eq!(serde_json::to_value(&scoped).unwrap()["scope"], "src/net");
    }

    #[test]
    fn a_tombstone_is_matched_by_file_rule_and_folded_symbol() {
        let t = LedgerRow {
            file: "a.rs".into(),
            rule_id: "R1".into(),
            symbol: "fn Parse<T>".into(),
            ..LedgerRow::default()
        };
        assert!(returns_as(
            &json!({"file": "a.rs", "ruleId": "R1", "symbol": "parse<Vec<u8>>"}),
            &t
        ));
        assert!(!returns_as(
            &json!({"file": "a.rs", "ruleId": "", "symbol": "parse"}),
            &t
        ));
        assert!(!returns_as(
            &json!({"file": "b.rs", "ruleId": "R1", "symbol": "parse"}),
            &t
        ));
    }

    #[test]
    fn rounds_open_defaults_to_one_on_open_omits_zero_and_never_enters_finding() {
        let f = json!({"file": "a.rs", "line": 3, "ruleId": "R1", "title": "t", "roundsOpen": 99});
        let opened = LedgerRow::open(&f);
        assert_eq!(opened.rounds_open, 1);
        assert!(!opened.kept.contains_key("roundsOpen"));
        let serialized = serde_json::to_value(&opened).unwrap();
        assert_eq!(serialized["roundsOpen"], json!(1));
        assert!(opened.finding().get("roundsOpen").is_none());

        let zero = LedgerRow::default();
        assert_eq!(zero.rounds_open, 0);
        assert!(
            serde_json::to_value(&zero)
                .unwrap()
                .get("roundsOpen")
                .is_none(),
            "zero rounds_open must be omitted in JSON"
        );
    }
}
