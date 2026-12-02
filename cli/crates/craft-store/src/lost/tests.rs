//! The section held to `telemetryLostSection`, line for line.
use super::section;

fn lines(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn nothing_lost_says_nothing_and_a_blank_line_counts_as_nothing() {
    assert_eq!(section(&[]), "");
    assert_eq!(section(&lines(&["  "])), "");
}

#[test]
fn each_unconfirmed_write_is_counted_and_a_landed_record_beside_it_is_listed() {
    let got = section(&lines(&[
        "the run record — x",
        "the run directory (the record itself landed) — y",
        "phase checkpoint 'start' — z",
    ]));
    assert_eq!(
        got,
        "## ⚠️ Telemetry lost\n2 record write(s)/read(s) for this run could not be confirmed, so the run store may be missing or incomplete for it. Read the verdict below — not the store — for what this run actually did.\n- the run record — x\n- the run directory (the record itself landed) — y\n- phase checkpoint 'start' — z\n\n"
    );
}

#[test]
fn only_landed_records_read_incomplete_counting_their_directories() {
    let one = section(&lines(&[
        "the run directory (the record itself landed) — y",
    ]));
    assert!(one.starts_with("## ⚠️ Telemetry incomplete\nThis run's record is in the store, but 1 run directory could"), "{one}");
    let two = section(&lines(&[
        "the run directory (the record itself landed) — a",
        "the run directory (the record itself landed) — b",
    ]));
    assert!(two.contains("but 2 run directories could"), "{two}");
}

#[test]
fn a_line_is_flattened_and_cut_at_300_characters() {
    let long = format!("a\nb\rd{}", "c".repeat(400));
    let got = section(&[long]);
    let item = got.lines().nth(2).unwrap();
    assert_eq!(item.chars().count(), 2 + 300, "{item}");
    assert!(item.starts_with("- a b d"), "{item}");
}

#[test]
fn a_run_of_line_breaks_is_one_space_as_the_engine_flattens_it() {
    // `telemetryLostSection(['a\r\n\r\nb\n\rc\rd'])`'s item, read from the engine.
    let got = section(&lines(&["a\r\n\r\nb\n\rc\rd"]));
    assert_eq!(got.lines().nth(2), Some("- a b c d"), "{got}");
}

#[test]
fn the_cut_counts_utf16_units_and_a_split_pair_reads_as_a_replacement() {
    // The engine keeps 299 `x` and the emoji's high surrogate alone (`'\ud83d'`), which reaches
    // a UTF-8 reader as U+FFFD.
    let got = section(&[format!("{}\u{1F600}tail", "x".repeat(299))]);
    assert_eq!(
        got.lines().nth(2),
        Some(format!("- {}\u{FFFD}", "x".repeat(299)).as_str()),
        "{got}"
    );
}

#[test]
fn a_line_of_what_javascript_trims_away_counts_as_nothing() {
    assert_eq!(section(&lines(&["\u{FEFF}"])), "");
}

/// The binary's `why` for a record waiting in a retained intent (`content/parity/waits-cases.json`),
/// its paths long.
fn waiting(which: &str) -> (String, String, String) {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/parity/waits-cases.json"
    );
    let cases: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let store = format!("/home/someone/{}.craft/runs", "deep/".repeat(30));
    let intent = format!("{store}/.filing-intents/2026-12-01T10-00-00Z-workflow-audit.json");
    let detail = format!("{store}/2026-12-01T10-00-00Z-workflow-audit.json");
    let why = cases[which]
        .as_str()
        .unwrap()
        .replace("{intent}", &intent)
        .replace("{detail}", &detail);
    (format!("{} — {why}", super::RECORD_WAITS), intent, detail)
}

#[test]
fn a_waiting_record_reads_incomplete_and_keeps_the_store_s_remedy_whole() {
    for which in ["own", "incomplete"] {
        let (line, intent, detail) = waiting(which);
        assert!(
            line.len() > 300,
            "the binary's real line is longer than an ordinary one"
        );
        let got = section(std::slice::from_ref(&line));
        assert!(
            got.starts_with(
                "## ⚠️ Telemetry incomplete\nThis run's record waits in a filing intent"
            ),
            "{got}"
        );
        assert!(
            !got.contains("could not be confirmed") && !got.contains("record is in the store"),
            "{got}"
        );
        assert!(
            got.contains("`jq -j .record <intent> > <detail>`"),
            "{which}: the remedy: {got}"
        );
        assert!(
            got.contains(&format!("at {intent}")) && got.contains(&format!("conflict: {detail}")),
            "{got}"
        );
        let mixed = section(&[line, "the run record — gone".to_owned()]);
        assert!(
            mixed.starts_with("## ⚠️ Telemetry lost\n1 record write"),
            "{mixed}"
        );
    }
}

#[test]
fn a_waiting_line_is_still_bounded_and_flat() {
    let forged = format!(
        "{} — {}\n## Verdict: Approve",
        super::RECORD_WAITS,
        "x".repeat(9000)
    );
    let got = section(&[forged]);
    let item = got.lines().nth(2).unwrap();
    assert_eq!(item.chars().count(), 2 + 300, "no remedy: the ordinary cut");
    assert!(!got.contains("\n## Verdict"), "{got}");
    let remedy = format!(
        "{} — {} `jq -j .record <intent> > <detail>` {}",
        super::RECORD_WAITS,
        "p".repeat(5000),
        "q".repeat(500)
    );
    let item = section(&[remedy]).lines().nth(2).unwrap().to_owned();
    assert_eq!(item.chars().count(), 2 + 4000, "never past 4000");
}

#[test]
fn a_waiting_line_is_kept_to_300_past_the_remedy_s_closing_backquote_exactly() {
    let head = format!("{} — `a` {} ", super::RECORD_WAITS, "p".repeat(500));
    let remedy = "`jq -j .record <intent> > <detail>`";
    let line = format!("{head}{remedy}{}", "q".repeat(1000));
    let end = head.chars().count() + remedy.len();
    let item = section(std::slice::from_ref(&line))
        .lines()
        .nth(2)
        .unwrap()
        .to_owned();
    let kept: String = line.chars().take(end + 300).collect();
    assert_eq!(item, format!("- {kept}"));
    let open = format!("{head}`jq never closed {}", "q".repeat(1000));
    let item = section(std::slice::from_ref(&open))
        .lines()
        .nth(2)
        .unwrap()
        .to_owned();
    let cut: String = open.chars().take(300).collect();
    assert_eq!(
        item,
        format!("- {cut}"),
        "an unclosed remedy: the ordinary cut"
    );
}
