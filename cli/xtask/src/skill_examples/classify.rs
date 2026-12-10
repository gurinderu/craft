//! A failure's class, read from the error codes the compiler gave the block.
//!
//! - *fragment*: only names it cannot resolve — the block leans on items the skill shows elsewhere or leaves out;
//! - *extraction artifact*: errors the extraction made — in the wrapper, `?` on what the wrapper's `anyhow::Result`
//!   cannot take, alternatives shown side by side under one name, an elided impl body, a `mod x;` with no file;
//! - *type-annotation only*: only "type annotations needed", which a fragment's missing context leaves open;
//! - *SUSPECT*: anything else — the example as written does not compile.

use std::collections::BTreeSet;

use super::diags::Diag;
use super::missing::missing_from_a_root;
use super::shape::Shaped;

/// One error's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// rustc's closing summary: not an error of its own.
    Ignored,
    /// Ranked under a name error: one a missing name leaves open does not make the block more than a fragment.
    Annotation,
    Name,
    Artifact,
    Suspect,
}

/// A failed block's class: the worst kind among its errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Annotation,
    Fragment,
    Artifact,
    Suspect,
}

impl Class {
    pub fn label(self) -> &'static str {
        match self {
            Self::Fragment => "fragment",
            Self::Annotation => "type-annotation only",
            Self::Artifact => "extraction artifact",
            Self::Suspect => "SUSPECT",
        }
    }
}

const NAME: &[&str] = &[
    "E0405", "E0412", "E0422", "E0425", "E0432", "E0433", "E0463", "E0531", "E0574", "E0576",
];
const ANNOTATION: &[&str] = &["E0282", "E0283", "E0284", "E0790"];
/// A name defined twice (alternatives side by side), a module file the block does not carry.
const ARTIFACT: &[&str] = &["E0428", "E0583"];
/// What `?` says of what the wrapper's own return type, `anyhow::Result`, cannot take: an `Option`, or an error
/// `anyhow::Error`'s blanket `From` refuses, which rustc 1.99 words "`?` couldn't convert the error: `String:
/// std::error::Error` is not satisfied". A closure's or an async block's `?` names its own kind on an `Option`, and
/// its conversion to its own error type is worded "couldn't convert the error to `MyErr`": both stay the example's.
const QUESTION: &[&str] = &[
    "the `?` operator can only be used on `Result`s, not `Option`s, in an async function that returns `Result`",
    "`?` couldn't convert the error: `",
];
/// Name errors rustc gives no code.
const UNCODED_NAME: &[&str] = &[
    "cannot find macro",
    "cannot find attribute",
    "cannot find derive macro",
];
/// Excerpts the extraction cannot make whole: a method shown without its impl, a signature without its body.
const UNCODED_ARTIFACT: &[&str] = &[
    "`self` parameter is only allowed in associated functions",
    "free function without a body",
];

/// An error with no code: a name, an excerpt, rustc's closing summary, or else the example's own — a parse error
/// included, even where it lands on the wrapper's lines: an unbalanced block runs on into them.
fn uncoded(d: &Diag) -> Kind {
    if d.message.starts_with("aborting due to") {
        Kind::Ignored
    } else if UNCODED_NAME.iter().any(|p| d.message.starts_with(p)) {
        Kind::Name
    } else if UNCODED_ARTIFACT.iter().any(|p| d.message.starts_with(p)) {
        Kind::Artifact
    } else {
        Kind::Suspect
    }
}

/// A method error that is a name's: its trait not imported, or its receiver typed `!` by an earlier unresolved name.
fn name_cascade(code: &str, d: &Diag) -> bool {
    code == "E0599" && (d.trait_scope || d.message.ends_with("for type `!` in the current scope"))
}

/// The kind of the error `d` in the target `shaped`, `roots` the crates the example crate links.
pub fn kind(d: &Diag, shaped: &Shaped, roots: &BTreeSet<String>) -> Kind {
    let line = d
        .line
        .and_then(|l| shaped.text.lines().nth(l))
        .unwrap_or_default();
    let k = kind_of(d, shaped);
    if k == Kind::Name && missing_from_a_root(d, line, roots) {
        Kind::Suspect
    } else {
        k
    }
}

fn kind_of(d: &Diag, shaped: &Shaped) -> Kind {
    let block_line = d.line.and_then(|l| shaped.map.get(l).copied().flatten());
    let synthetic = block_line.is_none();
    let Some(code) = d.code.as_deref() else {
        return uncoded(d);
    };
    // In the wrapper, holding statements only (a block that went in whole may hold its own nested function), and not
    // in a closure, an async block or a function of the block's own.
    let wrapped = shaped.hoisted
        && shaped.wrap.is_some_and(|w| d.line.is_some_and(|l| l > w))
        && block_line.is_some_and(|l| !shaped.in_own_body(l, d.column));
    // A lint at error level (deny by default, as `overflowing_literals`, or denied by the example) fails the build as
    // an error code does: it is judged like one, and no lint is a name, an annotation or the extraction's.
    if !super::skip::is_code(code) {
        Kind::Suspect
    } else if NAME.contains(&code) || d.message.starts_with("cannot find") || name_cascade(code, d)
    {
        Kind::Name
    } else if ANNOTATION.contains(&code) {
        Kind::Annotation
    } else if synthetic
        || ARTIFACT.contains(&code)
        || (code == "E0046" && block_line.is_some_and(|l| shaped.elided_impls.contains(&l)))
        || (code == "E0277" && wrapped && QUESTION.iter().any(|q| d.message.starts_with(q)))
    {
        Kind::Artifact
    } else {
        Kind::Suspect
    }
}

/// The class of a block whose errors are of `kinds`; `None` when none is a compile error.
pub fn class(kinds: &[Kind]) -> Option<Class> {
    match kinds.iter().max()? {
        Kind::Ignored => None,
        Kind::Name => Some(Class::Fragment),
        Kind::Annotation => Some(Class::Annotation),
        Kind::Artifact => Some(Class::Artifact),
        Kind::Suspect => Some(Class::Suspect),
    }
}
