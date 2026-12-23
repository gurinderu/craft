use std::path::{Path, PathBuf};
use std::time::Duration;

use super::StartOptions;
use crate::gate::GateSetup;
use crate::gate::mutants::MutantsSetup;

/// The mutants go beside the run's own gate alone, and a gate handed on is still a gate.
#[test]
fn a_run_asks_for_the_gate_it_is_given_and_mutants_only_beside_its_own() {
    let mutants = |off: bool| {
        Some(MutantsSetup {
            exe: PathBuf::new(),
            budget: Duration::from_secs(600),
            off,
            cargo: String::new(),
            nix: String::new(),
            note: String::new(),
            scratch: None,
        })
    };
    let asked = |own: bool, from: bool, mutants: Option<MutantsSetup>| {
        let options = StartOptions {
            gate: own.then(GateSetup::default),
            gate_from: from.then(|| PathBuf::from("/runs/launcher")),
            mutants,
            ..StartOptions::default()
        };
        let d = options.depth(Path::new("."), &[]);
        (d.gate, d.mutants)
    };
    assert_eq!(asked(false, false, mutants(false)), (false, 0));
    assert_eq!(asked(true, false, mutants(false)), (true, 600));
    assert_eq!(asked(true, false, mutants(true)), (true, 0));
    assert_eq!(asked(true, false, None), (true, 0));
    assert_eq!(asked(false, true, mutants(false)), (true, 0));
    assert_eq!(asked(true, true, mutants(false)), (true, 0));
}
