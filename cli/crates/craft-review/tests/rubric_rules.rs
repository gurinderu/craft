//! The Rust rubric's corrected rules as the binary renders them into a lens prompt, through each
//! lens's brief (realm @nick/craft, node #931).

#![expect(
    clippy::unwrap_used,
    reason = "the helpers are steps of the tests, failing loudly like them"
)]

mod common;

use common::catalogue::send_and_sync;
use craft_review::plan::Plan;
use craft_review::profile::Profile;
use craft_review::prompts::{LensIn, PromptContext, lens_prompt};

fn render(lens: &str) -> String {
    let p = Profile::load("rust").unwrap();
    let plan: Plan = serde_json::from_value(serde_json::json!({
        "sizeBucket": "small", "lenses": [lens], "maxRounds": 1, "verifyVotes": 1,
        "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "", "churn": [],
        "repoRules": [], "surfaceDropped": [], "lightSkipped": []
    }))
    .unwrap();
    let pathspec = p.pathspec(&[]);
    let at = LensIn {
        profile: &p,
        lens,
        plan: &plan,
        pathspec: &pathspec,
        prior: "none yet",
    };
    lens_prompt(&PromptContext::default(), &at).unwrap()
}

#[test]
fn the_safety_brief_rates_overflow_on_any_input_and_a_panic_across_extern_c_as_an_abort() {
    let p = render("safety");
    for want in [
        "the rust-review/unsafe.md rubric",
        "integer arithmetic whose outcome differs",
        "This holds on any input, not only untrusted input",
        "aborts the process since Rust 1.81",
        "a foreign exception unwinding into Rust",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
    assert!(!p.contains("arithmetic on an untrusted-input path"), "{p}");
}

#[test]
fn the_concurrency_brief_names_the_unsound_impl_not_the_compile_error() {
    let p = render("concurrency");
    for want in [
        "the rust-review/concurrency.md rubric",
        "silently stopped being `Send`/`Sync`",
    ] {
        assert!(p.contains(want), "{want}: {p}");
    }
    assert!(!p.contains("a missing `Send`/`Sync` bound"), "{p}");
    assert!(!p.contains("`unsafe impl Send`/`Sync`"), "{p}");
    let (send, sync) = send_and_sync(&p);
    assert!(
        send.contains("`Rc`") && send.contains("uniquely owns"),
        "{send}"
    );
    assert!(
        !send.contains("Cell"),
        "a Cell is Send when its value is: {send}"
    );
    assert!(
        sync.contains("`Cell`") && sync.contains("through `&self`"),
        "{sync}"
    );
}

#[test]
fn the_maintainability_brief_sends_a_truncating_cast_to_correctness() {
    let p = render("maintainability");
    assert!(
        p.contains("an `as` where no `From` impl exists")
            && p.contains("sign-changing")
            && p.contains("same-width")
            && p.contains("is a correctness finding"),
        "{p}"
    );
}
