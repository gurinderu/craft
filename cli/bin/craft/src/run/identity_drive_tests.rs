//! What the loop asks the host of itself and writes on each attempt line (realm @nick/craft, node
//! #89): the agent each task ran on and where its body came from; the host's configuration asked
//! once the run is open and not finished, a stopping signal meanwhile ending the ask and the run.

use std::time::Instant;

use super::*;

/// A 2.x OpenCode whose preflight listed `agents`, none naming a model of its own.
fn opencode(agents: &[&str]) -> Bench {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(agents.iter().map(|a| (*a).to_owned()).collect());
    bench.identity = crate::run::identity::Identity::known(Some("opencode v2.5.1".into()));
    bench
}

/// The stand-in host behind one that answers its configuration and agents as `config` says — echo
/// it, or hang, its pid in `ask-pid` — logging each ask in `asked`, and how every call was made —
/// its directory, plugin root and craft's task marker — in `how`.
fn asking(bench: &Bench, config: &str) {
    let (host, tasks, log) = (
        bench.path("host"),
        bench.path("host-tasks"),
        bench.path("log"),
    );
    std::fs::rename(&host, &tasks).unwrap();
    let script = format!(
        "#!/bin/sh\necho \"$1 | $(pwd -P) | $CLAUDE_PLUGIN_ROOT | $CRAFT_RETRO_HOOK\" >> '{log}/how'\nif [ \"$1\" = debug ]; then echo $$ > '{log}/ask-pid'; echo \"$*\" >> '{log}/asked'; {config}; exit 0; fi\nexec '{tasks}' \"$@\"\n",
        log = log.display(),
        tasks = tasks.display()
    );
    write_executable(&host, &script).unwrap();
}

/// Each attempt line's agent and body, by task id.
fn placed(bench: &Bench) -> Vec<(String, Option<String>, Option<String>)> {
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let mut out: Vec<_> = ledger
        .lines
        .into_iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some((a.id, a.agent, a.body)),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    out.sort();
    out
}

#[tokio::test]
async fn each_attempt_line_names_the_agent_its_task_ran_on_and_where_its_body_came_from() {
    let some = |s: &str| Some(s.to_owned());
    for (agents, own) in [
        (
            &["review-task", "rust-reviewer"][..],
            ("rust-reviewer", "own"),
        ),
        (
            &["review-task"][..],
            ("review-task", "claude-code:rust-reviewer"),
        ),
    ] {
        let bench = opencode(agents);
        asking(&bench, "echo '[]'");
        let fake = bench.fake(vec![
            Spec("a", "do a", Some("rust-reviewer")),
            Spec("b", "do b", None),
        ]);
        let answer = bench.drive(&fake).await;
        assert!(answer.finished, "{}", answer.text);
        assert_eq!(
            placed(&bench),
            [
                ("a".to_owned(), some(own.0), some(own.1)),
                ("b".to_owned(), some("review-task"), some("bare")),
            ],
            "{agents:?}"
        );
    }
}

#[tokio::test]
async fn an_open_run_asks_its_host_once_and_a_finished_one_asks_nothing() {
    let bench = opencode(&["review-task"]);
    asking(&bench, "echo '[]'");
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    assert!(bench.drive(&fake).await.finished);
    let asked = std::fs::read_to_string(bench.path("log/asked")).unwrap();
    assert_eq!(
        asked.lines().collect::<Vec<_>>(),
        ["debug config", "debug agents"],
        "asked as a task is run: no flag of its own"
    );
    let how = std::fs::read_to_string(bench.path("log/how")).unwrap();
    let ways: std::collections::BTreeSet<&str> = how
        .lines()
        .map(|l| l.split_once(" | ").map_or(l, |(_, way)| way))
        .collect();
    assert_eq!(ways.len(), 1, "every ask made as every task was run: {how}");
    assert!(how.lines().any(|l| l.starts_with("run ")), "{how}");
    // A resume whose step finished the run already asks nothing.
    let done = opencode(&["review-task"]);
    asking(&done, "echo '[]'");
    let fake = done.fake(Vec::new());
    let answer = done.drive_from(&fake, Some(&done.path("run"))).await;
    assert!(answer.finished, "{}", answer.text);
    assert!(
        !done.path("log/asked").exists(),
        "a finished run asks nothing"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_signal_during_the_ask_kills_it_and_ends_the_run_before_any_task() {
    let _turn = SETTLING.lock().await;
    let mut bench = opencode(&["review-task"]);
    asking(&bench, "sleep 30");
    bench.stop_after = Some((Duration::from_millis(100), 143));
    bench.stop_once = Some(bench.path("log/asked"));
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let began = Instant::now();
    let answer = bench.drive(&fake).await;
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "the ask's 30 s were not waited out: {:?}",
        began.elapsed()
    );
    assert!(!answer.finished);
    assert!(
        answer.text.contains("stopped by a signal (exit 143)"),
        "{}",
        answer.text
    );
    assert!(bench.calls().is_empty(), "no task ran: {:?}", bench.calls());
    let rounds: Vec<String> = bench
        .lines
        .borrow()
        .iter()
        .filter(|l| l.starts_with("round "))
        .cloned()
        .collect();
    assert!(rounds.is_empty(), "no round began: {rounds:?}");
    let noted: Vec<String> = bench
        .lines
        .borrow()
        .iter()
        .filter(|l| l.contains("OpenCode") && l.contains("shadow of narrowing"))
        .cloned()
        .collect();
    assert!(
        noted.is_empty(),
        "a stopped ask notes no host that could not say: {noted:?}"
    );
    let pid = std::fs::read_to_string(bench.path("log/ask-pid")).unwrap();
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    assert!(
        !Path::new(&format!("/proc/{}", pid.trim())).exists(),
        "the ask is gone"
    );
}
