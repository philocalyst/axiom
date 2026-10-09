//! The next dated entry of each independent stream, in due-day order.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use axiom_core::Day;

#[derive(Clone)]
pub(crate) struct Streams<K> {
    next: BinaryHeap<Reverse<(Day, K)>>,
}

impl<K> Default for Streams<K> {
    fn default() -> Self {
        Self { next: BinaryHeap::new() }
    }
}

impl<K: Copy + Ord> Streams<K> {
    pub fn push(&mut self, day: Day, stream: K) {
        self.next.push(Reverse((day, stream)));
    }

    pub fn peek(&self) -> Option<(Day, K)> {
        self.next.peek().map(|Reverse((day, stream))| (*day, *stream))
    }

    pub fn pop(&mut self) -> Option<(Day, K)> {
        self.next.pop().map(|Reverse(entry)| entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_day_then_stream_order_is_stable() {
        let mut streams = Streams::default();
        streams.push(Day(4), 2);
        streams.push(Day(3), 5);
        streams.push(Day(3), 1);
        assert_eq!(streams.peek(), Some((Day(3), 1)));
        assert_eq!(
            [streams.pop(), streams.pop(), streams.pop()],
            [Some((Day(3), 1)), Some((Day(3), 5)), Some((Day(4), 2))]
        );
        assert_eq!(streams.pop(), None);
    }
}
