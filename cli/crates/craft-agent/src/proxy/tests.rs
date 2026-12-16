use super::reply;

mod framing;

fn clean(text: &str) -> String {
    reply(text).expect("a document")
}

#[test]
fn multiline_suffix_elements_end_before_the_next_line() {
    for suffix in [
        "<script>\nprivate-marker\n</script>",
        "<!doctype html>\n<body>private-marker</body>",
        " (503) <STYLE media='>'>\n</style-x>\nprivate-marker\n</STYLE>",
        "<section>\n<section/><!-- </section> -->\nprivate-marker\n</section>",
        "<div><b title='</div>'>inner</b>\nprivate-marker\n</div>",
        "<div><div>inner</div>\n<script>'</div>'</script>\nprivate-marker</div>",
        "<!--a--><x-note\n title=\"/>\">\n</x-notes>\nprivate-marker</x-note>\n<!--b\n-->",
        "<span data-url=https://proxy.example/>\nprivate-marker\n</span>",
        "<b>inline</b><br><gateway/><img src='x'><custom a='>'/>",
        "<?trace\nid='x'?><!note><script/><custom />",
        "</body\n>",
        " 2 < 3",
    ] {
        for sep in ["\n", "\r\n", "\r"] {
            let page = format!("<html>denied</html>{suffix}").replace('\n', sep);
            assert_eq!(clean(&page), "", "{page:?}");
            let next = format!("  Error: отказ{sep}429: slow down");
            let input = format!("before{sep}{page}{sep}{next}");
            assert_eq!(clean(&input), format!("before{sep}{next}"), "{input:?}");
        }
    }
}

#[test]
fn multiline_suffix_elements_fail_closed_without_a_matching_end() {
    for suffix in [
        "<script>\nprivate-marker\n</script-extra>",
        "<panel><panel>\nprivate-marker\n</panel>",
        "<div data-a='>\nprivate-marker",
    ] {
        assert_eq!(clean(&format!("<html>x</html>{suffix}")), "", "{suffix}");
    }
    let next = "<script-runner> failed\n402 Payment Required";
    assert_eq!(clean(&format!("<html>x</html>\n{next}")), next);
}

#[test]
fn a_self_closed_suffix_does_not_change_the_document_boundary() {
    let input = "<html><script/>`</html>\nprivate-marker`</script></html><script/>\n429";
    assert_eq!(clean(input), "429");
}

#[test]
fn only_the_real_closing_tag_releases_the_next_line() {
    for page in [
        "<html data-url=https://proxy.example/>\n402\n</html>",
        "<html><html>nested</html>\n402\n</html>",
        "<!doctype html>\n<body><html>nested</html>\n402\n</body>",
        "<!doctype html><body><body>x</html>\n402\n</body></body>",
        "<!doctype html><body><body>x</body>\n402\n</html>",
        "<html>x</html> <html>\n402\n</html>",
        "<html>x</html> <!doctype html><body>\n402\n</body>",
        "<html><!-- </html>\n402\n--></html>",
        "<html><SCRIPT>let s = '</html>\n402';</script></html>",
        "<html><script>let s = '</script-x></html>\n402';</script></html>",
        "<html><body></body>\n402\n</html>",
        "<html><body>402</html>",
        "<html><textarea></body></html>\n402</textarea></html>",
        "<html><div data-a='> </html>\n402'>x</div></html>",
        "<html><div title=\"that's > </html>\n402\">text</div></html>",
        "<html>2<3</html><!-- \n402 -->",
        "<!DOCTYPE html>\n<body>402</body></html>",
        "<!DOCTYPE html>\n<body>402</body>",
        "<!DOCTYPE html>\n<body>402</body>\n</html>",
        "<!DOCTYPE html><body>402</body></html\n>",
        "<!DOCTYPE html><title>x</title>\n402\n</html>",
    ] {
        let input = format!("до\n{page}\nпосле\n<html>402</html>\n403");
        assert_eq!(reply(&input).as_deref(), Some("до\nпосле\n403"), "{page}");
    }
}

#[test]
fn an_unfinished_document_never_releases_the_body() {
    for page in [
        "<html>\n402",
        "<!DOCTYPE html>\n<title>x</title>\n402",
        "<html><!-- </html>\n402",
        "<html><script> `</html>\n402",
        "<html><span title='</html>\n402",
        "<html>\n</html\n402",
        "<html>denied</html><!--\n402",
        "<html>x</html> (503) <!--\n402",
        "<html>x</html><html>\n402",
    ] {
        assert_eq!(reply(page).as_deref(), Some(""), "{page}");
    }
}

#[test]
fn a_page_suffix_can_mix_text_and_comments_before_an_indented_line() {
    for sep in ["\r", "\n", "\r\n"] {
        let input = "<html>x</html> (503) <!--\n402--><!--a-->\n \n\t<!--b--> (502)\n  lost"
            .replace('\n', sep);
        assert_eq!(reply(&input).as_deref(), Some("  lost"));
    }
}

#[test]
fn only_a_document_at_a_reply_boundary_is_removed() {
    for prefix in [
        "",
        "403: ",
        "403 ",
        "HTTP 502 ",
        "HTTP/2 403 ",
        "HTTP/2 403 Forbidden ",
        "<!-- gateway -->\n",
        "<!-- one --><!-- two --> ",
    ] {
        let input = format!("before\n{prefix}\u{feff} <HtMl\nlang=en>inside</HTML>\nafter");
        assert_eq!(reply(&input).as_deref(), Some("before\nafter"));
    }
    for input in [
        "<html-parser>",
        "<!doctypex>",
        "403x <html>",
        "403 examples with <html>",
        "1234 <html>",
        "Example: <html>",
        "HTTP error <html>",
        "HTTP/2 403 {\"a\":\"<html>\"}",
        "HTTP/2 403x <html>",
        "non-http 403 <html>",
        "A string: \"<html>\"",
        "403: {\"a\":\"<html>\"}",
        "Text before <!-- gateway --> <html>",
    ] {
        assert_eq!(reply(input), None, "{input}");
    }
    let before = "Text before <!-- gateway -->\n";
    assert_eq!(clean(&format!("{before}<html>inside</html>")), before);
}
