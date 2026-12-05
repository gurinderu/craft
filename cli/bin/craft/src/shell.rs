//! A shell command's words, as the PR-reply hook and the judgement of a refused tool use read them:
//! quotes removed, the command cut into simple commands at `;`, `&`, `|`, a newline and
//! parentheses; a redirection with its target, a here-document's body and a comment make no word.
//! No expansion, no nesting: a command substitution inside double quotes stays in its word.

use std::iter::Peekable;
use std::str::Chars;

mod redirect;

use redirect::Skip;

/// The simple commands of `command`, each its words.
pub fn segments(command: &str) -> Vec<Vec<String>> {
    let mut lexer = Lexer::default();
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        lexer.take(c, &mut chars);
    }
    lexer.cut();
    lexer.segments
}

#[derive(Default)]
struct Lexer {
    segments: Vec<Vec<String>>,
    words: Vec<String>,
    word: String,
    /// Whether a word is open, an empty quoted one (`''`) included.
    started: bool,
    /// Whether the open word has a quoted or escaped part: then it is no file descriptor.
    quoted: bool,
    skip: Option<Skip>,
    /// The here-documents whose bodies start after this line: delimiter and `strip`.
    bodies: Vec<(String, bool)>,
}

type Rest<'a> = Peekable<Chars<'a>>;

impl Lexer {
    fn take(&mut self, c: char, chars: &mut Rest<'_>) {
        match c {
            '\'' => {
                self.quote();
                self.word.extend(chars.by_ref().take_while(|&d| d != '\''));
            }
            '"' => self.double_quoted(chars),
            // A backslash before a newline joins the lines and makes no word.
            '\\' => {
                if let Some(d) = chars.next().filter(|&d| d != '\n') {
                    self.quote();
                    self.word.push(d);
                }
            }
            '#' if !self.started => while chars.next_if(|&d| d != '\n').is_some() {},
            '<' | '>' => self.redirect(c, chars),
            '&' if chars.peek() == Some(&'>') => self.redirect(c, chars),
            '\n' => {
                self.cut();
                self.skip_bodies(chars);
            }
            ';' | '&' | '|' | '(' | ')' => self.cut(),
            c if c.is_whitespace() => self.end_word(),
            c => {
                self.started = true;
                self.word.push(c);
            }
        }
    }

    fn quote(&mut self) {
        self.started = true;
        self.quoted = true;
    }

    fn end_word(&mut self) {
        self.quoted = false;
        if !std::mem::take(&mut self.started) {
            return;
        }
        let word = std::mem::take(&mut self.word);
        match self.skip.take() {
            None => self.words.push(word),
            Some(Skip::Target) => {}
            Some(Skip::Delimiter { strip }) => self.bodies.push((word, strip)),
        }
    }

    fn cut(&mut self) {
        self.end_word();
        self.skip = None;
        if !self.words.is_empty() {
            self.segments.push(std::mem::take(&mut self.words));
        }
    }

    /// The rest of a double-quoted part: a backslash keeps only `"`, `\`, `$` and a backquote.
    fn double_quoted(&mut self, chars: &mut Rest<'_>) {
        self.quote();
        while let Some(d) = chars.next() {
            match d {
                '"' => return,
                '\\' => {
                    if let Some(e) = chars.next() {
                        if !matches!(e, '"' | '\\' | '$' | '`') {
                            self.word.push('\\');
                        }
                        self.word.push(e);
                    }
                }
                d => self.word.push(d),
            }
        }
    }
}
