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

/// How many seconds one of `unit` is.
fn seconds_in(unit: &str) -> f64 {
    match unit.to_ascii_lowercase().as_str() {
        "ms" | "millisecond" | "milliseconds" => 0.001,
        "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
        _ => 1.0,
    }
}

/// The wait `text` asks for: a `Retry-After` (`retry_after`, `retry-after-ms`) or a "try again in
/// N s"; `None` when it names none. The pace caps it (`craft_agent::pace::HINT_CAP`).
pub(crate) fn retry_hint(text: &str) -> Option<Duration> {
    let number = |s: &str| s.parse::<f64>().ok();
    if let Some(ms) = HINT_MS
        .as_ref()
        .and_then(|re| re.captures(text))
        .and_then(|c| number(c.get(1)?.as_str()))
    {
        return Duration::try_from_secs_f64(ms / 1000.0).ok();
    }
    HINTS.iter().find_map(|re| {
        let c = re.captures(text)?;
        let n = number(c.get(1)?.as_str())?;
        let unit = c.get(2).map_or(1.0, |u| seconds_in(u.as_str()));
        Duration::try_from_secs_f64(n * unit).ok()
    })
}
