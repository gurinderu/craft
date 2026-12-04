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
    Owners::new("/work/repo/", by_path)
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
