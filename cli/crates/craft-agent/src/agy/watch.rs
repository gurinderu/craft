//! Start-of-stderr detector for unauthenticated `agy` login prompts.
//! Checks only the first non-empty stderr line and ignores the rest in O(1).

const LOGIN_REQUIRED: &str = "authentication required; run 'agy login' to sign in";

fn starts_with_ascii_ci(text: &str, prefix: &str) -> bool {
    text.as_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

fn login_prompt_line(line: &str) -> bool {
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    starts_with_ascii_ci(
        line,
        "authentication required. please visit the url to log in:",
    ) || starts_with_ascii_ci(line, "waiting for authentication (timeout ")
}

fn is_blank_line(line: &str) -> bool {
    line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .is_empty()
}

/// Incremental start-of-stderr scanner for `agy`'s interactive login prompt.
#[derive(Default)]
pub(super) struct LoginWatch {
    pending: Vec<u8>,
    done: bool,
}

impl LoginWatch {
    /// Feed newly received stderr bytes; returns the static abort reason if the
    /// first non-empty line is a column-0 login prompt.
    pub(super) fn push(&mut self, chunk: &[u8]) -> Option<&'static str> {
        if self.done {
            return None;
        }
        for part in chunk.split_inclusive(|&b| matches!(b, b'\n' | b'\r')) {
            if let Some(body) = part
                .strip_suffix(b"\n")
                .or_else(|| part.strip_suffix(b"\r"))
            {
                self.pending.extend_from_slice(body);
                let buf = std::mem::take(&mut self.pending);
                let aborted = self.first_line(&String::from_utf8_lossy(&buf));
                if self.done {
                    return aborted;
                }
            } else {
                self.pending.extend_from_slice(part);
            }
        }
        None
    }

    fn first_line(&mut self, line: &str) -> Option<&'static str> {
        if is_blank_line(line) {
            return None;
        }
        self.done = true;
        login_prompt_line(line).then_some(LOGIN_REQUIRED)
    }
}

#[cfg(test)]
#[path = "watch_tests.rs"]
mod tests;
