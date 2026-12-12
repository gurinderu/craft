use serde_json::{Value, json};

use super::{Fake, answer, args, finding, found, ids, next, open, scratch};
use crate::step::{Said, report_path};

/// A run the binary drives itself (`craft audit run`) names that command's resume wherever it
/// names one — its finished step, `finished.json` and its report —, as its driver's stdout does,
/// never the step protocol's (realm @nick/craft, node #856).
#[test]
fn a_driven_run_names_its_own_resume_in_the_step_the_file_and_the_report() {
    let s = scratch(&["src/a.rs"]);
    let w = Fake::default();
    let driven = craft_step::stop::Driven {
        backend: "opencode".into(),
        flags: vec![("--models".into(), "p/m".into())],
        switches: Vec::new(),
    };
    let step = open(
        &s,
        crate::state::Args {
            driven: Some(driven.clone()),
            ..args(None)
        },
        &w,
    );
    let lens = ids(&step);
    answer(&s.run, &lens[0], &found(&[finding("High", "src/a.rs")]));
    for id in &lens[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let dead = ids(&next(&s.run, &w, &Said::default()));
    let done = next(
        &s.run,
        &w,
        &Said {
            abandoned: &dead,
            ..Said::default()
        },
    );
    let resume = driven.command("audit", &s.run);
    assert!(resume.starts_with("craft audit run --backend opencode --run '"));
    assert_eq!(done["resume"], json!(resume), "{done}");
    let file: Value =
        serde_json::from_str(&std::fs::read_to_string(crate::step::finished_path(&s.run)).unwrap())
            .unwrap();
    assert_eq!(file["resume"], json!(resume));
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains(&format!("`{resume}`")), "{report}");
    assert!(!report.contains("craft audit submit"), "{report}");
}
