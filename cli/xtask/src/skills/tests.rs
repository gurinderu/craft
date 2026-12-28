use super::Patterns;
use super::frontmatter::Keys;

mod access;
mod launch;
mod lint;
mod manifests;
mod refs;
mod run;

fn parse(src: &str) -> Option<Keys> {
    Patterns::new().unwrap().frontmatter.parse(src)
}

fn get(keys: Option<&Keys>, key: &str) -> Option<String> {
    keys.and_then(|k| k.get(key)).cloned()
}

#[test]
fn reads_inline_scalars() {
    let keys = parse("---\nname: rust-reviewer\nmodel: opus\n---\nbody");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("rust-reviewer"));
    assert_eq!(get(keys.as_ref(), "model").as_deref(), Some("opus"));
}

#[test]
fn collapses_a_folded_block_scalar_and_a_colon_inside_it_is_no_key() {
    let keys = parse("---\nname: x\ndescription: >-\n  first line\n  second line\n---\n");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("x"));
    assert_eq!(
        get(keys.as_ref(), "description").as_deref(),
        Some("first line second line")
    );
    let colon = parse("---\nname: x\ndescription: >-\n  Triggers: review, audit\n---\n");
    assert_eq!(
        get(colon.as_ref(), "description").as_deref(),
        Some("Triggers: review, audit")
    );
}

#[test]
fn no_block_or_one_that_does_not_open_the_file_is_none() {
    assert_eq!(parse("# just a heading\n"), None);
    assert_eq!(parse("intro\n---\nname: x\n---\n"), None);
}

#[test]
fn lines_before_the_first_key_belong_to_none_and_an_empty_block_has_none() {
    assert_eq!(parse("---\n# a comment\n---\n"), Some(Keys::new()));
    assert_eq!(
        parse("---\n  stray\nname: x\n---\n"),
        Some(Keys::from([("name".to_owned(), "x".to_owned())]))
    );
}

#[test]
fn whitespace_collapses_to_one_space_and_a_trailing_blank_line_leaves_none() {
    let keys = parse("---\nname: a   b\ndescription: >-\n  first\n\n---\n");
    assert_eq!(get(keys.as_ref(), "name").as_deref(), Some("a b"));
    assert_eq!(get(keys.as_ref(), "description").as_deref(), Some("first"));
    let crlf = parse("---\r\nname: a\r\ndescription: >-\r\n  one\r\n  two\r\n---\r\n");
    assert_eq!(
        get(crlf.as_ref(), "description").as_deref(),
        Some("one two")
    );
}

#[test]
fn only_a_bare_block_indicator_is_dropped() {
    let desc = |v: &str| {
        get(
            parse(&format!("---\ndescription: {v}\n  more\n---\n")).as_ref(),
            "description",
        )
    };
    assert_eq!(desc(">").as_deref(), Some("more"));
    assert_eq!(desc("|+").as_deref(), Some("more"));
    assert_eq!(desc("|-").as_deref(), Some("more"));
    assert_eq!(desc(">weird").as_deref(), Some(">weird more"));
    assert_eq!(desc("x >").as_deref(), Some("x > more"));
    assert_eq!(desc(">++").as_deref(), Some(">++ more"));
}
