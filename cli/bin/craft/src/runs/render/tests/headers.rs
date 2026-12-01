use craft_store::filter::Filter;
use craft_store::retro::Retro;
use craft_store::retro::unfinished::slice::Slice;

#[test]
fn retro_rankings_keep_the_first_datum_below_a_named_header() {
    let mut retro = Retro::default();
    retro.engines.insert("test-engine".into(), 2);
    retro.not_run.insert("check-skipped".into(), 3);
    retro.signals.saved.insert("saved-check".into(), 4);
    retro.signals.uncovered.insert("uncovered.rs".into(), 5);
    retro.signals.unavailable.insert("agent-task".into(), 6);
    let filter = Filter::default();
    let slice = Slice {
        filter: &filter,
        engine: None,
    };
    let mut out = Vec::new();
    super::super::retro(&mut out, &slice, &retro, false).unwrap();
    let text = String::from_utf8(out).unwrap();
    for (section, header, datum) in [
        ("\nEngines\n", ["RUNS", "ENGINE"], "test-engine"),
        ("\nNot run\n", ["RUNS", "WHAT"], "check-skipped"),
        ("\nSaved (", ["RUNS", "WHAT"], "saved-check"),
        ("\nNot reviewed (", ["RUNS", "FILE"], "uncovered.rs"),
        ("\nAgent unavailable (", ["COUNT", "AGENT"], "agent-task"),
    ] {
        let section = text.split_once(section).unwrap().1;
        let first_row = section.lines().find(|line| line.starts_with('│')).unwrap();
        let got: Vec<_> = first_row
            .trim_matches('│')
            .split('┆')
            .map(str::trim)
            .collect();
        assert_eq!(got, header, "{section}");
        let body = section
            .split_once('╞')
            .unwrap()
            .1
            .split_once('└')
            .unwrap()
            .0;
        assert!(
            body.contains(datum),
            "first datum must be in the body: {section}"
        );
    }
}
