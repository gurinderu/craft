//! Which of a wrapper's options take the next word as their value (realm @nick/craft, node #838).

/// The options of a wrapper that take the next word as their value; any other flag takes none.
const VALUED: [(&str, &[&str]); 10] = [
    (
        "sudo",
        &[
            "-u",
            "-g",
            "-C",
            "-D",
            "-h",
            "-p",
            "-r",
            "-R",
            "-t",
            "-T",
            "-U",
            "--user",
            "--group",
            "--close-from",
            "--chdir",
            "--host",
            "--prompt",
            "--role",
            "--chroot",
            "--type",
            "--command-timeout",
            "--other-user",
        ],
    ),
    ("doas", &["-u", "-C"]),
    (
        "env",
        &["-u", "-C", "-S", "--unset", "--chdir", "--split-string"],
    ),
    ("timeout", &["-s", "-k", "--signal", "--kill-after"]),
    ("nice", &["-n", "--adjustment"]),
    (
        "ionice",
        &[
            "-c",
            "-n",
            "-p",
            "-P",
            "-u",
            "--class",
            "--classdata",
            "--pid",
            "--pgid",
            "--uid",
        ],
    ),
    (
        "stdbuf",
        &["-i", "-o", "-e", "--input", "--output", "--error"],
    ),
    ("exec", &["-a"]),
    (
        "xargs",
        &[
            "-I",
            "-n",
            "-P",
            "-d",
            "-L",
            "-s",
            "-E",
            "-a",
            "--max-args",
            "--max-procs",
            "--delimiter",
            "--arg-file",
            "--max-chars",
            "--process-slot-var",
        ],
    ),
    ("time", &["-o", "-f", "--output", "--format"]),
];

/// Whether the wrapper `by` takes the word after its option `flag` as that option's value. In a
/// cluster of short options (`-Eu`) the first one that takes a value takes the rest of the cluster,
/// or the next word when it is the cluster's last letter.
pub(super) fn valued(by: &str, flag: &str) -> bool {
    if takes(by, flag) {
        return true;
    }
    let Some(letters) = flag.strip_prefix('-').filter(|l| !l.starts_with('-')) else {
        return false;
    };
    letters
        .char_indices()
        .find(|&(_, c)| takes(by, &format!("-{c}")))
        .is_some_and(|(at, c)| at + c.len_utf8() == letters.len())
}

fn takes(by: &str, flag: &str) -> bool {
    VALUED
        .iter()
        .any(|(w, flags)| *w == by && flags.contains(&flag))
}
