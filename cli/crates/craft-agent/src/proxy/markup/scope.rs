//! What a start tag does: HTML rules, or foreign ones inside `<svg>` and `<math>`.

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Foreign,
    // A MathML text integration point: start tags but mglyph and malignmark are HTML.
    Text,
    // An HTML integration point: start tags are HTML.
    Point,
    // An HTML element inside an integration point.
    Html,
}

pub(super) enum Start {
    Complete,
    Raw,
    Open,
}

const VOID: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

// HTML start tags that leave foreign content.
const BREAKOUT: &str = "b big blockquote body br center code dd div dl dt em embed font h1 h2 h3 h4 \
    h5 h6 head hr i img li listing menu meta nobr ol p pre ruby s small span strong strike sub sup \
    table tt u ul var";

fn single(tag: &str, token: &str) -> bool {
    // A slash at the end of an unquoted attribute value belongs to the value.
    VOID.contains(&tag)
        || tag.starts_with(['!', '?'])
        || token.strip_suffix("/>").is_some_and(|head| {
            head == tag || head.ends_with([' ', '\t', '\r', '\n', '\x0c', '\'', '"'])
        })
}

/// The elements open since the outermost `<svg>` or `<math>`; empty means
/// HTML. Where the parser's stack is uncertain, it ends in HTML.
#[derive(Default)]
pub(super) struct Scope<'a>(Vec<(&'a str, Kind)>);

impl<'a> Scope<'a> {
    fn top(&self) -> Option<Kind> {
        self.0.last().map(|&(_, kind)| kind)
    }

    /// `<![CDATA[` opens a section only in a foreign element.
    pub(super) fn cdata(&self) -> bool {
        self.top().is_some_and(|kind| kind != Kind::Html)
    }

    /// A foreign element is never raw text, and complete when self-closed.
    pub(super) fn start(&mut self, tag: &'a str, token: &str, suffix: bool) -> Start {
        const RAW: &[&str] = &[
            "script", "style", "textarea", "title", "iframe", "xmp", "noembed", "noframes",
        ];
        let foreign = self.foreign(tag);
        if (suffix || foreign) && single(tag, token) {
            return Start::Complete;
        }
        if !foreign && RAW.contains(&tag) {
            return Start::Raw;
        }
        self.open(tag, token, foreign);
        Start::Open
    }

    // An HTML start tag first leaves foreign content.
    fn foreign(&mut self, tag: &str) -> bool {
        let root = matches!(tag, "svg" | "math");
        match self.top() {
            Some(Kind::Foreign) if BREAKOUT.split_ascii_whitespace().any(|html| html == tag) => {
                let keep = self.0.iter().rposition(|&(_, kind)| kind != Kind::Foreign);
                self.0.truncate(keep.map_or(0, |at| at + 1));
                false
            }
            Some(Kind::Foreign) => true,
            Some(Kind::Text) => root || matches!(tag, "mglyph" | "malignmark"),
            Some(Kind::Point | Kind::Html) | None => root,
        }
    }

    // HTML outside foreign content is not tracked.
    fn open(&mut self, tag: &'a str, token: &str, foreign: bool) {
        // A character reference may spell either HTML encoding.
        let html = ["text/html", "application/xhtml+xml", "&"];
        let kind = match tag {
            _ if !foreign => Kind::Html,
            "mi" | "mo" | "mn" | "ms" | "mtext" => Kind::Text,
            "foreignobject" | "desc" | "title" => Kind::Point,
            "annotation-xml" if html.iter().any(|encoding| token.contains(encoding)) => Kind::Point,
            _ => Kind::Foreign,
        };
        if foreign || !(self.0.is_empty() || VOID.contains(&tag)) {
            self.0.push((tag, kind));
        }
    }

    /// Pop to the closed element where the parser surely would; an HTML
    /// element closes only when current, an unmatched close ends the scope.
    pub(super) fn close(&mut self, tag: &str) {
        if self.top() == Some(Kind::Html) {
            if self.0.last().is_some_and(|&(open, _)| open == tag) {
                self.0.pop();
            }
            return;
        }
        let at = self
            .0
            .iter()
            .rposition(|&(open, kind)| kind == Kind::Html || open == tag);
        let found = at.filter(|&at| self.0.get(at).is_some_and(|&(_, kind)| kind != Kind::Html));
        self.0.truncate(found.unwrap_or_default());
    }
}
