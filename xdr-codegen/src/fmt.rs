//! Reindents `.x` files.
//!
//! [`format()`] changes only whitespace: the indentation of each line, trailing
//! spaces, and blank lines. It never moves a token to another line, so how a
//! definition is broken into lines is up to its author.
//!
//! It works from brackets and statement ends alone, without parsing, so it
//! formats any file, including one that does not compile.
//!
//! # Rules
//!
//! Indentation is two spaces per level, without tabs.
//!
//! - **Braces** indent their contents one level, except those of a
//!   `namespace`, which stay where the namespace is. A `}` lines up with the
//!   line that began the definition it closes.
//! - **Unions**: `case` and `default` line up with the `union`, and each
//!   arm's declaration is one level in.
//! - **Brackets** `()`, `[]` and `<>` left open at the end of a line: the
//!   lines up to the closing bracket line up with what follows the opening
//!   bracket, or are one level in if nothing follows it on its line.
//! - **Continuation lines** elsewhere line up with the line that began the
//!   statement, as the `= 1;` after the `}` of a `version` does.
//! - **Comments** on lines of their own are indented like a declaration at
//!   that point. The later lines of a `/* */` comment move as far as its
//!   first line does, which keeps the comment's shape. A `//` line that
//!   continues the comment after the code on the line above, starting in the
//!   same column, stays lined up with it.
//! - **`%` lines** are left exactly as they are, trailing spaces included.
//!   So is an indented line that begins with `%`, which is not a `%` line
//!   but an error.
//! - Blank lines at the start and end of the file are removed, and several
//!   in a row become one. The file ends with a newline.
//!
//! ```
//! let src = "\
//! union Result switch (Status status) {
//!     case OK:
//!         opaque hash[32];   // of the block
//!     default:
//!         void;
//!     };
//! ";
//! assert_eq!(
//!     xdr_codegen::fmt::format(src),
//!     "\
//! union Result switch (Status status) {
//! case OK:
//!   opaque hash[32];   // of the block
//! default:
//!   void;
//! };
//! "
//! );
//! ```

#![expect(
    clippy::arithmetic_side_effects,
    reason = "offsets and columns are bounded by the size of the text"
)]

/// The width of one level of indentation.
const STEP: usize = 2;

/// An open brace or bracket.
#[derive(Clone, Copy, Debug)]
struct Scope {
    kind: Kind,
    /// For a brace, the indentation of the line that began its definition.
    /// For a bracket, that of the lines up to the closing bracket.
    indent: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    /// The braces of a struct, enum, program or version.
    #[default]
    Block,
    /// The braces of a union.
    Union,
    /// The braces of a namespace.
    Namespace,
    /// `(`, `[` or `<`.
    Bracket,
}

#[derive(Debug, Default)]
struct Formatter {
    /// The formatted text so far.
    out: String,
    /// The braces and brackets open at this point.
    scopes: Vec<Scope>,
    /// The indentation of the statement being read, if one has begun and
    /// not ended.
    stmt: Option<usize>,
    /// What the next `{` of this statement encloses.
    braces: Kind,
    /// Inside a `/* */` comment begun on an earlier line: the indentation of
    /// that line, before and after formatting.
    comment: Option<(usize, usize)>,
    /// The column of the `//` comment after the code on the line above,
    /// before and after formatting.
    trailing: Option<(usize, usize)>,
    /// Whether a blank line is due before the next line.
    blank: bool,
}

/// Formats the text of a `.x` file. See the [module documentation](self)
/// for the rules.
pub fn format(src: &str) -> String {
    let mut f = Formatter::default();
    for line in src.lines() {
        f.line(line);
    }
    f.out
}

impl Formatter {
    fn line(&mut self, line: &str) {
        let trailing = self.trailing.take();
        if self.comment.is_none() && line.trim_start().starts_with('%') {
            // Its text is passed through, so even its trailing spaces stay.
            // Indented, it is an error, and moving it to the start of the
            // line would make it a `%` line.
            return self.emit(0, line);
        }
        let line = line.trim_end();
        let Some(start) = line.find(|c: char| !c.is_whitespace()) else {
            // Not at the start of the file, and once for several.
            self.blank = !self.out.is_empty();
            return;
        };

        let (margin, body) = line.split_at(start);
        let old = column(0, margin);
        let scan = scan(body, self.comment.is_some());
        let first = scan.tokens.first().map(|&(_, token)| token);
        let indent = match (self.comment, trailing) {
            (Some((before, after)), _) => (old + after).saturating_sub(before),
            (None, Some((before, after))) if body.starts_with("//") && old == before => {
                self.trailing = trailing;
                after
            }
            (None, _) => self.indent(first),
        };
        let mut tokens = scan.tokens.iter().peekable();
        while let Some(&(_, token)) = tokens.next() {
            let next = tokens.peek();
            self.token(token, next.map(|&&(at, _)| column(indent, &body[..at])));
        }
        if let Some(at) = scan.trailing {
            let before = &body[..at];
            self.trailing = Some((column(old, before), column(indent, before)));
        }
        if scan.closed {
            self.comment = None;
        }
        if scan.open {
            self.comment = Some((old, indent));
        }
        self.emit(indent, body);
    }

    fn emit(&mut self, indent: usize, body: &str) {
        if core::mem::take(&mut self.blank) {
            self.out.push('\n');
        }
        self.out.extend(core::iter::repeat_n(' ', indent));
        self.out.push_str(body);
        self.out.push('\n');
    }

    /// The kind of the innermost open brace or bracket.
    fn kind(&self) -> Option<Kind> {
        self.scopes.last().map(|scope| scope.kind)
    }

    /// The indentation of a line whose first token is `first`, or which
    /// holds only a comment.
    fn indent(&self, first: Option<&str>) -> usize {
        if first == Some("}") {
            // That of the brace it closes, whatever brackets are open.
            let mut braces = self.scopes.iter().rev();
            let brace = braces.find(|scope| scope.kind != Kind::Bracket);
            return brace.map_or(0, |scope| scope.indent);
        }
        let Some(&Scope { kind, indent }) = self.scopes.last() else {
            return self.stmt.unwrap_or(0);
        };
        match kind {
            Kind::Bracket => indent,
            Kind::Union if matches!(first, Some("case" | "default")) => indent,
            Kind::Namespace => self.stmt.unwrap_or(indent),
            Kind::Block | Kind::Union => self.stmt.unwrap_or(indent + STEP),
        }
    }

    /// Reads `token`. `next` is the column of the token after it on the
    /// line, if there is one.
    fn token(&mut self, token: &str, next: Option<usize>) {
        let in_bracket = self.kind() == Some(Kind::Bracket);
        match token {
            "{" => {
                let indent = self.stmt.take().unwrap_or(self.indent(None));
                let kind = core::mem::take(&mut self.braces);
                self.scopes.push(Scope { kind, indent });
            }
            "}" => {
                // Also closes any brackets left open inside the braces.
                while let Some(Scope { kind, indent }) = self.scopes.pop() {
                    if kind != Kind::Bracket {
                        // A name or `= 1` may follow, up to the `;`.
                        self.stmt = (kind != Kind::Namespace).then_some(indent);
                        break;
                    }
                }
            }
            "(" | "[" | "<" => {
                let stmt = *self.stmt.get_or_insert(self.indent(None));
                let indent = next.unwrap_or(stmt + STEP);
                let kind = Kind::Bracket;
                self.scopes.push(Scope { kind, indent });
            }
            ")" | "]" | ">" if in_bracket => {
                self.scopes.pop();
            }
            // A `:` ends a `case` or `default` label, its only use.
            ";" | "," | ":" if !in_bracket => {
                self.stmt = None;
                self.braces = Kind::Block;
            }
            _ => {
                // Where the statement would be on a line of its own,
                // wherever it is on this one.
                self.stmt.get_or_insert(self.indent(Some(token)));
                match token {
                    "union" => self.braces = Kind::Union,
                    "namespace" => self.braces = Kind::Namespace,
                    _ => {}
                }
            }
        }
    }
}

/// What [`scan`] finds on a line.
#[derive(Debug, Default)]
struct Scan<'s> {
    /// The tokens outside comments, each with its offset in the line.
    tokens: Vec<(usize, &'s str)>,
    /// The offset of a `//` comment after a token.
    trailing: Option<usize>,
    /// Whether the `/* */` comment the line began in ends on it.
    closed: bool,
    /// Whether the line ends inside a `/* */` comment that begins on it.
    open: bool,
}

/// Splits `line`, which has no leading or trailing whitespace, into tokens:
/// each identifier, keyword or number is one, and so is any other
/// character. `in_comment` says whether the line begins inside a `/* */`
/// comment.
fn scan(line: &str, in_comment: bool) -> Scan<'_> {
    let mut scan = Scan::default();
    let mut at = 0;
    if in_comment {
        let Some(end) = line.find("*/") else {
            return scan;
        };
        scan.closed = true;
        at = end + 2;
    }
    while let Some(c) = line[at..].chars().next() {
        let rest = &line[at..];
        at += if c.is_whitespace() {
            c.len_utf8()
        } else if rest.starts_with("//") {
            scan.trailing = (!scan.tokens.is_empty()).then_some(at);
            rest.len()
        } else if let Some(comment) = rest.strip_prefix("/*") {
            let end = comment.find("*/");
            scan.open = end.is_none();
            // Past the `/*` and the `*/`.
            end.map_or(rest.len(), |end| end + 4)
        } else {
            let word = |c: char| c.is_alphanumeric() || c == '_';
            let len = rest.find(|c| !word(c)).unwrap_or(rest.len());
            let len = len.max(c.len_utf8());
            scan.tokens.push((at, &rest[..len]));
            len
        };
    }
    scan
}

/// The column reached by writing `text` from column `from`, counting from
/// 0, with tab stops every 8 columns.
fn column(from: usize, text: &str) -> usize {
    text.chars().fold(from, |col, c| match c {
        '\t' => col + 8 - col % 8,
        _ => col + 1,
    })
}
