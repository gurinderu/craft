use super::{clean, reply};

const FENCE: &str = "```craft-answer\n{\"a\":\"<html>source</html>\"}\n```";

#[test]
fn an_escaped_script_nest_keeps_the_page_to_its_real_end() {
    for script in [
        "<!--<script>\n</script>\"</html>\n{\"fake\":1}\n</script>-->",
        "<!-- <SCRIPT type=x>\n</script></html>\n{\"fake\":1}\n</script >\n-->",
        "<!--<script/>\n</script></html>\n{\"fake\":1}\n</script\n>--->",
        "<!--<script>--><!--<script>\n</script></html>\n{\"fake\":1}\n</script>-->",
        "x</script<b></html>\n{\"fake\":1}\n",
        "<!--<script>a<b-c\n</script></html>\n{\"fake\":1}\n</script>-->",
    ] {
        let page = format!("<html><script>{script}</script></html>");
        for sep in ["\n", "\r\n"] {
            let input = format!("{page}\n{FENCE}").replace('\n', sep);
            assert_eq!(clean(&input), FENCE.replace('\n', sep), "{script}");
        }
    }
}

#[test]
fn an_unfinished_escaped_script_runs_to_the_end() {
    for script in [
        "<!--<script></script>\n402",
        "<!--<script>--><!--<script>\n</script>\n402",
        "<!--</script\n402",
    ] {
        assert_eq!(
            reply(&format!("<html><script>{script}")).as_deref(),
            Some("")
        );
    }
}

#[test]
fn a_script_ends_where_its_states_let_it() {
    for script in [
        "<script>a-->b</script>",
        "<script/>x</script>",
        "<script><!--</script>",
        "<script><!--><script></script>",
        "<script><!---><script></script>",
        "<script><!--<scripts></script>",
        "<script><!--<script></script>--></script>",
        "<script><!--<script>--></script>",
        "<script><!--<script></script></script>",
        "<!--<script>--><script>-</script>",
    ] {
        for next in [FENCE, "402: Insufficient Balance"] {
            let input = format!("до\n<html>{script}</html>\n{next}");
            assert_eq!(clean(&input), format!("до\n{next}"), "{script}");
        }
    }
}

#[test]
fn a_raw_end_tag_needs_a_delimiter_after_its_name() {
    for tag in ["style", "textarea", "script"] {
        let input =
            format!("<html><{tag}>x</{tag}<b></html>\n{{\"fake\":1}}\n</{tag}></html>\n429");
        assert_eq!(clean(&input), "429", "{tag}");
    }
}

#[test]
fn a_quote_opens_only_at_an_attribute_value() {
    for (tag, q) in [
        ("<img alt=it's>", '\''),
        ("<div a=b'c>", '\''),
        ("<div a=b\"c>", '"'),
        ("<div a'>", '\''),
        ("<div 'a>", '\''),
        ("<div \t='>", '\''),
        ("<div a='x'='>", '\''),
        ("<a'b>", '\''),
        ("<a='>", '\''),
        ("<div></div a'>", '\''),
        ("<style></style a'>", '\''),
        ("<?x a=\"b>", '"'),
        ("<!x a=\"b>", '"'),
        ("<div></!x a=\"b>", '"'),
        ("<!doctype html system=\"x>", '"'),
    ] {
        let input =
            format!("<html>{tag}<script>{q}></html>\n{{\"fake\":1}}\n</script></html>\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
    let fenced =
        "<html><div a=b'c><script>'></html>\n```craft-answer\n{\"fake\":1}\n```\n</script></html>";
    assert_eq!(clean(fenced), "");
    for (value, q) in [
        ("a = '>", '\''),
        ("a b='>", '\''),
        ("a=1 b='>", '\''),
        ("a=\n\"x' >", '"'),
    ] {
        let input = format!("<html><p {value} </html>\n402{q}>x</p></html>\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
}

#[test]
fn only_a_slash_outside_a_value_closes_a_tag() {
    for suffix in [
        "<x a=b'/>\nprivate-marker\n</x>",
        "<x a=b\"/>\nprivate-marker\n</x>",
        "<x a/>",
        "<x a='b'c/>",
        "<x a=\"b\"/>",
    ] {
        let input = format!("<html>denied</html>{suffix}\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
    let input = "<html><math><mi a=b'/><style></html>\n{\"fake\":1}\n</style></html>\n429";
    assert_eq!(clean(input), "429");
}

#[test]
fn plaintext_runs_to_the_end() {
    for page in [
        "<html><plaintext></html>\n{\"fake\":1}",
        "<html><PLAINTEXT a=1></plaintext></html>\n{\"fake\":1}",
        "<html>x</html><plaintext>\n{\"fake\":1}",
    ] {
        assert_eq!(reply(page).as_deref(), Some(""), "{page}");
    }
    let foreign = "<html><svg><plaintext></plaintext></svg></html>\n429";
    assert_eq!(clean(foreign), "429");
}
