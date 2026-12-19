//! Where a tag ends: the HTML tokenizer's tag states. A quote opens only an
//! attribute value; anywhere else `'` and `"` are text, and `>` ends the tag.

#[derive(Clone, Copy)]
enum State {
    Tag,
    // Before an attribute name, also after a value or a slash.
    Before,
    // An attribute name and the space after it.
    Name,
    // After `=`, before the value's first character.
    Value,
    Quoted(char),
    Unquoted,
}

fn white(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | '\x0c')
}

// One character's step. A value keeps its own characters, a slash among them.
fn next(state: State, c: char) -> State {
    match (state, c) {
        (State::Quoted(q), _) if q == c => State::Before,
        (State::Quoted(_), _) => state,
        (State::Value, '\'' | '"') => State::Quoted(c),
        (State::Value, _) if white(c) => State::Value,
        (State::Unquoted, _) if white(c) => State::Before,
        (State::Value | State::Unquoted, _) => State::Unquoted,
        (_, '/') => State::Before,
        (State::Name, '=') => State::Value,
        (State::Tag, _) if white(c) => State::Before,
        (State::Before | State::Name, _) if white(c) => state,
        (State::Tag, _) => State::Tag,
        (State::Before | State::Name, _) => State::Name,
    }
}

/// The text after the tag's `>`, and whether a slash just before it closed
/// the tag. `<!` and `<?` open a bogus comment or a doctype: the first `>`.
fn close(text: &str) -> Option<(&str, bool)> {
    if text
        .strip_prefix('/')
        .unwrap_or(text)
        .starts_with(['!', '?'])
    {
        return text.split_once('>').map(|(_, rest)| (rest, false));
    }
    let mut state = State::Tag;
    let mut slash = false;
    for (at, c) in text.char_indices() {
        if c == '>' && !matches!(state, State::Quoted(_)) {
            return Some((text.split_at(at + 1).1, slash));
        }
        state = next(state, c);
        slash = c == '/' && matches!(state, State::Before);
    }
    None
}

pub(super) fn tag_end(text: &str) -> Option<&str> {
    close(text).map(|(rest, _)| rest)
}

/// A token from its name to its `>` is self-closed.
pub(super) fn self_closed(token: &str) -> bool {
    close(token).is_some_and(|(_, slash)| slash)
}
