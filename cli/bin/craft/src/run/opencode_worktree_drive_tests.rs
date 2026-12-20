//! OpenCode 2.x worktree-switch ephemeral server handoff, shutdown, and stop-signal handling
//! (`drive::host_there` / `drive_there`; realm @nick/craft, node #1049).

use std::sync::Arc;
use std::time::Duration;

use craft_agent::opencode::Server;

use super::{Bench, HostKind, SETTLING, Spec, write_executable};

#[cfg(target_os = "linux")]
fn pid_alive(pid: u32) -> bool {
    let Ok(text) = std::fs::read_to_string(format!("/proc/{pid}/stat")) else {
        return false;
    };
    !text
        .split_once(") ")
        .is_some_and(|(_, rest)| rest.starts_with('Z'))
}

#[tokio::test]
async fn worktree_switch_shuts_down_initial_server_immediately_and_worktree_server_on_exit() {
    let mut bench = Bench::new(HostKind::OpenCode);
    let worktree = bench.path("worktree");
    std::fs::create_dir_all(&worktree).unwrap();

    let init_pid_file = bench.path("init_serve.pid");
    let wt_pid_file = bench.path("wt_serve.pid");
    let run_saw = bench.path("run_saw.txt");
    let wt_canon = worktree.canonicalize().unwrap();

    let script = format!(
        r#"#!/bin/sh
case "$1" in
  --version) echo 'opencode v2.6.3' ;;
  serve)
    here=$(pwd -P)
    if [ "$here" = '{wt}' ]; then
      echo $$ > '{wt_pid}'
      printf 'server listening on http://127.0.0.1:42462\n'
    else
      echo $$ > '{init_pid}'
      printf 'server listening on http://127.0.0.1:42461\n'
    fi
    exec sleep 60
    ;;
  debug)
    case "$2" in
      agents) echo '[{{"id":"review-task"}}]' ;;
      config) echo '[{{"type":"document","info":{{"model":"p/m"}}}}]' ;;
      *) exit 9 ;;
    esac
    ;;
  'session') exit 0 ;;
  run)
    cat > /dev/null
    init_pid=$(cat '{init_pid}')
    if kill -0 "$init_pid" 2>/dev/null; then init_alive=yes; else init_alive=no; fi
    printf '%s|%s\n' "$*" "$init_alive" > '{run_saw}'
    printf '%s\n' '{{"type":"step_start","part":{{}}}}' '{{"type":"text","part":{{"id":"p","text":"```craft-answer\n{{\"answer\":\"ok\"}}\n```"}}}}'
    ;;
  *) exit 9 ;;
esac
"#,
        wt = wt_canon.display(),
        wt_pid = wt_pid_file.display(),
        init_pid = init_pid_file.display(),
        run_saw = run_saw.display(),
    );
    write_executable(&bench.path("host"), &script).unwrap();

    let initial = Arc::new(
        Server::start(
            &bench.path("host"),
            &bench.path("repo"),
            &[],
            Duration::from_secs(5),
        )
        .await
        .unwrap(),
    );
    assert_eq!(initial.url(), "http://127.0.0.1:42461");
    let init_pid = initial.pid().unwrap();
    bench.opencode_server = Some(Arc::clone(&initial));

    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.worktree = Some(worktree);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);

    assert_eq!(
        initial.pid(),
        None,
        "initial server must be shut down on worktree switch"
    );
    let saw = std::fs::read_to_string(&run_saw).unwrap();
    assert!(
        saw.contains("--server http://127.0.0.1:42462|no"),
        "task must target the worktree server after initial server is already gone: {saw:?}"
    );

    let wt_pid: u32 = std::fs::read_to_string(&wt_pid_file)
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    #[cfg(target_os = "linux")]
    {
        assert!(
            !pid_alive(init_pid),
            "initial server pid {init_pid} lingered"
        );
        assert!(
            !pid_alive(wt_pid),
            "worktree server pid {wt_pid} lingered after drive exited"
        );
    }
    let _ = (init_pid, wt_pid);
}

#[tokio::test]
async fn stop_signal_during_worktree_host_startup_returns_signalled_not_host_stop() {
    let _settling = SETTLING.lock().await;
    let mut bench = Bench::new(HostKind::OpenCode);
    let worktree = bench.path("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    let wt_pid_file = bench.path("wt_slow.pid");

    let script = format!(
        r#"#!/bin/sh
case "$1" in
  --version) echo 'opencode v2.6.3' ;;
  serve) echo $$ > '{wt_pid}'; exec sleep 60 ;;
  *) exit 9 ;;
esac
"#,
        wt_pid = wt_pid_file.display(),
    );
    write_executable(&bench.path("host"), &script).unwrap();

    bench.stop_once = Some(wt_pid_file.clone());
    bench.stop_after = Some((Duration::from_millis(20), 143));
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.worktree = Some(worktree);

    let (answer, code) = bench.drive_exit_from(&fake, None, false).await;
    assert_eq!(code, 143, "{}", answer.text);
    assert!(
        answer.text.contains("stopped by a signal (exit 143)"),
        "expected Ending::Signalled, not StopCause::Host: {}",
        answer.text
    );
    assert!(
        !answer.text.contains("cannot run its tasks"),
        "{}",
        answer.text
    );

    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    #[cfg(target_os = "linux")]
    {
        let wt_pid: u32 = std::fs::read_to_string(&wt_pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        assert!(
            !pid_alive(wt_pid),
            "worktree server pid {wt_pid} lingered after stop during host_there"
        );
    }
}
