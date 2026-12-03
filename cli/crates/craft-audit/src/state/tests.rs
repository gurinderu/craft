use super::{AuditState, Phase, STATE_VERSION, StateError, load, save, state_path};
use crate::scout::Scouted;

fn state() -> AuditState {
    AuditState {
        version: STATE_VERSION,
        cwd: "/repo".into(),
        args: super::Args {
            paths: vec!["src".into()],
            batch_bytes: 10,
            lens_agents: Some(3),
            craft_version: "9.9.9".into(),
            craft_root: Some("/plugins/craft".into()),
            record: Some(super::Recording {
                root: "/plugins/craft".into(),
                session: "s-1".into(),
                id: "run-1".into(),
            }),
            runtime: Some("codex".into()),
            ..super::Args::default()
        },
        scout: Scouted::default(),
        gate: craft_review::gate::Gate::default(),
        seeds: Vec::new(),
        gate_cut: false,
        dimensions: Some(crate::dimensions::Dimensions {
            skipped: true,
            ..crate::dimensions::Dimensions::default()
        }),
        phase: Phase::Lens,
        memory: None,
        pass: 1,
        tasks: Vec::new(),
        degraded: vec!["ran on a smaller model".into()],
        notes: vec!["a note".into()],
        stopped: None,
        recovered_stop: false,
    }
}

#[test]
fn a_saved_state_loads_back_whole_and_leaves_no_temporary_file() {
    let d = tempfile::tempdir().unwrap();
    save(d.path(), &state()).unwrap();
    assert_eq!(load(d.path()).unwrap(), state());
    assert!(!d.path().join("state.json.tmp").exists());
}

#[test]
fn a_state_of_another_format_is_named_as_such_whatever_its_shape() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(state_path(d.path()), r#"{"version": 5, "other": true}"#).unwrap();
    let got = load(d.path());
    assert!(
        matches!(got, Err(StateError::Version { found: 5, .. })),
        "{got:?}"
    );
    let said = got.unwrap_err().to_string();
    assert!(
        said.contains("this craft reads formats 1 to 4 only"),
        "{said}"
    );
}

#[test]
fn a_state_of_format_1_written_before_the_gate_loads_as_one_with_no_gate() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(super::STATE_VERSION, 4);
    let mut old = serde_json::to_value(state()).unwrap();
    old["version"] = serde_json::json!(1);
    std::fs::write(state_path(d.path()), old.to_string()).unwrap();
    let got = load(d.path()).unwrap();
    assert_eq!(got.version, 1);
    assert_eq!(got.gate, craft_review::gate::Gate::default());
    assert!(got.seeds.is_empty() && !got.gate_cut);
}

#[test]
fn a_state_that_is_not_json_or_not_there_is_refused() {
    let d = tempfile::tempdir().unwrap();
    assert!(matches!(load(d.path()), Err(StateError::Unreadable { .. })));
    std::fs::write(state_path(d.path()), "{").unwrap();
    assert!(matches!(load(d.path()), Err(StateError::Malformed { .. })));
}

#[test]
fn a_state_written_before_the_gate_reads_as_one_whose_profiles_had_none() {
    let d = tempfile::tempdir().unwrap();
    save(d.path(), &state()).unwrap();
    let text = std::fs::read_to_string(state_path(d.path())).unwrap();
    assert!(
        !text.contains("\"gate\"") && !text.contains("\"seeds\"") && !text.contains("gateCut"),
        "{text}"
    );
    let mut gated = state();
    gated.gate = craft_review::gate::Gate::not_asked();
    save(d.path(), &gated).unwrap();
    let text = std::fs::read_to_string(state_path(d.path())).unwrap();
    assert!(text.contains("\"gate\""), "{text}");
    assert_eq!(load(d.path()).unwrap(), gated);
}

#[test]
fn a_state_of_format_2_written_before_the_dimensions_loads_as_one_with_none() {
    let d = tempfile::tempdir().unwrap();
    let mut old = serde_json::to_value(state()).unwrap();
    old["version"] = serde_json::json!(2);
    old.as_object_mut().unwrap().remove("dimensions");
    std::fs::write(state_path(d.path()), old.to_string()).unwrap();
    let got = load(d.path()).unwrap();
    assert_eq!((got.version, got.dimensions), (2, None));
}

#[test]
fn the_dimensions_and_their_graph_parts_load_back_and_none_leaves_no_key() {
    let d = tempfile::tempdir().unwrap();
    let mut s = state();
    s.dimensions = Some(crate::dimensions::Dimensions {
        graph_skipped: String::new(),
        selected: vec!["architecture".into(), "rust-miri".into()],
        unneeded: vec![crate::dimensions::Unneeded {
            name: "rust-semver".into(),
            why: "not needed".into(),
        }],
        graph: [("architecture".to_owned(), "edges".to_owned())].into(),
        facts: [("rust-miri".to_owned(), "src/a.rs".to_owned())].into(),
        skipped: false,
    });
    save(d.path(), &s).unwrap();
    assert_eq!(load(d.path()).unwrap(), s);
    s.dimensions = None;
    save(d.path(), &s).unwrap();
    let text = std::fs::read_to_string(state_path(d.path())).unwrap();
    assert!(!text.contains("dimensions"), "{text}");
}
