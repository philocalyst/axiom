//! Append-only outputs have a different ownership contract from live state.
//! A simulation shares its sealed prefix and owns only records it can rewind.
use serde::{Serialize, Serializer, ser::SerializeSeq};
use std::{iter::Chain, ops::Index, slice, sync::Arc};

#[derive(Clone, Debug)]
pub struct Journal<T> {
    prefix: Option<Arc<[T]>>,
    appended: Vec<T>,
}
impl<T> Default for Journal<T> {
    fn default() -> Self {
        Self {
            prefix: None,
            appended: Vec::new(),
        }
    }
}
impl<T> Journal<T> {
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            prefix: None,
            appended: Vec::with_capacity(capacity),
        }
    }
    fn prefix(&self) -> &[T] {
        self.prefix.as_deref().unwrap_or_default()
    }
    pub fn len(&self) -> usize {
        self.prefix().len() + self.appended.len()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn get(&self, index: usize) -> Option<&T> {
        let prefix = self.prefix();
        if index < prefix.len() {
            prefix.get(index)
        } else {
            self.appended.get(index - prefix.len())
        }
    }
    /// Shared prefixes are immutable; only an appended record can be edited.
    pub(crate) fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        let index = index.checked_sub(self.prefix().len())?;
        self.appended.get_mut(index)
    }
    pub fn last(&self) -> Option<&T> {
        self.appended.last().or_else(|| self.prefix().last())
    }
    pub fn iter(&self) -> Chain<slice::Iter<'_, T>, slice::Iter<'_, T>> {
        self.prefix().iter().chain(self.appended.iter())
    }
    pub fn partition_point(&self, predicate: impl Fn(&T) -> bool) -> usize {
        let prefix = self.prefix();
        let at = prefix.partition_point(&predicate);
        if at < prefix.len() {
            at
        } else {
            at + self.appended.partition_point(predicate)
        }
    }
    pub fn since(&self, index: usize) -> Chain<slice::Iter<'_, T>, slice::Iter<'_, T>> {
        let prefix = self.prefix();
        prefix[index.min(prefix.len())..].iter().chain(
            self.appended[index.saturating_sub(prefix.len()).min(self.appended.len())..].iter(),
        )
    }
    pub(crate) fn push(&mut self, value: T) {
        self.appended.push(value);
    }
    pub(crate) fn truncate(&mut self, len: usize) {
        let appended = len
            .checked_sub(self.prefix().len())
            .expect("checkpoint precedes immutable history");
        self.appended.truncate(appended);
    }
    pub(crate) fn seal(&mut self) {
        assert!(
            self.prefix.is_none(),
            "history is sealed once at the branch boundary"
        );
        if !self.appended.is_empty() {
            self.prefix = Some(Arc::from(std::mem::take(&mut self.appended)));
        }
    }
}
impl<T> Index<usize> for Journal<T> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        self.get(index).expect("journal index out of bounds")
    }
}
impl<'a, T> IntoIterator for &'a Journal<T> {
    type Item = &'a T;
    type IntoIter = Chain<slice::Iter<'a, T>, slice::Iter<'a, T>>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}
impl<T: Serialize> Serialize for Journal<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut sequence = serializer.serialize_seq(Some(self.len()))?;
        for value in self {
            sequence.serialize_element(value)?;
        }
        sequence.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_mutation_cannot_edit_a_shared_prefix() {
        let mut journal = Journal::default();
        journal.push(1);
        journal.seal();
        let prefix = journal.clone();
        journal.push(2);
        assert!(journal.get_mut(0).is_none());
        *journal.get_mut(1).unwrap() = 3;
        assert_eq!(journal.get(0), Some(&1));
        assert_eq!(journal.get(1), Some(&3));
        assert_eq!(prefix.get(0), Some(&1));
    }
}
