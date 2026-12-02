//! Launch names checked by structure on the shipped engines, each real site falsified on its own (realm @nick/craft,
//! #83): the sites come from parsing the engines, not from a list, and every one, broken alone, must turn red at its
//! own line — one break per loop would let a site the check misses hide.

use std::collections::BTreeSet;
use std::path::Path;

use super::super::launch::{Known, Site, SiteKind, known, problems, sites};
use crate::js;

pub(super) fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub(super) fn engines() -> Vec<(String, String)> {
    let dir = root().join("integrations/claude-code/workflows");
    crate::skills::inventory::names(&dir, ".js", false)
        .unwrap()
        .into_iter()
        .map(|f| (f.clone(), js::read(&dir.join(&f)).unwrap()))
        .collect()
}

fn splice(src: &str, start: usize, end: usize, text: &str) -> String {
    format!(
        "{}{text}{}",
        src.get(..start).unwrap(),
        src.get(end..).unwrap()
    )
}

/// The break a site's own mistake looks like: the prefix dropped, or for a launcher (which qualifies the bare name
/// itself) written twice; a name bound to the agent's literal broken at its use; a fallback through the qualified
/// launch it falls back from.
fn break_site(src: &str, s: &Site, known: &Known) -> String {
    let prefix = format!("{}:", known.plugin);
    let ident = s
        .text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$');
    if ident {
        return splice(src, s.start, s.end, "'engine-service'");
    }
    if s.kind == SiteKind::Launcher {
        return splice(
            src,
            s.start,
            s.end,
            &format!("'{prefix}{}'", s.text.get(1..s.text.len() - 1).unwrap()),
        );
    }
    if s.text.contains(&prefix) {
        return splice(src, s.start, s.end, &s.text.replacen(&prefix, "", 1));
    }
    let before = src
        .get(..s.start)
        .unwrap()
        .rfind(&format!("`{prefix}${{"))
        .expect("a fallback has a qualified launch before it");
    splice(src, before + 1, before + 1 + prefix.len(), "")
}

#[test]
fn the_shipped_engines_launch_only_under_the_prefix_and_every_engine_that_launches_is_seen() {
    let known = known(&root()).unwrap();
    let mut kinds = BTreeSet::new();
    for (f, src) in engines() {
        let found = sites(&src, &known).unwrap();
        let wrong: Vec<&Site> = found.iter().filter(|s| s.problem.is_some()).collect();
        assert!(wrong.is_empty(), "{f}: {wrong:?}");
        let code: String = src
            .lines()
            .map(|l| l.split("//").next().unwrap_or_default())
            .collect();
        if code.contains("workflow(") || code.contains("agentType") {
            assert!(!found.is_empty(), "{f} launches but no site was found");
        }
        kinds.extend(found.iter().map(|s| s.kind));
    }
    // No shipped engine nests a workflow since the Rust audit went: the launcher's sites
    // are held by the fixtures of `shapes.rs` and `edges.rs`.
    assert!(kinds.contains(&SiteKind::Agent), "{kinds:?}");
    assert_eq!(problems(&engines(), &known).1, Vec::<String>::new());
}

#[test]
fn each_engine_launch_site_broken_alone_is_red_at_its_own_line() {
    let known = known(&root()).unwrap();
    let mut n = 0;
    for (f, src) in engines() {
        for s in sites(&src, &known).unwrap() {
            let red = sites(&break_site(&src, &s, &known), &known).unwrap();
            assert!(
                red.iter().any(|r| r.line == s.line && r.problem.is_some()),
                "{f}:{} ({:?} {}) broken stays green",
                s.line,
                s.kind,
                s.text
            );
            n += 1;
        }
    }
    // The service agent's two launches in each of the three engines that drive the binary; a task's agent is the
    // binary's launch plan (`plannedAgentType`), named by no literal in the engine.
    assert!(n >= 6, "only {n} engine sites falsified");
}
