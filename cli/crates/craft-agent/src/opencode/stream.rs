//! What `opencode run --format json` printed: one JSON event per line (observed on opencode 2.2.7
//! and 1.19.5; realm @nick/craft, node #502). A step opens with `step_start`, carries its `text`
//! parts (`part.text`, each part with an `id` of its own) and tool uses, and closes with
//! `step_finish`, whose `part.tokens` and `part.cost` are what the step spent (2.4.3, observed;
//! node #904; none said, unknown). A failure is an
//! `error` event on stdout, with a failed exit; its words are `error.message`, else the message
//! under `error.data` (opencode 1.19.6), else `error.type`. A tool use the agent's permissions
//! refuse is a `tool_use` event whose `part.state` has `status` `error`, its `error`
//! `Permission denied: <permission>` and the tool's `input` (opencode 2.4.3, observed; realm
//! @nick/craft, nodes #502, #857); one that went through has `status` `completed`, its `input`
//! and `output` beside it (opencode 2.4.3, observed). The reply is the text of the last step:
//! earlier steps are the agent's work before it, not its answer.

use std::time::Duration;

use serde_json::Value;

use crate::{Tally, Usage, price};

use super::denial::denial_of;
pub use super::denial::{Denial, each_once, said_once};

/// What one run printed, read.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Stream {
    /// The last step's text parts, in order, joined by newlines.
    pub text: String,
    /// Every step's tokens, reasoning counted as output; `None` when no step said its tokens.
    pub usage: Option<Usage>,
    /// Every step's cost; `None` when no step said one.
    pub cost_usd: Option<f64>,
    /// Each `error` event's message.
    pub errors: Vec<String>,
    /// What each `error` event marked apart from its words, beside [`Stream::errors`].
    pub marks: Vec<Marks>,
    /// Each tool use the host refused, in order.
    pub denials: Vec<Denial>,
    /// How many tool uses went through (`part.state.status` `completed`).
    pub looked: usize,
    /// The session the run made (`sessionID` on its events, 2.x): its own, which its child
    /// sessions hang under. `None` when no event named one.
    pub session_id: Option<String>,
}

/// What an `error` event carries apart from its words: the provider's status (`error.status`, or
/// 1.x's `data.statusCode`), opencode's type (`error.type`) and whether the body it answered is a
/// page ([`is_page`]), read from the event itself, so no number or type its words quote is taken
/// for them (realm @nick/craft, node #923).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Marks {
    pub status: Option<u64>,
    pub kind: String,
    /// The body is a page ([`is_page`]) — a proxy's (Cloudflare's challenge, a gateway's 404)
    /// answering in the provider's place; 2.4.3 drops such a body from its message and keeps it
    /// here alone.
    pub page: bool,
}

/// `text` past its leading whitespace and byte-order marks.
fn unspaced(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
}

/// What `body` opens with once whitespace, byte-order marks, XML prologs and comments are passed
/// over: its root element, when it is a document; empty when one of them is never closed.
#[must_use]
pub fn document_root(body: &str) -> &str {
    let mut rest = unspaced(body);
    loop {
        let close = if rest.starts_with("<!--") {
            "-->"
        } else if opens_with(rest, "<?xml") {
            "?>"
        } else {
            return rest;
        };
        let after = rest.get(4..).and_then(|r| r.split_once(close));
        rest = after.map_or("", |(_, r)| unspaced(r));
    }
}

/// Whether `text` opens with `tag`, whatever its case.
#[must_use]
pub fn opens_with(text: &str, tag: &str) -> bool {
    text.get(..tag.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(tag))
}

/// Whether the root of `body` ([`document_root`]) is `<error>`: the provider's own answer.
#[must_use]
pub fn is_error_document(body: &str) -> bool {
    let root = document_root(body);
    opens_with(root, "<error")
        && !root.get(6..).is_some_and(|after| {
            after.starts_with(|c: char| c.is_ascii_alphanumeric() || "-_.:".contains(c))
        })
}

/// Whether `body`, a provider's answer, is a page: after whitespace and a byte-order mark, its
/// first character is `<` — any markup, an XML prolog or a comment first among them; a JSON body
/// never opens so — and it is no [`is_error_document`]. The opencode plugin's `isPage` reads it the
/// same way.
#[must_use]
pub fn is_page(body: &str) -> bool {
    unspaced(body).starts_with('<') && !is_error_document(body)
}

/// A step's text parts by id: a part printed again replaces its earlier text.
#[derive(Default)]
struct Step(Vec<(String, String)>);

impl Step {
    fn add(&mut self, part: &Value) {
        let text = str_at(part, "text").to_owned();
        let id = str_at(part, "id").to_owned();
        match self.0.iter_mut().find(|(i, _)| !id.is_empty() && *i == id) {
            Some(slot) => slot.1 = text,
            None => self.0.push((id, text)),
        }
    }

    fn text(&self) -> String {
        let parts: Vec<&str> = self.0.iter().map(|(_, t)| t.as_str()).collect();
        parts.join("\n")
    }
}

pub(super) fn str_at<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// A count `v` says under `key`: 0 when it says none, `None` when it says one that is no whole
/// number of tokens (realm @nick/craft, node #892).
pub(crate) fn count(v: &Value, key: &str) -> Option<u64> {
    v.get(key).map_or(Some(0), Value::as_u64)
}

/// A step's tokens, reasoning counted as output; `None` when a count is no whole number of tokens
/// or the sum is past what a count holds.
fn step_usage(t: &Value) -> Option<Usage> {
    let empty = Value::Object(serde_json::Map::new());
    let cache = match t.get("cache") {
        None => &empty,
        Some(c) if c.is_object() => c,
        Some(_) => return None,
    };
    Some(Usage {
        input: count(t, "input")?,
        output: count(t, "output")?.checked_add(count(t, "reasoning")?)?,
        cache_read: count(cache, "read")?,
        cache_write: count(cache, "write")?,
    })
}

/// A finished step's spend added to the run's: tokens only when the step said them as an object —
/// unknown for good when a count is no whole number of tokens —, a price only when it is a finite,
/// non-negative number.
fn spent(s: &mut Stream, tally: &mut Tally, part: &Value) {
    if let Some(t) = part.get("tokens").filter(|t| t.is_object()) {
        match step_usage(t) {
            Some(u) => tally.add(&u),
            None => *tally = Tally::Past,
        }
    }
    if let Some(cost) = price(part.get("cost").and_then(Value::as_f64)) {
        *s.cost_usd.get_or_insert(0.0) += cost;
    }
}

/// How an error event's words say the provider's own status was a 429 ([`error_of`]): the mark a
/// refusal for the request rate is read by, whatever the words say.
pub const STATUS_429: &str = "status 429";
/// How an error event's words and a delegated child's kind mark say the provider's own status was
/// a 402, payment required ([`error_of`]): delegated children are matched by this mark in their
/// structured kind, while direct opencode error events drive structured 402 detection from
/// [`Marks::status`] (realm @nick/craft, nodes #639, #1004).
pub const STATUS_402: &str = "status 402";
/// How an error event's words say opencode typed it a refusal for a quota (`error.type`, as 2.2.7
/// and 2.4.3 print it). 2.4.3 types so a 402, a balance or quota code in the body, and any 429
/// whose words say "insufficient quota", "quota exceeded" or "usage limit" — a free tier's
/// per-minute quota among them, which asks for a wait — so the mark alone names no exhausted
/// balance: it is read as a refusal for the rate unless a balance mark stands beside it (realm
/// @nick/craft, node #639).
pub const QUOTA: &str = "provider.quota";
/// The types opencode 2.4.3 gives the usage limits of its own service, which reset (observed
/// against a stand-in): `FreeUsageLimitError` is `provider.free-limit` ("Free usage limit reached.
/// …"), `BudgetLimitError` is `provider.budget-limit` ("Workspace usage limit reached. Model use is
/// paused until the limit resets.") or, for one model, `provider.model-budget-limit` ("You've
/// reached the spend limit for this model. …"), and `GoUsageLimitError` is `provider.go-limit`
/// ("OpenCode Go <limit> usage limit reached. …"). Each is said after the words, which a usage
/// limit is read by whatever the words say (realm @nick/craft, node #639).
pub const LIMIT_TYPES: [&str; 4] = [
    "provider.free-limit",
    "provider.budget-limit",
    "provider.model-budget-limit",
    "provider.go-limit",
];
/// The types opencode 2.4.3 gives a provider's refusal of the request itself, observed: a request
/// the provider would not take (`provider.invalid-request`, a routing profile's price cap among
/// them) and a model it has no route to (`provider.no-route`, "Model unavailable: <model>"). Each
/// is said after the words, which a model's preflight reads a refusal by (realm @nick/craft, node
/// #923).
pub const REFUSAL_TYPES: [&str; 2] = ["provider.invalid-request", "provider.no-route"];
/// The codes a provider's error body names an exhausted balance or an account's cap by, which no
/// wait cures: openai's `insufficient_quota` (on a 429, beside the words a free tier's per-minute
/// quota shares) and deepseek's `insufficient_balance_error` (on a 402), both observed; and the
/// account caps opencode 2.4.3's own classifier types a quota by (read from its installed binary,
/// each printed as `provider.quota` with the provider's words, observed against a stand-in) — a
/// credit limit, a billing error and usage a plan does not include. Its `FreeUsageLimitError`,
/// `BudgetLimitError` and `GoUsageLimitError` are left out: usage limits that reset, typed apart
/// ([`LIMIT_TYPES`]). Matched whatever their case, each is said as a mark of its own, as listed,
/// which a refusal of the account's balance is read by (realm @nick/craft, node #639).
pub const BALANCE_CODES: [&str; 5] = [
    "insufficient_quota",
    "insufficient_balance_error",
    "creditlimitexceeded",
    "billing_error",
    "usage_not_included",
];

/// An error event's words: its `message`, else the `message` under its `data` (how opencode 1.19.6
/// prints a provider's refusal — realm @nick/craft, node #732), else its `type`, else the event as
/// printed. When the provider's response body is a proxy's HTML page ([`is_page`]), those plain
/// words are returned alone with no bracketed marks appended — save a 429's, which asks for a wait
/// whoever sent it (node #889) —, while [`marks_of`] still records the raw status, type, and
/// `page: true` for structured readers (nodes #923, #1001). Otherwise, after them in brackets,
/// what the event carries apart from its words and a refusal for the request rate is read by
/// (realm @nick/craft, node #889): [`STATUS_429`] whenever the provider's status
/// was a 429 — `error.status`, as opencode 2.4.3 prints it, or `data.statusCode`, as 1.x does —
/// whatever the words say of it, so the reader judges the mark and never the words' own number;
/// [`STATUS_402`] for a 402; `status <n>` for any other 4xx or 5xx, by which a model's preflight
/// tells a refusal from an error that may pass (node #923); [`QUOTA`], a [`LIMIT_TYPES`] or a
/// [`REFUSAL_TYPES`] for opencode's own quota or usage-limit type and the balance code its body
/// names ([`balance_code_of`]), which a refusal of the account's balance or quota is read by (node
/// #639); and the wait the provider asked for ([`wait_of`]).
fn error_of(event: &Value) -> String {
    let error = event.get("error").unwrap_or(&Value::Null);
    let data = error.get("data").unwrap_or(&Value::Null);
    let words = [
        str_at(error, "message"),
        str_at(data, "message"),
        str_at(error, "type"),
    ]
    .into_iter()
    .find(|s| !s.is_empty())
    .map_or_else(|| event.to_string(), str::to_owned);
    // A proxy's HTML page carries no provider status, quota or balance mark of its own: keep
    // only the message words so neither preflight nor a normal run stops on a proxy's 402/4xx
    // (realm @nick/craft, nodes #923, #1001). A 429 stops nothing and keeps its mark and wait.
    let status = status_of(error, data);
    if status != Some(429) && is_page(body_of(error, data)) {
        return words;
    }
    let mut more = Vec::new();
    // `status 429` and `status 402` are [`STATUS_429`] and [`STATUS_402`].
    if let Some(s @ 400..=599) = status {
        more.push(format!("status {s}"));
    }
    let kind = str_at(error, "type");
    if (kind == QUOTA || LIMIT_TYPES.contains(&kind) || REFUSAL_TYPES.contains(&kind))
        && words != kind
    {
        more.push(kind.to_owned());
    }
    more.extend(balance_code_of(error, data).map(str::to_owned));
    more.extend(wait_of(error, data));
    if more.is_empty() {
        words
    } else {
        format!("{words} ({})", more.join("; "))
    }
}

/// What `event`, an `error` event, carries apart from its words ([`Marks`]).
fn marks_of(event: &Value) -> Marks {
    let error = event.get("error").unwrap_or(&Value::Null);
    let data = error.get("data").unwrap_or(&Value::Null);
    Marks {
        status: status_of(error, data),
        kind: str_at(error, "type").to_owned(),
        page: is_page(body_of(error, data)),
    }
}

/// The body the provider answered: opencode 2.4.3's `error.response.body`, else a 1.x provider's
/// `data.responseBody`.
fn body_of<'a>(error: &'a Value, data: &'a Value) -> &'a str {
    let printed = error.get("response").map_or("", |r| str_at(r, "body"));
    if printed.is_empty() {
        str_at(data, "responseBody")
    } else {
        printed
    }
}

/// The provider's status an error event carries: `error.status` (2.4.3), else `data.statusCode`
/// (1.x).
fn status_of(error: &Value, data: &Value) -> Option<u64> {
    error
        .get("status")
        .and_then(Value::as_u64)
        .or_else(|| data.get("statusCode").and_then(Value::as_u64))
}

/// The balance code ([`BALANCE_CODES`]) the provider's error body names as its error's `code` or
/// `type`: opencode 2.4.3's `error.response.body`, else a 1.x provider's `data.responseBody`, a
/// JSON object or a list whose first item is one, its error under `error` or at its top.
fn balance_code_of(error: &Value, data: &Value) -> Option<&'static str> {
    let parsed: Value = serde_json::from_str(body_of(error, data)).ok()?;
    let top = parsed.as_array().and_then(|a| a.first()).unwrap_or(&parsed);
    let inner = top.get("error").filter(|e| e.is_object()).unwrap_or(top);
    ["code", "type"]
        .into_iter()
        .map(|k| str_at(inner, k))
        .find_map(|c| {
            BALANCE_CODES
                .into_iter()
                .find(|b| b.eq_ignore_ascii_case(c))
        })
}

/// The wait the provider asked for, as a refusal's hint is read: opencode 2.4.3's
/// `error.retryAfterMs` (`retry-after-ms: <n>`, a fraction rounded up to a whole millisecond) —
/// first, before any header, unless it is negative or past any wait a run could hold —, else a 1.x provider's `retry-after-ms` or
/// `retry-after` response header, in whole milliseconds or seconds — a date is passed over.
fn wait_of(error: &Value, data: &Value) -> Option<String> {
    if let Some(ms) = error
        .get("retryAfterMs")
        .and_then(Value::as_f64)
        .filter(|ms| *ms >= 0.0 && Duration::try_from_secs_f64(ms / 1000.0).is_ok())
    {
        return Some(format!("retry-after-ms: {}", ms.ceil()));
    }
    let headers = data.get("responseHeaders").and_then(Value::as_object)?;
    let header = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .and_then(|(_, v)| v.as_str())
            .and_then(|v| v.trim().parse::<u64>().ok())
    };
    header("retry-after-ms")
        .map(|ms| format!("retry-after-ms: {ms}"))
        .or_else(|| header("retry-after").map(|s| format!("retry-after: {s}")))
}

/// Whether a `tool_use` event's tool use went through (`status` `completed`).
fn went_through(part: &Value) -> bool {
    str_at(part.get("state").unwrap_or(&Value::Null), "status") == "completed"
}

/// The run as its events tell it; a line that is not a JSON event is passed over.
#[must_use]
pub fn read(out: &str) -> Stream {
    let mut s = Stream::default();
    let mut step = Step::default();
    let mut tally = Tally::default();
    for event in out
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
    {
        // Every event of 2.x names the session it belongs to, its first one soonest: the run's
        // own, which later events of its children never replace.
        if s.session_id.is_none()
            && let Some(id) = Some(str_at(&event, "sessionID")).filter(|id| !id.is_empty())
        {
            s.session_id = Some(id.to_owned());
        }
        let part = event.get("part").unwrap_or(&Value::Null);
        match str_at(&event, "type") {
            "step_start" => step = Step::default(),
            "text" => step.add(part),
            "step_finish" => spent(&mut s, &mut tally, part),
            "error" => {
                s.errors.push(error_of(&event));
                s.marks.push(marks_of(&event));
            }
            "tool_use" => match denial_of(part) {
                Some(d) => s.denials.push(d),
                None if went_through(part) => s.looked += 1,
                None => {}
            },
            _ => {}
        }
    }
    s.text = step.text();
    s.usage = tally.usage();
    s.cost_usd = s.cost_usd.filter(|c| c.is_finite());
    s
}

#[cfg(test)]
#[path = "stream_quota_tests.rs"]
mod quota_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A real `opencode run --format json` of opencode 2.4.3: two steps, a tool use between them.
    const REAL: &str = include_str!("../../tests/fixtures/opencode-2.4.3-run-tools.jsonl");

    #[test]
    fn a_real_runs_steps_are_summed_and_a_run_that_said_no_spend_is_unknown() {
        let s = read(REAL);
        assert_eq!(
            s.session_id.as_deref(),
            Some("ses_db4830808ffevWP78BwVKdDrmy"),
            "the run's own session is the one its first event names"
        );
        assert_eq!(
            s.usage,
            Some(Usage {
                input: 20,
                output: 290,
                cache_read: 4209,
                cache_write: 48026
            })
        );
        assert!((s.cost_usd.unwrap() - 0.061_923_4).abs() < 1e-9);
        let none = read(
            r#"{"type":"step_start","part":{}}
{"type":"text","part":{"id":"p","text":"hello"}}"#,
        );
        assert_eq!((none.usage, none.cost_usd), (None, None));
        assert_eq!(none.session_id, None, "no event named a session");
        let first_named = read(
            r#"{"type":"text","sessionID":"","part":{"id":"p","text":"hi"}}
{"type":"step_start","sessionID":"ses_first","part":{}}
{"type":"step_finish","sessionID":"ses_child","part":{}}"#,
        );
        assert_eq!(
            first_named.session_id.as_deref(),
            Some("ses_first"),
            "the first event that names a session names the run's own"
        );
    }

    #[test]
    fn the_last_steps_text_is_the_reply_and_every_steps_spend_is_counted() {
        let out = r#"{"type":"step_start","part":{}}
{"type":"text","part":{"id":"p1","text":"looking"}}
{"type":"tool_use","part":{"tool":"shell"}}
{"type":"step_finish","part":{"cost":0.5,"tokens":{"input":10,"output":2,"reasoning":1,"cache":{"read":7,"write":1}}}}
not json
{"type":"step_start","part":{}}
{"type":"text","part":{"id":"p2","text":"draft"}}
{"type":"text","part":{"id":"p3","text":"```craft-answer"}}
{"type":"text","part":{"id":"p2","text":"final"}}
{"type":"step_finish","part":{"cost":0.25,"tokens":{"input":1,"output":1}}}
"#;
        let s = read(out);
        assert_eq!(s.text, "final\n```craft-answer");
        assert_eq!(
            s.usage,
            Some(Usage {
                input: 11,
                output: 4,
                cache_read: 7,
                cache_write: 1
            })
        );
        assert!((s.cost_usd.unwrap() - 0.75).abs() < 1e-9);
        assert!(s.errors.is_empty());
    }

    #[test]
    fn tokens_that_are_no_object_say_no_spend_and_a_bad_price_is_no_price() {
        let s = read(
            r#"{"type":"step_finish","part":{"cost":-0.5,"tokens":null}}
{"type":"step_finish","part":{"cost":"0.5","tokens":7}}"#,
        );
        assert_eq!((s.usage, s.cost_usd), (None, None));
        let s = read(
            r#"{"type":"step_finish","part":{"cost":0.25,"tokens":{"input":1}}}
{"type":"step_finish","part":{"cost":-1.0,"tokens":null}}"#,
        );
        assert_eq!(
            s.usage,
            Some(Usage {
                input: 1,
                ..Usage::default()
            })
        );
        assert_eq!(s.cost_usd, Some(0.25), "a negative step price is no price");
    }

    #[test]
    fn a_count_that_is_no_whole_number_of_tokens_leaves_the_tokens_unknown() {
        for bad in [
            r#"{"input":-1}"#,
            r#"{"output":1.5}"#,
            r#"{"reasoning":"12"}"#,
            r#"{"input":null}"#,
            r#"{"cache":{"read":-3}}"#,
            r#"{"cache":7}"#,
        ] {
            let out = format!(
                r#"{{"type":"step_finish","part":{{"cost":0.5,"tokens":{bad}}}}}
{{"type":"step_finish","part":{{"tokens":{{"input":1}}}}}}"#
            );
            let s = read(&out);
            assert_eq!(s.usage, None, "{bad}");
            assert_eq!(s.cost_usd, Some(0.5), "{bad}: the price stands");
        }
        let missing = read(r#"{"type":"step_finish","part":{"tokens":{"input":2}}}"#);
        assert_eq!(
            missing.usage,
            Some(Usage {
                input: 2,
                ..Usage::default()
            }),
            "a count it does not say is none spent"
        );
    }

    #[test]
    fn steps_whose_counts_sum_past_a_count_leave_the_tokens_unknown() {
        let max = u64::MAX;
        let past = format!(
            r#"{{"type":"step_finish","part":{{"tokens":{{"input":{max}}}}}}}
{{"type":"step_finish","part":{{"tokens":{{"input":1}}}}}}"#
        );
        assert_eq!(read(&past).usage, None);
        let reasoning = format!(
            r#"{{"type":"step_finish","part":{{"tokens":{{"output":{max},"reasoning":1}}}}}}"#
        );
        assert_eq!(read(&reasoning).usage, None);
    }

    #[test]
    fn an_error_event_says_its_message_else_the_one_under_its_data_else_its_type_else_itself() {
        let out = r#"{"type":"error","error":{"type":"provider.no-route","message":"Model unavailable: nope/none"}}
{"type":"error","error":{"type":"unknown"}}
{"type":"error","error":{"data":{"isRetryable":false,"message":"Claude Max rate limit reached. Wait a moment and try again.","metadata":{"url":"https://gateway.example/v1/messages"},"responseBody":"{\"type\":\"rate_limit_error\",\"message\":\"Claude Max rate limit reached. Wait a moment and try again.\"}","responseHeaders":{"content-type":"application/json"},"statusCode":500},"name":"APIError"}}
{"type":"error","error":{"message":"Model unavailable: nope/none","data":{"message":"said under the data"}}}
{"type":"error","error":{"data":{"retry_after":3600}}}"#;
        let said = [
            // A refusal's own type is said after its words (realm @nick/craft, node #923).
            "Model unavailable: nope/none (provider.no-route)",
            "unknown",
            // opencode 1.19.6's event for a provider's refusal, its keys as the session store
            // keeps them (realm @nick/craft, nodes #502, #732): the words under `data`.
            "Claude Max rate limit reached. Wait a moment and try again. (status 500)",
            // Both said: `error.message` is the one read.
            "Model unavailable: nope/none",
            // Nothing said: the event as printed.
            r#"{"error":{"data":{"retry_after":3600}},"type":"error"}"#,
        ];
        let s = read(out);
        assert_eq!(s.errors, said);
        assert_eq!(s.text, "");
    }

    /// A run on `rust-reviewer` whose two reads OpenCode 2.4.3 refused, as it printed it (paths
    /// renamed; realm @nick/craft, node #857), with a read that went through before them — the
    /// `completed` event of another 2.4.3 run, its path, ids and times renamed to this one's.
    const DENIED_RUN: &str = include_str!("fixtures/denied-2.4.3.jsonl");

    #[test]
    fn a_refused_tool_use_is_a_denial_and_a_completed_or_failed_one_is_not() {
        let s = read(DENIED_RUN);
        let denial = |target: &str| Denial {
            tool: "read".into(),
            target: target.into(),
            permission: "external_directory".into(),
        };
        assert_eq!(
            s.denials,
            [
                denial("/work/outside/note.txt"),
                denial(
                    "/home/user/.craft/runs/cli/1796230324-816816/tasks/dimension-1-rust-contracts.md"
                )
            ]
        );
        assert!(
            s.text.starts_with("Neither file could be read."),
            "{}",
            s.text
        );
        assert!(s.errors.is_empty());
        assert_eq!(s.looked, 1, "its first read went through");
        let others = r#"{"type":"tool_use","part":{"tool":"read","state":{"status":"completed","input":{"path":"/a"}}}}
{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/b"},"error":"File not found: /b"}}}
{"type":"tool_use","part":{"tool":"read"}}
{"type":"tool_use","part":{"tool":"read","state":{"status":"running"}}}
{"type":"text","part":{"state":{"status":"completed"}}}
{"type":"text","part":{"state":{"status":"error","error":"Permission denied: x"}}}"#;
        let s = read(others);
        assert!(s.denials.is_empty());
        assert_eq!(s.looked, 1, "only the completed tool use went through");
    }

    #[test]
    fn each_once_keeps_the_first_of_each_in_order() {
        assert_eq!(each_once(["b", "a", "b", "c", "a"]), ["b", "a", "c"]);
        assert!(each_once(Vec::<u8>::new()).is_empty());
    }

    #[test]
    fn a_denial_names_what_it_was_aimed_at_and_its_permission_when_it_can() {
        let out = r#"{"type":"tool_use","part":{"tool":"bash","state":{"status":"error","input":{"command":"cat /x"},"error":"Permission denied: bash"}}}
{"type":"tool_use","part":{"tool":"edit","state":{"status":"error","input":{"filePath":"/y"},"error":"Permission denied"}}}
{"type":"tool_use","part":{"tool":"glob","state":{"status":"error","input":{"pattern":"**/*.rs"},"error":"Permission denied: external_directory"}}}
{"type":"tool_use","part":{"tool":"webfetch","state":{"status":"error","input":{},"error":"Permission denied: webfetch"}}}"#;
        let s = read(out);
        let described: Vec<String> = s.denials.iter().map(Denial::described).collect();
        let said: Vec<String> = s.denials.iter().map(Denial::said).collect();
        assert_eq!(
            described,
            ["bash(cat /x)", "edit(/y)", "glob(**/*.rs)", "webfetch()"]
        );
        assert_eq!(
            said,
            [
                "bash for cat /x",
                "a permission for /y",
                "external_directory for **/*.rs",
                "webfetch for webfetch"
            ]
        );
    }

    #[test]
    fn a_429_status_and_a_wait_are_said_after_the_words_whatever_they_say() {
        let out = r#"{"type":"error","error":{"type":"provider.rate-limit","message":"Rate limit reached for requests","status":429,"retryAfterMs":30000}}
{"type":"error","error":{"name":"APIError","data":{"message":"Provider returned error","statusCode":429}}}
{"type":"error","error":{"message":"429 Too Many Requests","status":429}}
{"type":"error","error":{"message":"Bad gateway","status":502}}
{"type":"error","error":{"message":"overloaded","status":"429"}}
{"type":"error","error":{"message":"refused (request 14290)","status":null,"data":{"statusCode":429}}}
{"type":"error","error":{"name":"APIError","data":{"message":"slow down","statusCode":429,"responseHeaders":{"Retry-After":"12","content-type":"application/json"}}}}
{"type":"error","error":{"name":"APIError","data":{"message":"slow down","responseHeaders":{"retry-after-ms":"1500","retry-after":"2"}}}}
{"type":"error","error":{"name":"APIError","data":{"message":"later","responseHeaders":{"retry-after":"Wed, 21 Oct 2026 07:28:00 GMT"}}}}
{"type":"error","error":{"message":"slow","status":429,"retryAfterMs":1500.2,"data":{"responseHeaders":{"retry-after-ms":"9000","retry-after":"9"}}}}
{"type":"error","error":{"message":"slow","retryAfterMs":-5}}
{"type":"error","error":{"message":"took 1.429 s","status":429}}
{"type":"error","error":{"message":"used 22,429 tokens","status":429}}
{"type":"error","error":{"message":"HTTP 429.","status":429}}
{"type":"error","error":{"message":"took 1.429 s"}}
{"type":"error","error":{"message":"(429)","status":429}}
{"type":"error","error":{"message":"HTTP/1.1 429","status":429}}
{"type":"error","error":{"message":"429","status":429}}
{"type":"error","error":{"message":"upstream returned 429","status":429}}
{"type":"error","error":{"message":"got 429 from upstream","status":429}}
{"type":"error","error":{"message":"slow","status":429,"retryAfterMs":1e300,"data":{"responseHeaders":{"retry-after":"7"}}}}
{"type":"error","error":{"message":"slow","retryAfterMs":-5,"data":{"responseHeaders":{"retry-after":"3"}}}}
{"type":"error","error":{"message":"slow","retryAfterMs":1e17,"data":{"responseHeaders":{"retry-after":"3"}}}}"#;
        assert_eq!(
            read(out).errors,
            [
                // opencode 2.4.3's refusal, as it printed it against a stand-in provider.
                "Rate limit reached for requests (status 429; retry-after-ms: 30000)",
                "Provider returned error (status 429)",
                // The host's own 429 is marked whatever the words say of it.
                "429 Too Many Requests (status 429)",
                "Bad gateway (status 502)",
                "overloaded",
                // A null status leaves the data's to say it.
                "refused (request 14290) (status 429)",
                "slow down (status 429; retry-after: 12)",
                "slow down (retry-after-ms: 1500)",
                "later",
                // The event's own wait wins over the headers', rounded up to a millisecond.
                "slow (status 429; retry-after-ms: 1501)",
                "slow",
                "took 1.429 s (status 429)",
                "used 22,429 tokens (status 429)",
                "HTTP 429. (status 429)",
                // No host status: the words alone, a number with 429 in it marking nothing.
                "took 1.429 s",
                "(429) (status 429)",
                "HTTP/1.1 429 (status 429)",
                "429 (status 429)",
                "upstream returned 429 (status 429)",
                "got 429 from upstream (status 429)",
                // A wait no run could hold, or a negative one, leaves the headers to say it.
                "slow (status 429; retry-after: 7)",
                "slow (retry-after: 3)",
                // A long wait still within reach is the event's own; the pace caps it.
                "slow (retry-after-ms: 100000000000000000)",
            ]
        );
    }

    #[test]
    fn an_error_events_words_under_its_data_win_over_its_type() {
        let out = r#"{"type":"error","error":{"type":"api_error","data":{"message":"Claude Max rate limit reached."}}}"#;
        assert_eq!(read(out).errors, ["Claude Max rate limit reached."]);
    }
}
