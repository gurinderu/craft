//! A shell command's words, as far as the PR-reply check needs them: quotes removed, the command
//! cut into simple commands at `;`, `&`, `|`, a newline and parentheses. No expansion, no
//! here-document, no nesting: a word it reads wrong is a miss the hook lets through, or a hit that
//! only costs a question to GitHub.

/// The simple commands of `command`, each its words.
pub fn segments(command: &str) -> Vec<Vec<String>> {
    let mut lexer = Lexer::default();
    let mut chars = command.chars();
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                lexer.started = true;
                lexer.word.extend(chars.by_ref().take_while(|&d| d != '\''));
            }
            '"' => lexer.double_quoted(&mut chars),
            '\\' => {
                lexer.started = true;
                lexer.word.extend(chars.next().filter(|&d| d != '\n'));
            }
            ';' | '&' | '|' | '\n' | '(' | ')' => lexer.cut(),
            c if c.is_whitespace() => lexer.end_word(),
            c => {
                lexer.started = true;
                lexer.word.push(c);
            }
        }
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
}

impl Lexer {
    fn end_word(&mut self) {
        if std::mem::take(&mut self.started) {
            self.words.push(std::mem::take(&mut self.word));
        }
    }

    fn cut(&mut self) {
        self.end_word();
        if !self.words.is_empty() {
            self.segments.push(std::mem::take(&mut self.words));
        }
    }

    /// The rest of a double-quoted part: a backslash keeps only `"`, `\`, `$` and a backquote.
    fn double_quoted(&mut self, chars: &mut std::str::Chars<'_>) {
        self.started = true;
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
