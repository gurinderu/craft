//! Engine shapes: each way to launch by a name the harness cannot resolve is refused, each sound one passes.

use std::path::Path;

use super::super::launch::{Known, known, problems, sites};

fn real() -> Known {
    known(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

fn wrap(body: &str) -> String {
    format!("export const meta = {{ name: 'w' }}\n{body}\n")
}

fn sound(body: &str, known: &Known) -> bool {
    sites(&wrap(body), known)
        .unwrap()
        .iter()
        .all(|s| s.problem.is_none())
}

const CASES: &[(&str, bool)] = &[
    ("return await workflow('review', {})", false),
    ("return await workflow('craft:review', {})", true),
    ("return await workflow('craft:nope', {})", false),
    ("return await workflow('other:review', {})", false),
    ("return await workflow(n, {})", false),
    ("return await workflow()", false),
    (
        "try { await workflow(`craft:${n}`) } catch { await workflow(n) }",
        true,
    ),
    (
        "try { await workflow('x') } catch { await workflow(n) }",
        false,
    ),
    ("await launch(workflow, 'review', {})", true),
    ("await launch(workflow, 'craft:review', {})", false),
    ("await launch(workflow, n, {})", false),
    ("await launch(workflow)", false),
    ("agent('p', { agentType: 'craft:rust-reviewer' })", true),
    ("agent('p', { agentType: 'rust-reviewer' })", false),
    ("agent('p', { agentType: 'craft:nobody' })", false),
    ("agent('p', { agentType: pick() })", false),
    ("agent('p', { agentType })", false),
    // The consumer's own agent, named by its repository and marked at the launch (realm @nick/craft, node #295).
    ("agent('p', { agentType: consumerAgentType(name) })", true),
    ("agent('p', { agentType: otherAgentType(name) })", false),
    // A name bound once to a literal is that literal (realm @nick/craft, node #397).
    (
        "const T = 'craft:rust-reviewer'\nagent('p', { agentType: T })",
        true,
    ),
    (
        "const T = 'rust-reviewer'\nagent('p', { agentType: T })",
        false,
    ),
    (
        "const T = 'craft:nobody'\nagent('p', { agentType: T })",
        false,
    ),
    ("const T = pick()\nagent('p', { agentType: T })", false),
    // A `let` or `var` binds only while nothing assigns it; never assigned it binds, as the bundler writes a `const`.
    (
        "var T = 'craft:rust-reviewer'\nagent('p', { agentType: T })",
        true,
    ),
    (
        "let T = 'craft:rust-reviewer'\nT = 'rust-reviewer'\nagent('p', { agentType: T })",
        false,
    ),
    (
        "var T = 'craft:rust-reviewer'\nT += ''\nagent('p', { agentType: T })",
        false,
    ),
    (
        "let T = 'craft:rust-reviewer'\n;[T] = pick()\nagent('p', { agentType: T })",
        false,
    ),
    (
        "let T = 'craft:rust-reviewer'\n;({ T } = pick())\nagent('p', { agentType: T })",
        false,
    ),
    (
        "let T = 'craft:rust-reviewer'\nfor (T of pick()) {}\nagent('p', { agentType: T })",
        false,
    ),
    (
        "const T = 'craft:rust-reviewer'\nconst o = {}\no.T = 'x'\nagent('p', { agentType: T })",
        true,
    ),
    (
        "let T = 'craft:rust-reviewer'\nfunction f() { const T = 'x' }\nagent('p', { agentType: T })",
        false,
    ),
    ("agent('p', { agentType: UNBOUND })", false),
    ("const p = { reviewerAgent: 'rust-reviewer' }", true),
    ("agent('p', { agentType: profile.reviewerAgent })", false),
    ("const p = { label: 'rust-reviewer' }", true),
    // Only the agent-type keys the engines use are read as one: another `…Agent` property is no launch.
    ("const h = { userAgent: 'Mozilla/5.0' }", true),
    ("const h = { 'userAgent': ua() }", true),
    ("agent('p', { agentType: h.userAgent })", false),
    // `workflow` handed on by alias or inside an object is a launch the check cannot read: refused whatever it names.
    ("const wf = workflow; await wf('review', {})", false),
    ("const wf = workflow; await wf('craft:review', {})", false),
    ("let wf; wf = workflow", false),
    ("await launch({ workflow }, 'review')", false),
    ("await launch({ run: workflow }, 'review')", false),
    (
        "const o = { workflow: 1 }; o.workflow = 2; function f(workflow) { return workflow('craft:review') }",
        true,
    ),
];

/// Shapes the TypeScript reader decided too, held to its verdicts by running both over them.
const EDGES: &[(&str, bool)] = &[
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
fn each_shape_is_refused_or_passes_as_the_typescript_reader_decided() {
    let known = real();
    for (body, ok) in CASES.iter().chain(EDGES) {
        assert_eq!(sound(body, &known), *ok, "{body}");
    }
}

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
