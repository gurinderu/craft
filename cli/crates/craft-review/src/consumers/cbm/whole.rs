//! The two `query_graph` questions an audit asks of a whole project (realm @nick/craft, nodes #774,
//! #530): every function the graph holds numbers for, and every call into one, grouped by the
//! called function and the caller's file. The dialect is codebase-memory-mcp 0.12.1's as
//! observed: no `<>`, no comparison of one property with another, an aggregate grouping by the
//! other columns, and an answer cut to a default output budget unless `max_output_tokens` raises it.

use std::time::Instant;

use serde_json::{Value, json};

use super::{Cbm, CbmError};

/// How many rows one question keeps.
pub const WHOLE_ROWS: usize = 40_000;
/// The output budget a question asks for: at the graph's 4 bytes a token, under the 16 MiB a
/// stream is read up to.
const OUTPUT_TOKENS: usize = 4_000_000;

/// A function the graph holds: its name, its file and its first line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Defined {
    pub name: String,
    pub file: String,
    pub line: u32,
}

/// The calls into `callee` from functions of `caller_file`, `count` of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub callee: Defined,
    pub caller_file: String,
    pub count: u64,
}

/// What one question read: its rows, whether more were there, how many rows did not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rows<T> {
    pub rows: Vec<T>,
    pub cut: bool,
    pub unreadable: usize,
}

/// What makes a node a function the graph measures: a `Function` or a `Method`.
const MEASURED: &str = "f.cognitive IS NOT NULL";

fn defined_query() -> String {
    format!(
        "MATCH (f) WHERE f.file_path IS NOT NULL AND {MEASURED} RETURN f.name, f.file_path, \
         f.start_line LIMIT {}",
        WHOLE_ROWS + 1
    )
}

fn calls_query() -> String {
    format!(
        "MATCH (c)-[r:CALLS]->(f) WHERE {MEASURED} RETURN f.name, f.file_path, f.start_line, \
         c.file_path, count(r) LIMIT {}",
        WHOLE_ROWS + 1
    )
}

/// A cell as a number: the graph prints numbers as strings.
fn number(v: &Value) -> Option<u64> {
    v.as_u64().or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value) -> Option<String> {
    v.as_str().filter(|s| !s.is_empty()).map(str::to_owned)
}

fn defined(row: &Value) -> Option<Defined> {
    Some(Defined {
        name: text(row.get(0)?)?,
        file: text(row.get(1)?)?,
        line: u32::try_from(number(row.get(2)?)?).ok()?,
    })
}

fn call(row: &Value) -> Option<Call> {
    Some(Call {
        callee: defined(row)?,
        caller_file: text(row.get(3)?)?,
        count: number(row.get(4)?)?,
    })
}

impl Cbm {
    /// Every function of `project` the graph holds numbers for, up to [`WHOLE_ROWS`].
    ///
    /// # Errors
    /// Past `deadline`, or when the graph gives no answer that holds rows.
    pub fn defined(&self, project: &str, deadline: Instant) -> Result<Rows<Defined>, CbmError> {
        self.whole_rows(project, &defined_query(), deadline, defined)
    }

    /// Every call into a function of `project` the graph measures, by callee and caller file, up
    /// to [`WHOLE_ROWS`].
    ///
    /// # Errors
    /// Past `deadline`, or when the graph gives no answer that holds rows.
    pub fn calls_into(&self, project: &str, deadline: Instant) -> Result<Rows<Call>, CbmError> {
        self.whole_rows(project, &calls_query(), deadline, call)
    }

    fn whole_rows<T>(
        &self,
        project: &str,
        query: &str,
        deadline: Instant,
        read: fn(&Value) -> Option<T>,
    ) -> Result<Rows<T>, CbmError> {
        let left = super::left(deadline)?;
        let budget_bound = left <= self.timeout;
        let args = json!({"project": project, "query": query, "max_rows": WHOLE_ROWS,
            "max_output_tokens": OUTPUT_TOKENS});
        let answer = self
            .call("query_graph", args, left.min(self.timeout))
            .map_err(|e| super::of_budget(e, budget_bound))?;
        let raw = answer
            .get("rows")
            .and_then(Value::as_array)
            .ok_or_else(|| CbmError::Graph("query_graph: its answer holds no rows".into()))?;
        let rows: Vec<T> = raw.iter().filter_map(read).collect();
        let flag = |k: &str| answer.get(k).and_then(Value::as_bool) == Some(true);
        Ok(Rows {
            unreadable: raw.len() - rows.len(),
            cut: flag("has_more") || flag("truncated") || raw.len() > WHOLE_ROWS,
            rows: rows.into_iter().take(WHOLE_ROWS).collect(),
        })
    }
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;
