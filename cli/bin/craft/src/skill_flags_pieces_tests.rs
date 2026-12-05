//! A skill's text cut into the commands it names and the prose between them: each fenced command (fences of
//! backticks or tildes, indented or not) and each inline code span, read as a shell would split them.

/// Where a piece of a skill's text belongs: another tool's command (`gh …`, `git …`, by its text), a `craft`
/// command, or prose — whose flags are the skill's `craft <kind> run`'s.
#[derive(Debug, PartialEq)]
pub(super) enum Piece {
    Foreign(String),
    Craft(String),
    Prose(String),
}

/// The words after the craft executable `command` runs: `craft …`, `sh <root>/bin/craft …` (the path quoted or not)
/// or `"$CRAFT_BIN" …`; none when it runs no craft.
pub(super) fn craft_words(command: &str) -> Option<&str> {
    let c = command.trim_start();
    ["craft ", "\"$CRAFT_BIN\" ", "$CRAFT_BIN "]
        .iter()
        .find_map(|exe| c.strip_prefix(exe))
        .or_else(|| {
            ["bin/craft\" ", "bin/craft "]
                .iter()
                .find_map(|exe| c.split_once(exe).map(|(_, rest)| rest))
        })
}

/// What `command` (an inline code span or one fenced command) is.
fn piece_of(command: &str) -> Piece {
    let c = command.trim_start();
    if c.starts_with("gh ") || c.starts_with("git ") {
        Piece::Foreign(c.to_owned())
    } else if craft_words(c).is_some() {
        Piece::Craft(c.to_owned())
    } else {
        Piece::Prose(command.to_owned())
    }
}

/// Whether the fenced `command` ends whole as a shell reads it: outside every quote, and its last line not
/// continued by a backslash. A `#` that opens a word outside quotes comments out the rest of its line, so an
/// apostrophe there (`# don't`) opens nothing; nor does one inside double quotes (`"it's"`).
fn whole(command: &str) -> bool {
    let mut quote: Option<char> = None;
    let mut continued = false;
    for line in command.lines() {
        continued = false;
        let mut chars = line.chars();
        let mut word_start = true;
        while let Some(c) = chars.next() {
            match quote {
                Some('\'') => {
                    if c == '\'' {
                        quote = None;
                    }
                }
                Some(_) => {
                    if c == '\\' {
                        chars.next();
                    } else if c == '"' {
                        quote = None;
                    }
                }
                None => match c {
                    '\'' | '"' => quote = Some(c),
                    '\\' => continued = chars.next().is_none(),
                    '#' if word_start => break,
                    _ => {}
                },
            }
            word_start = c.is_whitespace();
        }
    }
    quote.is_none() && !continued
}

/// The fence `line` opens or closes with: a run of three or more backticks or tildes after any indentation, its
/// mark and length.
fn fence(line: &str) -> Option<(char, usize)> {
    let t = line.trim_start();
    let mark = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let len = t.chars().take_while(|&c| c == mark).count();
    (len >= 3).then_some((mark, len))
}

/// Whether `line` closes the fence `open` opened: a run of its mark at least as long, and nothing else.
fn closes(line: &str, open: (char, usize)) -> bool {
    fence(line)
        .is_some_and(|(m, n)| m == open.0 && n >= open.1 && line.trim().chars().all(|c| c == m))
}

/// `text` cut into pieces — each fenced command, a line and the lines that continue it (`whole`), each inline code
/// span, the prose between them — and what keeps them from being read whole: a code fence never closed, whose
/// commands are still read.
pub(super) fn pieces(text: &str) -> (Vec<Piece>, Vec<String>) {
    let mut out = Vec::new();
    let mut prose = String::new();
    let mut fenced: Option<((char, usize), Vec<String>)> = None;
    for line in text.lines() {
        match (fenced.as_mut(), fence(line)) {
            (None, Some(m)) => fenced = Some((m, Vec::new())),
            (Some((open, _)), Some(_)) if closes(line, *open) => {
                let (_, cmds) = fenced.take().unwrap_or_default();
                out.extend(cmds.iter().map(|c| piece_of(c)));
            }
            (Some((_, cmds)), _) => match cmds.last_mut() {
                Some(last) if !whole(last) => {
                    last.push('\n');
                    last.push_str(line);
                }
                _ => cmds.push(line.to_owned()),
            },
            (None, None) => {
                prose.push_str(line);
                prose.push('\n');
            }
        }
    }
    let mut problems = Vec::new();
    if let Some((_, cmds)) = fenced {
        problems.push("a code fence never closed".to_owned());
        out.extend(cmds.iter().map(|c| piece_of(c)));
    }
    for (i, part) in prose.split('`').enumerate() {
        out.push(if i % 2 == 1 {
            piece_of(part)
        } else {
            Piece::Prose(part.to_owned())
        });
    }
    (out, problems)
}

#[test]
fn a_fenced_command_starts_on_any_line_its_previous_one_does_not_continue() {
    let text = "```sh\n# don't run twice\nCRAFT_BIN=x # it's cached\n\"$CRAFT_BIN\" runs recurring --path a\ngh api graphql -f q='\nx\n' \\\n  --jq '.y'\necho \"it's\"\ncraft runs\n```\n";
    let (got, problems) = pieces(text);
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(
        got[..6],
        [
            Piece::Prose("# don't run twice".to_owned()),
            Piece::Prose("CRAFT_BIN=x # it's cached".to_owned()),
            Piece::Craft("\"$CRAFT_BIN\" runs recurring --path a".to_owned()),
            Piece::Foreign("gh api graphql -f q='\nx\n' \\\n  --jq '.y'".to_owned()),
            Piece::Prose("echo \"it's\"".to_owned()),
            Piece::Craft("craft runs".to_owned()),
        ]
    );
}

#[test]
fn tilde_and_indented_fences_are_fences_and_one_never_closed_is_reported() {
    let craft = Piece::Craft("craft triage run --backend codex".to_owned());
    for text in [
        "~~~sh\ncraft triage run --backend codex\n~~~\n",
        "- Run:\n\n  ```sh\n  craft triage run --backend codex\n  ```\n",
        "````\ncraft triage run --backend codex\n```\n````\n",
    ] {
        let (got, problems) = pieces(text);
        assert_eq!(problems, Vec::<String>::new(), "{text}");
        assert!(got.contains(&craft), "{text}: {got:?}");
        assert!(
            !got.iter()
                .any(|p| matches!(p, Piece::Prose(t) if t.contains("craft "))),
            "{text}"
        );
    }
    let (got, problems) = pieces("Run:\n\n```sh\ncraft triage run --backend codex\n");
    assert_eq!(problems, ["a code fence never closed"]);
    assert!(got.contains(&craft), "its commands still read");
}
