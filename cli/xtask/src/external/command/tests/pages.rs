use craft_store::js::Js;
use serde_json::{Value, json};

use super::{args, at, base, comment_json, fs, pr_view, store, with_gh};

#[test]
fn each_requested_pr_reports_the_findings_from_its_comment_pages() {
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("report.json");
    let mut argv = base(&store(dir.path()));
    argv.extend(args(&["--pr", "8", "--json", output.to_str().unwrap()]));
    let gh = |args: &[String]| {
        let finding =
            |id, line| comment_json(id, "must-fix: missing guard", &at(&json!({"line": line})));
        let request: Vec<_> = args.iter().map(String::as_str).collect();
        let response = match request.as_slice() {
            [
                "api",
                "repos/example/repo/pulls/7/comments",
                "--paginate",
                "--slurp",
            ] => json!([[finding(71, 41)], [finding(72, 42)]]),
            [
                "api",
                "repos/example/repo/pulls/8/comments",
                "--paginate",
                "--slurp",
            ] => json!([[finding(81, 51)]]),
            [
                "pr",
                "view",
                n @ ("7" | "8"),
                "--repo",
                "example/repo",
                "--json",
                _,
            ] => {
                let mut view = pr_view();
                view["headRefName"] = json!(format!("feat/{n}"));
                view
            }
            other => panic!("unexpected gh call: {other:?}"),
        };
        Ok(Js::from(&response))
    };
    let r = with_gh(&argv, dir.path(), &gh);
    assert_eq!(r.code, 0, "{}", r.err);
    let report: Value = serde_json::from_slice(&fs::read(output).unwrap()).unwrap();
    for (pr, ids) in [("7", &["r71", "r72"][..]), ("8", &["r81"])] {
        let result = &report["prs"][pr];
        assert_eq!(result["head"], format!("feat/{pr}"));
        let found: Vec<_> = result["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap())
            .collect();
        assert_eq!(found, ids, "PR {pr}");
    }
}
