//! A batch's weight is its units' changed lines; the public signatures of the units they depend on
//! are context, not weight (realm @nick/craft, node #891).

use std::collections::BTreeMap;

use super::*;

/// `n` files of `lines` lines each under `root`, one module directory each.
fn modules(root: &str, n: usize, lines: u64) -> Vec<(String, u64)> {
    (0..n)
        .map(|i| (format!("{root}/src/m{i}/f.rs"), lines))
        .collect()
}

fn keys(slices: &[Slice]) -> Vec<&str> {
    slices.iter().map(|s| s.key.as_str()).collect()
}

/// A crate depending on every other one — `bin/craft` on the workspace — is one batch while its own
/// changed lines fit the budget, however many crates it depends on: weighed with their signature
/// lines, as it was, it went over the budget alone and crumbled into a slice per module.
#[test]
fn a_crate_depending_on_all_others_is_not_crumbled_by_their_signature_lines() {
    let lib: Vec<String> = (0..10).map(|i| format!("crates/c{i}")).collect();
    let names: Vec<String> = (0..10).map(|i| format!("c{i}")).collect();
    let deps: Vec<&str> = names.iter().map(String::as_str).collect();
    let mut packages: Vec<Package> = lib
        .iter()
        .zip(&names)
        .map(|(r, n)| pkg(r, n, &[]))
        .collect();
    packages.push(pkg("bin/app", "app", &deps));
    let roots: Vec<String> = packages.iter().map(|p| p.root.clone()).collect();
    let mut changed = modules("bin/app", 12, 100);
    changed.extend(lib.iter().flat_map(|r| modules(r, 1, 20)));
    let numstat: BTreeMap<String, u64> = changed.iter().cloned().collect();
    let all: Vec<String> = changed.into_iter().map(|(f, _)| f).collect();
    let g = Graph {
        roots: &roots,
        packages: &packages,
        numstat: &numstat,
    };
    let slices = batch_by_unit(&all, &g, BATCH_BUDGET, &rust, &none);
    let app: Vec<&Slice> = slices
        .iter()
        .filter(|s| s.units.contains(&"bin/app".to_owned()))
        .collect();
    assert_eq!(app.len(), 1, "{:?}", keys(&slices));
    let whole = app[0].files.iter().filter(|f| f.starts_with("bin/app/"));
    assert_eq!(whole.count(), 12, "{:?}", keys(&slices));
}

/// Ten small crates depending on one core, beside one big crate, share a batch: each weighs its own
/// changed lines, whatever the core's public surface; weighed with the core's signatures, as they
/// were, no two fitted a batch and each was a batch alone.
#[test]
fn small_crates_leaning_on_a_core_share_a_batch_beside_a_big_one() {
    let mut packages = vec![pkg("core", "core", &[]), pkg("big", "big", &[])];
    packages.extend((0..10).map(|i| pkg(&format!("s{i}"), &format!("s{i}"), &["core"])));
    let roots: Vec<String> = packages.iter().map(|p| p.root.clone()).collect();
    let mut changed = modules("big", 4, 365);
    changed.extend((0..10).flat_map(|i| modules(&format!("s{i}"), 2, 25)));
    let numstat: BTreeMap<String, u64> = changed.iter().cloned().collect();
    let all: Vec<String> = changed.into_iter().map(|(f, _)| f).collect();
    let g = Graph {
        roots: &roots,
        packages: &packages,
        numstat: &numstat,
    };
    let slices = batch_by_unit(&all, &g, BATCH_BUDGET, &rust, &none);
    assert_eq!(keys(&slices).len(), 2, "{:?}", keys(&slices));
    let small: Vec<String> = (0..10).map(|i| format!("s{i}")).collect();
    assert!(
        slices.iter().any(|s| s.units == small),
        "{:?}",
        keys(&slices)
    );
}
