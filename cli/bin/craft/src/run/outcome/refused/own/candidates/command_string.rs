//! The command string a shell runs with `-c`, as the shell reads its options.

/// The shells whose `-c` runs a command string.
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// The long options that take the next word as their argument.
const LONG_WITH_ARGUMENT: [&str; 2] = ["--rcfile", "--init-file"];

/// The command string a shell named in a simple command's `words` runs with `-c`: past the shell's
/// name, its options read in a row — a cluster of short ones (`-xc`, `+e`), where `o` and `O` each
/// take the next word as their argument, a long one, `--rcfile` and `--init-file` taking theirs —
/// to `--` or `-`, or to the first word that is no option; that word, if a cluster held `c`.
pub(super) fn shell_command(words: &[String]) -> Option<String> {
    let mut rest = words
        .iter()
        .skip_while(|w| !SHELLS.contains(&w.rsplit('/').next().unwrap_or(w)));
    rest.next()?;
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
    let c = word.starts_with('-') && flags.contains('c');
    Some((c, flags.matches(['o', 'O']).count()))
}
