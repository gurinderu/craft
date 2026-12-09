//! The `[allowed]` section as a profile holds it and as a write keeps, replaces or removes it.

use super::allowed::{AllowedFrom, Allowing, from, of};

fn read(text: &str) -> Result<Option<Vec<String>>, String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join("review.toml");
    std::fs::write(&path, text).map_err(|e| e.to_string())?;
    of(&path).map_err(|e| e.to_string())
}

#[test]
fn the_list_is_read_as_written_and_absent_without_its_section() {
    let got = read("version = 1\n[allowed]\nlenses = [\"rust:tests\", \"general:correctness\"]\n");
    assert_eq!(
        got.unwrap(),
        Some(vec![
            "rust:tests".to_owned(),
            "general:correctness".to_owned()
        ])
    );
    assert_eq!(read("version = 1\n").unwrap(), None);
    assert_eq!(
        read("version = 1\n[allowed]\nlenses = []\n").unwrap(),
        Some(Vec::new())
    );
}

/// What a test's list is written from.
fn stamp() -> AllowedFrom {
    AllowedFrom {
        craft: "0.64.0".into(),
        roster: vec!["rust:tests".into(), "rust:errors".into()],
        reviewers: Some(vec!["extra:auditor".into()]),
    }
}

/// The list `names`, written from [`stamp`].
fn set(names: Vec<String>) -> Allowing {
    Allowing::Set(names, stamp())
}

/// A profile of a repository, `allowing` its list.
fn profile(allowing: Allowing) -> crate::project::ProjectProfile {
    let mut p =
        crate::project::ProjectProfile::new("/r/.git".into(), Vec::new(), Vec::new()).unwrap();
    p.allowed = allowing;
    p
}

#[test]
fn a_write_keeps_the_list_unless_it_replaces_or_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let save = |a| crate::project::save(&path, &profile(a)).unwrap();
    save(set(vec!["rust:tests".into(), "general:correctness".into()]));
    let listed = Some(vec![
        "rust:tests".to_owned(),
        "general:correctness".to_owned(),
    ]);
    assert_eq!(of(&path).unwrap(), listed);
    // A write that does not name the list — this binary's, or an older one's, which does not
    // know the section and serializes no key for it — keeps it as it was.
    save(Allowing::Keep);
    assert_eq!(of(&path).unwrap(), listed);
    assert!(
        crate::project::load(&path).unwrap().is_some(),
        "the profile still loads"
    );
    save(set(vec!["rust:errors".into()]));
    assert_eq!(of(&path).unwrap(), Some(vec!["rust:errors".to_owned()]));
    save(Allowing::Remove);
    assert_eq!(of(&path).unwrap(), None);
}

#[test]
fn the_list_is_never_inside_the_lenses_section_an_older_binary_reads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let mut p = profile(set(vec!["rust:tests".into()]));
    p.lenses
        .insert("rust:money".into(), crate::composition::State::Off);
    crate::project::save(&path, &p).unwrap();
    let lenses = crate::project::lenses::of(&path).unwrap();
    assert_eq!(
        lenses,
        [("rust:money".to_owned(), crate::composition::State::Off)]
    );
}

#[test]
fn a_section_of_another_shape_is_refused_with_its_name() {
    for text in [
        "version = 1\n[allowed]\nlenses = \"rust:tests\"\n",
        "version = 1\n[allowed]\nlens = [\"rust:tests\"]\n",
    ] {
        let e = read(text).unwrap_err();
        assert!(e.contains("[allowed]"), "{e}");
    }
}

#[test]
fn what_a_list_was_written_from_is_kept_beside_it_and_goes_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let save = |a| crate::project::save(&path, &profile(a)).unwrap();
    assert_eq!(from(&path).unwrap(), None, "no profile");
    save(set(vec!["rust:tests".into()]));
    assert_eq!(from(&path).unwrap(), Some(stamp()));
    save(Allowing::Keep);
    assert_eq!(from(&path).unwrap(), Some(stamp()), "kept with the list");
    // A section of its own: `[allowed]` refuses a field it does not know, which would leave a
    // binary that knows only the list allowing nothing.
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.contains("[allowed_from]"), "{text}");
    assert_eq!(read(&text).unwrap(), Some(vec!["rust:tests".to_owned()]));
    save(Allowing::Remove);
    assert_eq!(from(&path).unwrap(), None, "removed with the list");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(
        !text.contains("[allowed_from]") && !text.contains("[allowed]"),
        "the record goes with its list: {text}"
    );
}

/// A record beside a list of another shape is not read past it: the list's error is said.
#[test]
fn a_record_beside_a_list_that_does_not_read_is_refused_with_the_lists_name() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    std::fs::write(
        &path,
        "version = 1\n[allowed]\nlenses = \"rust:tests\"\n[allowed_from]\ncraft = \"0.64.0\"\nroster = [\"rust:tests\"]\nlist = [\"rust:tests\"]\n",
    )
    .unwrap();
    let e = from(&path).unwrap_err().to_string();
    assert!(
        e.contains("[allowed]") && !e.contains("[allowed_from]"),
        "{e}"
    );
}

/// Written with an empty set of reviewers, the record reads back with that empty set: no
/// reviewer then, not a record from before reviewers were kept.
#[test]
fn a_record_written_with_no_reviewers_reads_back_with_an_empty_set() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let mut empty = stamp();
    empty.reviewers = Some(Vec::new());
    crate::project::save(
        &path,
        &profile(Allowing::Set(vec!["rust:tests".into()], empty)),
    )
    .unwrap();
    assert_eq!(from(&path).unwrap().unwrap().reviewers, Some(Vec::new()));
}

#[test]
fn a_list_written_without_what_it_was_written_from_reads_as_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    std::fs::write(&path, "version = 1\n[allowed]\nlenses = [\"rust:tests\"]\n").unwrap();
    assert_eq!(from(&path).unwrap(), None);
    std::fs::write(&path, "version = 1\n[allowed_from]\ncraft = 1\n").unwrap();
    let e = from(&path).unwrap_err().to_string();
    assert!(e.contains("[allowed_from]"), "{e}");
}

/// The profile at `path` with its `[allowed]` section as `edit` leaves it, every other section
/// kept as it was: what a craft that does not know `[allowed_from]` writes.
fn rewrite_list(path: &std::path::Path, edit: impl FnOnce(&mut toml::Table)) {
    let mut table: toml::Table = toml::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    edit(&mut table);
    std::fs::write(path, toml::to_string(&table).unwrap()).unwrap();
}

fn list_of(names: &[&str]) -> toml::Value {
    let mut section = toml::Table::new();
    section.insert(
        "lenses".into(),
        toml::Value::Array(names.iter().map(|n| toml::Value::from(*n)).collect()),
    );
    toml::Value::Table(section)
}

#[test]
fn a_stamp_beside_a_list_rewritten_after_it_is_no_stamp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    crate::project::save(&path, &profile(set(vec!["rust:tests".into()]))).unwrap();
    rewrite_list(&path, |t| {
        t.insert("allowed".into(), list_of(&["rust:errors", "rust:tests"]));
    });
    assert_eq!(
        of(&path).unwrap(),
        Some(vec!["rust:errors".to_owned(), "rust:tests".to_owned()])
    );
    assert_eq!(from(&path).unwrap(), None, "it describes another list");
}

#[test]
fn a_stamp_left_behind_with_no_list_is_no_stamp() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    crate::project::save(&path, &profile(set(vec!["rust:tests".into()]))).unwrap();
    rewrite_list(&path, |t| {
        t.remove("allowed");
    });
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("[allowed_from]")
    );
    assert_eq!(of(&path).unwrap(), None);
    assert_eq!(from(&path).unwrap(), None);
}

#[test]
fn a_stamp_describes_its_list_in_any_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let written = vec!["rust:tests".to_owned(), "rust:errors".to_owned()];
    crate::project::save(&path, &profile(set(written))).unwrap();
    assert_eq!(from(&path).unwrap(), Some(stamp()));
    // The same list written again by a craft that keeps the stamp as it was, in another order.
    rewrite_list(&path, |t| {
        t.insert("allowed".into(), list_of(&["rust:errors", "rust:tests"]));
    });
    assert_eq!(from(&path).unwrap(), Some(stamp()));
}

#[test]
fn a_stamp_written_before_the_reviewers_were_kept_reads_with_none() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    // As the craft before this one wrote it: no `reviewers`.
    std::fs::write(
        &path,
        "version = 1\n[allowed]\nlenses = [\"rust:tests\"]\n[allowed_from]\ncraft = \"0.64.0\"\nroster = [\"rust:tests\"]\nlist = [\"rust:tests\"]\n",
    )
    .unwrap();
    let got = from(&path).unwrap().unwrap();
    assert_eq!(got.reviewers, None);
    assert_eq!(got.roster, ["rust:tests"]);
    // Written with none, the record holds none, not an empty list: the two say different things.
    let mut none = stamp();
    none.reviewers = None;
    crate::project::save(
        &path,
        &profile(Allowing::Set(vec!["rust:tests".into()], none)),
    )
    .unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("reviewers"), "{text}");
    assert_eq!(from(&path).unwrap().unwrap().reviewers, None);
}
