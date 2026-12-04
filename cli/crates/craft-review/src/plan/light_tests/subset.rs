//! The light plan over a matrix of changes and asks: never a lens its full plan would not run, and
//! no lens both planned and named skipped (realm @nick/craft, node #880). The consumer
//! repository's own reviewer roles a light pass runs (node #297) are no lenses of a plan: they are
//! out of this rule and of this matrix, which plans lenses alone.

use serde_json::{Value, json};

use super::super::{Plan, PlanInput, plan};
use crate::profile::Profile;

/// A profile's source file, its test file, a data file, and the three together.
fn changes(id: &str) -> [Vec<String>; 4] {
    let (src, test) = match id {
        "rust" => ("src/lib.rs", "tests/a.rs"),
        "nix" => ("pkgs/a.nix", "tests/a.nix"),
        "sql" => ("db/a.sql", "tests/a.sql"),
        _ => ("web/app.ts", "web/app.test.ts"),
    };
    let data = "schemas/a.json";
    [
        vec![src.to_owned()],
        vec![test.to_owned()],
        vec![data.to_owned()],
        vec![src.to_owned(), test.to_owned(), data.to_owned()],
    ]
}

/// The scout's picks: none, correctness, intent, a signal-gated lens, a whole-diff lens that is no
/// always one, a name no profile holds; `None` for a scout that gave no answer.
fn picks(p: &Profile) -> Vec<Option<Vec<String>>> {
    let first = |f: &dyn Fn(&crate::profile::Lens) -> bool| {
        p.lenses
            .iter()
            .find(|l| f(l) && !p.always_lenses.contains(&l.id))
            .map_or_else(|| "intent".to_owned(), |l| l.id.clone())
    };
    let one = |l: &str| Some(vec![l.to_owned()]);
    vec![
        None,
        Some(Vec::new()),
        one("correctness"),
        one("intent"),
        one(&first(&|l| l.signal.is_some())),
        one(&first(&|l| l.whole_diff)),
        one("no-such-lens"),
    ]
}

fn signals(p: &Profile) -> [Option<Vec<String>>; 3] {
    let all = p.lenses.iter().filter_map(|l| l.signal.clone()).collect();
    [Some(Vec::new()), Some(all), None]
}

/// Each lens `got` both plans and names skipped, by the list that names it.
fn planned_and_skipped(got: &Plan) -> Vec<String> {
    let skipped = [
        ("light", &got.light_skipped),
        ("signal", &got.signal_skipped),
        ("data", &got.data_skipped),
        ("metrics", &got.metrics_dropped),
        ("surface", &got.surface_dropped),
    ];
    skipped
        .iter()
        .flat_map(|(k, s)| {
            s.iter()
                .filter(|l| got.lenses.contains(l))
                .map(move |l| format!("{l} ({k})"))
        })
        .collect()
}

/// The asks of one change: strict, metrics, the optional lenses bought, security-sensitive.
fn asks(bought: &[String]) -> Vec<(bool, bool, &[String], bool)> {
    let mut out = Vec::new();
    for strict in [false, true] {
        for metrics in [false, true] {
            for optional in [&[][..], bought] {
                for sensitive in [false, true] {
                    out.push((strict, metrics, optional, sensitive));
                }
            }
        }
    }
    out
}

struct Case<'a> {
    p: &'a Profile,
    files: &'a [String],
    scout: Option<&'a Value>,
    signals: Option<&'a [String]>,
    ask: (bool, bool, &'a [String], bool),
}

fn run(c: &Case<'_>, light: bool) -> Plan {
    let (strict, metrics, optional, _) = c.ask;
    plan(PlanInput {
        profile: c.p,
        scout: c.scout,
        changed_files: c.files,
        profile_files: c.files,
        read_paths: c.files,
        spec: "feat: x",
        light,
        strict,
        metrics,
        optional,
        embedded_sql: false,
        design: false,
        signals: c.signals,
        changed_lines: None,
        project: &crate::project::properties::NONE,
    })
}

/// What is wrong with case `c`: a light lens its full plan does not run, a lens planned and named
/// skipped in either plan.
fn faults(c: &Case<'_>) -> Vec<String> {
    let (full, light) = (run(c, false), run(c, true));
    let mut out: Vec<String> = light
        .lenses
        .iter()
        .filter(|l| !full.lenses.contains(l))
        .map(|l| format!("light runs {l}, full {:?}", full.lenses))
        .collect();
    for (k, got) in [("full", &full), ("light", &light)] {
        out.extend(
            planned_and_skipped(got)
                .into_iter()
                .map(|l| format!("{k} plans and skips {l}")),
        );
    }
    out
}

#[test]
fn a_light_plan_is_a_subset_of_the_full_plan_and_skips_nothing_it_plans() {
    let (mut cases, mut wrong) = (0, Vec::new());
    for id in ["rust", "nix", "general", "sql"] {
        let p = Profile::load(id).unwrap();
        let (bought, _) = crate::optional::request(Some("all"), std::slice::from_ref(&p));
        for files in changes(id) {
            for pick in picks(&p) {
                for signals in signals(&p) {
                    for ask in asks(&bought) {
                        let scout = pick.as_ref().map(|l| {
                            json!({"sizeBucket": "small", "lenses": l, "securitySensitive": ask.3})
                        });
                        let c = Case {
                            p: &p,
                            files: &files,
                            scout: scout.as_ref(),
                            signals: signals.as_deref(),
                            ask,
                        };
                        cases += 1;
                        for f in faults(&c) {
                            wrong.push(format!("{id} {files:?} {pick:?} {signals:?} {ask:?}: {f}"));
                        }
                    }
                }
            }
        }
    }
    assert!(cases >= 5000, "{cases}");
    assert!(
        wrong.is_empty(),
        "{} of {cases}:\n{}",
        wrong.len(),
        wrong[..wrong.len().min(20)].join("\n")
    );
}
