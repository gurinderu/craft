//! The wait a provider's refusal for its request rate asks for, when it names one (realm
//! @nick/craft, node #889).

use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;

use super::compiled;

/// A number of milliseconds, then one with its unit (seconds when it names none).
static HINT_MS: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)\bretry[-_ ]?after[-_ ]?ms\W{0,3}(\d+(?:\.\d+)?)").ok());
static HINTS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    compiled(&[
        r"(?i)\bretry[-_ ]?after\W{0,3}(\d+(?:\.\d+)?)\s*(ms|milliseconds?|s|secs?|seconds?|m|mins?|minutes?)?\b",
        r"(?i)\b(?:try again|retry) in (\d+(?:\.\d+)?)\s*(ms|milliseconds?|s|secs?|seconds?|m|mins?|minutes?)\b",
    ])
});

/// A wait in hours, minutes and seconds together, as a provider writes it: "try again in 1m30s",
/// "6m0s", "1h2m3s", "1m 30s", "1 minute 30 seconds" — at least hours or minutes, so "28ms" and
/// "20s" are the single units'.
static HINT_HMS: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)\b(?:try again|retry) in ",
        r"(?:(\d+)\s*h(?:ours?|rs?)?\s*)?",
        r"(?:(\d+)\s*m(?:in(?:ute)?s?)?\s*)?",
        r"(?:(\d+(?:\.\d+)?)\s*s(?:ec(?:ond)?s?)?)?\b",
    ))
    .ok()
});

/// The wait "try again in 1m30s" names, read by [`HINT_HMS`]: the first such phrase that names
/// hours or minutes, a bare "retry in" before it passed over; `None` when none does.
fn hms_of(text: &str) -> Option<Duration> {
    HINT_HMS.as_ref()?.captures_iter(text).find_map(|c| {
        let part = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok());
        let (h, m) = (part(1), part(2));
        if h.is_none() && m.is_none() {
            return None;
        }
        let secs = h.unwrap_or(0.0) * 3600.0 + m.unwrap_or(0.0) * 60.0 + part(3).unwrap_or(0.0);
        Duration::try_from_secs_f64(secs).ok()
    })
}

/// How many seconds one of `unit` is.
fn seconds_in(unit: &str) -> f64 {
    match unit.to_ascii_lowercase().as_str() {
        "ms" | "millisecond" | "milliseconds" => 0.001,
        "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
        _ => 1.0,
    }
}

/// The wait `text` asks for: a `Retry-After` (`retry_after`, `retry-after-ms`) or a "try again in
/// N s" (or "1m30s"); `None` when it names none. The pace caps it (`craft_agent::pace::HINT_CAP`).
pub(crate) fn retry_hint(text: &str) -> Option<Duration> {
    let number = |s: &str| s.parse::<f64>().ok();
    // A number of milliseconds past any wait falls through to the hints beside it.
    if let Some(wait) = HINT_MS
        .as_ref()
        .and_then(|re| re.captures(text))
        .and_then(|c| number(c.get(1)?.as_str()))
        .and_then(|ms| Duration::try_from_secs_f64(ms / 1000.0).ok())
    {
        return Some(wait);
    }
    if let Some(wait) = hms_of(text) {
        return Some(wait);
    }
    HINTS.iter().find_map(|re| {
        let c = re.captures(text)?;
        let n = number(c.get(1)?.as_str())?;
        let unit = c.get(2).map_or(1.0, |u| seconds_in(u.as_str()));
        Duration::try_from_secs_f64(n * unit).ok()
    })
}
