use std::collections::BTreeMap;
use std::path::Path;

use super::{Edge, Follow, Target, is_relative, normalize, reach, resolve};
use crate::js::imports::Import;
use crate::scratch::{dir, put};

fn on_disk(root: &Path) -> impl FnMut(&str) -> Result<bool, String> + '_ {
    |rel| Ok(root.join(rel).is_file())
}

/// The edges the walk handed over, per script.
type Visits = BTreeMap<String, Vec<Edge>>;

/// What `entries` reach under `root`, with the edges `visit` saw per script; one visited twice is refused.
fn walk(root: &Path, entries: &[&str], follow: Follow) -> Result<(Vec<String>, Visits), String> {
    let mut seen = Visits::new();
    let reached = reach(
        root,
        entries.iter().map(|e| (*e).to_owned()),
        follow,
        &mut on_disk(root),
        &mut |file, edges| match seen.insert(file.to_owned(), edges.to_vec()) {
            Some(_) => Err(format!("{file} visited twice")),
            None => Ok(()),
        },
    )?;
    Ok((reached.into_iter().collect(), seen))
}

#[test]
fn a_re_export_and_a_literal_dynamic_import_reach_their_modules_and_a_comment_does_not() {
    let root = dir();
    let r = root.path();
    put(
        r,
        "p/entry.mjs",
        "export * from './re.mjs'\n// import('./commented.mjs')\nconst s = \"import './quoted.mjs'\"\n",
    );
    put(r, "p/re.mjs", "await import('../q/dyn.mjs')\n");
    // A cycle back to the entry, and data that is reached but not read as a script.
    put(
        r,
        "q/dyn.mjs",
        "import '../p/entry.mjs'\nimport data from './data.json' with { type: 'json' }\n",
    );
    put(r, "q/data.json", "{ \"not\": \"a script\" }\n");
    put(r, "p/commented.mjs", "");
    put(r, "p/quoted.mjs", "");
    let (reached, seen) = walk(r, &["p/entry.mjs"], Follow::Loads).unwrap();
    assert_eq!(
        reached,
        ["p/entry.mjs", "p/re.mjs", "q/data.json", "q/dyn.mjs"]
    );
    assert_eq!(
        seen.keys().collect::<Vec<_>>(),
        ["p/entry.mjs", "p/re.mjs", "q/dyn.mjs"]
    );
    assert_eq!(
        seen["q/dyn.mjs"]
            .iter()
            .map(|(_, t)| t.clone())
            .collect::<Vec<_>>(),
        [
            Target::File("p/entry.mjs".to_owned()),
            Target::File("q/data.json".to_owned())
        ]
    );
}

#[test]
fn a_type_reference_is_followed_only_when_asked_and_may_name_a_declaration_file() {
    let root = dir();
    let r = root.path();
    put(
        r,
        "entry.mjs",
        "/** @type {import('./t.js').T} */\nlet t\nimport 'node:fs'\nimport 'zod'\n",
    );
    put(r, "t.d.ts", "export type T = number\n");
    let (loads, seen) = walk(r, &["entry.mjs"], Follow::Loads).unwrap();
    assert_eq!(loads, ["entry.mjs"]);
    assert_eq!(
        seen["entry.mjs"]
            .iter()
            .map(|(_, t)| t.clone())
            .collect::<Vec<_>>(),
        [Target::Builtin, Target::Package]
    );
    let (types, _) = walk(r, &["entry.mjs"], Follow::LoadsAndTypes).unwrap();
    assert_eq!(types, ["entry.mjs", "t.d.ts"]);
    // Node loads the path as written: a declaration file does not stand in for a module that runs.
    put(r, "entry.mjs", "import './t.js'\n");
    let err = walk(r, &["entry.mjs"], Follow::LoadsAndTypes).unwrap_err();
    assert_eq!(
        err,
        "entry.mjs imports ./t.js, which is not in the checkout"
    );
}

#[test]
fn a_refusal_from_the_visitor_or_the_file_check_stops_the_walk() {
    let root = dir();
    let r = root.path();
    put(r, "a.mjs", "import './b.mjs'\n");
    put(r, "b.mjs", "import './c.mjs'\n");
    let mut visited = Vec::new();
    let err = reach(
        r,
        ["a.mjs".to_owned()],
        Follow::Loads,
        &mut on_disk(r),
        &mut |file, _| {
            visited.push(file.to_owned());
            Err(format!("{file} refused"))
        },
    )
    .unwrap_err();
    assert_eq!(err, "a.mjs refused");
    assert_eq!(visited, ["a.mjs"]);
    let err = reach(
        r,
        ["a.mjs".to_owned()],
        Follow::Loads,
        &mut |rel| Err(format!("{rel}: unreadable")),
        &mut |_, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err, "b.mjs: unreadable");
}

#[test]
fn a_specifier_resolves_as_node_reads_it() {
    let mut there = |rel: &str| Ok(["p/x.mjs", "x.mjs", "p/t.d.ts"].contains(&rel));
    let load = |spec: &str| Import {
        spec: spec.to_owned(),
        value: true,
    };
    let file = |p: &str| Ok(Target::File(p.to_owned()));
    assert_eq!(
        resolve("p/q/a.mjs", &load("../x.mjs"), &mut there),
        file("p/x.mjs")
    );
    assert_eq!(
        resolve("p/a.mjs", &load("./../x.mjs"), &mut there),
        file("x.mjs")
    );
    assert_eq!(
        resolve("a.mjs", &load("./p/./x.mjs"), &mut there),
        file("p/x.mjs")
    );
    assert_eq!(
        resolve("p/a.mjs", &load("node:fs"), &mut there),
        Ok(Target::Builtin)
    );
    for bare in ["zod", "@scope/pkg/sub", ".hidden", "fs"] {
        assert_eq!(
            resolve("p/a.mjs", &load(bare), &mut there),
            Ok(Target::Package),
            "{bare}"
        );
    }
    let typed = Import {
        spec: "./t.js".to_owned(),
        value: false,
    };
    assert_eq!(resolve("p/a.ts", &typed, &mut there), file("p/t.d.ts"));
    assert_eq!(
        resolve("p/a.ts", &load("./t.js"), &mut there),
        Err("p/a.ts imports ./t.js, which is not in the checkout".to_owned())
    );
    for spec in ["../../x.mjs", "../.."] {
        assert_eq!(
            resolve("p/a.mjs", &load(spec), &mut there),
            Err(format!(
                "p/a.mjs imports {spec}, which resolves outside the checkout"
            )),
            "{spec}"
        );
    }
    for spec in ["./a", "../a", ".", ".."] {
        assert!(is_relative(spec), "{spec}");
    }
    for spec in [".a", "a/./b", "node:path", "/abs.mjs"] {
        assert!(!is_relative(spec), "{spec}");
    }
}

#[test]
fn a_path_is_normalized_as_posix_normalize_does() {
    assert_eq!(normalize("p/./x/../y.mjs"), "p/y.mjs");
    assert_eq!(normalize("a/../../b"), "../b");
    assert_eq!(normalize("../../x"), "../../x");
    assert_eq!(normalize("a//b"), "a/b");
    assert_eq!(normalize("a/.."), ".");
}
