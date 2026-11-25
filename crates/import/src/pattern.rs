//! Date patterns as banks write them: `MM/DD/YYYY`, `DD.MM.YYYY`, `YYYYMMDD`.
//!
//! A pattern is a year, a month and a day, each in one of a few widths, with literal separators between. It is read
//! strictly: a cell that does not fill the pattern exactly is not a date, so `1/5/26` never passes for `MM/DD/YYYY`.

use axiom_core::Day;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Piece {
    Year4,
    /// Two digits are read as 2000–2099.
    Year2,
    Month2,
    Month1,
    Day2,
    Day1,
    Literal(char),
}

impl Piece {
    /// The digits a field takes: `(least, most)`.
    fn width(self) -> Option<(usize, usize)> {
        match self {
            Piece::Year4 => Some((4, 4)),
            Piece::Year2 | Piece::Month2 | Piece::Day2 => Some((2, 2)),
            Piece::Month1 | Piece::Day1 => Some((1, 2)),
            Piece::Literal(_) => None,
        }
    }
}

/// A compiled date pattern. Keeps its spelling, to say what it expected.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DatePattern {
    spelling: String,
    pieces: Vec<Piece>,
}

const TOKENS: [(&str, Piece); 6] = [
    ("YYYY", Piece::Year4),
    ("YY", Piece::Year2),
    ("MM", Piece::Month2),
    ("M", Piece::Month1),
    ("DD", Piece::Day2),
    ("D", Piece::Day1),
];

impl DatePattern {
    /// `YYYY-MM-DD`, the way the language writes a date.
    pub fn iso() -> DatePattern {
        DatePattern::parse("YYYY-MM-DD").expect("ISO is a pattern")
    }

    /// Compiles a pattern; the error says what is wrong with it, ready to follow `` `pattern` ``.
    pub fn parse(spelling: &str) -> Result<DatePattern, String> {
        let mut pieces = Vec::new();
        let mut rest = spelling;
        while let Some(c) = rest.chars().next() {
            if let Some(&(token, piece)) = TOKENS.iter().find(|(token, _)| rest.starts_with(token)) {
                pieces.push(piece);
                rest = &rest[token.len()..];
            } else if c.is_ascii_alphanumeric() {
                return Err(format!("has `{c}`, which is not a field: a year is YYYY, a month MM, a day DD"));
            } else {
                pieces.push(Piece::Literal(c));
                rest = &rest[c.len_utf8()..];
            }
        }
        let count = |wanted: [Piece; 2]| pieces.iter().filter(|p| wanted.contains(p)).count();
        for (n, name, example) in [
            (count([Piece::Year4, Piece::Year2]), "year", "YYYY"),
            (count([Piece::Month2, Piece::Month1]), "month", "MM"),
            (count([Piece::Day2, Piece::Day1]), "day", "DD"),
        ] {
            match n {
                1 => {}
                0 => return Err(format!("has no {name}; write it as {example}")),
                _ => return Err(format!("has the {name} more than once")),
            }
        }
        if pieces.windows(2).any(|w| w[0].width().is_some_and(|(a, b)| a != b) && w[1].width().is_some()) {
            return Err("runs a one-digit-or-two field into the next, so where it ends is a guess; use MM and DD, or a separator".into());
        }
        Ok(DatePattern { spelling: spelling.to_owned(), pieces })
    }

    pub fn spelling(&self) -> &str {
        &self.spelling
    }

    /// `(year, month, day)` as written, if `text` fills the pattern exactly. Whether the date exists is [`read`](Self::read)'s
    /// question; this one lets a reader tell a swapped day and month from nonsense.
    pub fn fields(&self, text: &str) -> Option<(i32, u32, u32)> {
        let (mut year, mut month, mut day) = (0, 0, 0);
        let mut rest = text;
        for &piece in &self.pieces {
            if let Piece::Literal(c) = piece {
                rest = rest.strip_prefix(c)?;
                continue;
            }
            let (least, most) = piece.width()?;
            let digits = rest.bytes().take(most).take_while(u8::is_ascii_digit).count();
            if digits < least {
                return None;
            }
            let n: i32 = rest[..digits].parse().ok()?;
            rest = &rest[digits..];
            match piece {
                Piece::Year4 => year = n,
                Piece::Year2 => year = 2000 + n,
                Piece::Month2 | Piece::Month1 => month = n as u32,
                _ => day = n as u32,
            }
        }
        rest.is_empty().then_some((year, month, day))
    }

    /// The day `text` writes, if it fills the pattern and the date exists.
    pub fn read(&self, text: &str) -> Option<Day> {
        let (y, m, d) = self.fields(text)?;
        Day::from_ymd(y, m, d)
    }

    /// 31 January 2026 in this pattern: a day that cannot be mistaken for its month.
    pub fn example(&self) -> String {
        self.pieces
            .iter()
            .map(|p| match p {
                Piece::Year4 => "2026".into(),
                Piece::Year2 => "26".into(),
                Piece::Month2 => "01".into(),
                Piece::Month1 => "1".into(),
                Piece::Day2 | Piece::Day1 => "31".into(),
                Piece::Literal(c) => c.to_string(),
            })
            .collect()
    }

    /// The same pattern with the day and month exchanged, to ask "did you mean the other way round?".
    pub fn swapped(&self) -> DatePattern {
        let swap = |p: Piece| match p {
            Piece::Month2 => Piece::Day2,
            Piece::Month1 => Piece::Day1,
            Piece::Day2 => Piece::Month2,
            Piece::Day1 => Piece::Month1,
            other => other,
        };
        let pieces: Vec<Piece> = self.pieces.iter().map(|&p| swap(p)).collect();
        let spelling = pieces
            .iter()
            .map(|p| match p {
                Piece::Literal(c) => c.to_string(),
                other => TOKENS.iter().find(|(_, t)| t == other).map_or("", |(s, _)| s).to_owned(),
            })
            .collect();
        DatePattern { spelling, pieces }
    }
}
