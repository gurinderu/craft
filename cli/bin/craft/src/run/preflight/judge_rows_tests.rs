//! What each host's failure comes to, one row each (realm @nick/craft, node #923): a probe stops
//! the run only on a clear refusal of the model or the account; a lost way to the provider, a
//! server's fault, an abort or words that name no refusal leave the model unchecked, and a run goes
//! on with a degraded note. The rows the cold reviewer found refused a working model.

use super::tests::{host, opencode_said, quit};
use super::*;
use crate::run::HostKind::{self, Codex, OpenCode, Pi};
use craft_agent::opencode::stream::Marks;

/// What a row must come to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Want {
    Refused,
    Noted,
    Rate,
    Limit,
}

fn kind_of(j: &Judged) -> Option<Want> {
    match j {
        Judged::Refused(_) => Some(Want::Refused),
        Judged::Noted(_) => Some(Want::Noted),
        Judged::Said(_) => Some(Want::Rate),
        Judged::Limit(_) => Some(Want::Limit),
        Judged::Fine | Judged::Gone(_) => None,
    }
}

/// How a row's failure reached the binary.
#[derive(Debug, Clone, Copy)]
enum Form {
    /// An opencode 2.4.3 error event with its message, and its status when given.
    Event(Option<u16>),
    /// An opencode event as printed, whole.
    Raw,
    /// One of the events opencode printed for the probe's refusals (`fixtures/refused-2.4.3.jsonl`).
    Printed(usize),
    /// A delegated child's failure as the opencode plugin words it, after `the child session failed `.
    Child,
    /// pi's failed final message.
    PiSaid,
    /// What the host wrote on stderr of a failed exit.
    Stderr,
}

use Form::{Child, Event, PiSaid, Printed, Raw, Stderr};
use Want::{Limit, Noted, Rate, Refused};

/// A refusal whose words run past the 300 characters a reported line is cut to.
const LONG_CAP: &str = "Routing profile “Default” (fluence/default). No route fits your profile's price cap ($0.90 input / $2.00 output per 1M tokens). The cheapest costs $0.977084828 input / $1.659152722 output per 1M tokens. Raise the cap or choose another model, or ask the workspace owner to raise the routing profile's cap for every member.";

/// Each row: its name, the host, how its failure came, the words, and what it must come to.
const ROWS: &[(&str, HostKind, Form, &str, Want)] = &[
    // What the cold reviewer saw refused a working model: none of it names a refusal.
    ("oc terminated", OpenCode, Event(None), "terminated", Noted),
    (
        "oc socket",
        OpenCode,
        Event(None),
        "SocketError: other side closed",
        Noted,
    ),
    (
        "oc connect",
        OpenCode,
        Event(None),
        "Cannot connect to API: other side closed",
        Noted,
    ),
    (
        "oc unable",
        OpenCode,
        Event(None),
        "Unable to connect. Is the computer able to access the url?",
        Noted,
    ),
    (
        "oc dns",
        OpenCode,
        Event(None),
        "getaddrinfo EAI_AGAIN api.anthropic.com",
        Noted,
    ),
    (
        "oc premature",
        OpenCode,
        Event(None),
        "Premature close",
        Noted,
    ),
    ("oc undici", OpenCode, Event(None), "UND_ERR_SOCKET", Noted),
    (
        "oc json",
        OpenCode,
        Event(None),
        "Unexpected end of JSON input",
        Noted,
    ),
    (
        "oc aborted",
        OpenCode,
        Event(None),
        "The operation was aborted.",
        Noted,
    ),
    (
        "oc overloaded",
        OpenCode,
        Event(None),
        r#"{"type":"overloaded_error"}"#,
        Noted,
    ),
    (
        "oc provider",
        OpenCode,
        Event(None),
        "Provider returned error",
        Noted,
    ),
    (
        "pi 500",
        Pi,
        PiSaid,
        "500 The server had an error while processing your request.",
        Noted,
    ),
    (
        "pi 503",
        Pi,
        PiSaid,
        "503 upstream connect error or disconnect/reset before headers",
        Noted,
    ),
    (
        "pi 520",
        Pi,
        PiSaid,
        "520 <html><head><title>520</title></head></html>",
        Noted,
    ),
    ("pi terminated", Pi, PiSaid, "terminated", Noted),
    ("pi aborted", Pi, PiSaid, "Request was aborted.", Noted),
    (
        "child terminated",
        OpenCode,
        Child,
        "(unknown): terminated",
        Noted,
    ),
    (
        "child aborted",
        OpenCode,
        Child,
        "(MessageAbortedError): The operation was aborted",
        Noted,
    ),
    (
        "codex 409",
        Codex,
        Stderr,
        "ERROR: unexpected status 409 Conflict: busy, url: https://x/v1/responses",
        Noted,
    ),
    (
        "codex 403 page",
        Codex,
        Stderr,
        "ERROR: unexpected status 403 Forbidden: <html><head><title>Just a moment...</title></head><body>Cloudflare</body></html>, url: https://x",
        Noted,
    ),
    // A transient 4xx, or the request rate, is no refusal of the model either.
    (
        "oc 408",
        OpenCode,
        Event(Some(408)),
        "Request Timeout",
        Noted,
    ),
    ("oc 409", OpenCode, Event(Some(409)), "Conflict", Noted),
    ("oc 425", OpenCode, Event(Some(425)), "Too Early", Noted),
    (
        "child 409",
        OpenCode,
        Child,
        "(unknown; status 409): conflict",
        Noted,
    ),
    ("oc 429", OpenCode, Event(Some(429)), "slow down", Rate),
    (
        "codex 429",
        Codex,
        Stderr,
        "ERROR: exceeded retry limit, last status: 429 Too Many Requests",
        Rate,
    ),
    // What a provider or host says of the model or the account: the run stops.
    ("oc price cap", OpenCode, Printed(0), "", Refused),
    ("oc no route", OpenCode, Printed(1), "", Refused),
    (
        "oc 404",
        OpenCode,
        Event(Some(404)),
        "model not found",
        Refused,
    ),
    (
        "oc 401",
        OpenCode,
        Event(Some(401)),
        "invalid x-api-key",
        Refused,
    ),
    (
        "oc 403",
        OpenCode,
        Event(Some(403)),
        "This model is not available for your key",
        Refused,
    ),
    (
        "child cap",
        OpenCode,
        Child,
        "(provider.invalid-request; status 400): No route fits your profile's price cap",
        Refused,
    ),
    (
        "child no route",
        OpenCode,
        Child,
        "(provider.no-route): Model unavailable: x/y",
        Refused,
    ),
    (
        "codex unsupported",
        Codex,
        Stderr,
        "hook: SessionStart Failed\nERROR: The 'nosuch' model is not supported when using Codex with a ChatGPT account.",
        Refused,
    ),
    (
        "codex 404",
        Codex,
        Stderr,
        "ERROR: unexpected status 404 Not Found: The model `x` does not exist, url: https://x",
        Refused,
    ),
    (
        "codex 400",
        Codex,
        Stderr,
        "ERROR: unexpected status 400 Bad Request: unsupported parameter, url: https://x",
        Refused,
    ),
    (
        "codex login",
        Codex,
        Stderr,
        "ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: x",
        Refused,
    ),
    (
        "pi not found",
        Pi,
        Stderr,
        "Error: Model \"nosuch/x\" not found. Use --list-models to see available models.",
        Refused,
    ),
    (
        "pi 404",
        Pi,
        PiSaid,
        r#"404: {"message":"model not found"}"#,
        Refused,
    ),
    (
        "pi login",
        Pi,
        Stderr,
        "No API key found for openai.",
        Refused,
    ),
    // The status is the provider's, as the host marks it, never a number the words quote; a mark
    // past a long message still counts; only a proxy's page is no word on the model.
    ("oc long cap", OpenCode, Event(Some(400)), LONG_CAP, Refused),
    (
        "oc quotes 404",
        OpenCode,
        Event(Some(502)),
        "upstream returned status 404 for the route",
        Noted,
    ),
    (
        "child quotes 404",
        OpenCode,
        Child,
        "(unknown; status 502): upstream said status 404",
        Noted,
    ),
    (
        "codex quotes 404",
        Codex,
        Stderr,
        "ERROR: unexpected status 503 Service Unavailable: upstream status 404, url: https://x",
        Noted,
    ),
    (
        "pi quotes 404",
        Pi,
        PiSaid,
        "503 upstream answered status 404",
        Noted,
    ),
    (
        "oc names cloudflare",
        OpenCode,
        Event(Some(404)),
        r#"{"error":"model x is not served by Cloudflare Workers AI"}"#,
        Refused,
    ),
    (
        "oc words end in a status",
        OpenCode,
        Event(None),
        "Upstream error (status 404)",
        Noted,
    ),
    (
        "oc words end in a type",
        OpenCode,
        Event(None),
        "Upstream error (provider.no-route)",
        Noted,
    ),
    (
        "oc type alone",
        OpenCode,
        Raw,
        r#"{"type":"error","error":{"type":"provider.no-route"}}"#,
        Refused,
    ),
    (
        "child bare quotes 404",
        OpenCode,
        Child,
        "(unknown): upstream returned status 404",
        Noted,
    ),
    (
        "child bare ends in a status",
        OpenCode,
        Child,
        "(unknown): Upstream error (status 404)",
        Noted,
    ),
    // The account: the stop a limit makes.
    (
        "codex balance",
        Codex,
        Stderr,
        "ERROR: unexpected status 402 Payment Required: Insufficient Balance, url: x",
        Limit,
    ),
    (
        "pi balance",
        Pi,
        PiSaid,
        r#"402: {"message":"Insufficient Balance","type":"insufficient_balance_error"}"#,
        Limit,
    ),
];

/// The failure `form` says with `words`, and what the host marked apart from them.
fn failure(form: Form, words: &str) -> (Result<AgentReply, AgentError>, Vec<Marks>) {
    match form {
        Event(status) => {
            let mut error = serde_json::json!({"type": "unknown", "message": words});
            if let Some(s) = status {
                error["status"] = s.into();
            }
            opencode_said(&serde_json::json!({"type": "error", "error": error}).to_string())
        }
        Raw => opencode_said(words),
        Printed(i) => opencode_said(super::tests::REFUSED.lines().nth(i).unwrap_or_default()),
        Child => (
            Err(AgentError::Failed {
                subtype: format!("the child session failed {words}"),
            }),
            Vec::new(),
        ),
        PiSaid => (quit("", &[words.to_owned()]), Vec::new()),
        Stderr => (quit(words, &[]), Vec::new()),
    }
}

#[test]
fn a_probe_stops_the_run_only_on_a_clear_refusal() {
    let wrong: Vec<String> = ROWS
        .iter()
        .filter_map(|&(name, kind, form, words, want)| {
            let (outcome, marks) = failure(form, words);
            let got = judged(&host(kind), &outcome, &marks);
            (kind_of(&got) != Some(want)).then(|| format!("{name}: want {want:?}, got {got:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
