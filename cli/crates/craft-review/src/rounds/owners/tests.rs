use std::collections::BTreeMap;

use super::Owners;

const MEMBERS: [&str; 2] = ["rust", "general"];

fn owners() -> Owners {
    let by_path: BTreeMap<String, String> = [
        ("src/lib.rs", "rust"),
        ("web/app.ts", "general"),
        ("flake.nix", "nix"),
    ]
    .into_iter()
    .map(|(f, p)| (f.to_owned(), p.to_owned()))
    .collect();
    Owners::new("/work/repo/", "/work/repo", by_path)
}

/// The owners of a run started in `/work/repo/web`.
fn below() -> Owners {
    let o = owners();
    Owners::new("/work/repo", "/work/repo/web/", o.by_path)
}

#[test]
fn a_file_is_the_members_whose_part_holds_it_however_it_is_spelled() {
    let o = owners();
    for file in [
        "web/app.ts",
        "./web/app.ts",
        "/work/repo/web/app.ts",
        "web/../web/app.ts",
        "web/./app.ts",
        "web//app.ts",
        "./src/../web/app.ts",
    ] {
        assert_eq!(o.of(file, &MEMBERS), Some(1), "{file}");
    }
    assert_eq!(o.of("./src/lib.rs", &MEMBERS), Some(0));
}

#[test]
fn a_file_in_no_members_part_is_the_first_members() {
    let o = owners();
    for file in [
        "docs/x.md",
        "",
        "flake.nix",
        "/elsewhere/web/app.ts",
        "/work/repository/web/app.ts",
        "../web/app.ts",
        "web/../../web/app.ts",
    ] {
        assert_eq!(o.of(file, &MEMBERS), Some(0), "{file}");
    }
    assert_eq!(
        o.of("web/app.ts", &["general"]),
        Some(0),
        "a lone member owns its own"
    );
    assert_eq!(o.of("web/app.ts", &[]), None);
}

#[test]
fn below_the_top_a_relative_path_is_read_from_the_start_then_from_the_top() {
    let o = below();
    for file in [
        "app.ts",
        "./app.ts",
        "web/app.ts",
        "../web/app.ts",
        "/work/repo/web/app.ts",
    ] {
        assert_eq!(o.of(file, &MEMBERS), Some(1), "{file}");
    }
    for file in ["../src/lib.rs", "src/lib.rs", "/work/repo/src/lib.rs"] {
        assert_eq!(o.of(file, &["general", "rust"]), Some(1), "{file}");
    }
    assert_eq!(
        o.of("../../web/app.ts", &MEMBERS),
        Some(0),
        "a path that leaves the repository from the start is no part's"
    );
}

#[test]
fn a_start_outside_the_top_reads_relative_paths_from_the_top() {
    let o = Owners::new("/work/repo", "/elsewhere/web", owners().by_path);
    assert_eq!(o.of("app.ts", &MEMBERS), Some(0));
    assert_eq!(o.of("web/app.ts", &MEMBERS), Some(1));
}

#[test]
fn a_relative_path_both_readings_name_is_the_start_directorys() {
    let by_path: BTreeMap<String, String> = [("web/x.rs", "general"), ("x.rs", "rust")]
        .into_iter()
        .map(|(f, p)| (f.to_owned(), p.to_owned()))
        .collect();
    let o = Owners::new("/work/repo", "/work/repo/web", by_path);
    assert_eq!(o.of("x.rs", &["rust", "general"]), Some(1));
}
