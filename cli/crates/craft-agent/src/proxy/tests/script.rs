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
