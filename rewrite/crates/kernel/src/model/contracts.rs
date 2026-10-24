//! Contract symbols are dense within their own interner. Keep source order and
//! name lookup together; compiled callers can borrow rows but cannot reindex them.
use super::{Namespace, Promise, Sym};
use std::{num::NonZeroU32, ops::Index, slice};

#[derive(Clone, Debug, Default)]
pub struct Contracts {
    rows: Vec<Promise>,
    by_symbol: Vec<Option<NonZeroU32>>,
}
impl Contracts {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn iter(&self) -> slice::Iter<'_, Promise> {
        self.rows.iter()
    }
    pub fn index_of(&self, name: Sym) -> Option<usize> {
        if name.namespace() != Namespace::Contract {
            return None;
        }
        self.by_symbol
            .get(name.index())?
            .map(|row| (row.get() - 1) as usize)
    }
    pub fn get(&self, name: Sym) -> Option<&Promise> {
        self.index_of(name).map(|index| &self.rows[index])
    }
    pub(crate) fn template_mut(&mut self, index: usize) -> &mut Option<u32> {
        &mut self.rows[index].template
    }
    pub(crate) fn endpoints_mut(
        &mut self,
    ) -> impl Iterator<Item = (&mut Sym, &mut Sym, &mut Sym, super::Location)> {
        self.rows.iter_mut().map(|promise| {
            (
                &mut promise.holding,
                &mut promise.party,
                &mut promise.object,
                promise.location,
            )
        })
    }
    pub(crate) fn reset_indexes_mut(
        &mut self,
    ) -> impl Iterator<Item = (&mut Sym, super::Location)> {
        self.rows.iter_mut().filter_map(|promise| {
            Some((
                &mut promise.loan.as_mut()?.reset.as_mut()?.index,
                promise.location,
            ))
        })
    }
    pub(crate) fn push(&mut self, promise: Promise) {
        assert_eq!(promise.name.namespace(), Namespace::Contract);
        let row = u32::try_from(self.rows.len() + 1).expect("contract table exhausted");
        let index = promise.name.index();
        self.by_symbol
            .resize(self.by_symbol.len().max(index + 1), None);
        // Duplicate declarations retain their diagnostics/source rows; lookup
        // preserves the first declaration, as the original source-order search did.
        self.by_symbol[index].get_or_insert(NonZeroU32::new(row).unwrap());
        self.rows.push(promise);
    }
}
impl Index<usize> for Contracts {
    type Output = Promise;
    fn index(&self, index: usize) -> &Promise {
        &self.rows[index]
    }
}
impl<'a> IntoIterator for &'a Contracts {
    type Item = &'a Promise;
    type IntoIter = slice::Iter<'a, Promise>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
