//! What `craft runs tasks` prints: a table, unknown as `?`, or with `--json` one object per line,
//! unknown as `null`.

use std::io::{self, Write};

use serde::Serialize;

use super::Row;
use super::fit::Fit;
use crate::runs::render::{num, table};

fn ndjson<T: Serialize>(out: &mut dyn Write, items: &[T]) -> io::Result<()> {
    for item in items {
        writeln!(out, "{}", serde_json::to_string(item)?)?;
    }
    Ok(())
}

fn or_unknown<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "?".to_owned(), |v| v.to_string())
}

fn or_dash(v: Option<&String>) -> String {
    v.cloned().unwrap_or_else(|| "-".to_owned())
}

/// Each task, one row.
pub(super) fn rows(out: &mut dyn Write, rows: &[Row], json: bool) -> io::Result<()> {
    if json {
        return ndjson(out, rows);
    }
    let mut cells = vec![
        [
            "RUN",
            "TASK",
            "LENS",
            "ROUND",
            "BACKEND",
            "MODEL",
            "FILES",
            "LINES",
            "TOKENS",
            "OUTCOME",
            "RAISED",
            "CONFIRMED",
        ]
        .map(String::from)
        .to_vec(),
    ];
    for r in rows {
        let run = std::path::Path::new(&r.run)
            .file_name()
            .map_or_else(|| r.run.clone(), |n| n.to_string_lossy().into_owned());
        cells.push(vec![
            run,
            r.id.clone(),
            or_dash(r.lens.as_ref().or(r.kind.as_ref())),
            or_unknown(r.round),
            or_dash(r.backend.as_ref()),
            or_dash(r.model.as_ref()),
            or_unknown(r.files),
            or_unknown(r.lines),
            or_unknown(r.tokens.map(|t| t.total)),
            or_dash(r.outcome.as_ref()),
            or_unknown(r.raised),
            or_unknown(r.confirmed),
        ]);
    }
    table(out, &cells)
}

/// Each lens on each host and model, its sums.
pub(super) fn fits(out: &mut dyn Write, fits: &[Fit], json: bool) -> io::Result<()> {
    if json {
        return ndjson(out, fits);
    }
    let mut cells = vec![
        [
            "LENS",
            "BACKEND",
            "MODEL",
            "TASKS",
            "N",
            "MEDIAN TOKENS",
            "MEDIAN LINES",
            "TOKENS/1K LINES",
            "RAISED",
            "CONFIRMED",
        ]
        .map(String::from)
        .to_vec(),
    ];
    for f in fits {
        cells.push(vec![
            f.lens.clone(),
            f.backend.clone(),
            f.model.clone(),
            f.tasks.to_string(),
            f.n.to_string(),
            or_unknown(f.median_tokens),
            or_unknown(f.median_lines),
            f.tokens_per_1k_lines
                .map_or_else(|| "?".to_owned(), |r| num(r.round())),
            f.raised.to_string(),
            or_unknown(f.confirmed),
        ]);
    }
    table(out, &cells)
}
