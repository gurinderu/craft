//! A block's lines shaped into a test target that compiles as the block means: its items at the top level, its
//! statements in an async function returning `anyhow::Result`, so `?` and `.await` type-check in a fragment. Every
//! line of the target keeps the block line it came from, so a diagnostic is told at its Markdown line.

use super::elide::elide;
use super::roles::{Body, Role, nested, parse, roles};

/// The wrapper the statements go in; its lines map to no block line.
pub const WRAP_OPEN: &str = "async fn craft_skill_example() -> ::anyhow::Result<()> {";
const WRAP_CLOSE: [&str; 3] = [";", "Ok(())", "}"];

/// A test target's text, and for each of its lines the block line (0-based) it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shaped {
    pub text: String,
    pub map: Vec<Option<usize>>,
    /// The block lines (0-based) of each impl whose body is elided as `{ /* ... */ }`: its missing items are the
    /// extraction's.
    pub elided_impls: Vec<usize>,
    /// The target line (0-based) the wrapper opens on, when the statements were wrapped.
    pub wrap: Option<usize>,
    /// The wrapper holds statements only, the items hoisted above it; not so when the block could not be read into
    /// items and statements and went in whole.
    pub hoisted: bool,
    /// The closures, async blocks and nested functions of the block, those among a macro's arguments included, in
    /// block lines and columns.
    pub nested: Vec<Body>,
}

impl Shaped {
    /// Whether block line `line`, at `column` when known, is inside one of the block's own closures, async blocks or
    /// nested functions: `f(|| ..)?` puts the `?` after the closure, the wrapper's still.
    pub fn in_own_body(&self, line: usize, column: Option<usize>) -> bool {
        self.nested.iter().any(|&(start, end)| match column {
            Some(c) => start <= (line, c) && (line, c) < end,
            None => start.0 <= line && line <= end.0,
        })
    }
}

fn push(text: &mut String, map: &mut Vec<Option<usize>>, line: &str, from: Option<usize>) {
    text.push_str(line);
    text.push('\n');
    map.push(from);
}

/// The block's lines as a test target.
pub fn shape(at: &str, lines: &[String]) -> Shaped {
    let (lines, elided_impls) = elide(lines);
    let src = lines.join("\n");
    let tree = parse(&src);
    let roles = tree.as_ref().and_then(|t| roles(t, &src, lines.len()));
    let nested = tree.as_ref().map(|t| nested(t, &src)).unwrap_or_default();
    let (mut text, mut map) = (String::new(), Vec::new());
    push(&mut text, &mut map, &format!("// {at}"), None);
    let pass = |text: &mut String, map: &mut Vec<Option<usize>>, keep: &dyn Fn(usize) -> bool| {
        for (i, line) in lines.iter().enumerate() {
            push(text, map, if keep(i) { line } else { "" }, Some(i));
        }
    };
    let roles_read = roles.is_some();
    let wrap = match roles {
        Some(roles) if !roles.contains(&Some(Role::Stmt)) => {
            pass(&mut text, &mut map, &|_| true);
            None
        }
        Some(roles) => {
            let is = |i: usize, r: Role| roles.get(i).copied().flatten() == Some(r);
            pass(&mut text, &mut map, &|i| is(i, Role::Item));
            let at = map.len();
            push(&mut text, &mut map, WRAP_OPEN, None);
            pass(&mut text, &mut map, &|i| is(i, Role::Stmt));
            Some(at)
        }
        None => {
            let at = map.len();
            push(&mut text, &mut map, WRAP_OPEN, None);
            pass(&mut text, &mut map, &|_| true);
            Some(at)
        }
    };
    let hoisted = wrap.is_some() && roles_read;
    if wrap.is_some() {
        for line in WRAP_CLOSE {
            push(&mut text, &mut map, line, None);
        }
    }
    Shaped {
        text,
        map,
        elided_impls,
        wrap,
        hoisted,
        nested,
    }
}
