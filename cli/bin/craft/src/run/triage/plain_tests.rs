//! What agents and the binary wrote reaches the triage's answer plain: the plan's summary, and
//! why the run could not be established (realm @nick/craft, node #858).
use super::*;

fn esc(t: &str) -> String {
    format!("\u{1b}]52;c;cHduZWQ=\u{7}{t}\u{1b}[2J\u{1b}]0;x\u{7}")
}

fn plain(text: &str) {
    assert!(
        !text.contains('\u{1b}') && !text.contains('\u{7}'),
        "{text:?}"
    );
}

#[tokio::test]
async fn the_plan_s_summary_is_answered_plain() {
    let b = Bench::new(HostKind::Codex);
    let plan = b.path("run/plan.json");
    let summary = esc("checked plan");
    let file = json!({"plan_markdown": "body", "summary": summary, "ledger": []});
    std::fs::write(&plan, file.to_string()).unwrap();
    let status = json!({"done":true,"planFile":plan,"filing":{"record":"filed","lost":[]}});
    let a = b.drive(&fake(&b, Some(finished(&status)))).await;
    assert!(a.finished, "{}", a.text);
    assert!(a.text.contains("checked plan"), "{}", a.text);
    plain(&a.text);
}

#[tokio::test]
async fn why_a_triage_could_not_be_established_is_answered_plain() {
    let b = Bench::new(HostKind::Codex);
    let filed = json!({"filed": false, "lost": [esc("the run record — down")]});
    let ended = stopped(&b.path("run"), "", &esc("gather"), &filed);
    let a = b.drive(&fake(&b, Some(ended))).await;
    assert!(!a.finished);
    for said in ["the binary reports phase gather", "the run record — down"] {
        assert!(a.text.contains(said), "{said}: {}", a.text);
    }
    plain(&a.text);
}
