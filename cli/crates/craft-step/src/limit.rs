//! The line every task's prompt ends with: its time limit, as its kind's deadline sets it for every
//! host ([`crate::claude::plan::deadline_ms`]), so its agent knows the bound it works within.

use crate::claude::plan::deadline_ms;

/// The time limit of a task of `kind`, as the line its prompt file ends with.
#[must_use]
pub fn line(kind: &str) -> String {
    let minutes = deadline_ms(Some(kind)) / 60_000;
    format!(
        "\n\nTIME LIMIT: {minutes} minutes for this task, counted from its start; past that it is abandoned and its answer is lost.\n"
    )
}

#[cfg(test)]
mod tests {
    use super::line;

    #[test]
    fn each_kind_is_told_the_minutes_its_deadline_gives_it() {
        for (kind, minutes) in [
            ("scout", 15),
            ("recall", 15),
            ("touched", 15),
            ("lens", 90),
            ("dimension", 90),
            ("verify", 30),
            ("validate", 30),
        ] {
            let l = line(kind);
            assert!(
                l.contains(&format!("TIME LIMIT: {minutes} minutes for this task")),
                "{kind}: {l}"
            );
            assert_eq!(l.trim().lines().count(), 1, "{kind}: one line");
        }
    }
}
