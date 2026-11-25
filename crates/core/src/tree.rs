//! Hierarchies in pre-order.
//!
//! Kinds, purposes, places and jurisdictions are trees. Numbered in pre-order, every subtree is a contiguous range
//! of ids, so "is groceries food" is two comparisons, a subtree's members are a range, and a sum over a subtree is
//! a sum over a slice of a column sorted by the same numbering. A purpose column of a million flows answers "is
//! this spending" with one vector compare per eight flows.

use crate::id::Id;

/// A node's place in the pre-order: its own number and one past the end of its subtree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub at: u32,
    pub end: u32,
}

impl Span {
    pub const fn contains(self, at: u32) -> bool {
        self.at <= at && at < self.end
    }
}

/// A forest numbered in pre-order. Nodes are given in any order with their parents; [`Tree::build`] numbers them so
/// that each subtree is contiguous, and keeps the declared order among siblings.
#[derive(Clone, Debug)]
pub struct Tree<T> {
    items: Vec<T>,
    parents: Vec<Option<u32>>,
    spans: Vec<Span>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cycle(pub usize);

impl<T> Tree<T> {
    /// Builds the tree from items and the index of each one's parent among the items. Returns the tree and, for each
    /// item in the order given, its id in the tree. A parent chain that loops is an error naming an item on it.
    pub fn build(items: Vec<T>, parents: &[Option<usize>]) -> Result<(Tree<T>, Vec<Id<T>>), Cycle> {
        let n = items.len();
        let mut children: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut roots = Vec::new();
        for (i, parent) in parents.iter().enumerate() {
            match *parent {
                Some(p) => children[p].push(i),
                None => roots.push(i),
            }
        }
        let mut order = Vec::with_capacity(n);
        let mut stack: Vec<usize> = roots.into_iter().rev().collect();
        while let Some(i) = stack.pop() {
            order.push(i);
            stack.extend(children[i].iter().rev());
        }
        if order.len() != n {
            let seen: std::collections::HashSet<usize> = order.iter().copied().collect();
            return Err(Cycle((0..n).find(|i| !seen.contains(i)).expect("an unvisited node")));
        }
        let mut position = vec![0u32; n];
        for (at, &i) in order.iter().enumerate() {
            position[i] = at as u32;
        }
        let mut sizes = vec![1u32; n];
        for &i in order.iter().rev() {
            if let Some(p) = parents[i] {
                sizes[p] += sizes[i];
            }
        }
        let spans = order.iter().map(|&i| Span { at: position[i], end: position[i] + sizes[i] }).collect();
        let tree_parents = order.iter().map(|&i| parents[i].map(|p| position[p])).collect();
        let mut slots: Vec<Option<T>> = items.into_iter().map(Some).collect();
        let items = order.iter().map(|&i| slots[i].take().expect("each item once")).collect();
        let ids = position.iter().map(|&at| Id::new(at)).collect();
        Ok((Tree { items, parents: tree_parents, spans }, ids))
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn span(&self, id: Id<T>) -> Span {
        self.spans[id.index()]
    }

    /// `a` is `b` or lies beneath it.
    pub fn is_a(&self, a: Id<T>, b: Id<T>) -> bool {
        self.spans[b.index()].contains(a.raw())
    }

    pub fn parent(&self, id: Id<T>) -> Option<Id<T>> {
        self.parents[id.index()].map(Id::new)
    }

    /// `id` and its ancestors, nearest first.
    pub fn ancestry(&self, id: Id<T>) -> impl Iterator<Item = Id<T>> + '_ {
        std::iter::successors(Some(id), |&id| self.parent(id))
    }

    pub fn iter(&self) -> impl ExactSizeIterator<Item = (Id<T>, &T)> {
        self.items.iter().enumerate().map(|(i, item)| (Id::new(i as u32), item))
    }
}

impl<T> std::ops::Index<Id<T>> for Tree<T> {
    type Output = T;
    fn index(&self, id: Id<T>) -> &T {
        &self.items[id.index()]
    }
}

/// An item may be completed in place (a kind's inherited facts); the tree's shape never changes.
impl<T> std::ops::IndexMut<Id<T>> for Tree<T> {
    fn index_mut(&mut self, id: Id<T>) -> &mut T {
        &mut self.items[id.index()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subtrees_are_ranges() {
        // spending > food > groceries, dining; spending > rent; income
        let names = vec!["groceries", "food", "spending", "rent", "income", "dining"];
        let parents = [Some(1), Some(2), None, Some(2), None, Some(1)];
        let (tree, ids) = Tree::build(names, &parents).unwrap();
        let [groceries, food, spending, rent, income, dining] = ids[..] else { panic!() };
        assert!(tree.is_a(groceries, food) && tree.is_a(dining, spending) && tree.is_a(rent, spending));
        assert!(!tree.is_a(rent, food) && !tree.is_a(income, spending));
        assert_eq!(tree.span(food).end - tree.span(food).at, 3);
        assert_eq!(tree.ancestry(dining).map(|id| tree[id]).collect::<Vec<_>>(), ["dining", "food", "spending"]);
        assert_eq!(Tree::build(vec![(), ()], &[Some(1), Some(0)]).err(), Some(Cycle(0)));
    }
}
