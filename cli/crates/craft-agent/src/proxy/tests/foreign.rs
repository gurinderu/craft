use super::{clean, reply};

const FENCE: &str = "```craft-answer\n{\"a\":\"<html>source</html>\"}\n```";
const ERROR: &str = r#"{"type":"message_end","message":{"role":"assistant","stopReason":"error","errorMessage":"402: Insufficient Balance","usage":{"input":5,"output":6,"cost":{"total":0.50}}}}"#;

#[test]
fn a_self_closed_svg_title_keeps_the_reply_after_the_page() {
    for title in ["<title/>", "<title></title>", "<TITLE />"] {
        let page = format!("<html><body><svg>{title}</svg></body></html>\n");
        for suffix in [FENCE, ERROR] {
            let input = format!("{page}{suffix}");
            assert_eq!(reply(&input).as_deref(), Some(suffix), "{input}");
        }
    }
    for svg in [
        "<svg><svg></svg><title/></svg>",
        "<svg width=1/><title/></svg>",
        "<svg><g><script/></g><style/></svg>",
    ] {
        assert_eq!(clean(&format!("<html>{svg}</html>\n429")), "429", "{svg}");
    }
}

#[test]
fn a_self_closed_mathml_raw_name_keeps_the_reply_after_the_page() {
    for raw in [
        "<style/>",
        "<title/>",
        "<script/>",
        "<textarea/>",
        "<XMP />",
    ] {
        let page = format!("<html><body><math>{raw}</math></body></html>\n");
        for suffix in [FENCE, ERROR] {
            let input = format!("{page}{suffix}");
            assert_eq!(reply(&input).as_deref(), Some(suffix), "{input}");
        }
    }
    for math in [
        "<math><mrow><style/></mrow></math>",
        "<math><mi>x</mi><style/></math>",
        "<math><mi><b>x</b></mi><style/></math>",
        "<math><mi><mglyph><style/></mglyph></mi></math>",
        "<math><mtext/><style/></math>",
        "<math><annotation-xml encoding='application/mathml+xml'><style/></annotation-xml></math>",
        "<math><annotation-xml><style/></annotation-xml></math>",
        "<math><mi><svg><style/></svg></mi></math>",
        "<math><mi><svg><b>x</b></mi><style/></math>",
        "<math><mi><br></mi><style/></math>",
        "<svg><foreignObject><math><style/></math></foreignObject></svg>",
        "<svg><desc>x</desc><title/></svg>",
    ] {
        assert_eq!(clean(&format!("<html>{math}</html>\n429")), "429", "{math}");
    }
}

#[test]
fn integration_points_keep_html_rules() {
    for point in [
        "<math><mi>",
        "<math><mo>",
        "<math><mn>",
        "<math><ms>",
        "<math><mtext>",
        "<math><annotation-xml encoding=text/html>",
        "<math><annotation-xml encoding='APPLICATION/XHTML+XML'>",
        "<math><annotation-xml encoding=\"text&#47;html\">",
        "<math><mi><b>",
        "<math><mi><br>",
        "<math><mi><div><b></mi>",
        "<math><mi><div></b></mi>",
        "<math><mi><b><svg><desc></x></mi>",
        "<math><mi></math>",
        "<math><p>",
        "<math><mi><math><b>",
        "<svg><desc>",
        "<svg><title>",
        "<svg><g><foreignObject><b></g>",
        "<svg><foreignObject><div><math><mi></foreignObject>",
        "<svg><style><foreignObject><div></style>",
    ] {
        let input = format!("<html>{point}<script/>\"</html>\nprivate\"</script></html>\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
}

#[test]
fn foreign_content_is_not_raw_text() {
    for page in [
        "<svg><style><!--</style></html>\nprivate--></style></svg>",
        "<math><script><mi title='</script></html>\nprivate'></mi></script></math>",
        "<svg><title><script>\"</title></html>\nprivate\"</script></title></svg>",
        "<svg><![CDATA[ > </html>\nprivate ]]></svg>",
        "<math><mi><![CDATA[ > <!-- ]]></mi></math>",
        "<math><mi><b><![CDATA[ > ",
    ] {
        let input = format!("<html>{page}</html>\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
    assert_eq!(clean("<html><![CDATA[ > </html>\n429"), "429");
    assert_eq!(
        reply("<html><svg><![CDATA[ </html>\n402").as_deref(),
        Some("")
    );
}

#[test]
fn svg_scope_ends_before_the_following_html() {
    for svg in [
        "<svg></svg>",
        "<svg/>",
        "<svg><svg/></svg>",
        "<svg><svg></svg><g/></svg>",
        "<svg><g></svg>",
        "<div><svg></div>",
        "<svg><div>",
        "<svg><foreignObject>",
        "<svg><b/>",
        "<svg><b>x</b>",
        "<math><mi><svg><b>x</b>",
    ] {
        let input = format!("<html>{svg}<script/>\"</html>\nprivate\"</script></html>\n429");
        assert_eq!(clean(&input), "429", "{input}");
    }
}
