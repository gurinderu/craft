//! Elided bodies. A skill writes `fn parse(..) -> Config { /* ... */ }` for "a body not shown"; read literally it
//! returns `()` and fails to type-check. A body that holds only comments is such an elision, and becomes `todo!()`,
//! on the same line. An impl body elided the same way cannot be stood in for, and its line is reported, so the items
//! it misses count as the extraction's.

use tree_sitter::Node;

use super::roles::parse;

/// The single-line comments `node` holds, when they are all it holds.
fn elision(node: Node<'_>) -> Option<Vec<(usize, usize, usize)>> {
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.named_children(&mut cursor).collect();
    let all_comments = children.iter().all(|c| c.kind().ends_with("comment"));
    let one_line = children
        .iter()
        .all(|c| c.start_position().row == c.end_position().row);
    (all_comments && one_line && !children.is_empty()).then(|| {
        children
            .iter()
            .map(|c| {
                (
                    c.start_position().row,
                    c.start_position().column,
                    c.end_position().column,
                )
            })
            .collect()
    })
}

/// Every node under `root`, parents first.
fn walk<'t>(root: Node<'t>, each: &mut dyn FnMut(Node<'t>)) {
    let mut c = root.walk();
    loop {
        each(c.node());
        if c.goto_first_child() {
            continue;
        }
        while !c.goto_next_sibling() {
            if !c.goto_parent() {
                return;
            }
        }
    }
}

/// The lines with each elided function body made `todo!()`, and the line of each impl whose body was elided.
pub fn elide(lines: &[String]) -> (Vec<String>, Vec<usize>) {
    let src = lines.join("\n");
    let Some(tree) = parse(&src) else {
        return (lines.to_vec(), Vec::new());
    };
    let (mut edits, mut elided_impls) = (Vec::new(), Vec::new());
    walk(tree.root_node(), &mut |n| match (n.kind(), elision(n)) {
        ("block", Some(comments)) => edits.extend(comments.into_iter().enumerate()),
        ("declaration_list", Some(_)) => elided_impls.extend(
            n.parent()
                .filter(|p| p.kind() == "impl_item")
                .map(|p| p.start_position().row),
        ),
        _ => {}
    });
    let mut out = lines.to_vec();
    // Right to left, so an edit leaves the columns of the ones still to come on its line.
    edits.sort_by_key(|(_, (row, col, _))| std::cmp::Reverse((*row, *col)));
    for (nth, (row, from, to)) in edits {
        if let Some(line) = out.get_mut(row)
            && line.is_char_boundary(from)
            && line.is_char_boundary(to)
        {
            line.replace_range(from..to, if nth == 0 { "todo!()" } else { "" });
        }
    }
    (out, elided_impls)
}
