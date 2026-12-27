//! The loop's preflight of each model against a stand-in host (realm @nick/craft, node #923): the
//! host script is wrapped by one that keeps each call's arguments in `invoked` and says `first` —
//! the probe's answer, when the preflight is on — on its first call alone, before it hands every
//! call on to the stand-in, which answers the tasks.

use super::*;

/// codex-cli 0.172.0's own line for a model a `ChatGPT` account cannot use (observed).
const UNKNOWN: &str =
    "ERROR: The 'big' model is not supported when using Codex with a ChatGPT account.";

impl Bench {
    /// The stand-in host behind a wrapper that says `first` on its first call, if it says
    /// anything there, else hands the call on.
    fn wrapped(&self, first: &str) {
        let (host, real, log) = (self.path("host"), self.path("host.real"), self.path("log"));
        std::fs::rename(&host, &real).unwrap();
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\nif [ ! -f '{log}/probed' ]; then touch '{log}/probed'; {first}\nfi\nexec '{real}' \"$@\"\n",
            log = log.display(),
            real = real.display()
        );
        write_executable(&host, &script).unwrap();
    }

    /// The stand-in host behind a wrapper that refuses `model` as Codex refuses an unknown one,
    /// and hands every other call on.
    fn refusing(&self, model: &str) {
        let (host, real, log) = (self.path("host"), self.path("host.real"), self.path("log"));
        std::fs::rename(&host, &real).unwrap();
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\ncase \" $* \" in *\" -m {model} \"*) echo \"ERROR: The '{model}' model is not supported when using Codex with a ChatGPT account.\" >&2; exit 1;; esac\nexec '{real}' \"$@\"\n",
            log = log.display(),
            real = real.display()
        );
        write_executable(&host, &script).unwrap();
    }

    /// The arguments of each call the host was made, in order.
    fn invoked(&self) -> Vec<String> {
        std::fs::read_to_string(self.path("log/invoked"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

fn preflighted(kind: HostKind, first: &str) -> Bench {
    let mut bench = Bench::new(kind);
    bench.preflight = true;
    bench.wrapped(first);
    bench
}

#[tokio::test]
async fn a_model_the_host_refuses_ends_the_run_at_start_naming_it_with_no_task_dispatched() {
    let bench = preflighted(HostKind::Codex, &format!("echo \"{UNKNOWN}\" >&2; exit 1;"));
    let fake = bench.fake(vec![Spec("a", "do a", None), Spec("b", "do b", None)]);
    let (answer, code) = bench.drive_exit_from(&fake, None, false).await;
    assert!(!answer.finished, "{}", answer.text);
    assert_eq!(code, 1);
    assert!(
        answer.text.contains(&format!(
            "preflight: big was refused before any task ran: {UNKNOWN}"
        )),
        "{}",
        answer.text
    );
    assert!(
        answer.text.contains("choose another model with --models"),
        "{}",
        answer.text
    );
    assert_eq!(
        bench.invoked().len(),
        1,
        "the probe alone: {:?}",
        bench.invoked()
    );
    assert!(bench.calls().is_empty(), "no task dispatched");
    assert!(fake.submits.borrow().is_empty(), "nothing submitted");
    let filed = fake.filed.borrow();
    assert_eq!(filed.len(), 1, "{filed:?}");
    assert!(
        filed[0].contains("stopped: the host could not run the tasks")
            && filed[0].contains("preflight: big was refused before any task ran"),
        "the record names the model and why: {filed:?}"
    );
    assert!(
        !bench
            .events
            .borrow()
            .iter()
            .any(|e| matches!(e, Event::Round { .. })),
        "no round is announced"
    );
}

#[tokio::test]
async fn a_refusal_for_the_balance_at_preflight_stops_the_run_as_a_limit_with_no_task() {
    let bench = preflighted(HostKind::Codex, &format!("echo '{CODEX_402}' >&2; exit 1;"));
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(bench.calls().is_empty(), "no task dispatched");
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1, "{}", answer.text);
    assert_eq!(
        submits[0].limit.as_deref(),
        Some(
            format!("the provider refused for its account's balance or quota: {CODEX_402}")
                .as_str()
        )
    );
    assert_eq!(submits[0].agents, 0);
}

fn agy_selection(model: &str) -> String {
    format!(
        r#"invalid model selection (--model "{model}" --effort ""): model {model} is not recognized as a known model or custom model in settings"#
    )
}

fn agy_failure(model: &str, error: &str, stderr: &str, at_probe: bool) -> Bench {
    let result = json!({"event":"result","result":{"status":"ERROR","error":error}});
    let failure = format!(
        "cat >/dev/null; printf '%s\\n' '{result}'; printf '%s\\n' '{stderr}' >&2; exit 1;"
    );
    let mut bench = if at_probe {
        preflighted(HostKind::Agy, &failure)
    } else {
        let bench = preflighted(
            HostKind::Agy,
            r#"cat >/dev/null; echo '{"event":"result","result":{"status":"SUCCESS","response":"OK"}}'; exit 0;"#,
        );
        write_executable(&bench.path("host.real"), &format!("#!/bin/sh\n{failure}\n")).unwrap();
        bench
    };
    bench.models.insert("opus".into(), model.into());
    bench
}

#[tokio::test]
async fn agy_refuses_the_model_even_when_its_name_says_balance_cap_or_rate() {
    for model in [
        "denied-billing_error",
        "vendor/budgetlimiterror",
        "rate_limit_error",
        "vendor:denied-billing_error",
        "vendor:rate_limit",
        "vendor:org/budgetlimiterror",
    ] {
        let error = agy_selection(model);
        let bench = agy_failure(model, &error, &error, true);
        let fake = bench.fake(vec![Spec("a", "do a", None)]);
        let answer = bench.drive(&fake).await;
        assert!(
            answer.text.contains(&format!(
                "preflight: {model} was refused before any task ran: {error}"
            )),
            "{}: {:?}",
            answer.text,
            fake.submits.borrow()
        );
        assert_eq!(bench.invoked().len(), 1);
        assert!(fake.submits.borrow().is_empty());
        assert!(
            !bench
                .events
                .borrow()
                .iter()
                .any(|e| matches!(e, Event::UsageLimit { .. }))
        );
    }
}

#[tokio::test]
async fn agy_selection_on_stderr_alone_leaves_the_probe_unchecked() {
    let model = "denied-billing_error";
    let bench = agy_failure(model, "upstream failure", &agy_selection(model), true);
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    bench.drive(&fake).await;
    assert!(bench.invoked().len() > 1, "the task was dispatched");
    let submits = fake.submits.borrow();
    assert!(
        submits[0]
            .degraded
            .iter()
            .any(|note| note.contains("could not be checked before its first task"))
    );
    assert_eq!(submits[0].limit, None);
}

#[tokio::test]
async fn agy_selection_after_a_good_probe_does_not_stop_the_run_on_a_limit() {
    let model = "denied-billing_error";
    let bench = agy_failure(model, &agy_selection(model), "", false);
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    bench.drive(&fake).await;
    let submits = fake.submits.borrow();
    assert_eq!(submits[0].limit, None, "{submits:?}");
    assert_eq!(
        submits[0].host_errors,
        [format!("a={}", agy_selection(model))]
    );
    assert!(submits[0].degraded.is_empty());
    assert!(submits.len() > 1, "the failed task was handed out again");
}

#[tokio::test]
async fn agy_still_stops_for_an_independent_balance_refusal_beside_a_model_name() {
    let model = "denied-billing_error";
    let selection = agy_selection(model);
    let balance = "Request rejected: insufficient_quota";
    let expected = format!("the provider refused for its account's balance or quota: {balance}");
    for (error, stderr) in [
        (format!("{selection}\n{balance}"), ""),
        (format!("{balance}\n{selection}"), ""),
        (selection, balance),
    ] {
        for at_probe in [true, false] {
            let bench = agy_failure(model, &error, stderr, at_probe);
            let fake = bench.fake(vec![Spec("a", "do a", None)]);
            bench.drive(&fake).await;
            let submits = fake.submits.borrow();
            assert_eq!(submits.len(), 1, "{submits:?}");
            assert_eq!(submits[0].limit.as_ref(), Some(&expected));
            assert_eq!(bench.invoked().len(), if at_probe { 1 } else { 2 });
        }
    }
}

#[tokio::test]
async fn a_rate_refusal_at_preflight_does_not_end_the_run() {
    let bench = preflighted(
        HostKind::Codex,
        "echo 'ERROR: exceeded retry limit, last status: 429 Too Many Requests' >&2; exit 1;",
    );
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.calls().len(), 1, "the task ran");
    let lines = bench.lines.borrow();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with("preflight: big — refused for the request rate")),
        "{lines:?}"
    );
    assert!(fake.submits.borrow()[0].degraded.is_empty());
}

#[tokio::test]
async fn a_probe_that_cannot_tell_leaves_a_degraded_note_and_the_run_goes_on() {
    let bench = preflighted(HostKind::Codex, "echo boom >&2; exit 1;");
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let submits = fake.submits.borrow();
    let note = submits[0].degraded.first().cloned().unwrap_or_default();
    assert!(
        note.starts_with("preflight: big could not be checked before its first task"),
        "{note}"
    );
    assert!(
        bench
            .events
            .borrow()
            .iter()
            .any(|e| matches!(e, Event::Degraded { note: n } if *n == note))
    );
}

#[tokio::test]
async fn the_normal_path_asks_each_model_once_then_runs_its_tasks_as_before() {
    let bench = preflighted(HostKind::Codex, "");
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b", None),
        Spec("c", "FAIL-ONCE", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let invoked = bench.invoked();
    // The probe, the three tasks, and the one handed out again: the second round asks no model.
    assert_eq!(invoked.len(), 5, "{invoked:?}");
    assert!(invoked[0].contains("-m big"), "{invoked:?}");
    let probe = bench
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("craft checks that this model answers"))
        .count();
    assert_eq!(probe, 1);
    assert!(fake.submits.borrow().iter().all(|s| s.degraded.is_empty()));
    let lines = bench.lines.borrow();
    assert!(
        lines.iter().any(|l| l == "preflight: big answers"),
        "{lines:?}"
    );
}

#[tokio::test]
async fn no_preflight_dispatches_the_tasks_without_asking_the_model() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.wrapped(&format!("echo \"{UNKNOWN}\" >&2; exit 1;"));
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    bench.concurrency = 1;
    let answer = bench.drive(&fake).await;
    assert!(
        !bench.lines.borrow().iter().any(|l| l.contains("preflight")),
        "{:?}",
        bench.lines.borrow()
    );
    // The wrapper's refusal met the task itself, handed out again until it answered.
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(fake.submits.borrow().len(), 2);
}

#[tokio::test]
async fn opencode_s_probe_runs_on_its_light_task_agent_with_the_model() {
    let bench = preflighted(HostKind::OpenCode, "");
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let first = bench.invoked().first().cloned().unwrap_or_default();
    assert_eq!(first, "run --format json --agent review-task --model big");
}

#[tokio::test]
async fn a_delegated_run_asks_the_delegating_process_and_its_child_s_refusal_stops_the_run() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.preflight = true;
    bench.agents = Some(vec!["review-task".into()]);
    let (send, mut heard) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let delegate = super::super::delegate::Delegate::new(move |e| send.send(e).is_ok(), |_| {});
    bench.delegate = Some(delegate.clone());
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    // The delegating OpenCode: its child session on the model refused by the provider's cap.
    let responder = tokio::spawn(async move {
        let mut handed = Vec::new();
        while let Some(event) = heard.recv().await {
            if let Event::Task {
                key,
                id,
                agent,
                model,
                ..
            } = event
            {
                let error = "the child session failed (provider.invalid-request; status 400): No route fits your profile's price cap";
                delegate
                    .deliver(&json!({"key": key, "error": error}).to_string())
                    .unwrap();
                handed.push((id, agent, model));
                return handed;
            }
        }
        handed
    });
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(answer.text.contains("price cap"), "{}", answer.text);
    assert!(fake.submits.borrow().is_empty());
    let handed = tokio::time::timeout(Duration::from_secs(5), responder)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        handed,
        [(
            "preflight big".to_owned(),
            Some("review-task".to_owned()),
            Some("big".to_owned())
        )],
        "the probe was handed out first"
    );
    assert!(
        !bench
            .events
            .borrow()
            .iter()
            .any(|e| matches!(e, Event::Round { .. })),
        "no task followed it"
    );
}

#[tokio::test]
async fn each_model_of_a_round_is_asked_once_before_any_of_its_tasks() {
    let bench = preflighted(HostKind::Codex, "");
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b SONNET", None),
        Spec("c", "do c", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let invoked = bench.invoked();
    assert_eq!(
        invoked.len(),
        5,
        "two probes, then three tasks: {invoked:?}"
    );
    // The probes run at once, so either may start first; both come before any task.
    let probes = invoked.get(..2).unwrap_or_default();
    assert!(
        probes.iter().any(|c| c.contains("-m big"))
            && probes.iter().any(|c| c.contains("-m small")),
        "{invoked:?}"
    );
    assert!(
        probes.iter().all(|c| !c.contains("--output-schema")),
        "no task before both probes: {invoked:?}"
    );
    let lines = bench.lines.borrow();
    let said: Vec<&String> = lines
        .iter()
        .filter(|l| l.starts_with("preflight:"))
        .collect();
    assert_eq!(said, ["preflight: big answers", "preflight: small answers"]);
}

#[tokio::test]
async fn a_model_first_named_in_a_later_round_is_asked_there_and_one_asked_before_is_not() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.preflight = true;
    bench.refusing("small");
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.later = vec![Spec("b", "do b SONNET", None), Spec("c", "do c", None)];
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer
            .text
            .contains("preflight: small was refused before any task ran"),
        "{}",
        answer.text
    );
    let invoked = bench.invoked();
    // Round 1: big's probe and task a; round 2: small's probe alone, big not asked again.
    assert_eq!(invoked.len(), 3, "{invoked:?}");
    assert!(
        invoked[0].contains("-m big") && invoked[2].contains("-m small"),
        "{invoked:?}"
    );
    assert_eq!(
        bench.calls().len(),
        2,
        "big's probe and task a: no task of round 2 ran"
    );
    assert_eq!(fake.submits.borrow().len(), 1);
}

#[tokio::test]
async fn pi_s_probe_is_sent_the_thinking_level_its_tasks_are() {
    let mut bench = preflighted(HostKind::Pi, "");
    bench.thinking = [("opus".to_owned(), "high".to_owned())]
        .into_iter()
        .collect();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let invoked = bench.invoked();
    assert!(
        invoked[0].contains("--model big --thinking high"),
        "{invoked:?}"
    );
    assert!(
        invoked[1].contains("--model big --thinking high"),
        "{invoked:?}"
    );
    assert!(
        bench
            .lines
            .borrow()
            .iter()
            .any(|l| l == "preflight: big (thinking high) answers")
    );
}

#[tokio::test]
async fn one_model_sent_at_two_thinking_levels_is_asked_at_each() {
    let mut bench = preflighted(HostKind::Pi, "");
    bench.thinking = [("opus", "high"), ("sonnet", "low")]
        .into_iter()
        .map(|(t, l)| (t.to_owned(), l.to_owned()))
        .collect();
    bench.models = [("opus", "big"), ("sonnet", "big")]
        .into_iter()
        .map(|(t, m)| (t.to_owned(), m.to_owned()))
        .collect();
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b SONNET", None),
        Spec("c", "do c", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    // pi's task message spans lines: each call is counted by its first word.
    let invoked: Vec<String> = bench
        .invoked()
        .into_iter()
        .filter(|l| l.starts_with("-p "))
        .collect();
    assert_eq!(
        invoked.len(),
        5,
        "two probes, then three tasks: {invoked:?}"
    );
    let probes: Vec<&String> = invoked
        .iter()
        .filter(|l| l.contains("craft checks"))
        .collect();
    assert_eq!(probes.len(), 2, "{probes:?}");
    // The probes run at once, so either may start first.
    assert!(
        probes
            .iter()
            .any(|c| c.contains("--model big --thinking high"))
            && probes
                .iter()
                .any(|c| c.contains("--model big --thinking low")),
        "{probes:?}"
    );
}

#[tokio::test]
async fn a_note_of_a_model_unchecked_reaches_the_stop_a_later_model_of_its_round_meets() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.preflight = true;
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\ncase \" $* \" in *\" -m big \"*) echo boom >&2; exit 1;; *\" -m small \"*) echo '{CODEX_402}' >&2; exit 1;; esac\nexec '{real}' \"$@\"\n",
        log = log.display(),
        real = real.display()
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b SONNET", None),
    ]);
    bench.drive(&fake).await;
    assert!(bench.calls().is_empty(), "no task dispatched");
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1);
    assert!(submits[0].limit.is_some(), "{:?}", submits[0]);
    assert!(
        submits[0]
            .degraded
            .iter()
            .any(|n| n.starts_with("preflight: big could not be checked")),
        "{:?}",
        submits[0].degraded
    );
}

#[tokio::test]
async fn each_host_s_probe_is_told_the_plugin_root_its_tasks_are() {
    for kind in [HostKind::Codex, HostKind::Pi, HostKind::OpenCode] {
        let bench = preflighted(
            kind,
            r#"echo "$CLAUDE_PLUGIN_ROOT" > "$(dirname "$0")/log/probe-root";"#,
        );
        let fake = bench.fake(vec![Spec("a", "do a", None)]);
        let answer = bench.drive(&fake).await;
        assert!(answer.finished, "{kind:?}: {}", answer.text);
        let told = std::fs::read_to_string(bench.path("log/probe-root")).unwrap_or_default();
        assert_eq!(
            told.trim(),
            bench.path("root").display().to_string(),
            "{kind:?}"
        );
    }
}

#[tokio::test]
async fn a_round_s_probes_run_at_once_so_two_that_hang_cost_one_bound() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.preflight = true;
    bench.deadline = Some(Duration::from_secs(4));
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    // Each model's first call, its probe, marks itself and waits to see the other's in flight, then
    // hangs: both meet only when the probes run at once.
    let script = format!(
        r#"#!/bin/sh
log='{log}'
m=$(printf ' %s ' "$*" | sed -n 's/.* -m \([^ ]*\) .*/\1/p')
if [ ! -f "$log/asked-$m" ]; then
  touch "$log/asked-$m"
  if [ "$m" = big ]; then other=small; else other=big; fi
  n=0; while [ ! -f "$log/asked-$other" ] && [ $n -lt 200 ]; do sleep 0.05; n=$((n+1)); done
  if [ -f "$log/asked-$other" ]; then touch "$log/met-$m"; fi
  exec sleep 30
fi
exec '{real}' "$@"
"#,
        log = log.display(),
        real = real.display()
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b SONNET", None),
    ]);
    let began = std::time::Instant::now();
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert!(
        bench.path("log/met-big").exists() && bench.path("log/met-small").exists(),
        "both probes were in flight at once"
    );
    let notes = &fake.submits.borrow()[0].degraded;
    assert_eq!(
        notes
            .iter()
            .filter(|n| n.contains("could not be checked"))
            .count(),
        2,
        "{notes:?}"
    );
    assert!(
        began.elapsed() < Duration::from_secs(30),
        "no probe outlived its bound"
    );
}

#[tokio::test]
async fn a_delegating_process_gone_at_preflight_is_said_so_never_a_refused_model() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.preflight = true;
    bench.agents = Some(vec!["review-task".into()]);
    // Its task events cannot be written: the delegating process is gone.
    bench.delegate = Some(super::super::delegate::Delegate::new(|_| false, |_| {}));
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer
            .text
            .contains("preflight: the process that runs the tasks stopped answering"),
        "{}",
        answer.text
    );
    assert!(!answer.text.contains("was refused"), "{}", answer.text);
    assert!(fake.submits.borrow().is_empty());
    let filed = fake.filed.borrow();
    assert!(
        filed
            .iter()
            .any(|f| f.contains("preflight: the process that runs the tasks stopped answering")),
        "{filed:?}"
    );
}

/// opencode 2.4.3's event for a Cloudflare page answering 403 in the provider's place: its message
/// without the page, typed `provider.auth`, the page under `error.response.body`.
const OPENCODE_403_PAGE: &str = r#"{"type":"error","error":{"type":"provider.auth","message":"Provider request failed with HTTP 403 (POST https://api.example/v1/messages)","status":403,"response":{"body":"<!DOCTYPE html><html><head><title>Just a moment...</title></head><body>cloudflare</body></html>"}}}"#;

#[tokio::test]
async fn a_proxy_s_page_at_preflight_leaves_a_note_and_the_round_is_dispatched() {
    let bench = preflighted(
        HostKind::OpenCode,
        &format!("cat > /dev/null; printf '%s\\n' '{OPENCODE_403_PAGE}'; exit 1;"),
    );
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.calls().len(), 1, "the task ran");
    let notes = &fake.submits.borrow()[0].degraded;
    assert!(
        notes
            .iter()
            .any(|n| n.starts_with("preflight: big could not be checked before its first task")),
        "{notes:?}"
    );
}

/// Each probe's outcome is said of its own model, whichever ends first: `small` refused at once
/// while `big` is still on its way, the refusal names `small` and `big` answers.
#[tokio::test]
async fn each_probe_s_outcome_is_said_of_its_own_model_whichever_ends_first() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.preflight = true;
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\ncase \" $* \" in *\" -m small \"*) echo \"{SMALL}\" >&2; exit 1;; *\" -m big \"*) sleep 1;; esac\nexec '{real}' \"$@\"\n",
        log = log.display(),
        real = real.display()
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b SONNET", None),
    ]);
    let (answer, _) = bench.drive_exit_from(&fake, None, false).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer.text.contains(&format!(
            "preflight: small was refused before any task ran: {SMALL}"
        )),
        "{}",
        answer.text
    );
    let lines = bench.lines.borrow();
    assert!(
        lines.iter().any(|l| l == "preflight: big answers"),
        "{lines:?}"
    );
    let invoked = bench.invoked();
    assert!(
        invoked.len() == 2 && invoked.iter().all(|c| !c.contains("--output-schema")),
        "the two probes alone, no task: {invoked:?}"
    );
}

/// codex-cli's own line refusing `small`.
const SMALL: &str =
    "ERROR: The 'small' model is not supported when using Codex with a ChatGPT account.";

/// A stopping signal while the probes are in flight ends the check at once, the probes stopped,
/// no task dispatched, and the run stopped as the signal says — never after the probes' bound.
/// Linux only: a probe of the test's is told apart from a reused pid in `/proc`.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_stopping_signal_while_the_probes_are_in_flight_ends_the_check_at_once() {
    let _turn = SETTLING.lock().await;
    let mut bench = Bench::new(HostKind::Codex);
    bench.preflight = true;
    // Every call keeps its pid, under a mark of this test's own (`ours`): the first — a probe —
    // waits to be stopped, the others go on to the stand-in.
    let mark = crate::run::ours::fresh();
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    let body = format!(
        "echo $$ >> '{log}/probes'\necho \"$@\" >> '{log}/invoked'\nif [ ! -f '{log}/probed' ]; then touch '{log}/probed' '{log}/probing'; exec sleep 30; fi\nexec '{real}' \"$@\"\n",
        log = log.display(),
        real = real.display()
    );
    write_executable(&host, &crate::run::ours::marked(&mark, &body)).unwrap();
    bench.deadline = Some(Duration::from_secs(20));
    bench.stop_after = Some((Duration::from_millis(100), 143));
    bench.stop_once = Some(bench.path("log/probing"));
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let began = std::time::Instant::now();
    let answer = bench.drive(&fake).await;
    let outlived = probes_settled(&bench, &mark).await;
    assert!(outlived.is_empty(), "outlived the check: {outlived:?}");
    assert!(
        began.elapsed() < Duration::from_secs(15),
        "the check outlived the signal: {:?}",
        began.elapsed()
    );
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer.text.contains("stopped by a signal (exit 143)"),
        "{}",
        answer.text
    );
    assert!(bench.calls().is_empty(), "no task dispatched");
    assert!(
        !bench
            .lines
            .borrow()
            .iter()
            .any(|l| l.contains("could not be checked")),
        "no probe was waited out: {:?}",
        bench.lines.borrow()
    );
}

/// The stops of the probes the drive dropped, settled, and what of the test's own (`mark`) still
/// ran past them — each killed — or could not be told. The probes' tasks are aborted when the
/// drive returns, but each drops its guard, which starts its stop, only once the runtime gets to
/// it: so each settle comes after yielding to the runtime, and is taken again while a probe of the
/// test's still runs, up to a bound, never before the guards it settles were dropped.
#[cfg(target_os = "linux")]
async fn probes_settled(bench: &Bench, mark: &str) -> Vec<String> {
    let probes: Vec<i32> = std::fs::read_to_string(bench.path("log/probes"))
        .unwrap()
        .lines()
        .map(|l| l.trim().parse().unwrap())
        .collect();
    assert!(!probes.is_empty(), "no probe started");
    let until = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        tokio::task::yield_now().await;
        tokio::task::spawn_blocking(craft_agent::settle_stops)
            .await
            .unwrap();
        let running = probes.iter().any(|&p| {
            crate::run::ours::seen(p, mark).map_or(true, |s| s == crate::run::ours::Seen::Ours)
        });
        if !running || std::time::Instant::now() >= until {
            return crate::run::ours::outliving(&probes, mark);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn agy_preflight_probes_every_distinct_derived_tier_before_the_first_task() {
    let mut bench = Bench::new(HostKind::Agy);
    bench.preflight = true;
    bench.models = [
        ("opus", "gemini-4-neon-high"),
        ("sonnet", "gemini-4-neon-medium"),
        ("haiku", "gemini-4-carbon-low"),
    ]
    .into_iter()
    .map(|(t, m)| (t.to_owned(), m.to_owned()))
    .collect();
    bench.derived_models = vec![
        "gemini-4-neon-high".into(),
        "gemini-4-neon-medium".into(),
        "gemini-4-carbon-low".into(),
    ];
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\ncase \" $* \" in *\" --json-schema \"*) exec '{real}' \"$@\";; esac\ncat >/dev/null\necho '{{\"event\":\"result\",\"result\":{{\"status\":\"SUCCESS\",\"response\":\"OK\"}}}}'\n",
        log = log.display(),
        real = real.display()
    );
    write_executable(&host, &script).unwrap();
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.later = vec![Spec("b", "do b SONNET", None)];
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let invoked = bench.invoked();
    assert_eq!(
        invoked.len(),
        5,
        "three upfront probes + two tasks, zero re-probes in round 2: {invoked:?}"
    );
    let probes = invoked.get(..3).unwrap_or_default();
    for slug in [
        "gemini-4-neon-high",
        "gemini-4-neon-medium",
        "gemini-4-carbon-low",
    ] {
        assert!(
            probes
                .iter()
                .any(|c| c.contains(&format!("--model {slug}")) && !c.contains("--json-schema")),
            "missing probe for {slug}: {probes:?}"
        );
    }
    assert!(
        invoked[3].contains("--model gemini-4-neon-high")
            && invoked[4].contains("--model gemini-4-neon-medium"),
        "tasks use their derived tiers: {invoked:?}"
    );
}

#[tokio::test]
async fn agy_refused_derived_tier_stops_at_preflight_before_any_task_runs() {
    let mut bench = Bench::new(HostKind::Agy);
    bench.preflight = true;
    bench.models = [
        ("opus", "gemini-4-neon-high"),
        ("sonnet", "gemini-4-neon-medium"),
        ("haiku", "gemini-4-carbon-low"),
    ]
    .into_iter()
    .map(|(t, m)| (t.to_owned(), m.to_owned()))
    .collect();
    bench.derived_models = vec![
        "gemini-4-neon-high".into(),
        "gemini-4-neon-medium".into(),
        "gemini-4-carbon-low".into(),
    ];
    let error = agy_selection("gemini-4-carbon-low");
    let refused = json!({"event":"result","result":{"status":"ERROR","error":error}});
    let (host, real, log) = (
        bench.path("host"),
        bench.path("host.real"),
        bench.path("log"),
    );
    std::fs::rename(&host, &real).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\ncat >/dev/null\ncase \" $* \" in\n  *\" --model gemini-4-carbon-low \"*) printf '%s\\n' '{refused}'; exit 1;;\n  *) echo '{{\"event\":\"result\",\"result\":{{\"status\":\"SUCCESS\",\"response\":\"OK\"}}}}';;\nesac\n",
        log = log.display()
    );
    write_executable(&host, &script).unwrap();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer
            .text
            .contains("preflight: gemini-4-carbon-low was refused before any task ran"),
        "{}",
        answer.text
    );
    assert!(bench.calls().is_empty(), "no task dispatched");
    assert!(fake.submits.borrow().is_empty(), "nothing submitted");
}

#[tokio::test]
async fn an_inconclusive_probe_persists_its_degraded_note_before_the_first_task_runs() {
    for (inconclusive, probe) in [(true, "echo boom >&2; exit 1;"), (false, "")] {
        let mut bench = Bench::new(HostKind::Codex);
        bench.preflight = true;
        let (host, real, log, run) = (
            bench.path("host"),
            bench.path("host.real"),
            bench.path("log"),
            bench.path("run"),
        );
        std::fs::rename(&host, &real).unwrap();
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> '{log}/invoked'\nif [ ! -f '{log}/probed' ]; then touch '{log}/probed'; {probe}\nelse\n  for f in '{run}'/host-degraded.aside-*.json; do\n    if [ -f \"$f\" ]; then cp \"$f\" '{log}/seen-before-task.json'; fi\n  done\nfi\nexec '{real}' \"$@\"\n",
            log = log.display(),
            run = run.display(),
            real = real.display(),
        );
        write_executable(&host, &script).unwrap();
        let fake = bench.fake(vec![Spec("a", "do a", None)]);
        let answer = bench.drive(&fake).await;
        assert!(answer.finished, "{inconclusive}: {}", answer.text);
        let seen = bench.path("log/seen-before-task.json");
        if inconclusive {
            let text = std::fs::read_to_string(&seen).expect("set-aside note written before task");
            assert!(
                text.contains("preflight: big could not be checked before its first task"),
                "{text}"
            );
        } else {
            assert!(
                !seen.exists(),
                "a clean probe writes no degraded note before dispatch"
            );
            assert_eq!(fake.submits.borrow()[0].degraded, Vec::<String>::new());
        }
    }
}

/// [`Fake`] whose steps carry `degraded` (on pending steps too when `on_pending` is true) and can
/// fail a chosen 1-based `submit` call so recovery ends the run, letting the shared driver's
/// resume event replay be tested across every step and recovery shape.
struct CarriedDegraded {
    inner: Fake,
    degraded: Vec<String>,
    on_pending: bool,
    fail_on_submit: Option<usize>,
    calls: std::cell::Cell<usize>,
}

impl CarriedDegraded {
    fn new(inner: Fake, degraded: Vec<String>, on_pending: bool) -> Self {
        Self {
            inner,
            degraded,
            on_pending,
            fail_on_submit: None,
            calls: std::cell::Cell::new(0),
        }
    }
}

impl Protocol for CarriedDegraded {
    type Life = crate::run::protocol::Review;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.inner.start(cancel, taken)
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        let call = self.calls.get() + 1;
        self.calls.set(call);
        if self.fail_on_submit == Some(call) {
            return Err(anyhow::anyhow!("the step could not be read").into());
        }
        let mut step = self.inner.submit(run, said)?;
        let done = step.get("done").and_then(Value::as_bool) == Some(true);
        if !self.degraded.is_empty()
            && (done || self.on_pending)
            && let Some(obj) = step.as_object_mut()
        {
            obj.insert("degraded".into(), json!(self.degraded));
        }
        Ok(step)
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.inner.recover(run, seen, held)
    }

    fn comment(&self, run: &Path) -> Result<Value> {
        self.inner.comment(run)
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.inner.unfinished(run, not_run)
    }
}

fn degraded_events(bench: &Bench) -> Vec<String> {
    bench
        .events
        .borrow()
        .iter()
        .filter_map(|e| {
            if let Event::Degraded { note } = e {
                Some(note.clone())
            } else {
                None
            }
        })
        .collect()
}

#[tokio::test]
async fn a_resumed_run_emits_carried_over_degraded_notes_once_without_duplicating() {
    let note = "preflight: big could not be checked before its first task (exited with Some(1): boom); a refusal of it shows only when its tasks fail".to_owned();
    for (answered_before, on_pending, probe, carried, expected) in [
        // All answers landed before crash -> immediate finish on resume, no probe runs.
        (true, false, "", vec![note.clone()], 1usize),
        // Remaining task on resume; probe succeeds -> carried note still emitted once.
        (false, false, "", vec![note.clone()], 1usize),
        // Remaining task on resume; pending and finished steps both carry it -> emitted once.
        (false, true, "", vec![note.clone()], 1usize),
        // Remaining task on resume; probe fails with the same note -> emitted once, not twice.
        (
            false,
            false,
            "echo boom >&2; exit 1;",
            vec![note.clone()],
            1usize,
        ),
        // Remaining task on resume; pending step carries it and probe fails with the same note ->
        // emitted once, not duplicated by the probe or the finished step.
        (
            false,
            true,
            "echo boom >&2; exit 1;",
            vec![note.clone()],
            1usize,
        ),
        // Control: clean probe, no carried degraded note -> zero degraded events.
        (false, false, "", Vec::new(), 0usize),
    ] {
        let bench = preflighted(HostKind::Codex, probe);
        let run = bench.path("run");
        let proto = CarriedDegraded::new(
            bench.fake(vec![Spec("a", "do a", None)]),
            carried,
            on_pending,
        );
        proto.start(&Cancel::default(), &|| {}).unwrap();
        if answered_before {
            std::fs::create_dir_all(run.join("answers")).unwrap();
            std::fs::write(run.join("answers/a.json"), r#"{"answer":"ok"}"#).unwrap();
        }
        let answer = bench.drive_from(&proto, Some(&run)).await;
        assert!(answer.finished, "{}", answer.text);
        let emitted = degraded_events(&bench);
        assert_eq!(
            emitted.len(),
            expected,
            "answered={answered_before} on_pending={on_pending} probe={probe:?}: {emitted:?}"
        );
        if expected == 1 {
            assert!(
                emitted[0].contains("preflight: big could not be checked"),
                "{emitted:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_resumed_run_recovered_as_finished_emits_carried_over_degraded_notes_once() {
    let note = "preflight: big could not be checked before its first task (exited with Some(1): boom); a refusal of it shows only when its tasks fail".to_owned();
    for (fail_on_submit, on_pending, probe) in [
        // Initial resume submit fails on an already-finished degraded run (drive.rs recovery exit).
        (1usize, false, ""),
        // Post-save round submit fails during a resumed run; pending step omitted degraded.
        (2usize, false, ""),
        // Post-save round submit fails during a resumed run; pending step + failing probe both
        // saw the same note -> emitted once, not duplicated.
        (2usize, true, "echo boom >&2; exit 1;"),
    ] {
        let bench = preflighted(HostKind::Codex, probe);
        let run = bench.path("run");
        let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
        fake.ended = Some(crate::run::recovered::tests::finished(&json!({
            "run": run,
            "done": true,
            "verdict": "Approve",
            "line": "Approve — recovered",
            "report": run.join("report.md"),
            "findings": [],
            "degraded": [note],
            "filing": {"record": "filed", "lost": []},
        })));
        let mut proto = CarriedDegraded::new(fake, vec![note.clone()], on_pending);
        proto.fail_on_submit = Some(fail_on_submit);
        proto.start(&Cancel::default(), &|| {}).unwrap();
        let answer = bench.drive_from(&proto, Some(&run)).await;
        assert!(answer.finished, "{}", answer.text);
        assert_eq!(
            proto.inner.recovered.borrow().len(),
            1,
            "fail_on_submit={fail_on_submit} must exit via recovery"
        );
        let emitted = degraded_events(&bench);
        assert_eq!(
            emitted,
            vec![note.clone()],
            "fail_on_submit={fail_on_submit} on_pending={on_pending} probe={probe:?}: {emitted:?}"
        );
    }
}

/// [`Fake`] whose submit fails while holding the run's lock, after snapshotting set-aside notes
/// as the real `submitting_told` step does.
struct FailingUnderLock(Fake);

impl Protocol for FailingUnderLock {
    type Life = crate::run::protocol::Review;

    fn start(&self, cancel: &Cancel, taken: &dyn Fn()) -> Result<Value> {
        self.0.start(cancel, taken)
    }

    fn submit(&self, run: &Path, _said: &Said) -> Stepped<Value> {
        let held = craft_step::claude::lock::hold_within(run, Duration::from_secs(1))
            .map_err(anyhow::Error::from)?;
        craft_step::noted::snapshot(run);
        Err(crate::run::lock::Failed {
            error: anyhow::anyhow!("the step could not be read"),
            held: Some(held),
        })
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, held: Option<Held>) -> Result<Value> {
        self.0.recover(run, seen, held)
    }

    fn comment(&self, run: &Path) -> Result<Value> {
        self.0.comment(run)
    }

    fn unfinished(&self, run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.0.unfinished(run, not_run)
    }
}

fn aside_note_files(run: &Path) -> Vec<Vec<String>> {
    let mut files: Vec<Vec<String>> = std::fs::read_dir(run)
        .unwrap()
        .filter_map(|e| {
            let path = e.unwrap().path();
            let name = path.file_name()?.to_string_lossy();
            (name.starts_with("host-degraded.aside-") && name.ends_with(".json"))
                .then(|| serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap())
        })
        .collect();
    files.sort();
    files
}

#[tokio::test]
async fn keep_remaining_without_lock_adds_only_round_notes_without_duplicating_preflight() {
    let mut bench = preflighted(HostKind::Codex, "echo boom >&2; exit 1;");
    bench.concurrency = 1;
    let fake = bench.fake(vec![
        Spec("n", "do n", Some("nix-reviewer")),
        Spec("a", "NOLOGIN", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert_eq!(fake.submits.borrow().len(), 0, "nothing submitted");
    let run = bench.path("run");
    assert!(
        !craft_step::noted::file(&run).exists(),
        "unlocked stop writes set-aside files, not host-degraded.json"
    );
    let aside = aside_note_files(&run);
    assert_eq!(
        aside.len(),
        2,
        "one preflight aside + one round-only aside: {aside:?}"
    );
    assert_eq!(
        aside
            .iter()
            .filter(|notes| notes.len() == 1
                && notes[0].contains("preflight: big could not be checked"))
            .count(),
        1,
        "preflight note must not be duplicated across aside files: {aside:?}"
    );
    assert_eq!(
        aside
            .iter()
            .filter(|notes| notes.len() == 1 && notes[0].contains("`nix-reviewer`"))
            .count(),
        1,
        "round note written alone to its own aside file: {aside:?}"
    );
    craft_step::noted::snapshot(&run);
    let kept = craft_step::noted::kept(&run).unwrap();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(
        kept.iter()
            .any(|n| n.contains("preflight: big could not be checked")),
        "{kept:?}"
    );
    assert!(
        kept.iter().any(|n| n.contains("`nix-reviewer`")),
        "{kept:?}"
    );
}

#[tokio::test]
async fn keep_remaining_under_lock_writes_all_notes_to_host_degraded_json() {
    let bench = preflighted(HostKind::Codex, "echo boom >&2; exit 1;");
    let proto = FailingUnderLock(bench.fake(vec![Spec("n", "do n", Some("nix-reviewer"))]));
    let answer = bench.drive(&proto).await;
    assert!(!answer.finished, "{}", answer.text);
    assert_eq!(proto.0.recovered.borrow().len(), 1);
    let run = bench.path("run");
    let held_notes: Vec<String> = serde_json::from_str(
        &std::fs::read_to_string(craft_step::noted::file(&run))
            .expect("host-degraded.json written under lock"),
    )
    .unwrap();
    assert_eq!(held_notes.len(), 2, "{held_notes:?}");
    assert!(
        held_notes
            .iter()
            .any(|n| n.contains("preflight: big could not be checked")),
        "{held_notes:?}"
    );
    assert!(
        held_notes.iter().any(|n| n.contains("`nix-reviewer`")),
        "{held_notes:?}"
    );
    craft_step::noted::snapshot(&run);
    let kept = craft_step::noted::kept(&run).unwrap();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(
        kept.iter()
            .any(|n| n.contains("preflight: big could not be checked")),
        "{kept:?}"
    );
    assert!(
        kept.iter().any(|n| n.contains("`nix-reviewer`")),
        "{kept:?}"
    );
}
