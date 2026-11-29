//! Shapes beyond the suite's, the inventory's closed failure, and where a site says it stands.

use super::super::launch::{problems, sites};
use super::shapes::{real, wrap};

/// Shapes the TypeScript reader decided too, held to its verdicts by running both over them.
pub(super) const EDGES: &[(&str, bool)] = &[
    ("const { workflow: wf } = o", false),
    ("const { workflow } = o", true),
    ("({ workflow } = o)", false),
    ("function f(workflow = 1) {}", true),
    ("new workflow('craft:review')", false),
    ("workflow`craft:review`", false),
    ("workflow?.('craft:review')", true),
    ("workflow(`review`)", false),
    ("workflow('craft:re\\u0076iew')", true),
    ("agent('p', { 'agentType': 'rust-reviewer' })", false),
    ("({ agentType = 'x' } = o)", false),
    ("const { agentType } = o", true),
    (
        "let T = 'craft:rust-reviewer'\n;[a = f(T)] = x\nagent('p', { agentType: T })",
        false,
    ),
    (
        "const T = 'craft:rust-reviewer'\ntry {} catch (T) {}\nagent('p', { agentType: T })",
        false,
    ),
    (
        "try { (() => workflow('craft:review'))() } catch { await workflow('review') }",
        true,
    ),
    (
        "try { await workflow('craft:review') } catch { (() => workflow('review'))() }",
        false,
    ),
    ("f(workflow /* c */, 'review')", true),
];

#[test]
fn an_inventory_with_no_launch_site_fails_closed_and_an_aliased_only_launch_is_refused() {
    let known = real();
    let one = |body: &str| problems(&[("w.js".to_owned(), wrap(body))], &known);
    assert_eq!(one("return 1"), (0, vec!["no launch site found in any engine — the launch-name check read nothing, so it cannot pass".to_owned()]));
    let (_, aliased) = one("const wf = workflow\nreturn await wf('review', {})");
    assert_eq!(
        aliased
            .iter()
            .map(|p| p.split(" ::").next().unwrap())
            .collect::<Vec<_>>(),
        ["w.js:2"]
    );
    assert_eq!(
        one("return await workflow('craft:review', {})"),
        (1, Vec::new())
    );
}

#[test]
fn a_script_whose_tree_cannot_be_read_whole_is_refused_naming_it() {
    let known = real();
    let (_, said) = problems(
        &[(
            "w.js".to_owned(),
            wrap("workflow('craft:review')\nfunction ("),
        )],
        &known,
    );
    assert_eq!(
        said[0],
        "w.js :: its syntax tree has an error, so a launch in it could go unread"
    );
}

#[test]
fn a_site_says_where_its_name_is_written_in_the_script() {
    let known = real();
    let src = wrap("a\nb\u{2028}c\nreturn workflow('review')");
    let found = sites(&src, &known).unwrap();
    assert_eq!(
        (found[0].line, found[0].text.as_str()),
        (5, "'review'"),
        "a line separator breaks a line"
    );
    assert_eq!(src.get(found[0].start..found[0].end), Some("'review'"));
    let crlf = sites(&wrap("a\r\nreturn workflow('review')"), &known).unwrap();
    assert_eq!(crlf[0].line, 3, "a CRLF is one line break");
}
