//! The sandbox wrapper's compile, through Node.

use super::super::syntax::{check, check_with, wrapped};
use crate::scratch::dir;

fn sources(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

#[test]
fn what_compiles_only_inside_the_wrapper_passes_and_a_syntax_error_says_v8s_message() {
    let said = check(&sources(&[
        "export const meta = {}\nconst x = await f()\nreturn x\n",
        "function (\n",
        "return 1\n}\n{",
        "export const other = 1\n",
    ]))
    .unwrap();
    assert_eq!(
        said[0], None,
        "top-level export of meta, await and return compile in the wrapper"
    );
    assert_eq!(
        said[1].as_deref(),
        Some("Function statements require a function name")
    );
    assert_eq!(
        said[2], None,
        "a script that closes the wrapper early still compiles, as `new Function` takes it"
    );
    assert_eq!(
        said[3].as_deref(),
        Some("Unexpected token 'export'"),
        "only meta's export is the wrapper's to drop"
    );
    assert_eq!(check(&[]).unwrap(), Vec::<Option<String>>::new());
}

#[test]
fn the_wrapper_is_the_sandboxs() {
    assert_eq!(
        wrapped("export const meta = 1\nreturn 2"),
        "async function __wf(){\nconst meta = 1\nreturn 2\n}"
    );
}

#[test]
fn node_that_cannot_say_is_an_error_not_a_pass() {
    let d = dir();
    let missing = check_with(
        d.path().join("no-node").as_os_str(),
        &sources(&["return 1"]),
    )
    .unwrap_err();
    assert!(missing.starts_with("node did not start: "), "{missing}");
    let fake = |name: &str, script: &str| {
        let path = d.path().join(name);
        crate::exe::write_executable(&path, &format!("#!/bin/sh\ncat >/dev/null\n{script}\n"))
            .unwrap();
        check_with(path.as_os_str(), &sources(&["return 1", "return 2"])).unwrap_err()
    };
    assert_eq!(
        fake("silent", "echo nothing"),
        "node printed no `craft-xtask-workflow-syntax:` line"
    );
    assert!(
        fake("garbled", "echo 'craft-xtask-workflow-syntax: {'")
            .starts_with("node's line is not the answer: ")
    );
    assert_eq!(
        fake("short", "echo 'craft-xtask-workflow-syntax: [null]'"),
        "node answered for 1 of 2 scripts"
    );
    let failed = fake("failing", "echo broke >&2; exit 3");
    assert!(
        failed.starts_with("node exit status: 3: ") && failed.ends_with("broke"),
        "{failed}"
    );
}
