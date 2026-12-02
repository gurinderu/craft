//! Each pass of one audit files a record of its own in the real store, under the run's identity
//! and the pass (realm @nick/craft, node #757): a second pass is not answered `already filed` by
//! the first's record.

use craft_review::filing::StoreWriter;

use super::{RESUME, args, clean, next, open, scratch};
use crate::step::Said;

#[test]
fn a_second_pass_files_its_own_record_beside_the_first() {
    let (s, store) = (
        scratch(&["src/a.rs", "src/b.rs", "tool.py"]),
        tempfile::tempdir().unwrap(),
    );
    let w = StoreWriter {
        store: Some(store.path().to_path_buf()),
    };
    let step = open(&s, args(Some(2)), &w);
    clean(&s.run, &step);
    let first = next(&s.run, &w, &Said::default());
    assert!(first.get("unread").is_some(), "{first}");
    let step = next(&s.run, &w, &RESUME);
    assert_eq!(step["pass"], 2, "{step}");
    clean(&s.run, &step);
    let second = next(&s.run, &w, &Said::default());
    assert_eq!(second["filing"]["record"], "filed", "{second}");
    let kept = crate::state::load(&s.run).unwrap().args.record.unwrap().id;
    let index = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
    let ids: Vec<String> = index
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).unwrap()["filingId"].to_string())
        .collect();
    assert_eq!(
        ids,
        [format!("\"{kept}#1\""), format!("\"{kept}#2\"")],
        "{index}"
    );
    assert_ne!(first["filing"]["file"], second["filing"]["file"]);
}
