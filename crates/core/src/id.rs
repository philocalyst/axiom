//! Typed numbers into typed arenas.
//!
//! An `Id<Place>` cannot index the entities. Ids are `u32`, `Copy`, and carry their type only at compile time. A
//! [`Run`] is a contiguous stretch of them: what one transaction made, a subtree, a position's slice of a column.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::ops::{Index, IndexMut, Range};

pub struct Id<T> {
    raw: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    pub const fn new(raw: u32) -> Id<T> {
        Id { raw, of: PhantomData }
    }

    pub const fn index(self) -> usize {
        self.raw as usize
    }

    pub const fn raw(self) -> u32 {
        self.raw
    }
}

impl<T> Clone for Id<T> {
    fn clone(&self) -> Id<T> {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Id<T>) -> bool {
        self.raw == other.raw
    }
}
impl<T> Eq for Id<T> {}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Id<T>) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Id<T>) -> std::cmp::Ordering {
        self.raw.cmp(&other.raw)
    }
}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u32(self.raw);
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = std::any::type_name::<T>().rsplit("::").next().unwrap_or("?");
        write!(f, "{name}#{}", self.raw)
    }
}

fn index(len: usize) -> u32 {
    u32::try_from(len).expect("fewer than 2^32 items")
}

/// A vector indexed by `Id<T>`.
#[derive(Clone, PartialEq)]
pub struct Arena<T> {
    items: Vec<T>,
}

impl<T> Arena<T> {
    pub const fn new() -> Arena<T> {
        Arena { items: Vec::new() }
    }

    pub fn push(&mut self, item: T) -> Id<T> {
        let id = Id::new(index(self.items.len()));
        self.items.push(item);
        id
    }

    /// Appends `items` and returns the run they occupy.
    pub fn extend(&mut self, items: impl IntoIterator<Item = T>) -> Run<T> {
        let start = index(self.items.len());
        self.items.extend(items);
        Run::new(Id::new(start), index(self.items.len()) - start)
    }

    /// Appends the items of `other` after these, in order, and returns the run they occupy: an id of `other` is the id
    /// at the same place in the run.
    pub fn append(&mut self, mut other: Arena<T>) -> Run<T> {
        let start = index(self.items.len());
        self.items.append(&mut other.items);
        Run::new(Id::new(start), index(self.items.len()) - start)
    }

    /// Room for `more` items beyond these, so that appending them moves none of these again.
    pub fn reserve(&mut self, more: usize) {
        self.items.reserve(more);
    }

    pub fn get(&self, id: Id<T>) -> Option<&T> {
        self.items.get(id.index())
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (Id<T>, &T)> + Clone {
        self.items.iter().enumerate().map(|(i, item)| (Id::new(i as u32), item))
    }

    pub fn as_slice(&self) -> &[T] {
        &self.items
    }

    /// The items, to change in place.
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.items
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Arena<T> {
        Arena::new()
    }
}

impl<T: fmt::Debug> fmt::Debug for Arena<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(&self.items).finish()
    }
}

impl<T> Index<Id<T>> for Arena<T> {
    type Output = T;
    fn index(&self, id: Id<T>) -> &T {
        &self.items[id.index()]
    }
}

impl<T> IndexMut<Id<T>> for Arena<T> {
    fn index_mut(&mut self, id: Id<T>) -> &mut T {
        &mut self.items[id.index()]
    }
}

/// A contiguous run of ids: `start .. start + len`.
pub struct Run<T> {
    start: u32,
    len: u32,
    of: PhantomData<fn() -> T>,
}

impl<T> Run<T> {
    pub const fn new(start: Id<T>, len: u32) -> Run<T> {
        Run { start: start.raw, len, of: PhantomData }
    }

    pub fn of(range: Range<usize>) -> Run<T> {
        let start = index(range.start);
        Run::new(Id::new(start), index(range.end) - start)
    }

    pub const fn start(self) -> Id<T> {
        Id::new(self.start)
    }

    pub const fn len(self) -> u32 {
        self.len
    }

    pub const fn is_empty(self) -> bool {
        self.len == 0
    }

    pub fn range(self) -> Range<usize> {
        self.start as usize..(self.start + self.len) as usize
    }

    pub fn contains(self, id: Id<T>) -> bool {
        id.raw.wrapping_sub(self.start) < self.len
    }

    pub fn ids(self) -> impl ExactSizeIterator<Item = Id<T>> + Clone {
        (self.start..self.start + self.len).map(Id::new)
    }
}

impl<T> Clone for Run<T> {
    fn clone(&self) -> Run<T> {
        *self
    }
}
impl<T> Copy for Run<T> {}
impl<T> Default for Run<T> {
    fn default() -> Run<T> {
        Run::new(Id::new(0), 0)
    }
}
impl<T> PartialEq for Run<T> {
    fn eq(&self, other: &Run<T>) -> bool {
        (self.start, self.len) == (other.start, other.len)
    }
}
impl<T> Eq for Run<T> {}
impl<T> fmt::Debug for Run<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = std::any::type_name::<T>().rsplit("::").next().unwrap_or("?");
        write!(f, "{name}#{}..{}", self.start, self.start + self.len)
    }
}

impl<T> Index<Run<T>> for Arena<T> {
    type Output = [T];
    fn index(&self, run: Run<T>) -> &[T] {
        &self.items[run.range()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appended_items_are_numbered_after_these_and_the_run_names_them() {
        let (mut first, mut second) = (Arena::new(), Arena::new());
        first.extend(["a", "b"]);
        second.extend(["c", "d", "e"]);
        let run = first.append(second);
        assert_eq!((run.range(), first.as_slice()), (2..5, &["a", "b", "c", "d", "e"][..]));
        assert_eq!(first[run.start()], "c");
        first.as_mut_slice()[0] = "z";
        assert_eq!(first[Id::new(0)], "z");
        assert_eq!(Arena::<u8>::new().append(Arena::new()).range(), 0..0);
    }
}
