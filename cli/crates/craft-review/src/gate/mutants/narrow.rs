//! Which tests a package's mutants run (realm @nick/craft, node #902): its own unit tests only —
//! its library's (`--lib`) and its binaries' (`--bin=<name>`), never its integration tests — read
//! from `cargo metadata`'s targets and handed to cargo-mutants as cargo arguments, which reach its
//! baseline's and every mutant's build and test alike. Where that cannot be read safely — the
//! metadata does not read, the package is not in it, a target is of a kind craft does not know, or
//! it has no library or binary — the package runs its whole suite, and why is said (realm
//! @nick/craft, node #910): a package is never narrowed to nothing on a guess.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The tests a package's mutants run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "tests")]
pub(crate) enum Tests {
    /// Its unit tests alone, by these cargo arguments (`--lib`, `--bin=<name>`).
    Unit { args: Vec<String> },
    /// Its whole suite, and why.
    Whole { why: String },
}

/// The kinds of a library target.
const LIB: [&str; 6] = ["lib", "rlib", "dylib", "cdylib", "staticlib", "proc-macro"];
/// The kinds of the targets whose tests are not unit tests: left out.
const OTHER: [&str; 4] = ["test", "bench", "example", "custom-build"];

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    kind: Vec<String>,
    #[serde(default, rename = "required-features")]
    required_features: Vec<String>,
}

/// The tests each of `packages` runs, by `metadata` (`cargo metadata`'s output, or why it could not
/// be read).
pub(crate) fn of(metadata: Result<&str, &str>, packages: &[String]) -> BTreeMap<String, Tests> {
    // Past whatever a dev shell's hook printed before it.
    let read = metadata.map_err(str::to_owned).and_then(|text| {
        let object = super::super::whole_rust::meta::object(text)
            .ok_or("its output did not read: it holds no JSON object")?;
        serde_json::from_value::<Metadata>(object)
            .map_err(|e| format!("its output did not read: {e}"))
    });
    packages
        .iter()
        .map(|name| {
            let tests = match &read {
                Ok(m) => m
                    .packages
                    .iter()
                    .find(|p| p.name == *name)
                    .map_or_else(|| whole("cargo metadata does not name it"), unit_of),
                Err(why) => whole(&format!(
                    "the workspace's targets could not be read ({why})"
                )),
            };
            (name.clone(), tests)
        })
        .collect()
}

fn whole(why: &str) -> Tests {
    Tests::Whole {
        why: why.to_owned(),
    }
}

/// The unit tests of `p`, or why its whole suite runs.
fn unit_of(p: &Package) -> Tests {
    let mut args = Vec::new();
    for t in &p.targets {
        let kind = |k: &[&str]| t.kind.iter().any(|x| k.contains(&x.as_str()));
        if let Some(odd) = t
            .kind
            .iter()
            .find(|k| !LIB.contains(&k.as_str()) && !OTHER.contains(&k.as_str()) && *k != "bin")
        {
            return whole(&format!(
                "its target `{}` is of a kind craft does not know (`{odd}`)",
                t.name
            ));
        }
        if kind(&LIB) {
            if !args.iter().any(|a| a == "--lib") {
                args.push("--lib".to_owned());
            }
        } else if kind(&["bin"]) && t.required_features.is_empty() {
            // A binary that needs features left off is not built by a plain `cargo test` either.
            args.push(format!("--bin={}", t.name));
        }
    }
    if args.is_empty() {
        return whole("it has no library or binary whose unit tests could be run alone");
    }
    Tests::Unit { args }
}

#[cfg(test)]
mod tests {
    use super::{Tests, of};

    fn meta(targets: &str) -> String {
        format!(r#"{{"packages":[{{"name":"p","targets":[{targets}]}}],"version":1}}"#)
    }

    fn target(name: &str, kind: &str) -> String {
        format!(r#"{{"name":"{name}","kind":["{kind}"],"src_path":"x"}}"#)
    }

    fn tests_of(text: Result<&str, &str>) -> Tests {
        of(text, &["p".to_owned()]).remove("p").unwrap()
    }

    #[test]
    fn a_library_and_its_binaries_run_their_unit_tests_and_never_the_integration_tests() {
        let text = meta(
            &[
                target("p", "lib"),
                target("p", "bin"),
                target("tool", "bin"),
                target("it", "test"),
                target("build-script-build", "custom-build"),
            ]
            .join(","),
        );
        assert_eq!(
            tests_of(Ok(&text)),
            Tests::Unit {
                args: vec!["--lib".into(), "--bin=p".into(), "--bin=tool".into()]
            }
        );
        let proc_macro = meta(&target("m", "proc-macro"));
        assert_eq!(
            tests_of(Ok(&proc_macro)),
            Tests::Unit {
                args: vec!["--lib".into()]
            }
        );
    }

    #[test]
    fn a_library_listed_after_a_binary_is_still_named() {
        let text = meta(&[target("tool", "bin"), target("p", "lib")].join(","));
        assert_eq!(
            tests_of(Ok(&text)),
            Tests::Unit {
                args: vec!["--bin=tool".into(), "--lib".into()]
            }
        );
    }

    #[test]
    fn a_binary_needing_features_left_off_is_not_named() {
        let text = meta(&format!(
            r#"{},{{"name":"x","kind":["bin"],"required-features":["f"]}}"#,
            target("p", "bin")
        ));
        assert_eq!(
            tests_of(Ok(&text)),
            Tests::Unit {
                args: vec!["--bin=p".into()]
            }
        );
    }

    #[test]
    fn a_dev_shell_s_hook_printing_before_the_metadata_does_not_stop_it_reading() {
        let text = format!(
            "pre-commit installed at /copy/.git/hooks/pre-commit\n{}\n",
            meta(&target("p", "lib"))
        );
        assert_eq!(
            tests_of(Ok(&text)),
            Tests::Unit {
                args: vec!["--lib".into()]
            }
        );
    }

    #[test]
    fn whatever_cannot_be_narrowed_safely_runs_its_whole_suite_and_says_why() {
        let whole = |t: Tests| match t {
            Tests::Whole { why } => why,
            Tests::Unit { args } => panic!("narrowed to {args:?}"),
        };
        assert!(whole(tests_of(Ok(&meta(&target("w", "wasm-thing"))))).contains("`wasm-thing`"));
        assert!(whole(tests_of(Ok(&meta(&target("it", "test"))))).contains("no library or binary"));
        assert!(whole(tests_of(Ok(r#"{"packages":[]}"#))).contains("does not name it"));
        assert!(whole(tests_of(Ok("{not json"))).contains("did not read"));
        // A JSON object, past a hook's words too, that is not cargo's metadata: no package is
        // taken from it, whatever it names.
        for wrong in [
            r#"{"packages":3}"#,
            r#"{"packages":[{"name":"p"}]}"#,
            "hook says hi\n{\"packages\":[{\"name\":\"p\",\"targets\":\"lib\"}]}",
        ] {
            let why = whole(tests_of(Ok(wrong)));
            assert!(why.contains("its output did not read: "), "{wrong}: {why}");
            assert!(!why.contains("holds no JSON object"), "{wrong}: {why}");
        }
        assert!(whole(tests_of(Err("cargo metadata exited 101"))).contains("exited 101"));
    }
}
