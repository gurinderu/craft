//! An arithmetic expansion, `$((…))`: one part of a word up to its closing parentheses, so its
//! `<<` is a shift, not a here-document, and its parentheses cut nothing.

use super::{Lexer, Rest};

/// Whether `$` starts an arithmetic expansion: `((` follows it.
pub(super) fn opens(chars: &Rest<'_>) -> bool {
    let mut ahead = chars.clone();
    ahead.next() == Some('(') && ahead.next() == Some('(')
}

impl Lexer {
    /// `$((…))` into the open word, up to the parenthesis that closes the first, or to the end.
    pub(super) fn arithmetic(&mut self, chars: &mut Rest<'_>) {
        self.started = true;
        self.word.push('$');
        let mut depth = 0_usize;
        for d in chars.by_ref() {
            self.word.push(d);
            match d {
                '(' => depth += 1,
                ')' => depth = depth.saturating_sub(1),
                _ => continue,
            }
            if depth == 0 {
                return;
            }
        }
    }
}
