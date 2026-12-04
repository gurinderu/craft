//! The command string a shell runs with `-c` or `+c`, as the shell reads its options.

/// The shells whose `-c` and `+c` run a command string.
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// The long options that take the next word as their argument.
const LONG_WITH_ARGUMENT: [&str; 2] = ["--rcfile", "--init-file"];

/// The command string a shell named in a simple command's `words` runs with `-c` or `+c`: past the
/// shell's name, its options read in a row — a cluster of short ones (`-xc`, `+e`), where `o` and
/// `O` each take the next word as their argument, a long one, `--rcfile` and `--init-file` taking
/// theirs — to `--` or `-`, or to the first word that is no option; that word, if a cluster held
/// `c`. None where an odd number of backquotes comes before the shell's name ends: the shell runs
/// inside a backquoted part the shared lexer does not know, whose escapes it misreads — the
/// quote-aware split reads that part as a command of its own.
pub(super) fn shell_command(words: &[String]) -> Option<String> {
    let at = words
        .iter()
        .position(|w| SHELLS.contains(&w.rsplit('/').next().unwrap_or(w)))?;
    let backquotes: usize = words
        .iter()
        .take(at + 1)
        .map(|w| w.matches('`').count())
        .sum();
    if backquotes % 2 == 1 {
        return None;
    }
    let mut rest = words.iter().skip(at + 1);
    let mut runs = false;
    while let Some(word) = rest.next() {
        if word == "--" || word == "-" {
            break;
        }
        let Some((c, arguments)) = option(word) else {
            return runs.then(|| word.clone());
        };
        runs |= c;
        rest.by_ref().take(arguments).for_each(drop);
    }
    rest.next().filter(|_| runs).cloned()
}

/// Whether `word` is an option, and then whether it holds `c` and how many words after it are its
/// arguments.
fn option(word: &str) -> Option<(bool, usize)> {
    if word.starts_with("--") {
        return Some((false, usize::from(LONG_WITH_ARGUMENT.contains(&word))));
    }
    let flags = word.strip_prefix('-').or_else(|| word.strip_prefix('+'))?;
    if flags.is_empty() {
        return None;
    }
    Some((flags.contains('c'), flags.matches(['o', 'O']).count()))
}
