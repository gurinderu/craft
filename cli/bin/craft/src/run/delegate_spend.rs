//! What a delegated task's reply line says it spent (realm @nick/craft, node #904): `tokens
//! {input, output, cache_read, cache_write}`, each a whole number of tokens, and `cost_usd`, a
//! non-negative price, as the OpenCode plugin reads them from its child session's records
//! (`integrations/opencode/plugin/child-spend.ts`). Numbers only, kept for the run's task ledger
//! and never for a prompt; anything else — absent, as an older plugin or 1.x sends, or malformed —
//! is unknown, never zero (#892).

use craft_agent::Usage;
use serde_json::Value;

/// The tokens, when every count is a whole number of tokens.
pub(super) fn tokens_of(v: &Value) -> Option<Usage> {
    let n = |k: &str| v.get(k).and_then(Value::as_u64);
    Some(Usage {
        input: n("input")?,
        output: n("output")?,
        cache_read: n("cache_read")?,
        cache_write: n("cache_write")?,
    })
}

/// The price, when it is a non-negative number.
pub(super) fn cost_of(v: &Value) -> Option<f64> {
    v.as_f64().filter(|c| *c >= 0.0)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn whole_counts_are_tokens_and_anything_else_is_unknown() {
        let all = json!({"input": 1, "output": 2, "cache_read": 3, "cache_write": 4});
        assert_eq!(
            tokens_of(&all),
            Some(Usage {
                input: 1,
                output: 2,
                cache_read: 3,
                cache_write: 4
            })
        );
        for part in ["input", "output", "cache_read", "cache_write"] {
            for bad in [json!(null), json!(-1), json!(1.5), json!("1")] {
                let mut v = all.clone();
                v[part] = bad.clone();
                assert_eq!(tokens_of(&v), None, "{part}: {bad}");
            }
            let mut v = all.clone();
            v.as_object_mut().unwrap().remove(part);
            assert_eq!(tokens_of(&v), None, "{part} missing");
        }
        assert_eq!(tokens_of(&json!(null)), None);
        assert_eq!(tokens_of(&json!([1, 2, 3, 4])), None);
    }

    #[test]
    fn a_non_negative_number_is_a_price_and_anything_else_is_unknown() {
        assert_eq!(cost_of(&json!(0.5)), Some(0.5));
        assert_eq!(
            cost_of(&json!(0)),
            Some(0.0),
            "a zero the host said is kept"
        );
        for bad in [json!(-0.01), json!("0.5"), json!(null), json!({})] {
            assert_eq!(cost_of(&bad), None, "{bad}");
        }
    }
}
