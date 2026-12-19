use std::path::PathBuf;
use std::time::Duration;

use clap::Parser;

use super::*;
use crate::run::args::{Finders, host_of};
use crate::run::events::Sink;
use crate::run::exe::write_executable;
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
        "Available models:\n",
        "gemini-4-neon-medium\tGemini Neon (Medium)\n",
        "gemini-4-carbon-low Gemini Carbon (Low)\n",
        "gemini-4-neon-high\tDuplicate Ignored\n",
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
    ] {
        assert_eq!(tiers(&derive_tiers(anchor, &full)), want, "{anchor}");
    }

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
        assert!(distinct_derived(anchor, &table).is_empty(), "{anchor}");
    }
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

fn run_ready(argv: &[&str], dir: &Path) -> Host {
    let cli = Cli::try_parse_from([&["craft"], argv].concat()).unwrap();
    let root = plugin_root(dir);
    let nothing: &'static dyn Fn() -> Option<PathBuf> = &|| None;
    let none_pkg = |_: &dyn Fn(&str)| None;
    let found = Finders {
        above: nothing,
        package: &none_pkg,
        installed: nothing,
    };
    let sink = Sink::new(false);
    let (_, host, _) = ready_among(&cli.run.host, (Some(&root), None), dir, &sink, found).unwrap();
    host
}

#[test]
fn ready_resolves_single_slug_once_and_preserves_explicit_or_omitted_models() {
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

    // Single bare slug queries `agy models` once and derives verified tiers.
    let single = run_ready(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "gemini-4-neon-high",
        ],
        tmp.path(),
    );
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
    assert_eq!(
        std::fs::read_to_string(&count).unwrap().lines().count(),
        1,
        "`agy models` is invoked once"
    );

    // Explicit tier=model pairs (3 entries or 2 entries) are preserved untouched without calling `agy models`.
    let explicit_three = run_ready(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "opus=gemini-4-neon-high,sonnet=gemini-4-carbon-high,haiku=gemini-helium-low",
        ],
        tmp.path(),
    );
    assert_eq!(
        tiers(&explicit_three.models),
        (
            "gemini-4-neon-high",
            "gemini-4-carbon-high",
            "gemini-helium-low"
        )
    );
    assert!(explicit_three.derived_models.is_empty());

    let explicit_two = run_ready(
        &[
            "--backend",
            "agy",
            "--host-bin",
            &bin_str,
            "--models",
            "opus=gemini-4-neon-high,sonnet=gemini-4-neon-high",
        ],
        tmp.path(),
    );
    assert_eq!(
        tiers(&explicit_two.models),
        ("gemini-4-neon-high", "gemini-4-neon-high", "")
    );
    assert!(explicit_two.derived_models.is_empty());

    // Omitting `--models` leaves the table empty (host default) without calling `agy models`.
    let omitted = run_ready(
        &["--backend", "agy", "--host-bin", &bin_str, "--models", ""],
        tmp.path(),
    );
    assert!(omitted.models.is_empty());
    assert!(omitted.derived_models.is_empty());

    assert_eq!(
        std::fs::read_to_string(&count).unwrap().lines().count(),
        1,
        "explicit and omitted specs never invoke `agy models`"
    );
}

#[test]
fn agy_models_failure_or_timeout_falls_back_cleanly_to_original_slug() {
    let tmp = tempfile::tempdir().unwrap();
    for (name, script, timeout) in [
        ("fail", "exit 1", Duration::from_secs(5)),
        ("empty", "true", Duration::from_secs(5)),
        ("slow", "sleep 5", Duration::from_millis(80)),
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
        resolve_tiers_within(&mut host, "gemini-4-neon-high", &dir, timeout);
        assert_eq!(
            tiers(&host.models),
            (
                "gemini-4-neon-high",
                "gemini-4-neon-high",
                "gemini-4-neon-high"
            ),
            "{name}"
        );
        assert!(host.derived_models.is_empty(), "{name}");
    }
}
