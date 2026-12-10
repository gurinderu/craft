use std::time::Duration;

use super::super::{MAX_CANDIDATES, MAX_INNER, candidates};
use super::names;

/// A path with a space in it, numbered: only reading the command it is substituted in finds it.
fn spaced(n: usize) -> String {
    format!("/home/u/my runs/{n}.md")
}

/// `n` commands substituted side by side, the `i`-th reading `spaced(i)` after `fill` quoted words,
/// each with a space in it, so that only reading that command gives them.
fn substituted(n: usize, fill: usize) -> String {
    let parts: Vec<String> = (1..=n)
        .map(|i| {
            let words: Vec<String> = (0..fill).map(|w| format!("'w{i}x{w} y'")).collect();
            format!("\"$(cat {} '{}')\"", words.join(" "), spaced(i))
        })
        .collect();
    format!("echo {}", parts.join(" "))
}

/// The first [`MAX_INNER`] commands inside a target are read, the next one not.
#[test]
fn the_commands_inside_are_read_up_to_the_bound() {
    let target = substituted(MAX_INNER + 1, 0);
    assert!(names(&target, &spaced(1)));
    assert!(names(&target, &spaced(MAX_INNER)));
    assert!(!names(&target, &spaced(MAX_INNER + 1)));
}

/// The commands inside a target add at most [`MAX_CANDIDATES`]; the target's own words are never
/// cut, however many.
#[test]
fn the_commands_inside_add_candidates_up_to_the_bound() {
    let target = substituted(3, 200);
    assert!(names(&target, "w1x0 y"));
    assert!(!names(&target, "w3x199 y"));
    assert!(names(&target, &spaced(1)));
    assert!(names(&target, &spaced(2)));
    assert!(!names(&target, &spaced(3)));

    let long = format!(
        "{} cat '{}'",
        (0..2 * MAX_CANDIDATES)
            .map(|w| format!("w{w}"))
            .collect::<Vec<_>>()
            .join(" "),
        spaced(0)
    );
    assert!(names(&long, &spaced(0)));
}

/// The least CPU time of five readings of `target`.
fn fastest(target: &str) -> Duration {
    (0..5)
        .map(|_| crate::run::cpu::timed(|| std::hint::black_box(candidates(target))).1)
        .min()
        .unwrap()
}

/// A target that substitutes thousands of commands, each inside the last, is read in bounded work:
/// timed against the same target a tenth as deep, each the least CPU time of five, which the
/// host's other work does not stretch. Work linear in the target keeps the ratio near ten (9.9 to
/// 13 measured); a reading that goes over the target again at each depth makes it near a hundred,
/// past the bound of forty.
#[test]
fn thousands_of_nested_substitutions_are_read_fast() {
    let shapes: [fn(usize) -> String; 4] = [
        |n| format!("echo \"{}\"", "$(".repeat(n)),
        |n| format!("echo \"{}\"", "$(cat x ".repeat(n)),
        |n| format!("echo \"{}\"", "`".repeat(n)),
        |n| "bash -c \"".repeat(n * 2 / 5),
    ];
    for shape in shapes {
        let (deep, shallow) = (shape(5000), shape(500));
        let (long, short) = (fastest(&deep), fastest(&shallow));
        assert!(
            long < short * 40,
            "{} bytes took {long:?}, {} bytes {short:?}",
            deep.len(),
            shallow.len()
        );
        let found = candidates(&deep);
        assert!(found.len() < 2 * MAX_CANDIDATES, "{}", found.len());
    }
}
