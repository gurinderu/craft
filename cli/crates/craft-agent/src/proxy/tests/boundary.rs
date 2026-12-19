use super::{clean, reply};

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
        "403<!-- a <!-- b -->",
        "403<!-- a --><!-- b -->",
        "HTTP/1.1 502<!-- a <!-- b -->",
    ] {
        let input = format!("before\n{prefix}\u{feff} <HtMl\nlang=en>inside</HTML>\nafter");
        assert_eq!(reply(&input).as_deref(), Some("before\nafter"));
    }
    for opener in [
        "<html\r\nlang=en>inside</html>",
        "<html\rlang=en>inside</html>",
        "<!doctype\r\nhtml><body>inside</body>",
        "<!doctype\nhtml><body>inside</body>",
    ] {
        let input = format!("before\n{opener}\nafter");
        assert_eq!(
            reply(&input).as_deref(),
            Some("before\nafter"),
            "{opener:?}"
        );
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
        "403<!-- a --> extra<html>",
        "403<!-- a <html>",
    ] {
        assert_eq!(reply(input), None, "{input}");
    }
    for before in [
        "Text before <!-- gateway -->\n",
        "Prose <!-- unclosed\n",
        "403<!-- a --> prose\n",
    ] {
        let input = format!("{before}403<!-- a <!-- b --><html>inside</html>");
        assert_eq!(clean(&input), before, "{before:?}");
    }
    assert_eq!(
        reply("403<!--!>\n403<!-- a <!-- b --><html>inside</html>").as_deref(),
        Some("")
    );
    let before = "Text before <!-- gateway -->\n";
    assert_eq!(clean(&format!("{before}<html>inside</html>")), before);
}
