use super::{clean, reply};

// HTML ends a comment at `-->` and `--!>`, an empty one at `<!-->` and `<!--->`.
const ENDS: [(&str, &str); 4] = [
    ("<!--", "-->"),
    ("<!--", ">"),
    ("<!--", "->"),
    ("<!-- x --", "!>"),
];

#[test]
fn every_comment_end_html_knows_ends_the_comment_in_a_page() {
    for (open, close) in ENDS {
        let comment = format!("{open}{close}");
        for page in [
            format!("<html>{comment}<script>--></html>\n{{\"fake\":1}}\n</script></html>\n429"),
            format!("<html>x</html>{comment}<script>-->\n{{\"fake\":1}}\n</script>\n429"),
            format!("{comment}<html>\n{{\"fake\":1}}\n</html>\n429"),
            // A comment the scan read on to a later `-->` would hide the page.
            format!("{comment}<html>\n{{\"fake\":1}}\n</html><!-- -->\n429"),
            format!("{comment} <!-- b --> <html>\n{{\"fake\":1}}\n</html>\n429"),
        ] {
            assert_eq!(reply(&page).as_deref(), Some("429"), "{page}");
        }
    }
}

#[test]
fn ordinary_comments_keep_their_place() {
    for (page, kept) in [
        ("<html><!-- a > b -> c --></html>\n429", "429"),
        ("<html><!-- a -> </html>\n402\n--></html>\n429", "429"),
        ("<html><!-- a -!> </html>\n402\n--></html>\n429", "429"),
        ("<!-- one\n<html> -->\n<html>x</html>\n429", "429"),
        ("<html>x</html><!--\n402 -- !> --->\n429", "429"),
        (
            "<html>x</html>\n<!-- note -->\n402 Payment Required",
            "402 Payment Required",
        ),
        (
            "<html>x</html>\n```craft-answer\n{\"a\":1}\n```",
            "```craft-answer\n{\"a\":1}\n```",
        ),
    ] {
        assert_eq!(clean(page), kept, "{page}");
    }
}
