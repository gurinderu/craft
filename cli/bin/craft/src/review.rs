//! `craft review probe`: one agent run end to end — spec, backend, progress view, result — the
//! pipe the step protocol (`craft review start`) leaves for later serve and compare use.

use std::cell::Cell;
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use anyhow::{Context, Result};
use craft_agent::anthropic_api::AnthropicApi;
use craft_agent::claude_code::ClaudeCode;
use craft_agent::runner::{Batch, RunEvent, run_until};
use craft_agent::{AgentBackend, AgentRequest};
use craft_review::{AgentSpec, prompts};
use craft_tui::ProgressEvent;
use tokio::sync::{mpsc, oneshot};

use crate::{Backend, ReviewArgs};

const PHASE: &str = "probe";

/// The exit status of a run the viewer stopped: 128 + SIGINT, as a shell reports it.
const INTERRUPTED: u8 = 130;
/// The exit status of a run stopped by SIGTERM: 128 + 15.
#[cfg(unix)]
const TERMINATED: u8 = 143;
/// The exit status of a run stopped by SIGHUP: 128 + 1.
#[cfg(unix)]
const HUNG_UP: u8 = 129;
/// The exit status of a run stopped by SIGQUIT (`Ctrl-\`): 128 + 3.
#[cfg(unix)]
const QUIT: u8 = 131;

pub async fn run(args: ReviewArgs) -> Result<ExitCode> {
    let cwd = args
        .cwd
        .canonicalize()
        .with_context(|| format!("reading the review directory {}", args.cwd.display()))?;
    let spec = load_spec(args.spec.as_deref(), &args.base)?;
    match args.backend {
        Backend::ClaudeCode => {
            let craft_root = match &args.craft_root {
                Some(given) => Some(plugin_dir(given)),
                None => find_craft_root(),
            };
            let backend = ClaudeCode {
                command: args.claude.clone(),
                plugin_dirs: craft_root.into_iter().collect(),
                ..ClaudeCode::default()
            };
            run_one(backend, spec, cwd, &args).await
        }
        Backend::AnthropicApi => run_one(AnthropicApi, spec, cwd, &args).await,
    }
}

fn load_spec(path: Option<&Path>, base: &str) -> Result<AgentSpec> {
    let Some(path) = path else {
        return Ok(AgentSpec::probe(base));
    };
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading the agent spec {}", path.display()))?;
    serde_json::from_str(&text)
        .with_context(|| format!("parsing the agent spec {}", path.display()))
}

/// The nearest plugin root above the executable: for a development build, the Claude Code delivery
/// (`integrations/claude-code`) of the checkout it sits in.
pub(crate) fn find_craft_root() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().find_map(prompts::plugin_root_at)
}

/// The plugin directory an explicit `--craft-root` names, made absolute against craft's own working
/// directory (`claude` runs in the review directory, where a relative path would name another place).
/// Only an exact plugin root, or an exact checkout root (which names its `integrations/claude-code`),
/// is mapped; no ancestor is searched, so a typo or another delivery's directory is not silently
/// replaced by the Claude Code delivery. Anything else is passed as given, with a warning.
fn plugin_dir(given: &Path) -> PathBuf {
    let given = std::path::absolute(given).unwrap_or_else(|_| given.to_path_buf());
    prompts::plugin_root_at(&given).unwrap_or_else(|| {
        #[expect(clippy::print_stderr, reason = "a one-line warning to the CLI's user")]
        {
            eprintln!("{}", not_a_root(&given));
        }
        given
    })
}

/// The warning on a `--craft-root` that names no plugin root: the path as given, every control
/// spelled (realm @nick/craft, node #884).
fn not_a_root(given: &Path) -> String {
    format!(
        "craft: warning: --craft-root {} is neither a plugin root nor a checkout root \
             (no .claude-plugin/plugin.json there or under integrations/claude-code); passed to claude as given",
        craft_review::plain::visible(&given.display().to_string())
    )
}

async fn run_one<B: AgentBackend + 'static>(
    backend: B,
    spec: AgentSpec,
    cwd: PathBuf,
    args: &ReviewArgs,
) -> Result<ExitCode> {
    let (progress_tx, progress_rx) = mpsc::unbounded_channel();
    let (run_tx, run_rx) = mpsc::unbounded_channel();
    let ids = vec![spec.id.clone()];
    for event in [
        ProgressEvent::Phase { name: PHASE.into() },
        ProgressEvent::Agent {
            phase: PHASE.into(),
            agent: spec.id.clone(),
        },
    ] {
        progress_tx
            .send(event)
            .context("the progress view stopped early")?;
    }
    let bridge = tokio::spawn(bridge(run_rx, progress_tx, ids));
    // Before any agent starts, so no stopping signal finds craft without a handler while an
    // agent's group is up.
    let signal = stop_signal();
    let (stop_tx, stop_rx) = oneshot::channel();
    let view = tokio::spawn(view(progress_rx, args.plain, stop_tx));

    let request = AgentRequest {
        label: spec.id.clone(),
        agent: None,
        prompt: spec.prompt,
        model: spec.model,
        thinking: None,
        schema: spec.schema,
        allowed_tools: spec.allowed_tools,
        cwd,
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    };
    let stopped_with = Cell::new(INTERRUPTED);
    let batch = run_until(
        Arc::new(backend),
        vec![request],
        args.concurrency,
        run_tx,
        async { stopped_with.set(stopped_by(stop_rx, signal).await) },
    )
    .await;
    // Every runner event is sent by now, so the bridge and then the view end; the view has left
    // the terminal by the time it returns.
    bridge.await.context("the progress bridge failed")?;
    view.await.context("the progress view failed")??;

    match batch {
        Batch::Complete(mut outcomes) => {
            let outcome = outcomes.pop().context("the runner returned no outcome")?;
            match outcome {
                Ok(reply) => {
                    let result = serde_json::json!({ "agent": spec.id, "reply": reply });
                    write_result(args.out.as_deref(), &result)?;
                    Ok(ExitCode::SUCCESS)
                }
                Err(e) => Err(anyhow::Error::new(e).context(format!("agent {}", spec.id))),
            }
        }
        Batch::Stopped(slots) => {
            let total = slots.len();
            let finished: Vec<_> = slots.into_iter().flatten().collect();
            writeln!(
                std::io::stderr(),
                "craft: stopped; {} of {total} agents had finished",
                finished.len()
            )?;
            for outcome in finished {
                match outcome {
                    Ok(reply) => {
                        let result = serde_json::json!({ "agent": spec.id, "reply": reply });
                        write_result(args.out.as_deref(), &result)?;
                    }
                    Err(e) => writeln!(
                        std::io::stderr(),
                        "craft: agent {}: {}",
                        spec.id,
                        craft_review::plain::escaped_lines(&e.to_string())
                    )?,
                }
            }
            Ok(ExitCode::from(stopped_with.get()))
        }
    }
}

/// Resolves when the run is to stop — `q` or Ctrl-C in the live view, or SIGINT, SIGTERM, SIGHUP or
/// SIGQUIT — with the exit status to report. The plain view leaves the terminal cooked, so Ctrl-C
/// arrives as the signal — as it also does after the live view has ended on its own (with an
/// error, say), which is why the signals are still awaited then. The agents run in process groups
/// of their own, so a signal to craft's group reaches craft alone.
async fn stopped_by(
    from_view: oneshot::Receiver<()>,
    signal: impl Future<Output = Option<u8>>,
) -> u8 {
    let signal = async {
        match signal.await {
            Some(code) => code,
            // No handler, no signal to wait for: only the view can stop the run.
            None => std::future::pending().await,
        }
    };
    let mut signal = std::pin::pin!(signal);
    tokio::select! {
        sent = from_view => {
            if sent.is_err() {
                signal.await
            } else {
                INTERRUPTED
            }
        }
        code = &mut signal => code,
    }
}

/// Registers the stopping signals now and resolves with 128 + the number of the first to arrive;
/// `None` when none could be registered. Each would otherwise end craft by default, with no drop
/// run, and leave the agents' groups behind.
#[cfg(unix)]
pub(crate) fn stop_signal() -> impl Future<Output = Option<u8>> {
    use tokio::signal::unix::{Signal, SignalKind, signal};
    async fn arrival(signal: &mut Option<Signal>) -> Option<()> {
        match signal {
            Some(signal) => signal.recv().await,
            None => None,
        }
    }
    let mut interrupt = signal(SignalKind::interrupt()).ok();
    let mut terminate = signal(SignalKind::terminate()).ok();
    let mut hangup = signal(SignalKind::hangup()).ok();
    let mut quit = signal(SignalKind::quit()).ok();
    async move {
        tokio::select! {
            Some(()) = arrival(&mut interrupt) => Some(INTERRUPTED),
            Some(()) = arrival(&mut terminate) => Some(TERMINATED),
            Some(()) = arrival(&mut hangup) => Some(HUNG_UP),
            Some(()) = arrival(&mut quit) => Some(QUIT),
            else => None,
        }
    }
}

/// Off unix only Ctrl-C stops the run.
#[cfg(not(unix))]
pub(crate) async fn stop_signal() -> Option<u8> {
    tokio::signal::ctrl_c().await.ok().map(|()| INTERRUPTED)
}

/// Runner events by index → view events by agent id.
async fn bridge(
    mut runs: mpsc::UnboundedReceiver<RunEvent>,
    progress: mpsc::UnboundedSender<ProgressEvent>,
    ids: Vec<String>,
) {
    let id = |index: usize| ids.get(index).cloned().unwrap_or_else(|| index.to_string());
    while let Some(event) = runs.recv().await {
        let event = match event {
            RunEvent::Started { index } => ProgressEvent::Started { agent: id(index) },
            RunEvent::Finished { index, reply } => ProgressEvent::Finished {
                agent: id(index),
                tokens: reply.usage.and_then(|u| u.total()).unwrap_or(0),
                cost_usd: reply.cost_usd.unwrap_or_default(),
            },
            RunEvent::Failed { index, error } => ProgressEvent::Failed {
                agent: id(index),
                reason: error,
            },
            // This batch runs unpaced (`run_until`): its pace never moves and nothing is refused.
            RunEvent::Paced { .. } | RunEvent::Refused { .. } => continue,
        };
        if progress.send(event).is_err() {
            return;
        }
    }
}

/// Shows progress until the events end; a viewer's interrupt is passed on through `stop` and is
/// not an error of the view.
async fn view(
    events: mpsc::UnboundedReceiver<ProgressEvent>,
    plain: bool,
    stop: oneshot::Sender<()>,
) -> Result<()> {
    if plain || !std::io::stderr().is_terminal() {
        craft_tui::run_plain(events, &mut std::io::stderr()).await?;
        return Ok(());
    }
    match craft_tui::run_tty(events).await {
        Ok(_) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {
            // The run may have ended meanwhile; then nobody is left to stop.
            let _ended = stop.send(());
            Ok(())
        }
        Err(e) => Err(e.into()),
    }
}

fn write_result(out: Option<&Path>, result: &serde_json::Value) -> Result<()> {
    let text = crate::printed::json_pretty(result)?;
    if let Some(path) = out {
        std::fs::write(path, format!("{text}\n"))
            .with_context(|| format!("writing the result to {}", path.display()))
    } else {
        let mut stdout = std::io::stdout().lock();
        writeln!(stdout, "{text}")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn manifest_at(dir: &Path) {
        std::fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
        std::fs::write(dir.join(".claude-plugin/plugin.json"), "{}").unwrap();
    }

    #[test]
    fn a_checkout_root_names_its_claude_code_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        let delivery = tmp.path().join("integrations/claude-code");
        manifest_at(&delivery);
        assert_eq!(plugin_dir(tmp.path()), delivery);
    }

    #[test]
    fn an_installed_plugin_root_is_kept() {
        let tmp = tempfile::tempdir().unwrap();
        manifest_at(tmp.path());
        assert_eq!(plugin_dir(tmp.path()), tmp.path());
    }

    #[test]
    fn a_path_with_no_plugin_root_is_passed_as_given() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(plugin_dir(tmp.path()), tmp.path());
    }

    #[test]
    fn a_typo_inside_a_checkout_is_not_mapped_to_the_delivery() {
        let tmp = tempfile::tempdir().unwrap();
        manifest_at(&tmp.path().join("integrations/claude-code"));
        let typo = tmp.path().join("integrations/claude-cod");
        assert_eq!(plugin_dir(&typo), typo);
    }

    #[test]
    fn another_delivery_inside_a_checkout_is_not_mapped_to_the_claude_code_one() {
        let tmp = tempfile::tempdir().unwrap();
        manifest_at(&tmp.path().join("integrations/claude-code"));
        let opencode = tmp.path().join("integrations/opencode");
        std::fs::create_dir_all(&opencode).unwrap();
        assert_eq!(plugin_dir(&opencode), opencode);
    }

    /// The result written to `--out` is the reply as JSON, what JSON leaves raw spelled, reading
    /// back the same (realm @nick/craft, node #884).
    #[test]
    fn a_result_is_written_to_its_file_spelled_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("r.json");
        let result = serde_json::json!({"agent": "a", "reply": "x\u{9b}2J\u{202e}"});
        write_result(Some(&out), &result).unwrap();
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.contains(r#""reply": "x\u009b2J\u202e""#), "{text}");
        let back: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(back, result);
    }

    #[test]
    fn the_warning_spells_every_control_of_the_root_it_names() {
        let said = not_a_root(Path::new("/x\u{1b}]52;c;aGk=\u{7}\n✅ Approve"));
        assert!(
            said.contains(r"--craft-root /x\u001b]52;c;aGk=\u0007\u000a✅ Approve is neither"),
            "{said}"
        );
        assert!(!said.chars().any(char::is_control), "{said:?}");
    }

    #[test]
    fn a_relative_root_is_made_absolute_against_crafts_own_directory() {
        let given = Path::new("no-such-dir/craft");
        let dir = plugin_dir(given);
        assert!(dir.is_absolute(), "{}", dir.display());
        assert_eq!(dir, std::env::current_dir().unwrap().join(given));
    }

    #[tokio::test(start_paused = true)]
    async fn an_interrupt_still_stops_the_run_after_the_view_ended() {
        let (stop_tx, stop_rx) = oneshot::channel::<()>();
        drop(stop_tx);
        let (signal_tx, signal_rx) = oneshot::channel::<()>();
        let stop = tokio::spawn(stopped_by(stop_rx, async move {
            signal_rx.await.ok().map(|()| 143)
        }));
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(!stop.is_finished(), "stopped with no interrupt");
        signal_tx.send(()).unwrap();
        let code = tokio::time::timeout(Duration::from_secs(1), stop)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(code, 143);
    }

    #[tokio::test]
    async fn the_view_stops_the_run() {
        let (stop_tx, stop_rx) = oneshot::channel();
        stop_tx.send(()).unwrap();
        assert_eq!(
            stopped_by(stop_rx, std::future::pending()).await,
            INTERRUPTED
        );
    }

    #[tokio::test]
    async fn the_bridge_names_each_run_event_by_its_agent_and_passes_no_pace() {
        let (runs, heard) = mpsc::unbounded_channel();
        let (progress, mut shown) = mpsc::unbounded_channel();
        for event in [
            RunEvent::Started { index: 0 },
            RunEvent::Paced {
                model: None,
                from: 2,
                to: 1,
                wait: None,
                said: None,
            },
            RunEvent::Failed {
                index: 1,
                error: "boom".into(),
            },
        ] {
            runs.send(event).unwrap();
        }
        drop(runs);
        bridge(heard, progress, vec!["a".into()]).await;
        let mut got = Vec::new();
        while let Ok(e) = shown.try_recv() {
            got.push(e);
        }
        assert_eq!(
            got,
            [
                ProgressEvent::Started { agent: "a".into() },
                ProgressEvent::Failed {
                    agent: "1".into(),
                    reason: "boom".into()
                }
            ]
        );
    }
}
