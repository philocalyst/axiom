//! `known-as PATTERN`: how a bank's memo spells a party or a code.
//!
//! ```text
//! known-as "TRADER JOE"                 // the bank writes "TRADER JOE'S #552"
//! known-as "INV-" digit+ "-" digit+     // INV-2026-01
//! ```
//!
//! A pattern is a sequence of pieces, each a text in quotes or a class of characters, and any piece may be followed by
//! a repeat mark. It is looked for anywhere in the memo, ignoring case; where it matches, the match is the longest
//! one from the leftmost place it fits.
//!
//! | piece | reads |
//! |---|---|
//! | `"TEXT"` | exactly that text |
//! | `digit` | one of 0-9 |
//! | `letter` | one letter |
//! | `alnum` | one letter or digit |
//! | `space` | one space, tab or other white space |
//! | `any` | one character, whichever |
//! | `PIECE+` / `PIECE*` / `PIECE?` | one or more / any number / at most one |

use axiom_model::verify::glob;
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Span, Token, Vocabulary, vocabulary};

vocabulary! {
    /// A class of characters a `known-as` pattern may name.
    enum Class {
        Digit = "digit",
        Letter = "letter",
        Alnum = "alnum",
        Space = "space",
        Any = "any",
    }
}

impl Class {
    fn holds(self, c: char) -> bool {
        match self {
            Class::Digit => c.is_ascii_digit(),
            Class::Letter => c.is_alphabetic(),
            Class::Alnum => c.is_alphanumeric(),
            Class::Space => c.is_whitespace(),
            Class::Any => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Repeat {
    Once,
    Optional,
    OneOrMore,
    ZeroOrMore,
}

impl Repeat {
    fn of(mark: &str) -> Option<Repeat> {
        match mark {
            "?" => Some(Repeat::Optional),
            "+" => Some(Repeat::OneOrMore),
            "*" => Some(Repeat::ZeroOrMore),
            _ => None,
        }
    }

    /// How many times a piece may be read: `(least, most)`.
    fn bounds(self) -> (usize, usize) {
        match self {
            Repeat::Once => (1, 1),
            Repeat::Optional => (0, 1),
            Repeat::OneOrMore => (1, usize::MAX),
            Repeat::ZeroOrMore => (0, usize::MAX),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Atom {
    Text(Vec<char>),
    Class(Class),
}

impl Atom {
    /// How many characters of `text` this atom takes once, at `at`, if it is there.
    fn takes(&self, text: &[char], at: usize) -> Option<usize> {
        match self {
            Atom::Text(wanted) => {
                let here = text.get(at..at + wanted.len())?;
                wanted.iter().zip(here).all(|(a, b)| same(*a, *b)).then_some(wanted.len())
            }
            Atom::Class(class) => text.get(at).is_some_and(|c| class.holds(*c)).then_some(1),
        }
    }

    /// The least number of characters it reads.
    fn width(&self) -> usize {
        match self {
            Atom::Text(text) => text.len(),
            Atom::Class(_) => 1,
        }
    }
}

/// Whether two characters are the same letter ignoring case.
fn same(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

#[derive(Clone, PartialEq, Eq, Debug)]
struct Piece {
    atom: Atom,
    repeat: Repeat,
    /// Where the piece is written, its repeat mark included.
    span: Span,
}

/// A `known-as` pattern, read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Spelling {
    pieces: Vec<Piece>,
}

impl Spelling {
    /// The pattern written in `tokens`, or what is wrong with each piece that is not one. Nothing partial is returned:
    /// half a pattern would recognize what its author did not mean.
    pub fn parse(doc: &Document<'_>, file: u32, tokens: &[Token]) -> Result<Spelling, Vec<Diagnostic>> {
        let mut pieces: Vec<Piece> = Vec::new();
        let mut problems = Vec::new();
        for token in tokens {
            let text = doc.text(token.span);
            let problem = |why: String, label: &str| Diagnostic::error(Code::KnownAs, why).at(file, token.span, label.to_owned());
            let repeat = Repeat::of(text).filter(|_| token.kind == Tok::Mark);
            match (token.kind, repeat) {
                (Tok::Text, _) if text.len() > 2 => pieces.push(Piece { atom: Atom::Text(text.trim_matches('"').chars().collect()), repeat: Repeat::Once, span: token.span }),
                (Tok::Text, _) => problems.push(problem("an empty text matches everywhere".into(), "nothing between the quotes").help("write the text to look for: `\"TRADER JOE\"`")),
                (Tok::Word, _) => match Class::of(text) {
                    Some(class) => pieces.push(Piece { atom: Atom::Class(class), repeat: Repeat::Once, span: token.span }),
                    None => {
                        let mut d = problem(format!("`{text}` is not a class of characters"), "expected a class");
                        for near in Class::nearest(text) {
                            d = d.fix(format!("did you mean `{}`?", near.word()), vec![Edit { file, span: token.span, text: near.word().to_owned() }]);
                        }
                        problems.push(d.note_that(format!("the classes are {}", Class::words().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", "))));
                    }
                },
                (_, Some(repeat)) => match pieces.last_mut() {
                    Some(last) if last.repeat == Repeat::Once => {
                        last.repeat = repeat;
                        last.span.end = token.span.end;
                    }
                    Some(_) => problems.push(problem(format!("`{text}` follows a repeat mark"), "a piece repeats once").help("one mark after a piece: `digit+`")),
                    None => problems.push(problem(format!("`{text}` repeats nothing"), "no piece before it").help("a mark follows a piece: `digit+`")),
                },
                _ => problems.push(problem(format!("`{text}` is not part of a pattern"), "expected a text in quotes, a class, or a mark `+` `*` `?` after one")),
            }
        }
        let spelling = Spelling { pieces };
        if problems.is_empty() && spelling.width() == 0 {
            let whole = Span { start: tokens[0].span.start, end: tokens[tokens.len() - 1].span.end };
            problems.push(Diagnostic::error(Code::KnownAs, "this pattern can match nothing at all, so it matches every memo").at(file, whole, "every piece of it is optional").help("keep at least one piece that must be there"));
        }
        if problems.is_empty() { Ok(spelling) } else { Err(problems) }
    }

    /// The least number of characters a match has.
    fn width(&self) -> usize {
        self.pieces.iter().map(|p| p.repeat.bounds().0 * p.atom.width()).sum()
    }

    /// The text of `memo` this pattern matches: from the leftmost place it fits, the longest it reads there.
    pub fn find(&self, memo: &str) -> Option<String> {
        let text: Vec<char> = memo.chars().collect();
        (0..text.len()).find_map(|at| reach(&self.pieces, &text, at).map(|end| text[at..end].iter().collect()))
    }

    /// The text every match is certain to hold, in lower case, as chunks with a gap of anything between consecutive
    /// ones: a class, or text that may be absent, is a gap, and text that may repeat is a chunk and then a gap.
    fn chunks(&self) -> Vec<String> {
        let mut chunks = vec![String::new()];
        for piece in &self.pieces {
            match (&piece.atom, piece.repeat) {
                (Atom::Text(text), Repeat::Once | Repeat::OneOrMore) => {
                    chunks.last_mut().expect("there is always a chunk").extend(text.iter().flat_map(|c| c.to_lowercase()));
                    if piece.repeat == Repeat::OneOrMore {
                        chunks.push(String::new());
                    }
                }
                _ => chunks.push(String::new()),
            }
        }
        chunks
    }

    /// Whether every text this pattern matches, in lower case, fits `shape`, a code's shape with `*` for any run of
    /// characters (`inv-*`). A class, or text that may repeat, can be anything between the parts it must have, so
    /// the shape has to be satisfied by those parts alone.
    pub fn fits(&self, shape: &str) -> bool {
        let chunks = self.chunks();
        if let [only] = chunks.as_slice() {
            return glob(shape, only);
        }
        let parts: Vec<&str> = shape.split('*').collect();
        let [first, middle @ .., last] = parts.as_slice() else { return false };
        let (head, tail) = (chunks.first().expect("chunks"), chunks.last().expect("chunks"));
        let (Some(head), Some(tail)) = (head.strip_prefix(first), tail.strip_suffix(last)) else { return false };
        // The parts between the stars are found in order, each inside one chunk.
        let between: Vec<&str> = std::iter::once(head).chain(chunks[1..chunks.len() - 1].iter().map(String::as_str)).chain([tail]).collect();
        let (mut chunk, mut from) = (0, 0);
        for part in middle {
            loop {
                let Some(rest) = between.get(chunk) else { return false };
                if let Some(at) = rest[from..].find(part) {
                    from += at + part.len();
                    break;
                }
                (chunk, from) = (chunk + 1, 0);
            }
        }
        true
    }

    /// Where the first piece is written that can read a character a code cannot be made of: a space, or whatever.
    pub fn stray(&self) -> Option<Span> {
        let allowed = |c: &char| c.is_ascii_alphanumeric() || "_-./%'".contains(*c);
        self.pieces
            .iter()
            .find(|p| match &p.atom {
                Atom::Text(text) => !text.iter().all(allowed),
                Atom::Class(class) => matches!(class, Class::Space | Class::Any),
            })
            .map(|p| p.span)
    }
}

/// Where the longest match of `pieces` that starts at `at` ends.
fn reach(pieces: &[Piece], text: &[char], at: usize) -> Option<usize> {
    let Some((piece, rest)) = pieces.split_first() else { return Some(at) };
    let (least, most) = piece.repeat.bounds();
    // Where the piece can end: after none of it, after one read, after two, as many as fit.
    let mut ends = vec![at];
    let mut end = at;
    while ends.len() <= most
        && let Some(step) = piece.atom.takes(text, end)
    {
        end += step;
        ends.push(end);
    }
    ends.get(least..)?.iter().filter_map(|&end| reach(rest, text, end)).max()
}
