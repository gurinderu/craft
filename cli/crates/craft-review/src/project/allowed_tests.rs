//! The `[allowed]` section as a profile holds it and as a write keeps, replaces or removes it.

use super::allowed::{Allowing, of};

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
    save(Allowing::Set(vec![
        "rust:tests".into(),
        "general:correctness".into(),
    ]));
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
    save(Allowing::Set(vec!["rust:errors".into()]));
    assert_eq!(of(&path).unwrap(), Some(vec!["rust:errors".to_owned()]));
    save(Allowing::Remove);
    assert_eq!(of(&path).unwrap(), None);
}

#[test]
fn the_list_is_never_inside_the_lenses_section_an_older_binary_reads() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("review.toml");
    let mut p = profile(Allowing::Set(vec!["rust:tests".into()]));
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
