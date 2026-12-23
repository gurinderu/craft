//! The graph's answer kept per head (realm @nick/craft, node #89): a later run of the same head,
//! range, checkout, uncommitted changes and graph takes the answer an earlier one kept, partial
//! too, and says so in the report alone; any of them differing, or the kept file unreadable, asks
//! the graph again.

use std::path::{Path, PathBuf};

use super::metrics::{COLS, stand_in};
use super::{fixture, git};
use crate::cancel::Cancel;
use crate::consumers::make::build_until;
use crate::consumers::{Consumers, lens_block, of_checkout, section};
use crate::project::CodeGraph;

/// A run's scratch: the fixture's repository, the stand-in graph answering the numbers it finds in
/// `rows`, and the directory the answers are kept in.
pub(super) struct Scratch {
    pub(super) t: tempfile::TempDir,
    pub(super) repo: PathBuf,
    rows: PathBuf,
    pub(super) graph: CodeGraph,
}

impl Scratch {
    pub(super) fn new(moves: bool) -> Self {
        Self::naming(moves, "HEAD")
    }

    /// [`Scratch::new`], its index naming the commit `rev` names in the repository as the one its
    /// root's HEAD is at.
    pub(super) fn naming(moves: bool, rev: &str) -> Self {
        let t = tempfile::tempdir().unwrap();
        let repo = fixture(t.path(), "");
        let head = format!(
            r#","git":{{"head_sha":"'"$(git -C '{}' rev-parse {rev})"'"}}"#,
            repo.display()
        );
        let rows = t.path().join("rows.json");
        // Fails when a `rows.json.fail` stands beside the rows, then runs a `rows.json.hook`
        // when one does.
        let cat = format!(
            "cat '{0}'; s=0; [ ! -e '{0}.fail' ] || s=1; [ ! -e '{0}.hook' ] || sh '{0}.hook'; exit $s",
            rows.display()
        );
        let graph = stand_in(t.path(), (&head, &cat, moves));
        Self {
            t,
            repo,
            rows,
            graph,
        }
    }

    /// The graph answers `k8s_rule_to_api` over lines 1-3 with `cognitive`, `more` rows beside it.
    pub(super) fn answers(&self, cognitive: u32, more: &str) {
        let row = format!(
            r#"["k8s_rule_to_api","1","3","{cognitive}","1","0","0","1","0","false","false","1"]"#
        );
        let json = format!(r#"{{{COLS},"rows":[{row}{more}]}}"#);
        std::fs::write(&self.rows, json).unwrap();
    }

    fn asked(&self) -> PathBuf {
        self.t.path().join("asked")
    }

    pub(super) fn kept(&self) -> PathBuf {
        self.t.path().join("kept")
    }

    /// The list of the change against `base`, its graph answer kept under [`Scratch::kept`];
    /// whether the graph was asked its numbers.
    pub(super) fn run(&self, base: &str) -> (Consumers, bool) {
        drop(std::fs::remove_file(self.asked()));
        self.run_as_is(base)
    }

    /// [`Scratch::run`], the marker of an earlier question left as it is.
    fn run_as_is(&self, base: &str) -> (Consumers, bool) {
        self.run_with(base, true)
    }

    /// [`Scratch::run`], the numbers asked when `metrics`.
    fn run_with(&self, base: &str, metrics: bool) -> (Consumers, bool) {
        let diff = crate::git::read_diff(&self.repo, Some(base), None).unwrap();
        let locks = self.t.path().join("locks");
        let graph = (Ok(self.graph.clone()), locks.as_path(), metrics);
        let kept = self.kept();
        let c = build_until(
            &self.repo,
            &diff,
            graph,
            (Some(kept.as_path()), &Cancel::default()),
        );
        (c, self.asked().exists())
    }
}

pub(super) fn cognitive(c: &Consumers) -> Vec<i64> {
    c.metrics
        .iter()
        .map(|m| m.metrics["cognitive"].as_i64().unwrap())
        .collect()
}

/// `c` without the report's word that its answer was reused.
fn unsaid(c: &Consumers) -> Consumers {
    Consumers {
        graph_reused: String::new(),
        ..c.clone()
    }
}

/// The answers kept under `dir`, none when it does not stand.
pub(super) fn kept_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect()
}

#[test]
fn a_repeat_of_one_head_takes_the_kept_answer_though_the_graph_would_answer_otherwise() {
    let s = Scratch::new(false);
    s.answers(2, "");
    let (first, asked) = s.run("base");
    assert!(asked && first.graph_reused.is_empty(), "{first:?}");
    assert_eq!(cognitive(&first), [2]);
    s.answers(9, "");
    let (second, asked) = s.run("base");
    assert!(!asked, "the graph was asked again");
    assert_eq!(unsaid(&second), first, "the same head, another answer");
    assert!(
        second
            .graph_reused
            .starts_with("not asked again: this head's answer was kept"),
        "{}",
        second.graph_reused
    );
    let (report, block) = (section(&second), lens_block(&second).unwrap());
    assert!(
        report.contains("- codebase-memory not asked again"),
        "{report}"
    );
    assert!(!block.contains("not asked again"), "{block}");
    assert!(!report.contains("partial"), "{report}");
}

#[test]
fn another_head_range_tool_or_uncommitted_change_asks_the_graph_again() {
    let s = Scratch::new(false);
    s.answers(1, "");
    assert_eq!(cognitive(&s.run("base").0), [1]);
    // Uncommitted work in a changed file.
    let lib = s.repo.join("src/lib.rs");
    let committed = std::fs::read_to_string(&lib).unwrap();
    std::fs::write(&lib, committed.replace("x + 1", "x + 3")).unwrap();
    s.answers(2, "");
    let (c, asked) = s.run("base");
    assert!(asked, "uncommitted work: {c:?}");
    assert_eq!(cognitive(&c), [2]);
    std::fs::write(&lib, &committed).unwrap();
    // Another head.
    git(&s.repo, &["branch", "mid"]);
    std::fs::write(&lib, committed.replace("x + 1", "x + 2")).unwrap();
    git(&s.repo, &["commit", "-qam", "feat: again"]);
    s.answers(3, "");
    let (c, asked) = s.run("base");
    assert!(asked, "another head: {c:?}");
    assert_eq!(cognitive(&c), [3]);
    // Another range of that head.
    s.answers(4, "");
    let (c, asked) = s.run("mid");
    assert!(asked, "another range: {c:?}");
    assert_eq!(cognitive(&c), [4]);
    // Another build of the graph's program: its file rewritten.
    let tool = PathBuf::from(&s.graph.tool);
    let script = std::fs::read_to_string(&tool).unwrap();
    crate::gate::tests::exe::write_executable(&tool, &format!("{script}# rebuilt\n")).unwrap();
    s.answers(5, "");
    let (c, asked) = s.run("mid");
    assert!(asked, "another graph: {c:?}");
    assert_eq!(cognitive(&c), [5]);
    // Each key its own file: none overwrote another's.
    assert_eq!(kept_files(&s.kept()).len(), 5);
}

#[test]
fn a_partial_answer_is_taken_as_partial_and_said_to_be() {
    let s = Scratch::new(false);
    s.answers(2, r#",["short"]"#);
    let (first, _) = s.run("base");
    assert_eq!(
        first.metrics_unread,
        ["src/lib.rs (1 of its rows did not read as a function)"]
    );
    s.answers(2, "");
    let (second, asked) = s.run("base");
    assert!(!asked, "the graph was asked again");
    assert_eq!(second.metrics_unread, first.metrics_unread);
    assert!(second.graph_reused.contains("partial"), "{second:?}");
    let both = [first.graph_answered(), second.graph_answered()];
    assert_eq!(both, [true; 2], "no run of this head gets more");
    assert!(section(&second).contains("partial as that run left it"));
}

#[test]
fn a_question_the_graph_failed_is_not_kept_and_asked_again() {
    let s = Scratch::new(false);
    let fail = s.t.path().join("rows.json.fail");
    std::fs::write(&fail, "").unwrap();
    std::fs::write(&s.rows, r#"{"error":"no such property"}"#).unwrap();
    let (first, _) = s.run("base");
    assert!(
        first.metrics_failed.contains("no such property"),
        "{first:?}"
    );
    assert!(kept_files(&s.kept()).is_empty(), "a failed answer was kept");
    assert!(!first.graph_answered(), "{first:?}");
    std::fs::remove_file(&fail).unwrap();
    s.answers(2, "");
    let (second, asked) = s.run("base");
    assert!(asked && second.graph_reused.is_empty(), "{second:?}");
    assert_eq!(cognitive(&second), [2]);
    assert!(second.graph_answered(), "{second:?}");
}

#[test]
fn a_later_question_of_the_callers_the_graph_failed_is_not_kept_and_asked_again() {
    // The first symbol's non-test question answers and its test one fails; then the first
    // symbol's two answer and the next symbol's fail.
    for answered in [1, 2] {
        let s = Scratch::new(false);
        let tool = PathBuf::from(&s.graph.tool);
        let script = std::fs::read_to_string(&tool).unwrap();
        let count = s.t.path().join("callers-asked");
        let failing = script.replace(
            r#"*) echo '{"rows":[]}';;"#,
            &format!(
                r#"*) echo x >> '{0}'; [ "$(wc -l < '{0}')" -le {answered} ] || exit 1; echo '{{"rows":[]}}';;"#,
                count.display()
            ),
        );
        assert_ne!(failing, script);
        crate::gate::tests::exe::write_executable(&tool, &failing).unwrap();
        s.answers(2, "");
        let (first, _) = s.run("base");
        assert!(first.graph_skipped.is_empty(), "{answered}: {first:?}");
        assert!(!first.graph_unasked.is_empty(), "{answered}: {first:?}");
        assert!(!first.graph_answered(), "{answered}: {first:?}");
        assert!(
            kept_files(&s.kept()).is_empty(),
            "{answered}: an answer a later failure cut was kept"
        );
        crate::gate::tests::exe::write_executable(&tool, &script).unwrap();
        let (second, _) = s.run("base");
        assert!(second.graph_unasked.is_empty(), "{answered}: {second:?}");
        assert_eq!(kept_files(&s.kept()).len(), 1);
    }
}

#[test]
fn a_later_file_the_graph_failed_is_not_kept_and_asked_again() {
    let s = Scratch::new(false);
    std::fs::write(
        s.repo.join("src/more.rs"),
        "pub fn more() -> u8 {\n    1\n}\n",
    )
    .unwrap();
    git(&s.repo, &["add", "."]);
    git(&s.repo, &["commit", "-qm", "feat: more"]);
    // The first file answers; every one asked after it fails.
    let fail = s.t.path().join("rows.json.fail");
    std::fs::write(
        s.t.path().join("rows.json.hook"),
        format!("touch '{}'\n", fail.display()),
    )
    .unwrap();
    s.answers(2, "");
    let (first, _) = s.run("base");
    assert!(first.metrics_failed.is_empty(), "{first:?}");
    assert_eq!(first.metrics_unread.len(), 1, "{first:?}");
    assert!(!first.graph_answered(), "{first:?}");
    assert!(
        kept_files(&s.kept()).is_empty(),
        "an answer a later failure cut was kept"
    );
    std::fs::remove_file(s.t.path().join("rows.json.hook")).unwrap();
    std::fs::remove_file(&fail).unwrap();
    let (second, asked) = s.run("base");
    assert!(asked && second.metrics_unread.is_empty(), "{second:?}");
}

#[test]
fn an_answer_without_the_numbers_is_not_taken_by_a_run_that_asks_them() {
    let s = Scratch::new(false);
    s.answers(2, "");
    let (first, asked) = s.run_with("base", false);
    assert!(!asked && first.metrics.is_empty(), "{first:?}");
    let (second, asked) = s.run_with("base", true);
    assert!(asked && second.graph_reused.is_empty(), "{second:?}");
    assert_eq!(cognitive(&second), [2]);
}

#[test]
fn an_index_that_was_never_ready_is_not_kept() {
    let s = Scratch::new(false);
    let tool = PathBuf::from(&s.graph.tool);
    let script = std::fs::read_to_string(&tool).unwrap();
    // Its index names another checkout's root.
    let root = super::repo_root(s.t.path());
    let foreign = script.replace(&root, "/elsewhere");
    crate::gate::tests::exe::write_executable(&tool, &foreign).unwrap();
    s.answers(2, "");
    let (c, _) = s.run("base");
    assert!(c.graph_skipped.contains("not of this checkout"), "{c:?}");
    assert!(!c.graph_answered(), "{c:?}");
    assert!(
        kept_files(&s.kept()).is_empty(),
        "an unready index's answer was kept"
    );
}

#[test]
fn a_run_beside_one_asking_waits_for_it_and_takes_what_it_kept() {
    let s = Scratch::new(false);
    s.answers(2, "");
    s.run("base");
    let [file] = kept_files(&s.kept()).try_into().unwrap();
    let aside = s.t.path().join("first.json");
    std::fs::rename(&file, &aside).unwrap();
    // Another run holds the key's lock while it asks, and keeps its answer before it lets go.
    let stem = file.file_stem().unwrap().to_str().unwrap().to_owned();
    let lock = s.kept().join("locks").join(format!("{stem}.lock"));
    let held = std::fs::File::options().write(true).open(&lock).unwrap();
    held.lock().unwrap();
    let other = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(500));
        std::fs::rename(&aside, &file).unwrap();
        drop(held);
    });
    s.answers(9, "");
    let (c, asked) = s.run("base");
    other.join().unwrap();
    assert!(!asked, "asked beside a run asking: {c:?}");
    assert_eq!(cognitive(&c), [2], "the first answer stands");
    assert!(c.graph_reused.starts_with("not asked again"), "{c:?}");
}

#[test]
fn a_review_of_a_checkout_keeps_the_answer_beside_its_profiles() {
    let s = Scratch::new(false);
    let tool = PathBuf::from(&s.graph.tool);
    let script = std::fs::read_to_string(&tool).unwrap();
    let answering = script.replace(
        "list_projects) true;;",
        r#"list_projects) echo '{"projects":[]}';;"#,
    );
    crate::gate::tests::exe::write_executable(&tool, &answering).unwrap();
    let home = s.t.path().join("home");
    let projects = home.join("projects");
    std::fs::create_dir_all(&projects).unwrap();
    let diff = crate::git::read_diff(&s.repo, Some("base"), None).unwrap();
    let review = || {
        drop(std::fs::remove_file(s.asked()));
        let c = of_checkout(
            &s.repo,
            (Some(projects.as_path()), &s.graph.tool, true),
            &diff,
            &Cancel::default(),
        );
        (c, s.asked().exists())
    };
    s.answers(2, "");
    let (first, asked) = review();
    assert!(asked && first.graph_reused.is_empty(), "{first:?}");
    assert_eq!(kept_files(&home.join("cbm-answers")).len(), 1);
    s.answers(9, "");
    let (second, asked) = review();
    assert!(!asked, "{second:?}");
    assert_eq!(unsaid(&second), first);
}

#[test]
fn an_answer_another_run_moved_the_index_under_is_not_kept() {
    let s = Scratch::new(true);
    s.answers(2, "");
    let (first, _) = s.run("base");
    assert!(first.metrics_failed.contains("changed while"), "{first:?}");
    // The index stays put now (the stand-in's marker stays): the graph is asked again and its
    // answer stands.
    let (second, _) = s.run_as_is("base");
    assert!(second.graph_reused.is_empty(), "{second:?}");
    assert!(second.metrics_failed.is_empty(), "{second:?}");
    assert_eq!(cognitive(&second), [2]);
}

#[test]
fn a_kept_file_that_does_not_read_or_is_another_key_s_is_asked_again_and_replaced() {
    let s = Scratch::new(false);
    s.answers(1, "");
    s.run("base");
    let [file] = kept_files(&s.kept()).try_into().unwrap();
    std::fs::write(&file, "{ not json").unwrap();
    s.answers(2, "");
    let (c, asked) = s.run("base");
    assert!(asked && c.graph_reused.is_empty(), "{c:?}");
    assert_eq!(cognitive(&c), [2]);
    // Rewritten by that run: the next takes it.
    s.answers(3, "");
    let (c, asked) = s.run("base");
    assert!(!asked, "{c:?}");
    assert_eq!(cognitive(&c), [2]);
    // A file at this key's name that holds another key's answer.
    let text = std::fs::read_to_string(&file).unwrap();
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["key"]["head"] = "0000".into();
    std::fs::write(&file, v.to_string()).unwrap();
    let (c, asked) = s.run("base");
    assert!(asked, "{c:?}");
    assert_eq!(cognitive(&c), [3]);
}
