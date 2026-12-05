//! A redirection, its target and a here-document's body, which make no word of a command.

use super::{Lexer, Rest};

/// What the next word is, after a redirection operator.
pub(super) enum Skip {
    /// The redirection's target: no word.
    Target,
    /// A here-document's delimiter; `strip` for `<<-`, whose lines lose their leading tabs.
    Delimiter { strip: bool },
}

impl Lexer {
    /// A redirection operator starting with `first`: a file descriptor written right before it
    /// (`2>`) is its, not a word, and the word after it is its target, or a here-document's
    /// delimiter.
    pub(super) fn redirect(&mut self, first: char, chars: &mut Rest<'_>) {
        let fd =
            !self.quoted && !self.word.is_empty() && self.word.chars().all(|d| d.is_ascii_digit());
        if fd {
            self.word.clear();
            self.started = false;
        }
        self.end_word();
        let mut op = String::from(first);
        while let Some(d) = chars.next_if(|&d| matches!(d, '<' | '>' | '&' | '|')) {
            op.push(d);
        }
        let strip = op == "<<" && chars.next_if_eq(&'-').is_some();
        self.skip = Some(if op == "<<" {
            Skip::Delimiter { strip }
        } else {
            Skip::Target
        });
    }

    /// The bodies of the here-documents the line just ended opened: each up to its delimiter's
    /// line, or to the end.
    pub(super) fn skip_bodies(&mut self, chars: &mut Rest<'_>) {
        for (delimiter, strip) in std::mem::take(&mut self.bodies) {
            while chars.peek().is_some() {
                let line: String = chars.by_ref().take_while(|&d| d != '\n').collect();
                let line = if strip {
                    line.trim_start_matches('\t')
                } else {
                    &line
                };
                if line == delimiter {
                    break;
                }
            }
        }
    }
}
