//! What reaches the jobs' scripts from the workflow files themselves: the variables of a job and a step, and the release's
//! tag from release-please.yml.
use std::fs;

use super::{named, workflow};

/// The `env:` block of `text` whose key stands at `indent`, what Actions would write in it written for v1.2.3.
fn variables(text: &str, indent: &str) -> Vec<(String, String)> {
    let Some((_, block)) = text.split_once(&format!("\n{indent}env:\n")) else {
        return Vec::new();
    };
    block
        .lines()
        .map_while(|line| line.strip_prefix(&format!("{indent}  ")))
        .filter(|line| !line.starts_with('#'))
        .map(|line| {
            let (key, value) = line.split_once(": ").expect("KEY: value");
            let value = match value {
                "${{ inputs.ref }}" => "v1.2.3",
                "${{ github.token }}" => "token",
                plain => plain,
            };
            assert!(!value.contains("${{"), "{line}");
            (key.to_owned(), value.to_owned())
        })
        .collect()
}

/// What the file gives the step `name` of `workflow`'s one job: the job's variables and the step's own.
pub fn given(workflow: &str, name: &str) -> Vec<(String, String)> {
    let (job, _) = workflow.split_once("\n    steps:\n").expect("steps");
    [
        variables(job, "    "),
        variables(named(workflow, name), "        "),
    ]
    .concat()
}

/// The lines of the job `name`.
fn job<'a>(workflow: &'a str, name: &str) -> Vec<&'a str> {
    let (_, job) = workflow.split_once(&format!("\n  {name}:\n")).unwrap();
    job.lines().take_while(|l| l.starts_with("    ")).collect()
}

#[test]
fn a_release_calls_each_publishing_job_with_its_tag_and_only_once_it_is_cut() {
    let file = ".github/workflows/release-please.yml";
    let release = fs::read_to_string(crate::root().join(file)).unwrap();
    let cut = job(&release, "release-please").join("\n");
    for output in ["release_created", "tag_name"] {
        let from = format!("      {output}: ${{{{ steps.release.outputs.{output} }}}}\n");
        assert!(cut.contains(&from), "{output}");
    }
    assert!(cut.contains("\n        id: release\n"));
    for plugin in ["claude-code", "opencode", "codex"] {
        let uses = format!("    uses: ./.github/workflows/{plugin}-plugin.yml");
        assert_eq!(
            job(&release, &format!("{plugin}-plugin")),
            [
                "    needs: [release-please, cli-binaries]",
                "    if: ${{ needs.release-please.outputs.release_created == 'true' }}",
                "    permissions:",
                "      contents: write",
                &uses,
                "    with:",
                "      ref: ${{ needs.release-please.outputs.tag_name }}",
            ]
        );
        let called = "\n  workflow_call:\n    inputs:\n      ref:\n";
        assert!(workflow(plugin).contains(called), "{plugin}");
    }
}
