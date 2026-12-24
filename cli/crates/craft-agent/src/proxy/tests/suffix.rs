use super::clean;

#[test]
fn multiline_suffix_elements_end_before_the_next_line() {
    for suffix in [
        "<script>\nprivate-marker\n</script>",
        "<!doctype html>\n<body>private-marker</body>",
        "<!doctypehtml>\n<body>private-marker</body>",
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
