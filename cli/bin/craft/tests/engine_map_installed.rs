//! A mapped lookup through the CLI with the plugin root a host would supply.

use std::{fs, process::Command};

#[test]
fn installed_workflow_reports_its_exact_source_position_and_line() -> anyhow::Result<()> {
    let root = tempfile::tempdir()?;
    let workflows = root.path().join("workflows");
    let shared = root.path().join("integrations/shared");
    fs::create_dir(&workflows)?;
    fs::create_dir_all(&shared)?;
    fs::write(workflows.join("review.js"), "// bundled\n    run();\n")?;
    // One segment: generated 2:5 maps to source 3:9 (both one-based).
    fs::write(
        workflows.join("review.js.map"),
        r#"{"version":3,"sources":["../integrations/shared/run.mjs"],"names":[],"mappings":";IAEQ"}"#,
    )?;
    fs::write(
        shared.join("run.mjs"),
        "// source\nfunction run() {\n        performStep();\n}\n",
    )?;

    // A checkout-only resolver would still succeed, but print this unmapped engine instead.
    let checkout = root.path().join("integrations/claude-code/workflows");
    fs::create_dir_all(&checkout)?;
    fs::write(checkout.join("review.js"), "// checkout\n    other();\n")?;

    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .env("CRAFT_ROOT", root.path())
        .args(["engine-map", "review", "workflow.js:2:5"])
        .output()?;
    anyhow::ensure!(
        out.status.success(),
        "engine-map failed ({}): {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout)?;
    let expected = "integrations/shared/run.mjs:3:9\n  performStep();\n";
    anyhow::ensure!(
        stdout == expected,
        "engine-map stdout: expected {expected:?}, got {stdout:?}"
    );
    Ok(())
}
