use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use clap::Parser;
use tokio::sync::watch;

use super::*;
use crate::run::args::{Finders, bare_model_spec_with, host_of};
use crate::run::events::stream::{self, Kept};
use crate::run::events::{Event, Sink};
use crate::run::exe::write_executable;
use crate::run::models::OPUS_SONNET;
use crate::run::{HostKind, RunArgs, ready_among};

const LIVE_CATALOG: &str = "\
Fetching available models...
gemini-4-neon-high\tGemini Neon (High)
gemini-4-neon-xhigh\tGemini Neon (XHigh)
gemini-4-neon-medium\tGemini Neon (Medium)
gemini-4-neon-low\tGemini Neon (Low)
gemini-4-carbon-medium\tGemini Carbon (Medium)
gemini-4-carbon-high\tGemini Carbon (High)
gemini-4-carbon-low\tGemini Carbon (Low)
gemini-helium-high\tGemini Helium (High)
gemini-helium-xhigh\tGemini Helium (XHigh)
gemini-helium-medium\tGemini Helium (Medium)
gemini-helium-low\tGemini Helium (Low)
gemini-4-hydrogen-high\tGemini Hydrogen (High)
gemini-4-hydrogen-xhigh\tGemini Hydrogen (XHigh)
gemini-4-hydrogen-medium\tGemini Hydrogen (Medium)
gemini-4-hydrogen-low\tGemini Hydrogen (Low)
gemini-pro-orchestrator-neon\tOrchestrator (Neon)
gemini-pro-orchestrator\tOrchestrator (Carbon)
claude-opus-5-5-low\tClaude Opus 5.5 (Low)
claude-opus-5-5-medium\tClaude Opus 5.5 (Medium)
claude-opus-5-5-high\tClaude Opus 5.5 (High)
claude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)
claude-sonnet-5-5-medium\tClaude Sonnet 5.5 (Medium)
claude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)
";

#[derive(Parser)]
struct Cli {
    #[command(flatten)]
    run: RunArgs,
}

fn tiers(table: &ModelTable) -> (&str, &str, &str) {
    (
        table.get("opus").map_or("", String::as_str),
        table.get("sonnet").map_or("", String::as_str),
        table.get("haiku").map_or("", String::as_str),
    )
}

#[test]
fn parse_models_handles_spinner_ansi_blank_lines_and_extra_columns() {
    let raw = concat!(
        "\r⠋ Fetching available models...\r⠙ Fetching available models...",
        "\r\x1b[2K\x1b[32mgemini-4-neon-high\x1b[0m            Gemini Neon (High)\n",
        "\n",
        "   \x1b[2K   \n",
        "Fetching available models...\n",
        "Loading...\n",
        "agy-cli loading models...\n",
        "Available models:\n",
        "gemini-4-neon-medium\tGemini Neon (Medium)\n",
        "gemini-4-carbon-low\tGemini Carbon (Low) — fast...\n",
        "gemini-4-neon-low   Gemini Neon (Low) — compact...\n",
        "gemini-4-hydrogen-low Gemini Hydrogen (Low)\n",
        "gemini-4-neon-high\tDuplicate Ignored\n",
        "gemini-4-carbon-low...\tTruncated Slug Ignored\n",
        "claude-opus-5-5-high\n",
        "-bad-leading-dash\tIgnored\n",
        "⠋ spinner-only\n",
    );
    assert_eq!(
        parse_models(raw),
        [
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-carbon-low",
            "gemini-4-neon-low",
            "gemini-4-hydrogen-low",
            "claude-opus-5-5-high",
        ]
    );
    assert_eq!(parse_models(LIVE_CATALOG).len(), 23);
}

#[test]
fn gemini_families_derive_verified_tiers_and_fall_back_when_carbon_low_absent() {
    let full = parse_models(LIVE_CATALOG);
    for (anchor, want) in [
        (
            "gemini-4-neon-high",
            (
                "gemini-4-neon-high",
                "gemini-4-neon-medium",
                "gemini-4-carbon-low",
            ),
        ),
        (
            "gemini-4-neon-xhigh",
            (
                "gemini-4-neon-xhigh",
                "gemini-4-neon-medium",
                "gemini-4-carbon-low",
            ),
        ),
        (
            "gemini-4-neon-medium",
            (
                "gemini-4-neon-medium",
                "gemini-4-neon-medium",
                "gemini-4-carbon-low",
            ),
        ),
        (
            "gemini-4-neon-low",
            (
                "gemini-4-neon-low",
                "gemini-4-neon-low",
                "gemini-4-neon-low",
            ),
        ),
        (
            "gemini-4-hydrogen-high",
            (
                "gemini-4-hydrogen-high",
                "gemini-4-hydrogen-medium",
                "gemini-4-hydrogen-low",
            ),
        ),
        (
            "gemini-4-hydrogen-xhigh",
            (
                "gemini-4-hydrogen-xhigh",
                "gemini-4-hydrogen-medium",
                "gemini-4-hydrogen-low",
            ),
        ),
        (
            "gemini-helium-high",
            (
                "gemini-helium-high",
                "gemini-helium-medium",
                "gemini-helium-low",
            ),
        ),
        (
            "gemini-4-carbon-high",
            (
                "gemini-4-carbon-high",
                "gemini-4-carbon-medium",
                "gemini-4-carbon-low",
            ),
        ),
    ] {
        let got = derive_tiers(anchor, &full);
        assert_eq!(tiers(&got), want, "{anchor}");
    }

    let without_carbon_low: Vec<String> = full
        .iter()
        .filter(|m| m.as_str() != "gemini-4-carbon-low")
        .cloned()
        .collect();
    assert_eq!(
        tiers(&derive_tiers("gemini-4-neon-high", &without_carbon_low)),
        (
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-neon-low"
        )
    );

    let only_medium = vec!["gemini-4-neon-medium".to_owned()];
    assert_eq!(
        tiers(&derive_tiers("gemini-4-neon-high", &only_medium)),
        (
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-neon-medium"
        )
    );
}

#[test]
fn claude_families_derive_verified_lower_tiers_without_upgrading() {
    let full = parse_models(LIVE_CATALOG);
    for (anchor, want) in [
        (
            "claude-opus-5-5-high",
            (
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-low",
            ),
        ),
        (
            "claude-opus-5-5-medium",
            (
                "claude-opus-5-5-medium",
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-low",
            ),
        ),
        (
            "claude-opus-5-5-low",
            (
                "claude-opus-5-5-low",
                "claude-sonnet-5-5-low",
                "claude-sonnet-5-5-low",
            ),
        ),
        (
            "claude-sonnet-5-5-high",
            (
                "claude-sonnet-5-5-high",
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-low",
            ),
        ),
        (
            "claude-sonnet-5-5-medium",
            (
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-low",
            ),
        ),
        (
            "claude-sonnet-5-5-low",
            (
                "claude-sonnet-5-5-low",
                "claude-sonnet-5-5-low",
                "claude-sonnet-5-5-low",
            ),
        ),
    ] {
        assert_eq!(tiers(&derive_tiers(anchor, &full)), want, "{anchor}");
    }

    // When `sonnet` stays on `claude-opus-*`, `haiku` may step down to `claude-opus-*-low`.
    let opus_only: Vec<String> = full
        .iter()
        .filter(|m| !m.starts_with("claude-sonnet-"))
        .cloned()
        .collect();
    assert_eq!(
        tiers(&derive_tiers("claude-opus-5-5-high", &opus_only)),
        (
            "claude-opus-5-5-high",
            "claude-opus-5-5-medium",
            "claude-opus-5-5-low"
        )
    );
    assert_eq!(
        tiers(&derive_tiers("claude-opus-5-5-medium", &opus_only)),
        (
            "claude-opus-5-5-medium",
            "claude-opus-5-5-medium",
            "claude-opus-5-5-low"
        )
    );
}

#[test]
fn claude_family_monotonicity_and_haiku_branches() {
    // Once `sonnet` downgrades to `claude-sonnet-5-5-medium`, `haiku` must NOT jump back up to
    // `claude-opus-5-5-low` when sonnet-low and haiku-low are absent.
    let sonnet_medium_and_opus_low = vec![
        "claude-sonnet-5-5-medium".to_owned(),
        "claude-opus-5-5-low".to_owned(),
    ];
    for anchor in ["claude-opus-5-5-high", "claude-opus-5-5-medium"] {
        assert_eq!(
            tiers(&derive_tiers(anchor, &sonnet_medium_and_opus_low)),
            (
                anchor,
                "claude-sonnet-5-5-medium",
                "claude-sonnet-5-5-medium"
            ),
            "{anchor}"
        );
    }

    // Haiku and un-efforted Claude branches.
    let mut with_haiku = parse_models(LIVE_CATALOG);
    with_haiku.extend([
        "claude-haiku-5-5-low".to_owned(),
        "claude-sonnet-5-5".to_owned(),
        "claude-haiku-5-5".to_owned(),
    ]);
    for (anchor, want) in [
        (
            "claude-opus-5-5-high",
            (
                "claude-opus-5-5-high",
                "claude-sonnet-5-5-medium",
                "claude-haiku-5-5-low",
            ),
        ),
        (
            "claude-sonnet-5-5-low",
            (
                "claude-sonnet-5-5-low",
                "claude-sonnet-5-5-low",
                "claude-haiku-5-5-low",
            ),
        ),
        (
            "claude-opus-5-5",
            ("claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"),
        ),
        (
            "claude-sonnet-5-5",
            ("claude-sonnet-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"),
        ),
    ] {
        assert_eq!(tiers(&derive_tiers(anchor, &with_haiku)), want, "{anchor}");
    }
}

#[test]
fn unknown_or_uncatalogued_slugs_fall_back_cleanly() {
    let full = parse_models(LIVE_CATALOG);
    for anchor in [
        "gemini-pro-orchestrator-neon",
        "custom-local-model",
        "gemini-9-unknown-high",
        "claude-opus-9-9-high",
    ] {
        let table = derive_tiers(anchor, &full);
        assert_eq!(tiers(&table), (anchor, anchor, anchor), "{anchor}");
        assert_eq!(
            distinct_derived(anchor, &table, &TIERS),
            Vec::<String>::new(),
            "{anchor}"
        );
    }
}

#[test]
fn bare_model_spec_reads_flag_then_craft_agy_models_env() {
    let parse = |argv: &[&str]| {
        Cli::try_parse_from([&["craft", "--backend", "agy"], argv].concat())
            .unwrap()
            .run
            .host
    };
    let env_val = |v: Option<&str>| {
        let owned = v.map(str::to_owned);
        move |k: &str| (k == "MODELS").then(|| owned.clone()).flatten()
    };
    assert_eq!(
        bare_model_spec_with(&parse(&[]), &env_val(Some("  gemini-4-neon-high  "))),
        Some("gemini-4-neon-high".to_owned())
    );
    assert_eq!(
        bare_model_spec_with(
            &parse(&["--models", "claude-opus-5-5-high"]),
            &env_val(Some("gemini-4-neon-high")),
        ),
        Some("claude-opus-5-5-high".to_owned())
    );
    assert_eq!(
        bare_model_spec_with(
            &parse(&[]),
            &env_val(Some("opus=gemini-4-neon-high,sonnet=gemini-4-neon-medium")),
        ),
        None
    );
    assert_eq!(
        bare_model_spec_with(&parse(&[]), &env_val(Some("   "))),
        None
    );
    assert_eq!(bare_model_spec_with(&parse(&[]), &env_val(None)), None);
}

fn fake_agy(dir: &Path, body: &str) -> PathBuf {
    let bin = dir.join("agy");
    write_executable(&bin, &format!("#!/bin/sh\n{body}\n")).unwrap();
    bin
}

fn plugin_root(dir: &Path) -> PathBuf {
    let root = dir.join("craft");
    std::fs::create_dir_all(root.join(".claude-plugin")).unwrap();
    std::fs::write(root.join(".claude-plugin/plugin.json"), "{}").unwrap();
    root
}

async fn run_ready_logged(argv: &[&str], dir: &Path, used_tiers: &[&str]) -> (Host, Vec<String>) {
    let cli = Cli::try_parse_from([&["craft"], argv].concat()).unwrap();
    let root = plugin_root(dir);
    let nothing: &'static dyn Fn() -> Option<PathBuf> = &|| None;
    let none_pkg = |_: &dyn Fn(&str)| None;
    let found = Finders {
        above: nothing,
        package: &none_pkg,
        installed: nothing,
    };
    let kept = Arc::new(Kept::default());
    let sink = Sink::with(true, 64, Duration::from_secs(5), stream::writing(&kept));
    let (_tx, stop) = watch::channel(None);
    let (_, host, _) = ready_among(
        &cli.run.host,
        (Some(&root), None),
        dir,
        &sink,
        (used_tiers, &stop),
        found,
    )
    .await
    .unwrap();
    sink.finish();
    let logs = kept
        .lines()
        .into_iter()
        .filter_map(|line| {
            if let Event::Log { line } = serde_json::from_str::<Event>(&line).ok()? {
                Some(line)
            } else {
                None
            }
        })
        .collect();
    (host, logs)
}

fn counting_agy(dir: &Path) -> (PathBuf, String) {
    let count = dir.join("calls");
    let bin = fake_agy(
        dir,
        &format!(
            "echo \"$@\" >> '{}'\nprintf '%s' '{}'",
            count.display(),
            LIVE_CATALOG
        ),
    );
    (count, bin.display().to_string())
}

fn assert_no_tiers_log(logs: &[String]) {
    assert!(
        !logs.iter().any(|l| l.starts_with("agy model tiers:")),
        "{logs:?}"
    );
}

#[tokio::test]
async fn ready_resolves_single_slug_once_and_logs_derived_tiers() {
    let tmp = tempfile::tempdir().unwrap();
    let (count, bin_str) = counting_agy(tmp.path());

    let (single, single_logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-high",
        ],
        tmp.path(),
        &TIERS,
    )
    .await;
    assert_eq!(
        tiers(&single.models),
        (
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-carbon-low"
        )
    );
    assert_eq!(
        single.derived_models,
        [
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-carbon-low"
        ]
    );
    assert!(
        single_logs.iter().any(|l| {
            l == "agy model tiers: opus=gemini-4-neon-high, sonnet=gemini-4-neon-medium, haiku=gemini-4-carbon-low"
        }),
        "{single_logs:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&count).unwrap().lines().count(),
        1,
        "`agy models` is invoked once"
    );
}

#[tokio::test]
async fn ready_preserves_explicit_omitted_lowest_and_non_agy_without_logging_tiers() {
    let tmp = tempfile::tempdir().unwrap();
    let (count, bin_str) = counting_agy(tmp.path());

    // Explicit tier=model pairs (3 or 2 entries) are preserved untouched without calling `agy models`.
    let (explicit_three, logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "opus=gemini-4-neon-high,sonnet=gemini-4-carbon-high,haiku=gemini-helium-low",
        ],
        tmp.path(),
        &TIERS,
    )
    .await;
    assert_eq!(
        tiers(&explicit_three.models),
        (
            "gemini-4-neon-high",
            "gemini-4-carbon-high",
            "gemini-helium-low"
        )
    );
    assert_eq!(explicit_three.derived_models, Vec::<String>::new());
    assert_no_tiers_log(&logs);

    let (explicit_two, logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "opus=gemini-4-neon-high,sonnet=gemini-4-neon-high",
        ],
        tmp.path(),
        &TIERS,
    )
    .await;
    assert_eq!(
        tiers(&explicit_two.models),
        ("gemini-4-neon-high", "gemini-4-neon-high", "")
    );
    assert_eq!(explicit_two.derived_models, Vec::<String>::new());
    assert_no_tiers_log(&logs);

    // Omitting `--models` (both absent `None` and empty `""`) leaves the table empty.
    for argv in [
        &["--backend", "agy", "--host-bin", &bin_str][..],
        &["--backend", "agy", "--host-bin", &bin_str, "--models", ""][..],
    ] {
        let (omitted, logs) = run_ready_logged(argv, tmp.path(), &TIERS).await;
        assert_eq!(omitted.models, ModelTable::new(), "{argv:?}");
        assert_eq!(omitted.derived_models, Vec::<String>::new(), "{argv:?}");
        assert_no_tiers_log(&logs);
    }

    // Lowest-tier bare slug logs no `agy model tiers:` line and does not invoke `agy models`.
    let (lowest, logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-low",
        ],
        tmp.path(),
        &TIERS,
    )
    .await;
    assert_eq!(lowest.derived_models, Vec::<String>::new());
    assert_no_tiers_log(&logs);

    // Non-agy backend skips tier derivation and never invokes its binary during `ready`.
    let (codex, logs) = run_ready_logged(
        &[
            "--backend",
            "codex",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-high",
        ],
        tmp.path(),
        &TIERS,
    )
    .await;
    assert_eq!(
        tiers(&codex.models),
        (
            "gemini-4-neon-high",
            "gemini-4-neon-high",
            "gemini-4-neon-high"
        )
    );
    assert_eq!(codex.derived_models, Vec::<String>::new());
    assert_no_tiers_log(&logs);
    assert!(!count.exists(), "none of these cases invoke `agy models`");
}

#[tokio::test]
async fn ready_limits_derived_tiers_to_used_tiers_for_triage_and_audit() {
    let tmp = tempfile::tempdir().unwrap();
    let count = tmp.path().join("calls");
    let bin = fake_agy(
        tmp.path(),
        &format!(
            "echo \"$@\" >> '{}'\nprintf '%s' '{}'",
            count.display(),
            LIVE_CATALOG
        ),
    );
    let bin_str = bin.display().to_string();

    // Triage/audit only dispatch `opus` and `sonnet`, so `haiku` is not derived or probed.
    let (host, logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-high",
        ],
        tmp.path(),
        &OPUS_SONNET,
    )
    .await;
    assert_eq!(
        tiers(&host.models),
        (
            "gemini-4-neon-high",
            "gemini-4-neon-medium",
            "gemini-4-neon-high"
        )
    );
    assert_eq!(
        host.derived_models,
        ["gemini-4-neon-high", "gemini-4-neon-medium"]
    );
    assert!(
        logs.iter()
            .any(|l| l == "agy model tiers: opus=gemini-4-neon-high, sonnet=gemini-4-neon-medium"),
        "{logs:?}"
    );

    // For a medium anchor on `OPUS_SONNET`, no lower `sonnet` candidate exists: skip `agy models`.
    let (med, med_logs) = run_ready_logged(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-medium",
        ],
        tmp.path(),
        &OPUS_SONNET,
    )
    .await;
    assert_eq!(med.derived_models, Vec::<String>::new());
    assert!(
        !med_logs.iter().any(|l| l.starts_with("agy model tiers:")),
        "{med_logs:?}"
    );
    assert_eq!(
        std::fs::read_to_string(&count).unwrap().lines().count(),
        1,
        "medium anchor under OPUS_SONNET never queries `agy models`"
    );
}

#[tokio::test]
async fn there_host_in_preserves_agy_derived_models() {
    let host = Host {
        kind: HostKind::Agy,
        models: [
            ("opus".to_owned(), "gemini-4-neon-high".to_owned()),
            ("sonnet".to_owned(), "gemini-4-neon-medium".to_owned()),
            ("haiku".to_owned(), "gemini-4-carbon-low".to_owned()),
        ]
        .into_iter()
        .collect(),
        thinking: crate::run::models::ThinkingTable::new(),
        command: PathBuf::from("agy"),
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: vec![
            "gemini-4-neon-high".into(),
            "gemini-4-neon-medium".into(),
            "gemini-4-carbon-low".into(),
        ],
    };
    let (_tx, stop) = watch::channel(None);
    let there = crate::run::there::host_in(
        &host,
        Path::new("/nowhere"),
        Path::new("/craft"),
        &|_| {},
        &stop,
    )
    .await
    .unwrap();
    assert_eq!(there.models, host.models);
    assert_eq!(there.derived_models, host.derived_models);
}

#[tokio::test]
async fn agy_models_failure_empty_and_overflow_fall_back_cleanly() {
    let tmp = tempfile::tempdir().unwrap();
    for (name, script) in [
        (
            "fail",
            "printf 'gemini-4-neon-high\\tGemini Neon (High)\\ngemini-4-neon-medium\\tGemini Neon (Medium)\\n'; exit 1",
        ),
        ("empty", "true"),
    ] {
        let dir = tmp.path().join(name);
        std::fs::create_dir_all(&dir).unwrap();
        let bin = fake_agy(&dir, script);
        let cli = Cli::try_parse_from([
            "craft",
            "--backend",
            "agy",
            "--host-bin",
            &bin.display().to_string(),
            "--models",
            "gemini-4-neon-high",
        ])
        .unwrap();
        let mut host = host_of(&cli.run.host).unwrap();
        assert_eq!(host.kind, HostKind::Agy);
        resolve_tiers_within(
            &mut host,
            "gemini-4-neon-high",
            &dir,
            &TIERS,
            Duration::from_secs(5),
            None,
        )
        .await;
        assert_eq!(
            tiers(&host.models),
            (
                "gemini-4-neon-high",
                "gemini-4-neon-high",
                "gemini-4-neon-high"
            ),
            "{name}"
        );
        assert_eq!(host.derived_models, Vec::<String>::new(), "{name}");
    }

    // Output exceeding the byte cap returns `None` rather than parsing a truncated buffer.
    let overflow_dir = tmp.path().join("overflow");
    std::fs::create_dir_all(&overflow_dir).unwrap();
    let payload =
        "gemini-4-neon-high\tGemini Neon (High)\ngemini-4-neon-medium\tGemini Neon (Medium)\n";
    let bin = fake_agy(&overflow_dir, &format!("printf '%s' '{payload}'"));
    assert_eq!(
        list_models_within(
            &bin,
            &overflow_dir,
            Duration::from_secs(5),
            payload.len() - 1,
            None
        )
        .await,
        None,
        "1 byte over the cap must return None"
    );
    assert_eq!(
        list_models_within(
            &bin,
            &overflow_dir,
            Duration::from_secs(5),
            payload.len(),
            None
        )
        .await,
        Some(vec![
            "gemini-4-neon-high".to_owned(),
            "gemini-4-neon-medium".to_owned()
        ])
    );
}

fn write_marked_agy(dir: &Path, name: &str, body: &str) -> (PathBuf, String) {
    let bin = dir.join(name);
    #[cfg(target_os = "linux")]
    let mark = {
        let mark = crate::run::ours::fresh();
        write_executable(&bin, &crate::run::ours::marked(&mark, body)).unwrap();
        mark
    };
    #[cfg(not(target_os = "linux"))]
    let mark = {
        write_executable(&bin, &format!("#!/bin/sh\n{body}\n")).unwrap();
        String::new()
    };
    (bin, mark)
}

/// Settles the stop list: its caller holds its turn (`SETTLING`).
async fn settle_and_check_orphan(pidfile: &Path, mark: &str, require_pid: bool) {
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    #[cfg(target_os = "linux")]
    {
        let raw = std::fs::read_to_string(pidfile);
        if !require_pid && raw.is_err() {
            return;
        }
        let pid: i32 = raw.unwrap().trim().parse().unwrap();
        let outlived = crate::run::ours::outliving_after(&[pid], mark, Duration::from_secs(3));
        assert_eq!(outlived, Vec::<String>::new(), "orphaned grandchild");
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (pidfile, mark, require_pid);
}

#[cfg(not(target_os = "linux"))]
#[tokio::test]
async fn agy_models_inherited_stdout_and_slow_timeout_kill_process_group() {
    let _turn = crate::run::drive_tests::SETTLING.lock().await;
    let tmp = tempfile::tempdir().unwrap();

    // Child spawns `(sleep 60) &` inheriting stdout, prints a valid model line, and exits 0.
    // Must return within the short timeout (never blocking 60s) and leave no orphaned grandchild.
    let inherit_dir = tmp.path().join("inherit");
    std::fs::create_dir_all(&inherit_dir).unwrap();
    let inherit_pid = inherit_dir.join("grandchild.pid");
    let inherit_body = format!(
        "sleep 60 &\necho $! > '{}'\nprintf 'gemini-4-neon-high\\tGemini Neon (High)\\n'\nexit 0\n",
        inherit_pid.display()
    );
    let (inherit_bin, inherit_mark) = write_marked_agy(&inherit_dir, "agy", &inherit_body);
    let started = Instant::now();
    let got = list_models_within(
        &inherit_bin,
        &inherit_dir,
        Duration::from_millis(200),
        LIST_STDOUT_LIMIT,
        None,
    )
    .await;
    assert_eq!(got, None);
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "inherited stdout must not hang past timeout: {:?}",
        started.elapsed()
    );
    settle_and_check_orphan(&inherit_pid, &inherit_mark, true).await;

    // Slow child spawns a grandchild and sleeps 5s; must time out well under 1s and
    // kill the entire process group with no orphaned grandchild.
    let slow_dir = tmp.path().join("slow");
    std::fs::create_dir_all(&slow_dir).unwrap();
    let slow_pid = slow_dir.join("grandchild.pid");
    let slow_body = format!("sleep 60 &\necho $! > '{}'\nsleep 5\n", slow_pid.display());
    let (slow_bin, slow_mark) = write_marked_agy(&slow_dir, "agy", &slow_body);
    let started = Instant::now();
    let got = list_models_within(
        &slow_bin,
        &slow_dir,
        Duration::from_millis(200),
        LIST_STDOUT_LIMIT,
        None,
    )
    .await;
    assert_eq!(got, None);
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "slow child must return well under 1s: {:?}",
        started.elapsed()
    );
    settle_and_check_orphan(&slow_pid, &slow_mark, true).await;
}

#[cfg(target_os = "linux")]
mod timeout_readiness {
    use std::io::Write;

    use super::*;
    use crate::run::ours::{self, Seen};

    const DEADLINE: Duration = Duration::from_millis(200);
    const SETUP_BOUND: Duration = Duration::from_secs(10);

    struct Fixture {
        dir: tempfile::TempDir,
        bin: PathBuf,
        mark: String,
    }

    impl Fixture {
        fn new(before_child: &str, after_child: &str) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let body = format!(
                "echo $$ > leader.tmp && mv leader.tmp leader.pid\n\
                 {before_child}\n\
                 sleep 60 &\n\
                 echo $! > grandchild.tmp && mv grandchild.tmp grandchild.pid\n\
                 {after_child}\n"
            );
            let (bin, mark) = write_marked_agy(dir.path(), "agy", &body);
            Self { dir, bin, mark }
        }

        fn lookup(
            &self,
            stop: Option<watch::Receiver<Option<u8>>>,
        ) -> tokio::task::JoinHandle<Option<Vec<String>>> {
            let (bin, dir) = (self.bin.clone(), self.dir.path().to_owned());
            tokio::spawn(async move {
                list_models_within(&bin, &dir, DEADLINE, LIST_STDOUT_LIMIT, stop.as_ref()).await
            })
        }

        async fn live(&self, name: &str) -> i32 {
            let until = Instant::now() + SETUP_BOUND;
            loop {
                if let Ok(raw) = std::fs::read_to_string(self.dir.path().join(name)) {
                    let pid: i32 = raw.trim().parse().expect("SETUP: invalid PID");
                    assert!(pid > 1, "SETUP: invalid PID {pid}");
                    assert_eq!(
                        ours::seen(pid, &self.mark).expect("SETUP: identity unreadable"),
                        Seen::Ours,
                        "SETUP: child must be live and marked"
                    );
                    writeln!(
                        std::io::stderr().lock(),
                        "LIVE {name} pid={pid} mark={}",
                        self.mark
                    )
                    .unwrap();
                    return pid;
                }
                assert!(
                    Instant::now() < until,
                    "SETUP: {name} was not published within {SETUP_BOUND:?}"
                );
                runnable_tick().await;
            }
        }

        async fn leader_exited(&self) {
            let raw = std::fs::read_to_string(self.dir.path().join("leader.pid"))
                .expect("SETUP: leader PID missing");
            let pid = raw.trim().parse().expect("SETUP: invalid leader PID");
            let until = Instant::now() + SETUP_BOUND;
            while ours::seen(pid, &self.mark).expect("SETUP: leader identity unreadable")
                != Seen::Gone
            {
                assert!(Instant::now() < until, "SETUP: stdout leader did not exit");
                runnable_tick().await;
            }
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            for name in ["grandchild.pid", "leader.pid"] {
                if let Ok(raw) = std::fs::read_to_string(self.dir.path().join(name))
                    && let Ok(pid) = raw.trim().parse::<i32>()
                    && pid > 1
                {
                    let _stopped = ours::stop_if_ours(pid, &self.mark);
                }
            }
        }
    }

    // Keep a runnable task: paused Tokio must not jump to the lookup deadline during real setup.
    async fn runnable_tick() {
        std::thread::sleep(Duration::from_millis(1));
        tokio::task::yield_now().await;
    }

    async fn returned(query: tokio::task::JoinHandle<Option<Vec<String>>>) -> Option<Vec<String>> {
        let until = Instant::now() + SETUP_BOUND;
        while !query.is_finished() {
            assert!(
                Instant::now() < until,
                "DEADLINE: lookup did not return after cancellation"
            );
            runnable_tick().await;
        }
        query.await.unwrap()
    }

    /// Settles the stop list: its caller holds its turn (`SETTLING`).
    async fn gone(pid: i32, mark: &str) {
        tokio::task::spawn_blocking(craft_agent::settle_stops)
            .await
            .unwrap();
        let outlived = ours::outliving_after(&[pid], mark, Duration::from_secs(3));
        assert!(outlived.is_empty(), "ORPHAN: {outlived:?}");
    }

    async fn timeout_after_ready(after_child: &str, leader_exits: bool) {
        // Before the lookup sets a timer: with none, a wait here cannot move the paused clock.
        let _turn = crate::run::drive_tests::SETTLING.lock().await;
        let fixture = Fixture::new("", after_child);
        let frozen = tokio::time::Instant::now();
        let query = fixture.lookup(None);
        let pid = fixture.live("grandchild.pid").await;
        if leader_exits {
            fixture.leader_exited().await;
        }
        assert_eq!(
            ours::seen(pid, &fixture.mark).unwrap(),
            Seen::Ours,
            "SETUP: child must remain live before advance"
        );
        assert_eq!(
            tokio::time::Instant::now(),
            frozen,
            "SETUP: deadline advanced before LIVE"
        );
        assert!(
            !query.is_finished(),
            "SETUP: lookup ended before its deadline"
        );
        tokio::time::advance(DEADLINE).await;
        let got = returned(query).await;
        gone(pid, &fixture.mark).await;
        assert_eq!(got, None, "deadline must cancel the actual lookup");
    }

    #[tokio::test(start_paused = true)]
    async fn agy_models_inherited_stdout_timeout_after_live_child() {
        timeout_after_ready(
            "printf 'gemini-4-neon-high\\tGemini Neon (High)\\n'\nexit 0",
            true,
        )
        .await;
    }

    #[tokio::test(start_paused = true)]
    async fn agy_models_slow_timeout_after_live_child() {
        timeout_after_ready("wait", false).await;
    }

    #[tokio::test(start_paused = true)]
    async fn agy_models_cancel_before_child_ready() {
        // Before the lookup, as in `timeout_after_ready`.
        let _turn = crate::run::drive_tests::SETTLING.lock().await;
        let fixture = Fixture::new("read -r release < gate", "wait");
        assert!(
            std::process::Command::new("mkfifo")
                .arg(fixture.dir.path().join("gate"))
                .status()
                .unwrap()
                .success()
        );
        let (tx, rx) = watch::channel(None);
        let frozen = tokio::time::Instant::now();
        let query = fixture.lookup(Some(rx));
        let pid = fixture.live("leader.pid").await;
        assert_eq!(tokio::time::Instant::now(), frozen);
        tx.send(Some(143)).unwrap();
        let got = returned(query).await;
        gone(pid, &fixture.mark).await;
        assert_eq!(got, None);
        assert!(
            !fixture.dir.path().join("grandchild.pid").exists(),
            "cancelled before intended-child creation"
        );
    }
}

#[tokio::test]
async fn agy_models_stop_signal_cancels_lookup_and_kills_process_group() {
    let _turn = crate::run::drive_tests::SETTLING.lock().await;
    let tmp = tempfile::tempdir().unwrap();
    let stop_pid = tmp.path().join("stop.pid");
    let stop_pid_tmp = tmp.path().join("stop.pid.tmp");
    let stop_body = format!(
        "sleep 60 &\necho $! > '{}' && mv '{}' '{}'\nsleep 5\n",
        stop_pid_tmp.display(),
        stop_pid_tmp.display(),
        stop_pid.display(),
    );
    let (stop_bin, stop_mark) = write_marked_agy(tmp.path(), "agy-stop", &stop_body);
    let (tx, rx) = watch::channel(None);
    let wait_pid = stop_pid.clone();
    let trigger = tokio::spawn(async move {
        let deadline = Instant::now() + Duration::from_secs(4);
        while !wait_pid.exists() && Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let sent_at = Instant::now();
        let _sent = tx.send(Some(143));
        sent_at
    });
    let got = list_models_within(
        &stop_bin,
        tmp.path(),
        Duration::from_secs(5),
        LIST_STDOUT_LIMIT,
        Some(&rx),
    )
    .await;
    let sent_at = trigger.await.unwrap();
    assert_eq!(got, None);
    assert!(
        sent_at.elapsed() < Duration::from_secs(1),
        "stop signal must cancel lookup promptly: {:?}",
        sent_at.elapsed()
    );
    settle_and_check_orphan(&stop_pid, &stop_mark, true).await;
}
