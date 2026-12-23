//! How a round after an incomplete one says what each lens read, under its plan's line.

use std::collections::BTreeMap;

use super::Narrow;
use crate::plain;
use crate::rounds::lens_and_slice;

/// The report's lines on the lenses of `profile` in a round some lens of which read less than its
/// range, `whose` naming the profile when the run has several: those not sent, those sent over what
/// changed since they were read, and those that read the whole range, each with why.
pub(crate) fn lines(narrow: &Narrow, profile: &str, whose: &str) -> String {
    if !narrow.narrowed() {
        return String::new();
    }
    let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |key: &str, how: String| {
        if let Some(lens) = lens_and_slice(profile, key) {
            by.entry(how).or_default().push(plain::visible(lens));
        }
    };
    for (key, s) in &narrow.starts {
        let commit: String = s.commit.chars().take(12).collect();
        let how = if s.files.is_empty() {
            format!(
                "Not sent{whose}, already read in round {}, nothing of theirs changed since",
                s.round
            )
        } else {
            format!(
                "Read only what changed since `{commit}`{whose}, the rest already read in round {}",
                s.round
            )
        };
        add(key, how);
    }
    for (key, why) in &narrow.whole {
        add(
            key,
            format!("Read the whole range{whose}, as {}", plain::line(why)),
        );
    }
    by.into_iter()
        .map(|(how, lenses)| format!("{how}: {}.\n", lenses.join(", ")))
        .collect()
}
