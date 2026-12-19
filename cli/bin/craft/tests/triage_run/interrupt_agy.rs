//! A stopping signal during `agy models` lookup in `craft triage run` (realm @nick/craft,
//! node #1050): kills the lookup's process group and exits with the signal's code before
//! `pinned::refusal_in` and before `start`.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::fixture::{Bench, result};
use super::ours;

#[test]
fn a_signal_during_agy_models_exits_with_signal_before_refusal_and_start() {
    for pinned in [true, false] {
        let b = Bench::new();
        let mark = ours::fresh();
        let body = r#"if [ "$1" = "models" ]; then
  sleep 300 &
  echo $! > "$FIXTURE/grandchild"
  echo $$ > "$FIXTURE/pid.tmp"
  mv "$FIXTURE/pid.tmp" "$FIXTURE/pid"
  wait
fi
echo "$@" > "$FIXTURE/unexpected"
exit 1
"#;
        crate::common::write_executable(&b.path("host"), &ours::marked(&mark, body)).unwrap();
        let mut cmd = b.new_run("agy", "ok");
        cmd.args(["--models", "claude-opus-4-6-thinking"])
            .env(ours::MARK, &mark)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if pinned {
            cmd.env("CRAFT_MEMORY", "mcp test store");
        }
        let mut child = cmd.spawn().unwrap();
        let bound = Instant::now() + Duration::from_secs(15);
        while !b.path("pid").exists() && Instant::now() < bound {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(b.path("pid").exists(), "agy models never started");
        assert!(
            Command::new("kill")
                .args(["-TERM", &child.id().to_string()])
                .status()
                .unwrap()
                .success()
        );
        let bound = Instant::now() + Duration::from_secs(10);
        while child.try_wait().unwrap().is_none() && Instant::now() < bound {
            std::thread::sleep(Duration::from_millis(20));
        }
        if child.try_wait().unwrap().is_none() {
            child.kill().unwrap();
        }
        let out = child.wait_with_output().unwrap();
        let pids: Vec<i32> = ["pid", "grandchild"]
            .iter()
            .map(|f| {
                std::fs::read_to_string(b.path(f))
                    .unwrap()
                    .trim()
                    .parse()
                    .unwrap()
            })
            .collect();
        let left = ours::outliving_after(&pids, &mark, Duration::from_secs(3));
        assert!(left.is_empty(), "agy models outlived craft: {left:?}");
        b.expect(&out, 143);
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(
            said.contains(
                "Triage stopped: triage run was stopped by a signal (exit 143). Nothing ran."
            ),
            "pinned={pinned}: {said}"
        );
        assert_eq!(result(&out)["exit_code"], 143);
        assert!(result(&out)["run"].is_null());
        assert!(!b.path("unexpected").exists(), "no host task may run");
        assert!(!b.path("run").exists(), "start must not create run dir");
        assert!(b.index().is_empty(), "nothing filed in run store");
    }
}
