//! Which copy of a re-filed run the retro counts (realm @nick/craft, node #966): of the copies
//! sharing a fold key ([`crate::retro::run_key`]), the newest by its time, compared as the store's
//! text is — UTF-16 code units —, the one read first on a tie.
//!
//! The one rule the store's walk, `craft runs stats`, the library's fold and the parts' ledger
//! owners ([`crate::parts::Parts::owner`]) share: offered the same copies, each picks the same one.
//! A filtered view offers only the copies it keeps.

use std::collections::BTreeMap;

use crate::js::JsString;

/// The copies offered so far, the one counted for each run by its fold key.
#[derive(Debug, Clone)]
pub struct Refiled<V> {
    kept: BTreeMap<String, Kept<V>>,
    offered: usize,
}

#[derive(Debug, Clone)]
struct Kept<V> {
    ts: JsString,
    value: V,
    /// When the run's first copy was offered, for the order runs were first met in.
    first: usize,
}

impl<V> Default for Refiled<V> {
    fn default() -> Self {
        Self {
            kept: BTreeMap::new(),
            offered: 0,
        }
    }
}

impl<V> Refiled<V> {
    /// Offers `value`, a copy of the run `key` filed at `ts`, read after every copy offered before
    /// it: whether a copy of that run was offered already — one copy more is folded.
    pub fn offer(&mut self, key: String, ts: JsString, value: V) -> bool {
        self.offered += 1;
        match self.kept.entry(key) {
            std::collections::btree_map::Entry::Vacant(e) => {
                e.insert(Kept {
                    ts,
                    value,
                    first: self.offered,
                });
                false
            }
            std::collections::btree_map::Entry::Occupied(mut e) => {
                if ts > e.get().ts {
                    let first = e.get().first;
                    e.insert(Kept { ts, value, first });
                }
                true
            }
        }
    }

    /// The copy counted for the run `key`, with its time.
    #[must_use]
    pub fn kept(&self, key: &str) -> Option<(&JsString, &V)> {
        self.kept.get(key).map(|k| (&k.ts, &k.value))
    }

    /// Every run's counted copy with its time, by fold key.
    pub fn into_kept(self) -> impl Iterator<Item = (String, JsString, V)> {
        self.kept.into_iter().map(|(key, k)| (key, k.ts, k.value))
    }

    /// Every run's counted copy, in the order each run's first copy was offered.
    #[must_use]
    pub fn into_first_met(self) -> Vec<V> {
        let mut kept: Vec<Kept<V>> = self.kept.into_values().collect();
        kept.sort_by_key(|k| k.first);
        kept.into_iter().map(|k| k.value).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::Refiled;
    use crate::js::JsString;

    /// The newest copy is counted, the first read of the newest on a tie, whatever order the
    /// others came in; each copy after a run's first is one more folded.
    #[test]
    fn the_newest_copy_is_counted_the_first_read_on_a_tie() {
        let mut r = Refiled::default();
        let ts = |t: &str| JsString::from(t);
        assert!(!r.offer("a".into(), ts("2"), "a2"));
        assert!(r.offer("a".into(), ts("3"), "a3"));
        assert!(r.offer("a".into(), ts("3"), "a3-tie"));
        assert!(r.offer("a".into(), ts("1"), "a1"));
        assert!(!r.offer("b".into(), ts("1"), "b1"));
        assert_eq!(r.kept("a").map(|(_, v)| *v), Some("a3"));
        assert_eq!(r.clone().into_first_met(), ["a3", "b1"]);
        // A run first met before another keeps its place when a newer copy replaces its first.
        assert!(r.offer("b".into(), ts("2"), "b2"));
        assert!(r.offer("a".into(), ts("4"), "a4"));
        assert_eq!(r.clone().into_first_met(), ["a4", "b2"]);
        let keys: Vec<String> = r.into_kept().map(|(k, _, _)| k).collect();
        assert_eq!(keys, ["a", "b"]);
    }

    /// Times are compared as UTF-16 code units, where a character past the Basic Multilingual Plane
    /// sorts below U+FF01 — the order UTF-8 bytes reverse —, whichever copy is offered first.
    #[test]
    fn times_compare_as_utf16_code_units() {
        let (bmp, astral) = (
            "2026-12-10T10-00-00Z\u{ff01}",
            "2026-12-10T10-00-00Z\u{1f600}",
        );
        assert!(
            astral.as_bytes() > bmp.as_bytes(),
            "UTF-8 orders them the other way"
        );
        for order in [[bmp, astral], [astral, bmp]] {
            let mut r = Refiled::default();
            for ts in order {
                r.offer("a".into(), JsString::from(ts), ts);
            }
            assert_eq!(r.kept("a").map(|(_, v)| *v), Some(bmp), "{order:?}");
        }
    }
}
