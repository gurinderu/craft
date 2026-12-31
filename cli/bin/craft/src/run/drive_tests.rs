//! The loop end to end against a stand-in binary ([`Fake`], acting as the step protocol's binary
//! does) and stand-in host CLIs: shell scripts that act on a word in their task's
//! prompt — FAIL fails, FAIL-ONCE fails the first time, HANG outlives its deadline, LIMIT says the
//! usage limit, MAX-RATE-TEXT says a sustained rate limit's words on stderr and MAX-RATE the host's
//! error event for it on stdout (realm @nick/craft, node #715), NOLOGIN says no account is logged
//! in, BLOCKED (Codex, opencode) answers that it could not look, PROSE (opencode) answers in prose
//! alone, DENIED (opencode) has its reads refused and answers nothing, RATE refuses for the request
//! rate while as many RATE tasks as the `cap` file in the log says are answering (counted under a
//! lock, so exactly) and RATE-ALWAYS always, each try of either a line in `tries` (realm @nick/craft,
//! node #889); BALANCE and its kin refuse for the account's balance or fail at the provider, as
//! `provider_drive_tests.rs` says (realm @nick/craft, node #639), PER-MINUTE-SPENT (opencode) after
//! a step that spent, QUICK answers at once rather than after 0.3 s — and otherwise answer. With a `deaf` file in the log the script ignores SIGTERM from
//! its first line and says so with `deaf-ready`, once its `call-` file is written.

use std::cell::RefCell;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Result, bail};
use craft_review::cancel::Cancel;
use craft_step::claude::lock::Held;
use serde_json::{Value, json};

use super::HostKind;
use super::drive::Driver;
use super::ending::{Answer, drive};
use super::events::Event;
use super::exe::write_executable;
use super::host::Host;
use super::limit::{MAX_RATE, MAX_RATE_EVENT};
use super::models::ModelTable;
use super::protocol::{Protocol, Said, Seen, Stepped};
use super::round::RoundCtx;
use provider::{
    CODEX_402, CODEX_500, OPENCODE_402, OPENCODE_500, OPENCODE_PER_MINUTE, PI_402, PI_PER_MINUTE,
};

/// How long the stopping signal waits for its file: past it the signal is sent anyway, and the
/// test's own checks on what the file stands for fail instead of the test hanging.
const STOP_ONCE_BOUND: Duration = Duration::from_secs(10);

/// The longest a RATE task the stand-in took holds for a refusal, by the clock, in whole seconds;
/// past it the task answers and says the state it gave up in, in `waited-out`. Each hold's end is a
/// line in `holds`: `refusal`, `width`, `all` (every task answered or taken) or `clock`, and
/// `refusal-at-once` for a refusal its first look already finds — no wait it held; a task whose
/// first look finds the width at or under `cap`, or every task answered or taken, never held. With
/// a `pause` file in the log a task it took writes `paused` and waits for `go` — with no `go`,
/// for 6000 sleeps of 10 ms, at least a minute — before its first look, so a test can put a
/// refusal between the two. A GATHER task holds its answer as long as a RATE task's hold, until a
/// task has seen as many in flight as `gather` says.
const RATE_HOLD: Duration = Duration::from_secs(5);

/// Every test of this binary that settles the stop list, in whatever module, takes its turn here,
/// from before it stops anything until its settle is over: the list is the process's own, a settle
/// joins every listed grace, another test's too, and a test that checks its own group is gone after
/// its settle — or that craft's exit waits its grace out — must not find it joined, and still
/// running, by a settle elsewhere.
pub(super) static SETTLING: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// One task the fake start lays out: its id, prompt, and the agent it names.
struct Spec(&'static str, &'static str, Option<&'static str>);

/// The stand-in binary: one step of tasks; each submit hands out again (twice at most) each task
/// with no answer that was not abandoned — none once a submit carries a limit — then finishes with
/// one finding and `verdict`.
struct Fake {
    run: PathBuf,
    tasks: Vec<Spec>,
    verdict: &'static str,
    /// What came of the finished run's record.
    record: &'static str,
    broken: bool,
    /// craft's own worktree the steps name as the run's repo, with its line.
    worktree: Option<PathBuf>,
    submits: RefCell<Vec<Said>>,
    filed: RefCell<Vec<String>>,
    /// The start runs until a stop is asked of it, as a long gate does: whether one was.
    slow_start: Option<std::cell::Cell<bool>>,
    /// The start fails with this error once it returns.
    start_fails: Option<&'static str>,
    /// What the recovery of a lost step prints, in place of a run it stopped in round 2, its stop
    /// filed.
    ended: Option<Value>,
    /// What each recovery was told of the usage limit the loop saw.
    recovered: RefCell<Vec<Option<String>>>,
    /// Tasks first handed out by the second step.
    later: Vec<Spec>,
}

impl Fake {
    fn new(run: &Path, tasks: Vec<Spec>) -> Self {
        Self {
            run: run.to_path_buf(),
            tasks,
            verdict: "Approve",
            record: "filed",
            broken: false,
            worktree: None,
            submits: RefCell::default(),
            filed: RefCell::default(),
            slow_start: None,
            start_fails: None,
            ended: None,
            recovered: RefCell::default(),
            later: Vec::new(),
        }
    }

    fn task(&self, s: &Spec) -> Value {
        let file = |d: &str, ext: &str| {
            self.run
                .join(d)
                .join(format!("{}{ext}", s.0))
                .display()
                .to_string()
        };
        // A task whose prompt says SONNET asks for that tier, every other for opus.
        let tier = if s.1.contains("SONNET") {
            "sonnet"
        } else {
            "opus"
        };
        // One whose prompt says RECALL is the memory recall, every other a lens.
        let kind = if s.1.contains("RECALL") {
            "recall"
        } else {
            "lens"
        };
        let mut t = json!({"id": s.0, "label": s.0, "model": tier, "kind": kind, "promptFile": file("tasks", ".md"), "schemaFile": file("tasks", ".schema.json"), "answerFile": file("answers", ".json")});
        if let (Some(a), Some(o)) = (s.2, t.as_object_mut()) {
            o.insert("agentType".into(), json!(a));
        }
        t
    }

    fn pending(&self, missing: &[&Spec]) -> Value {
        self.placed(json!({"run": self.run, "done": false, "phase": "lenses", "tasks": missing.iter().map(|s| self.task(s)).collect::<Vec<_>>()}))
    }

    /// `step` naming the worktree as the run's repo, when there is one.
    fn placed(&self, mut step: Value) -> Value {
        if let Some(w) = &self.worktree {
            step["repo"] = json!(w);
            step["worktree"] = json!(format!("reviewed in craft's own worktree {}", w.display()));
        }
        step
    }
}

impl Protocol for Fake {
    type Life = super::protocol::Review;

    fn start(&self, cancel: &Cancel, _: &dyn Fn()) -> Result<Value> {
        if let Some(stopped) = &self.slow_start {
            let began = std::time::Instant::now();
            while !cancel.is_cancelled() && began.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(20));
            }
            stopped.set(cancel.is_cancelled());
        }
        if let Some(why) = self.start_fails {
            bail!("{why}");
        }
        std::fs::create_dir_all(self.run.join("tasks"))?;
        for s in self.tasks.iter().chain(&self.later) {
            std::fs::write(self.run.join("tasks").join(format!("{}.md", s.0)), s.1)?;
            let schema = json!({"type": "object", "additionalProperties": false, "required": ["answer"], "properties": {"answer": {"type": "string"}, "note": {"type": "string"}, "blocked": {"type": "object"}}});
            std::fs::write(
                self.run.join("tasks").join(format!("{}.schema.json", s.0)),
                schema.to_string(),
            )?;
        }
        Ok(self.pending(&self.tasks.iter().collect::<Vec<_>>()))
    }

    fn submit(&self, run: &Path, said: &Said) -> Stepped<Value> {
        if self.broken {
            return Err(anyhow::anyhow!("the step could not be read").into());
        }
        self.submits.borrow_mut().push(said.clone());
        let submits = self.submits.borrow();
        let abandoned: Vec<&String> = submits.iter().flat_map(|s| &s.abandoned).collect();
        let missing: Vec<&Spec> = self
            .tasks
            .iter()
            .chain(&self.later)
            .filter(|s| {
                !run.join("answers").join(format!("{}.json", s.0)).exists()
                    && !abandoned.iter().any(|a| *a == s.0)
            })
            .collect();
        // A limit stops the run, as the binary stops it: nothing is handed out again.
        let limited = said.limit.is_some();
        if !missing.is_empty() && submits.len() < 3 && !limited {
            return Ok(self.pending(&missing));
        }
        Ok(self.placed(
            json!({"run": run, "done": true, "report": run.join("report.md"), "verdict": self.verdict, "line": format!("{} — fake review", self.verdict), "findings": [{"severity": "High", "file": "src/a.rs", "line": 3, "title": "a fake finding", "tier": "confirmed"}], "filing": {"record": self.record, "lost": []}}),
        ))
    }

    fn recover(&self, run: &Path, seen: &Seen<'_>, _: Option<Held>) -> Result<Value> {
        self.recovered
            .borrow_mut()
            .push(seen.limit.map(str::to_owned));
        Ok(self.ended.clone().unwrap_or_else(|| {
            super::recovered::tests::stopped(
                run,
                "round 2, phase lenses",
                "lenses",
                &json!({"filed": true, "lost": []}),
            )
        }))
    }

    fn comment(&self, _run: &Path) -> Result<Value> {
        bail!("not asked")
    }

    fn unfinished(&self, _run: &Path, not_run: &[&str]) -> Option<Vec<String>> {
        self.filed.borrow_mut().push(not_run.join(" | "));
        Some(Vec::new())
    }
}

/// The stand-in host CLI's script: `read` puts the task's prompt in `$input`, `answer` answers.
fn host_script(log: &Path, read: &str, answer: &str) -> String {
    let log = log.display();
    format!(
        r#"#!/bin/sh
if [ -f '{log}/deaf' ]; then trap '' TERM; fi
{read}
mkdir -p '{log}/live'; touch '{log}/live/'$$; ls '{log}/live' | wc -l >> '{log}/alive'
case "$input" in
  *RATE-ALWAYS*) echo $$ >> '{log}/tries'; rm -f '{log}/live/'$$; echo 'ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s' >&2; exit 1;;
  *RATE*) echo $$ >> '{log}/tries'; l=0; until mkdir '{log}/lock' 2>/dev/null || [ $l -ge 6000 ]; do sleep 0.01; l=$((l+1)); done
    mkdir -p '{log}/held'; n=$(ls '{log}/held' | wc -l)
    if [ "$n" -ge "$(cat '{log}/cap')" ]; then echo $$ >> '{log}/refused'; rmdir '{log}/lock'; rm -f '{log}/live/'$$; echo 'ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s' >&2; exit 1; fi
    touch '{log}/held/'$$; seen=$(cat '{log}/refused' 2>/dev/null | wc -l); rmdir '{log}/lock'
    if [ -f '{log}/pause' ]; then touch '{log}/paused'; p=0; until [ -f '{log}/go' ] || [ $p -ge 6000 ]; do sleep 0.01; p=$((p+1)); done; fi
    ends=$(($(date +%s) + {hold})); w=0
    while :; do
      if [ "$(cat '{log}/refused' 2>/dev/null | wc -l)" -gt "$seen" ]; then why=refusal
      elif [ "$(cat '{log}/width')" -le "$(cat '{log}/cap')" ]; then why=width
      elif [ $(($(ls '{log}/answered' 2>/dev/null | wc -l) + $(ls '{log}/held' | wc -l))) -ge "$(cat '{log}/total')" ]; then why=all
      elif [ "$(date +%s)" -ge "$ends" ]; then why=clock; echo "width $(cat '{log}/width'), held $(ls '{log}/held' | wc -l), answered $(ls '{log}/answered' 2>/dev/null | wc -l), refused $(cat '{log}/refused' 2>/dev/null | wc -l) ($seen when taken)" >> '{log}/waited-out'
      else w=$((w+1)); sleep 0.01; continue; fi
      break; done
    if [ $w -gt 0 ]; then echo "$why" >> '{log}/holds'; elif [ "$why" = refusal ]; then echo refusal-at-once >> '{log}/holds'; fi;;
esac
printf '%s' "$input" > '{log}/call-'$$; echo "$@" > '{log}/argv-'$$; echo "$CLAUDE_PLUGIN_ROOT" > '{log}/root'; pwd -P > '{log}/cwd'
if [ -f '{log}/deaf' ]; then touch '{log}/deaf-ready'; fi
case "$input" in *HANG*) sleep 30;; esac
case "$input" in *GATHER*) ends=$(($(date +%s) + {hold}))
  until [ "$(sort -n '{log}/alive' | tail -n 1)" -ge "$(cat '{log}/gather')" ] || [ "$(date +%s)" -ge "$ends" ]; do sleep 0.01; done;; esac
case "$input" in *QUICK*) ;; *) sleep 0.3;; esac; rm -f '{log}/live/'$$ '{log}/held/'$$
case "$input" in *RATE*) mkdir -p '{log}/answered'; touch '{log}/answered/'$$;; esac
case "$input" in
  *FAIL-ONCE*) if [ ! -f '{log}/failed-once' ]; then touch '{log}/failed-once'; echo boom >&2; exit 1; fi;;
  *FAIL*) echo boom >&2; exit 1;;
  *AGY-LOGIN*) echo '{{"event":"result","result":{{"status":"ERROR","error":"authentication failed or timed out"}}}}'; exit 1;;
  *NOLOGIN*) echo 'ERROR: unexpected status 401 Unauthorized: Missing bearer or basic authentication in header, url: x' >&2; echo 'No API key found for x' >&2; exit 1;;
  *MAX-RATE-TEXT*) echo '{MAX_RATE}' >&2; exit 1;;
  *MAX-RATE*) printf '%s\n' '{MAX_RATE_EVENT}'; exit 1;;
  *LIMIT*) echo "ERROR: You've hit your usage limit. Try again in 3 hours." >&2; exit 1;;
  *QUOTES-BALANCE*) echo 'src/pay.rs: 402 Payment Required: Insufficient Balance' >&2; echo boom >&2; exit 1;;
  *BALANCE-EVENT*) printf '%s\n' '{OPENCODE_402}'; exit 1;;
  *BALANCE-PI*) printf '%s\n' '{PI_402}'; exit 0;;
  *BALANCE*) echo 'ERROR: Reconnecting... 1/5' >&2; echo '{CODEX_402}' >&2; exit 1;;
  *PROVIDER-EVENT*) printf '%s\n' '{OPENCODE_500}'; exit 1;;
  *PER-MINUTE-SPENT*) printf '%s\n' '{{"type":"step_finish","part":{{"cost":0.01,"tokens":{{"input":5,"output":2}}}}}}' '{OPENCODE_PER_MINUTE}'; exit 1;;
  *PER-MINUTE-EVENT*) printf '%s\n' '{OPENCODE_PER_MINUTE}'; exit 1;;
  *PER-MINUTE-PI*) printf '%s\n' '{PI_PER_MINUTE}'; exit 0;;
  *PROVIDER*) echo '{CODEX_500}' >&2; exit 1;;
  *BLOCKED*) blocked=1;;
  *DENIED*) denied=1;;
  *REFUSED*) refused=1;;
  *INCIDENTAL*) incidental=1;;
esac
{answer}
"#,
        hold = RATE_HOLD.as_secs()
    )
}

const CODEX_READ: &str =
    r#"input=$(cat); prev=""; for a in "$@"; do [ "$prev" = "-o" ] && out="$a"; prev="$a"; done"#;
const CODEX_ANSWER: &str = r#"if [ -n "$blocked" ]; then printf '{"answer":"","note":null,"blocked":{"couldNotLook":true,"what":"bwrap: Operation not permitted"}}' > "$out"; else printf '{"answer":"ok","note":null}' > "$out"; fi"#;
const PI_READ: &str = r#"for a in "$@"; do msg="$a"; done; file=$(printf '%s' "$msg" | sed -n 's/^Read the file \([^ ]*\) and do.*/\1/p'); input=$(cat "$file")"#;
const PI_ANSWER: &str = r#"printf 'Done.\n```craft-answer\n{"answer": "ok"}\n```\n'"#;
/// A message that names no prompt file carries its prompt itself.
const OPENCODE_READ: &str = r#"msg=$(cat); printf '%s' "$msg" > "$0.msg-$$"; file=$(printf '%s' "$msg" | sed -n 's/^Read the file \([^ ]*\) and do.*/\1/p'); if [ -n "$file" ]; then input=$(cat "$file"); else input="$msg"; fi"#;
/// opencode's reply as `opencode run --format json` prints it: PROSE answers in prose with no
/// answer block, BLOCKED with one that says it could not look (realm @nick/craft, node #858);
/// DENIED, REFUSED and INCIDENTAL print a refused read before what they answer; on `memory-recall`,
/// which may read nothing outside the repository, a craft skill file the message names is read and
/// refused first, as opencode refuses it (realm @nick/craft, node #951).
const OPENCODE_ANSWER: &str = r#"case "$*" in *"--agent memory-recall"*) skill=$(printf '%s' "$msg" | grep -o '/[^ `]*/root/skills/[^ `]*' | head -n 1)
  if [ -n "$skill" ]; then printf '%s\n' '{"type":"step_start","part":{}}' "{\"type\":\"tool_use\",\"part\":{\"tool\":\"read\",\"state\":{\"status\":\"error\",\"input\":{\"path\":\"$skill\"},\"error\":\"Permission denied: external_directory\"}}}"; fi;; esac
case "$input" in *PROSE*) printf '%s\n' '{"type":"text","part":{"id":"p","text":"I ran nothing.\n\n2. paste both files here.\n\nThen I will carry out the brief."}}'; exit 0;; esac
if [ -n "$blocked" ]; then printf '%s\n' '{"type":"text","part":{"id":"p","text":"```craft-answer\n{\"answer\": \"\", \"blocked\": {\"couldNotLook\": true, \"what\": \"cargo-audit not installed\"}}\n```"}}'; exit 0; fi
if [ -n "$denied" ]; then printf '%s\n' '{"type":"step_start","part":{}}' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/run/x"},"error":"Permission denied: external_directory"}}}' '{"type":"text","part":{"id":"p","text":"I could not read it."}}'; exit 0; fi
if [ -n "$refused$incidental" ]; then printf '%s\n' '{"type":"step_start","part":{}}' '{"type":"tool_use","part":{"tool":"read","state":{"status":"completed","input":{"path":"src/a.rs"}}}}' '{"type":"tool_use","part":{"tool":"read","state":{"status":"error","input":{"path":"/home/u/.cargo/registry/x.rs"},"error":"Permission denied: external_directory"}}}'; fi
if [ -n "$incidental" ]; then printf '%s\n' '{"type":"text","part":{"id":"p","text":"Out of turns."}}'; exit 0; fi
printf '%s\n' '{"type":"step_start","part":{}}' '{"type":"text","part":{"id":"p","text":"Done.\n```craft-answer\n{\"answer\": \"ok\"}\n```"}}' '{"type":"step_finish","part":{"cost":0.01,"tokens":{"input":5,"output":2}}}'"#;

struct Bench {
    dir: tempfile::TempDir,
    kind: HostKind,
    concurrency: usize,
    deadline: Option<Duration>,
    /// The pace's first backoff wait: a millisecond, so no test sleeps through a backoff.
    backoff: Duration,
    agents: Option<Vec<String>>,
    /// opencode's tasks handed to this delegate rather than run as `opencode run`.
    delegate: Option<super::delegate::Delegate>,
    /// Dedicated ephemeral OpenCode 2.x server owned by the run, when set.
    opencode_server: Option<std::sync::Arc<craft_agent::opencode::Server>>,
    /// Whether each model is tried before its first task (`preflight.rs`): off but where a test
    /// asks for it, so the stand-in host sees only the tasks.
    preflight: bool,
    /// pi's thinking level for each tier: none but where a test gives one.
    thinking: super::models::ThinkingTable,
    /// The host's model for each tier: opus `big`, sonnet `small`, but where a test gives others.
    models: ModelTable,
    events: RefCell<Vec<Event>>,
    /// The progress lines the drive said.
    lines: RefCell<Vec<String>>,
    /// A stopping signal's exit status, sent this long after the drive starts — after
    /// [`Self::stop_once`] and [`Self::stop_calls`] are met, when they are set.
    stop_after: Option<(Duration, u8)>,
    /// A file the stopping signal also waits for, sent once it exists or after [`STOP_ONCE_BOUND`].
    stop_once: Option<PathBuf>,
    /// How many tasks' processes the stopping signal also waits for, each known by its `call-`
    /// file in the log, within the same bound.
    stop_calls: usize,
    /// What the host's preflight said of it: nothing but where a test gives it.
    identity: crate::run::identity::Identity,
    derived_models: Vec<String>,
}

impl Bench {
    fn new(kind: HostKind) -> Self {
        let dir = tempfile::tempdir().unwrap();
        for d in ["log", "root/agents", "repo", "run"] {
            std::fs::create_dir_all(dir.path().join(d)).unwrap();
        }
        std::fs::write(
            dir.path().join("root/agents/rust-reviewer.md"),
            "---\nname: r\n---\nRUBRIC BODY",
        )
        .unwrap();
        let (read, answer) = match kind {
            HostKind::Agy => (
                "input=$(cat)",
                r#"echo '{"event":"result","result":{"status":"SUCCESS","structured_output":{"answer":"ok"}}}'"#,
            ),
            HostKind::Codex => (CODEX_READ, CODEX_ANSWER),
            HostKind::Pi => (PI_READ, PI_ANSWER),
            HostKind::OpenCode => (OPENCODE_READ, OPENCODE_ANSWER),
        };
        write_executable(
            &dir.path().join("host"),
            &host_script(&dir.path().join("log"), read, answer),
        )
        .unwrap();
        Self {
            dir,
            kind,
            concurrency: 4,
            deadline: None,
            backoff: Duration::from_millis(1),
            agents: None,
            delegate: None,
            opencode_server: None,
            preflight: false,
            thinking: super::models::ThinkingTable::new(),
            models: [("opus", "big"), ("sonnet", "small")]
                .into_iter()
                .map(|(t, m)| (t.to_owned(), m.to_owned()))
                .collect(),
            events: RefCell::default(),
            lines: RefCell::default(),
            stop_after: None,
            stop_once: None,
            stop_calls: 0,
            identity: crate::run::identity::Identity::default(),
            derived_models: Vec::new(),
        }
    }

    fn path(&self, p: &str) -> PathBuf {
        self.dir.path().join(p)
    }

    fn fake(&self, tasks: Vec<Spec>) -> Fake {
        Fake::new(&self.path("run"), tasks)
    }

    async fn drive<P: Protocol>(&self, fake: &P) -> Answer {
        self.drive_from(fake, None).await
    }

    async fn drive_from<P: Protocol>(&self, fake: &P, resume: Option<&Path>) -> Answer {
        self.drive_exit_from(fake, resume, false).await.0
    }

    /// [`Self::drive_from`], a publication when `comment`, with the exit its run command ends with.
    async fn drive_exit_from<P: Protocol>(
        &self,
        fake: &P,
        resume: Option<&Path>,
        comment: bool,
    ) -> (Answer, u8) {
        let host = Host {
            kind: self.kind,
            models: self.models.clone(),
            thinking: self.thinking.clone(),
            command: self.path("host"),
            agents: self.agents.clone(),
            delegate: self.delegate.clone(),
            opencode_server: self.opencode_server.clone(),
            identity: self.identity.clone(),
            derived_models: self.derived_models.clone(),
        };
        let (root, repo) = (self.path("root"), self.path("repo"));
        // The kind's own command, as each kind's run names it.
        let name = <P::Life as super::protocol::Lifecycle>::NAME;
        let again = |run: &str| {
            format!("this command again, `craft {name} run --backend codex --run '{run}'`")
        };
        let round = RoundCtx {
            host: &host,
            root: &root,
            repo: &repo,
            concurrency: NonZeroUsize::new(self.concurrency).unwrap(),
            deadline: self.deadline,
            backoff: Some(self.backoff),
            preflight: self.preflight,
            log: &|l| {
                // The lane's width the drive said, which the stand-in's RATE tasks read.
                if let Some(width) = l
                    .split_once(" task(s) at once now")
                    .and_then(|(said, _)| said.rsplit(' ').next())
                {
                    // Whole or not at all to the stand-in reading it: renamed into place.
                    let new = self.path("log/width.new");
                    std::fs::write(&new, width).unwrap();
                    std::fs::rename(&new, self.path("log/width")).unwrap();
                }
                self.lines.borrow_mut().push(l.to_owned());
            },
            emit: &|e| self.events.borrow_mut().push(e),
            stop: {
                let (send, stop) = tokio::sync::watch::channel(None);
                if let Some((after, code)) = self.stop_after {
                    let once = self.stop_once.clone();
                    let (log, calls) = (self.path("log"), self.stop_calls);
                    tokio::spawn(async move {
                        let bound = tokio::time::Instant::now() + STOP_ONCE_BOUND;
                        while (once.as_ref().is_some_and(|f| !f.exists()) || called(&log) < calls)
                            && tokio::time::Instant::now() < bound
                        {
                            tokio::time::sleep(Duration::from_millis(10)).await;
                        }
                        tokio::time::sleep(after).await;
                        let _gone = send.send(Some(code));
                        std::future::pending::<()>().await;
                    });
                }
                stop
            },
        };
        let driver = Driver {
            proto: fake,
            round,
            again: &again,
        };
        let (answer, code) = drive(&driver, resume, comment).await;
        // Whatever the ending, the answer says it names the way to go on exactly when it does.
        assert_eq!(
            answer.says_next,
            !answer.finished && names_next(&answer.text),
            "{}",
            answer.text
        );
        (answer, code)
    }

    fn calls(&self) -> Vec<String> {
        let mut calls: Vec<String> = std::fs::read_dir(self.path("log"))
            .unwrap()
            .filter_map(|e| {
                let e = e.unwrap();
                e.file_name()
                    .to_string_lossy()
                    .starts_with("call-")
                    .then(|| std::fs::read_to_string(e.path()).unwrap())
            })
            .collect();
        calls.sort();
        calls
    }

    fn answer(&self, id: &str) -> Value {
        serde_json::from_str(
            &std::fs::read_to_string(self.path("run/answers").join(format!("{id}.json"))).unwrap(),
        )
        .unwrap()
    }
}

/// Whether `text` names the way to go on with its run: the command on it, or a start afresh.
fn names_next(text: &str) -> bool {
    [
        " run --backend codex --run '",
        "Start a fresh review",
        "Start a new audit",
    ]
    .iter()
    .any(|way| text.contains(way))
}

/// How many tasks' processes wrote their `call-` file in `log`.
fn called(log: &Path) -> usize {
    std::fs::read_dir(log).map_or(0, |entries| {
        entries
            .filter(|e| {
                e.as_ref()
                    .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("call-"))
            })
            .count()
    })
}

#[tokio::test]
async fn agy_login_failure_in_the_envelope_stops_before_the_next_task() {
    let mut bench = Bench::new(HostKind::Agy);
    bench.concurrency = 1;
    let fake = bench.fake(vec![Spec("a", "AGY-LOGIN", None), Spec("b", "do b", None)]);
    let answer = bench.drive(&fake).await;
    assert!(
        !answer.finished
            && answer.text.contains("agy is not logged in")
            && answer.text.contains("agy login"),
        "{}",
        answer.text
    );
    assert_eq!(bench.calls().len(), 1);
}

#[tokio::test]
async fn codex_tasks_run_in_parallel_up_to_the_limit_with_their_rubric_and_model_and_the_verdict_is_printed()
 {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 2;
    let fake = bench.fake(vec![
        Spec("a", "do a", Some("rust-reviewer")),
        Spec("b", "do b", None),
        Spec("c", "do c", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert!(
        answer
            .text
            .starts_with("## Verdict\n\n✅ Approve — fake review"),
        "{}",
        answer.text
    );
    assert!(
        answer
            .text
            .contains("- [High] src/a.rs:3 — a fake finding (confirmed)"),
        "{}",
        answer.text
    );
    assert_eq!(
        bench.answer("a"),
        json!({"answer": "ok"}),
        "the forced null is dropped"
    );
    let alive = std::fs::read_to_string(bench.path("log/alive")).unwrap();
    assert!(
        alive
            .split_whitespace()
            .all(|n| n.parse::<u32>().unwrap() <= 2),
        "{alive}"
    );
    let calls = bench.calls();
    assert!(
        calls
            .iter()
            .any(|c| c.starts_with("RUBRIC BODY\n\n---\n\n") && c.contains("do a")),
        "{calls:?}"
    );
    assert_eq!(
        std::fs::read_to_string(bench.path("log/root"))
            .unwrap()
            .trim(),
        bench.path("root").display().to_string()
    );
    let submits = fake.submits.borrow();
    assert_eq!((submits.len(), submits[0].agents), (1, 3));
}

#[tokio::test]
async fn a_task_that_fails_once_is_handed_out_again_and_its_retry_answers() {
    let bench = Bench::new(HostKind::Codex);
    let fake = bench.fake(vec![Spec("a", "FAIL-ONCE", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(fake.submits.borrow().len(), 2);
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    // Both processes are in the run's task ledger; codex says no spend: unknown, never zero.
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let got: Vec<(String, bool)> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some((a.got.clone(), a.tokens.is_none())),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    assert_eq!(
        got,
        [("unanswered".into(), true), ("answered".into(), true)]
    );
}

#[tokio::test]
async fn a_late_task_is_abandoned_and_an_agent_with_no_body_said_degraded() {
    let _turn = SETTLING.lock().await;
    let mut bench = Bench::new(HostKind::Codex);
    // Between the two tasks' times with room either side: `n` answers in a third of a second
    // idle, and past two seconds was seen on a loaded host; `slow` hangs for thirty.
    bench.deadline = Some(Duration::from_secs(10));
    let fake = bench.fake(vec![
        Spec("slow", "HANG", None),
        Spec("n", "do n", Some("nix-reviewer")),
    ]);
    let answer = bench.drive(&fake).await;
    // The abandoned task's group was stopped: its grace is waited out here, not left running.
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    assert!(answer.finished, "{}", answer.text);
    let submits = fake.submits.borrow();
    assert_eq!(submits[0].abandoned, ["slow"]);
    assert_eq!(submits[0].degraded.len(), 1);
    assert!(
        submits[0].degraded[0].contains("`nix-reviewer`"),
        "{:?}",
        submits[0].degraded
    );
}

#[tokio::test]
async fn a_task_on_the_usage_limit_starts_no_other_and_the_submit_carries_the_limit() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 1;
    let fake = bench.fake(vec![
        Spec("a", "LIMIT", None),
        Spec("b", "do b", None),
        Spec("c", "do c", None),
    ]);
    bench.drive(&fake).await;
    let limit = fake.submits.borrow()[0].limit.clone();
    assert_eq!(
        limit.as_deref(),
        Some("ERROR: You've hit your usage limit. Try again in 3 hours.")
    );
    assert_eq!(fake.submits.borrow()[0].agents, 1);
    assert_eq!(
        bench.calls().iter().filter(|c| c.contains("do b")).count(),
        0
    );
}

#[tokio::test]
async fn a_sustained_rate_limit_refusal_starts_no_other_and_the_submit_carries_its_words() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 1;
    let fake = bench.fake(vec![
        Spec("a", "MAX-RATE-TEXT", None),
        Spec("b", "do b", None),
    ]);
    bench.drive(&fake).await;
    let limit = fake.submits.borrow()[0].limit.clone();
    assert_eq!(limit.as_deref(), Some(MAX_RATE));
    assert_eq!(fake.submits.borrow()[0].agents, 1);
    assert_eq!(
        bench.calls().iter().filter(|c| c.contains("do b")).count(),
        0
    );
}

#[tokio::test]
async fn no_login_stops_the_run_before_the_submit_naming_how_to_resume_and_files_it() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 1;
    let fake = bench.fake(vec![Spec("a", "NOLOGIN", None), Spec("b", "do b", None)]);
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished);
    assert!(fake.submits.borrow().is_empty());
    assert!(
        answer
            .text
            .contains("⚠️ INCOMPLETE — Codex is not logged in (401 Unauthorized"),
        "{}",
        answer.text
    );
    assert!(
        answer
            .text
            .contains("`craft review run --backend codex --run '"),
        "{}",
        answer.text
    );
    assert_eq!(
        *fake.filed.borrow(),
        ["the craft binary did not finish the run | stopped: the host could not run the tasks"],
        "the record names the cause (realm @nick/craft, node #638)"
    );
}

#[tokio::test]
async fn pi_reads_its_answer_from_what_it_printed_and_its_prompt_with_the_root_written_in() {
    let bench = Bench::new(HostKind::Pi);
    let fake = bench.fake(vec![Spec(
        "a",
        "see ${CLAUDE_PLUGIN_ROOT}/skills",
        Some("rust-reviewer"),
    )]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    assert_eq!(
        bench.calls(),
        [format!("see {}/skills", bench.path("root").display())]
    );
}

#[tokio::test]
async fn a_run_cut_short_exits_non_zero_and_says_what_the_dead_agents_wrote() {
    let bench = Bench::new(HostKind::Pi);
    let mut fake = bench.fake(vec![Spec("a", "FAIL", None), Spec("b", "FAIL", None)]);
    fake.verdict = "Warning (INCOMPLETE)";
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished);
    assert!(
        !answer.says_next,
        "the binary ended it, no resume left: {}",
        answer.text
    );
    assert!(answer.text.contains("## What the agents said\n\nThe tasks that gave no answer last wrote:\n\n- 6 task(s): `boom`"), "{}", answer.text);
    let mut died: Vec<String> = fake.submits.borrow()[0].died.clone();
    died.sort();
    assert_eq!(
        died,
        ["a=boom", "b=boom"],
        "the binary is told what each dead task wrote (realm @nick/craft, node #666)"
    );
}

/// A review the binary ended INCOMPLETE whose record did not land has a resume left, the one that
/// files it; a whole one's answer names it too, and is finished all the same.
#[tokio::test]
async fn a_run_cut_short_whose_record_did_not_land_says_how_to_go_on() {
    for (verdict, cut) in [("Warning (INCOMPLETE)", true), ("Approve", false)] {
        let bench = Bench::new(HostKind::Pi);
        let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
        (fake.verdict, fake.record) = (verdict, "failed");
        let answer = bench.drive(&fake).await;
        assert_eq!(
            (answer.finished, answer.says_next),
            (!cut, cut),
            "{}",
            answer.text
        );
        assert!(
            answer.text.contains("The run record can be filed again: "),
            "{}",
            answer.text
        );
    }
}

#[tokio::test]
async fn an_answer_that_could_not_look_is_a_failed_task_with_its_reason() {
    let bench = Bench::new(HostKind::Codex);
    let mut fake = bench.fake(vec![Spec("a", "BLOCKED", None), Spec("b", "do b", None)]);
    fake.verdict = "Warning (INCOMPLETE)";
    let answer = bench.drive(&fake).await;
    assert_eq!(
        bench.answer("a")["blocked"]["what"],
        json!("bwrap: Operation not permitted"),
        "written for the binary to fail with its reason"
    );
    let events = bench.events.borrow();
    assert!(
        events.iter().any(|e| matches!(e, Event::TaskFailed { id, reason } if id == "a" && reason == "could not review: bwrap: Operation not permitted")),
        "{events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TaskFinished { id, .. } if id == "b")),
        "{events:?}"
    );
    assert!(
        answer.text.contains("## What the agents said\n\nThe tasks that answered they could not look said:\n\n- 1 task(s): `bwrap: Operation not permitted`"),
        "{}",
        answer.text
    );
}

#[tokio::test]
async fn a_submit_that_fails_is_recovered_and_the_run_said_where_it_stands() {
    for (task, limit) in [
        ("do a", None),
        (
            "LIMIT",
            Some("ERROR: You've hit your usage limit. Try again in 3 hours."),
        ),
    ] {
        let bench = Bench::new(HostKind::Codex);
        let mut fake = bench.fake(vec![Spec("a", task, None)]);
        fake.broken = true;
        let answer = bench.drive(&fake).await;
        assert!(!answer.finished);
        assert!(
            answer.text.contains(
                "review stopped (the binary reports round 2, phase lenses): the step could not be read."
            ),
            "{}",
            answer.text
        );
        assert_eq!(
            *fake.recovered.borrow(),
            [limit.map(str::to_owned)],
            "recovered once, told the limit the round met: its stop's cause (realm @nick/craft, node #731)"
        );
        assert!(
            fake.filed.borrow().is_empty(),
            "the recovery filed the stop, the loop files no second record: {:?}",
            fake.filed.borrow()
        );
    }
}

#[tokio::test]
async fn a_stopping_signal_stops_the_round_s_tasks_and_files_the_run_incomplete() {
    let _turn = SETTLING.lock().await;
    let mut bench = Bench::new(HostKind::Codex);
    // Once both tasks run, however long the machine takes to start them.
    bench.stop_after = Some((Duration::from_millis(100), 143));
    bench.stop_calls = 2;
    let fake = bench.fake(vec![Spec("slow", "HANG", None), Spec("b", "HANG", None)]);
    let answer = bench.drive(&fake).await;
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    assert!(!answer.finished);
    assert!(
        answer
            .text
            .contains("INCOMPLETE — review run was stopped by a signal (exit 143)"),
        "{}",
        answer.text
    );
    assert!(answer.text.contains("To resume it"), "{}", answer.text);
    assert!(fake.submits.borrow().is_empty(), "nothing is submitted");
    assert_eq!(
        *fake.filed.borrow(),
        ["review run was stopped by a signal (exit 143)"]
    );
    let pids: Vec<String> = std::fs::read_dir(bench.path("log"))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            name.strip_prefix("call-").map(str::to_owned)
        })
        .collect();
    assert_eq!(pids.len(), 2, "both tasks started");
    for pid in pids {
        let alive = std::process::Command::new("kill")
            .args(["-0", "--", &format!("-{pid}")])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success();
        assert!(!alive, "the group of task process {pid} is left behind");
    }
}

/// One task at a time, a stop cuts the running one off and finds the other still waiting: the
/// ledger keeps an attempt of the one process that ran, none of the task that never started
/// (realm @nick/craft, node #892).
#[tokio::test]
async fn a_stop_writes_an_attempt_only_for_the_process_it_cut_off() {
    let _turn = SETTLING.lock().await;
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 1;
    // Once the first task runs, however long the machine takes to start it.
    bench.stop_after = Some((Duration::from_millis(100), 143));
    bench.stop_calls = 1;
    let fake = bench.fake(vec![Spec("slow", "HANG", None), Spec("b", "HANG", None)]);
    let answer = bench.drive(&fake).await;
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    assert!(!answer.finished);
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let ran: Vec<String> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some(a.id.clone()),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    assert_eq!(ran, ["slow"], "{:?}", ledger.lines);
}

#[path = "audit/ending_tests.rs"]
mod audit;

#[path = "busy_drive_tests.rs"]
mod busy;

#[path = "declined_drive_tests.rs"]
mod declined;

#[path = "publish_drive_tests.rs"]
mod publish;

#[path = "recover_busy_drive_tests.rs"]
mod recover_busy;

#[path = "norun_drive_tests.rs"]
mod norun;

#[path = "exit_drive_tests.rs"]
mod exit;

#[path = "identity_drive_tests.rs"]
mod identity;

#[path = "kept_drive_tests.rs"]
mod kept;

#[path = "opencode_drive_tests.rs"]
mod opencode;

#[path = "start_stop_tests.rs"]
mod start_stop;

#[path = "unknown_drive_tests.rs"]
mod unknown;

#[path = "recovered_drive_tests.rs"]
mod recovered;

#[path = "recovered_real_tests.rs"]
mod recovered_real;

#[path = "recovered_review_tests.rs"]
mod recovered_review;

#[path = "refused_drive_tests.rs"]
mod refused;

#[path = "one_lock_drive_tests.rs"]
mod one_lock;

#[path = "paced_drive_tests.rs"]
mod paced;

#[path = "provider_drive_tests.rs"]
mod provider;

#[path = "triage/recovery_tests.rs"]
mod triage;

#[path = "stopped_answer_drive_tests.rs"]
mod stopped_answer;

#[path = "watched_drive_tests.rs"]
mod watched;

#[path = "unlinked_drive_tests.rs"]
mod unlinked;

#[tokio::test]
async fn the_tasks_run_in_the_worktree_the_step_names_and_the_answer_names_it() {
    let bench = Bench::new(HostKind::Pi);
    let worktree = bench.path("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.worktree = Some(worktree.clone());
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let cwd = std::fs::read_to_string(bench.path("log/cwd")).unwrap();
    assert_eq!(
        cwd.trim(),
        worktree.canonicalize().unwrap().display().to_string()
    );
    assert!(
        answer.text.contains(&format!(
            "reviewed in craft's own worktree {}.",
            worktree.display()
        )),
        "{}",
        answer.text
    );
}

#[tokio::test]
async fn a_delegated_round_hands_each_task_out_in_the_worktree_and_reads_its_reply() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    let (send, mut heard) = tokio::sync::mpsc::unbounded_channel::<Event>();
    let delegate = super::delegate::Delegate::new(move |e| send.send(e).is_ok(), |_| {});
    bench.delegate = Some(delegate.clone());
    let worktree = bench.path("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    let mut fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b", Some("rust-reviewer")),
    ]);
    fake.worktree = Some(worktree.clone());
    // The delegating process: each task answered, what it was handed kept.
    let responder = tokio::spawn(async move {
        let mut tasks = Vec::new();
        while let Some(event) = heard.recv().await {
            if let Event::Task {
                key,
                id,
                agent,
                cwd,
                ..
            } = event
            {
                let text = "```craft-answer\n{\"answer\": \"ok\"}\n```";
                delegate
                    .deliver(&json!({"key": key, "text": text}).to_string())
                    .unwrap();
                tasks.push((id, agent, cwd));
                if tasks.len() == 2 {
                    return tasks;
                }
            }
        }
        tasks
    });
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let mut tasks = tokio::time::timeout(Duration::from_secs(5), responder)
        .await
        .unwrap()
        .unwrap();
    tasks.sort();
    let at = worktree.display().to_string();
    assert_eq!(
        tasks,
        vec![
            ("a".to_owned(), Some("review-task".to_owned()), at.clone()),
            // Its own agent is not among those listed: it runs on review-task, said degraded.
            ("b".to_owned(), Some("review-task".to_owned()), at),
        ]
    );
    assert!(bench.calls().is_empty(), "no opencode ran");
    assert_eq!(bench.answer("a")["answer"], "ok");
    assert!(
        fake.submits.borrow()[0]
            .degraded
            .iter()
            .any(|n| n.contains("`rust-reviewer`")),
        "{:?}",
        fake.submits.borrow()
    );
}

#[tokio::test]
async fn a_delegate_that_stopped_answering_stops_the_run_resumable_before_the_submit() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    // Its task events cannot be written: no task could ever answer.
    bench.delegate = Some(super::delegate::Delegate::new(|_| false, |_| {}));
    let fake = bench.fake(vec![Spec("a", "do a", None), Spec("b", "do b", None)]);
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished);
    assert!(
        fake.submits.borrow().is_empty(),
        "no task is failed to be handed out again"
    );
    assert!(
        answer.text.contains(
            "the process that runs the tasks stopped answering: a task could not be handed to it"
        ),
        "{}",
        answer.text
    );
    assert!(answer.text.contains("--run '"), "{}", answer.text);
    assert_eq!(
        *fake.filed.borrow(),
        ["the craft binary did not finish the run | stopped: the host could not run the tasks"],
        "the record names the cause (realm @nick/craft, node #638)"
    );
}

/// A task ledger the drive cannot write is said as it happens and in the run's answer, and the run
/// goes on to its end (realm @nick/craft, node #892): its spend is lost, never the run.
#[tokio::test]
async fn a_task_ledger_that_cannot_be_written_is_said_and_the_run_goes_on() {
    let bench = Bench::new(HostKind::Codex);
    std::fs::create_dir_all(bench.path("run").join(craft_step::ledger::FILE)).unwrap();
    let fake = bench.fake(vec![Spec("a", "do a", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    let said = format!(
        "the task ledger {} could not be written:",
        bench.path("run").join(craft_step::ledger::FILE).display()
    );
    let lines = bench.lines.borrow();
    assert!(
        lines
            .iter()
            .any(|l| l.starts_with(&format!("⚠️ telemetry lost: {said}"))),
        "{lines:#?}"
    );
    assert!(answer.text.contains(&said), "{}", answer.text);
}

#[path = "ledger_drive_tests.rs"]
mod ledger;
#[cfg(unix)]
#[path = "opencode_worktree_drive_tests.rs"]
mod opencode_worktree;
#[path = "preflight_drive_tests.rs"]
mod preflight;
