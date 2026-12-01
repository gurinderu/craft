//! The module specifiers a JavaScript or TypeScript module loads at run time, read from its syntax tree: static
//! imports and re-exports (not type-only ones, which compile away), dynamic `import()`s of a literal, and the `import()`s
//! a comment names (`JSDoc` types, which a type checker resolves, so the module must be there).

use regex::Regex;
use tree_sitter::Parser;

mod read;

use read::Read;

/// The grammar `file` is read with: TypeScript for `.ts`, `.mts` and `.cts` (declaration files included),
/// JavaScript otherwise.
fn language(file: &str) -> tree_sitter::Language {
    if [".ts", ".mts", ".cts"]
        .iter()
        .any(|ext| file.ends_with(ext))
    {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
    } else {
        tree_sitter_javascript::LANGUAGE.into()
    }
}

/// One specifier a module names, and whether it is loaded as a value: a declaration file cannot stand for one that is.
pub struct Import {
    pub spec: String,
    pub value: bool,
}

/// The specifiers `text` (the module `file`) loads: the static ones in order, then the dynamic ones in order.
pub fn value_imports_of(file: &str, text: &str) -> Result<Vec<String>, String> {
    Ok(imports_of(file, text)?
        .into_iter()
        .map(|i| i.spec)
        .collect())
}

/// The imports `text` (the module `file`) names, as `value_imports_of` orders them; every one in a declaration file,
/// in a comment or in a type position is type-only. Refused when its syntax tree has an error, as an import in the
/// part not read would go unseen, and when a specifier is written with an escape, as its source spelling is not the
/// name the runtime resolves, and when an `import()` names its module by anything but a literal.
pub fn imports_of(file: &str, text: &str) -> Result<Vec<Import>, String> {
    let mut parser = Parser::new();
    parser
        .set_language(&language(file))
        .map_err(|e| format!("{file}: {e}"))?;
    let tree = parser
        .parse(text, None)
        .ok_or_else(|| format!("{file}: the parser returned no tree"))?;
    let root = tree.root_node();
    if root.has_error() {
        return Err(format!(
            "{file}: its syntax tree has an error, so an import in it could go unread"
        ));
    }
    let comment = Regex::new(r#"(?-u:\b)import\((?-u:\s)*['"]([^'"]+)['"](?-u:\s)*\)"#)
        .map_err(|e| e.to_string())?;
    let mut read = Read::new(text, comment, file.ends_with(".d.ts"));
    read.visit(root);
    if let Some(spec) = read.escaped {
        return Err(format!(
            "{file}: the module specifier {spec} is written with an escape; write it plainly"
        ));
    }
    if let Some(written) = read.unreadable {
        return Err(format!(
            "{file}: import({written}) names no module the scan can read; write it as a plain string"
        ));
    }
    read.dynamics.sort_by_key(|(at, _)| *at);
    Ok(read
        .statics
        .into_iter()
        .chain(read.dynamics.into_iter().map(|(_, s)| s))
        .collect())
}

#[cfg(test)]
mod tests;
