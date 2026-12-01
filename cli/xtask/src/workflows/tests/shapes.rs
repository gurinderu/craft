//! Engine shapes: each way to launch by a name the harness cannot resolve is refused, each sound one passes.

use std::path::Path;

use super::super::launch::{Known, known, sites};

pub(super) fn real() -> Known {
    known(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

pub(super) fn wrap(body: &str) -> String {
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

#[test]
fn each_shape_is_refused_or_passes_as_the_typescript_reader_decided() {
    let known = real();
    for (body, ok) in CASES.iter().chain(super::edges::EDGES) {
        assert_eq!(sound(body, &known), *ok, "{body}");
    }
}

#[test]
fn a_shorthand_with_a_default_in_an_assignment_is_one_agent_site() {
    let found = sites(&wrap("({ agentType = 'x' } = o)"), &real()).unwrap();
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].text, "agentType = 'x'");
}
