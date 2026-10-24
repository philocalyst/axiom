//! One text owner and compact row spans; views borrow it without self references.
use crate::{Day, Money};
use anyhow::{Context, Result, ensure};
use serde::{Serialize, Serializer};
use std::{borrow::Cow, convert::Infallible};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Original<T = String> {
    pub amount: Money,
    pub unit: T,
}

/// A normalized observation. The text parameter separates storage from views.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Row<T> {
    pub row: usize,
    pub date: Day,
    pub amount: Money,
    pub memo: T,
    pub party: Option<T>,
    pub via: Option<T>,
    pub id: Option<T>,
    pub code: Option<T>,
    pub unit: Option<T>,
    pub account: Option<T>,
    pub balance: Option<Money>,
    pub pending: bool,
    pub gross: Option<Money>,
    pub fee: Option<Money>,
    pub category: Option<T>,
    pub object: Option<T>,
    pub route: Option<T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<Original<T>>,
}

pub type Record<'a> = Row<Cow<'a, str>>;

impl<T> Row<T> {
    fn try_map_text<U, E>(
        self,
        mut map: impl FnMut(T) -> std::result::Result<U, E>,
    ) -> std::result::Result<Row<U>, E> {
        Ok(Row {
            row: self.row,
            date: self.date,
            amount: self.amount,
            memo: map(self.memo)?,
            party: self.party.map(&mut map).transpose()?,
            via: self.via.map(&mut map).transpose()?,
            id: self.id.map(&mut map).transpose()?,
            code: self.code.map(&mut map).transpose()?,
            unit: self.unit.map(&mut map).transpose()?,
            account: self.account.map(&mut map).transpose()?,
            balance: self.balance,
            pending: self.pending,
            gross: self.gross,
            fee: self.fee,
            category: self.category.map(&mut map).transpose()?,
            object: self.object.map(&mut map).transpose()?,
            route: self.route.map(&mut map).transpose()?,
            original: self
                .original
                .map(|original| {
                    Ok(Original {
                        amount: original.amount,
                        unit: map(original.unit)?,
                    })
                })
                .transpose()?,
        })
    }

    fn map_text<U>(self, mut map: impl FnMut(T) -> U) -> Row<U> {
        match self.try_map_text(|text| Ok::<_, Infallible>(map(text))) {
            Ok(row) => row,
            Err(never) => match never {},
        }
    }
}

impl Record<'_> {
    /// Explicitly detach one view. Detaching a collection copies its owner once.
    pub fn into_owned(self) -> Record<'static> {
        self.map_text(|text| Cow::Owned(text.into_owned()))
    }
}

/// The high bit selects decoded text; other offsets refer to the input buffer.
/// Both buffers have a checked 2 GiB address domain.
#[derive(Clone, Copy, Debug)]
struct TextId {
    start: u32,
    len: u32,
}
const DECODED: u32 = 1 << 31;

/// Rows retain scalar facts and spans. Borrowed views never allocate.
#[derive(Clone, Debug, Default)]
pub struct Records<'a> {
    input: Cow<'a, str>,
    decoded: String,
    rows: Vec<Row<TextId>>,
}

impl<'a> Records<'a> {
    pub(crate) fn borrowing(input: &'a str) -> Result<Self> {
        ensure!(
            input.len() < DECODED as usize,
            "statement input exceeds 2 GiB"
        );
        Ok(Self {
            input: Cow::Borrowed(input),
            ..Self::default()
        })
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn get(&self, index: usize) -> Option<Record<'_>> {
        self.rows.get(index).map(|row| self.view(*row))
    }

    pub fn last(&self) -> Option<Record<'_>> {
        self.get(self.len().checked_sub(1)?)
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = Record<'_>> + DoubleEndedIterator {
        self.rows.iter().map(|row| self.view(*row))
    }

    pub fn into_owned(self) -> Records<'static> {
        Records {
            input: Cow::Owned(self.input.into_owned()),
            decoded: self.decoded,
            rows: self.rows,
        }
    }

    fn view(&self, row: Row<TextId>) -> Record<'_> {
        row.map_text(|id| {
            let text = if id.start & DECODED == 0 {
                &*self.input
            } else {
                &self.decoded
            };
            let start = (id.start & !DECODED) as usize;
            Cow::Borrowed(&text[start..start + id.len as usize])
        })
    }

    pub(crate) fn push(&mut self, row: Record<'_>) -> Result<()> {
        let row = row.try_map_text(|text| self.store(&text))?;
        self.rows.push(row);
        Ok(())
    }

    pub(crate) fn at(&self, index: usize) -> Record<'_> {
        self.get(index).expect("normalized row index")
    }

    fn store(&mut self, text: &str) -> Result<TextId> {
        if let Some(start) = (text.as_ptr() as usize).checked_sub(self.input.as_ptr() as usize)
            && start
                .checked_add(text.len())
                .is_some_and(|end| end <= self.input.len())
        {
            return Ok(TextId {
                start: start as u32,
                len: text.len() as u32,
            });
        }
        let start = self.decoded.len();
        let end = start
            .checked_add(text.len())
            .context("statement text capacity exceeded")?;
        ensure!(end < DECODED as usize, "decoded statement exceeds 2 GiB");
        self.decoded.push_str(text);
        Ok(TextId {
            start: start as u32 | DECODED,
            len: text.len() as u32,
        })
    }
}

impl Records<'static> {
    /// Collect normalized records under one text owner for an embedded reader.
    pub fn from_rows<'a>(rows: impl IntoIterator<Item = Record<'a>>) -> Result<Self> {
        let mut records = Self::default();
        for row in rows {
            records.push(row)?;
        }
        Ok(records)
    }
}

impl Serialize for Records<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}
