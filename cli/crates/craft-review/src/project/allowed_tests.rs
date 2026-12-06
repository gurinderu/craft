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
