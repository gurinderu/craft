//! How a sibling pair is said: its NDJSON line and its line of text.

use craft_store::js::{Js, Obj, number_text};

use super::Sibling;

fn cost_js(c: Option<f64>) -> Js {
    c.map_or(Js::Null, Js::Num)
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a finding count is far below 2^52"
)]
fn count(n: usize) -> Js {
    Js::Num(n as f64)
}

/// A sibling pair as its NDJSON line.
pub(in crate::runs::pairs) fn json(s: &Sibling) -> Obj {
    let carried = s
        .carried
        .map_or(Js::Null, |(a, b)| Js::Arr(vec![count(a), count(b)]));
    Obj::new()
        .with("section", Js::str("siblingPair"))
        .with("project", Js::str(s.project.as_str()))
        .with("branch", Js::str(s.branch.as_str()))
        .with("head", Js::str(s.head.as_str()))
        .with("priorRound", s.prior_round.clone())
        .with("fromTs", s.from_ts.clone())
        .with("toTs", s.to_ts.clone())
        .with("fromCost", cost_js(s.from_cost))
        .with("toCost", cost_js(s.to_cost))
        .with("both", count(s.both))
        .with("onlyFirst", count(s.only_first))
        .with("onlySecond", count(s.only_second))
        .with("carried", carried)
}

/// A sibling pair in words, the branch and project spelled (realm @nick/craft, node #884).
pub(in crate::runs::pairs) fn text(s: &Sibling) -> String {
    let cost = |c: Option<f64>| c.map_or_else(|| "unknown".to_owned(), number_text);
    let carried = s.carried.map_or_else(
        || {
            "the prior round's record is not in the store, so its carried rows are counted too"
                .to_owned()
        },
        |(a, b)| format!("carried from the prior round {a} and {b}"),
    );
    format!(
        "{} ({}) siblings on {} from round {}: findings in both {}, only the first {}, only the second {} (by ledger identity; {carried}); cost {} → {}",
        craft_review::plain::visible(&s.branch),
        craft_review::plain::visible(&s.project),
        craft_review::plain::visible(s.head.get(..12).unwrap_or(&s.head)),
        craft_review::plain::visible(&s.prior_round.to_js_text().to_utf8_lossy()),
        s.both,
        s.only_first,
        s.only_second,
        cost(s.from_cost),
        cost(s.to_cost)
    )
}
