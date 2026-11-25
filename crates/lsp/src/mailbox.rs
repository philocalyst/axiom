//! A mailbox for the newest of a stream of values: one thread publishes, one takes, and neither waits for the other.
//!
//! The checker publishes a snapshot each time it finishes a check, and the request thread publishes the texts each time
//! they change. Only the newest matters to the one who takes: a value that is published over one nobody took has
//! displaced it, and the publisher drops it. There is exactly one `Publisher` and one `Taker` of a mailbox at a time,
//! and the borrow checker holds them to it: `split` borrows the mailbox mutably for as long as the pair lives, neither
//! end can be cloned, and each takes `&mut self`.
//!
//! The pointer is owned by the mailbox, or by the publisher, or by the taker, and by one of them at a time:
//!
//! 1. `publish` boxes the value (the publisher owns the pointer) and exchanges it into the slot (the slot owns it).
//!    The exchange hands back the pointer the slot held before, which the publisher now owns and drops: the taker has
//!    not seen it, and cannot, because it is not in the slot any more.
//! 2. `take` exchanges null into the slot, which hands the taker whatever pointer the slot held, and leaves the slot
//!    empty, so the next `take` cannot see it again. The taker owns the box from then on, and keeps it for as long as
//!    it likes: the publisher never touches a value after it has been exchanged in.
//! 3. A mailbox that is dropped drops the slot, which drops what is in it (see `Slot`).
//!
//! So a `Box::from_raw` happens once for each `Box::into_raw`: by whoever's exchange took the pointer out. Because a
//! pointer is never read through while it is in the slot, a taker that is slow, or stopped, harms nothing, and no
//! reclamation scheme is needed (there is no moment at which another thread could still hold a pointer that was
//! freed). The orderings are `AcqRel` on every exchange: the release half publishes the value's construction, the
//! acquire half of the exchange that takes it out sees all of it.

use crate::slot::Slot;

pub(crate) struct Mailbox<T> {
    slot: Slot<T>,
}

impl<T> Mailbox<T> {
    pub(crate) const fn new() -> Mailbox<T> {
        Mailbox { slot: Slot::new() }
    }

    /// The two ends of the mailbox. They borrow it, so there is only one pair of them until both are gone.
    pub(crate) fn split(&mut self) -> (Publisher<'_, T>, Taker<'_, T>) {
        (Publisher { slot: &self.slot }, Taker { slot: &self.slot })
    }
}

/// The end that puts values in.
pub(crate) struct Publisher<'a, T> {
    slot: &'a Slot<T>,
}

impl<T> Publisher<'_, T> {
    /// Makes `value` the one the taker finds next, and drops the one it displaced, if the taker had not taken it.
    pub(crate) fn publish(&mut self, value: Box<T>) {
        drop(self.slot.put(value));
    }
}

/// The end that takes values out.
pub(crate) struct Taker<'a, T> {
    slot: &'a Slot<T>,
}

impl<T> Taker<'_, T> {
    /// The newest value published since the last time, if there is one: the caller owns it from here.
    pub(crate) fn take(&mut self) -> Option<Box<T>> {
        self.slot.take()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
    use std::thread;

    use super::*;

    /// A numbered value that counts its own drops, in the table that has a count for each number.
    struct Numbered<'a> {
        number: usize,
        drops: &'a [AtomicU8],
    }

    impl Drop for Numbered<'_> {
        fn drop(&mut self) {
            self.drops[self.number].fetch_add(1, Ordering::Relaxed);
        }
    }

    fn table(n: usize) -> Vec<AtomicU8> {
        (0..n).map(|_| AtomicU8::new(0)).collect()
    }

    fn dropped(drops: &[AtomicU8]) -> Vec<u8> {
        drops.iter().map(|d| d.load(Ordering::Relaxed)).collect()
    }

    #[test]
    fn the_taker_finds_the_newest_value_once() {
        let drops = table(3);
        let mut mailbox = Mailbox::new();
        let (mut publisher, mut taker) = mailbox.split();
        assert!(taker.take().is_none());
        publisher.publish(Box::new(Numbered { number: 0, drops: &drops }));
        publisher.publish(Box::new(Numbered { number: 1, drops: &drops }));
        assert_eq!(dropped(&drops), [1, 0, 0], "the second displaced the first, which the publisher dropped");
        let newest = taker.take().expect("the newest value");
        assert_eq!(newest.number, 1);
        assert!(taker.take().is_none(), "taken once");
        publisher.publish(Box::new(Numbered { number: 2, drops: &drops }));
        assert_eq!(dropped(&drops), [1, 0, 0], "a value that was taken is the taker's, not displaced");
        drop(newest);
        assert_eq!(dropped(&drops), [1, 1, 0]);
    }

    #[test]
    fn a_mailbox_that_is_dropped_frees_what_is_left_in_it() {
        let drops = table(2);
        {
            let mut mailbox = Mailbox::new();
            let (mut publisher, _taker) = mailbox.split();
            publisher.publish(Box::new(Numbered { number: 0, drops: &drops }));
            publisher.publish(Box::new(Numbered { number: 1, drops: &drops }));
        }
        assert_eq!(dropped(&drops), [1, 1]);
    }

    #[test]
    fn two_threads_publishing_and_taking_drop_every_value_once_and_take_each_at_most_once() {
        const VALUES: usize = 300_000;
        let drops = table(VALUES);
        let (done, taken) = (AtomicBool::new(false), AtomicUsize::new(0));
        let mut mailbox = Mailbox::new();
        let (mut publisher, mut taker) = mailbox.split();
        thread::scope(|scope| {
            scope.spawn(|| {
                for number in 0..VALUES {
                    publisher.publish(Box::new(Numbered { number, drops: &drops }));
                }
                done.store(true, Ordering::Release);
            });
            scope.spawn(|| {
                let mut last = None;
                loop {
                    // Read the flag before the slot: whatever was published before the flag was set is seen by the take.
                    let finished = done.load(Ordering::Acquire);
                    match taker.take() {
                        Some(value) => {
                            assert!(last < Some(value.number), "values arrive in the order they were published, once each");
                            last = Some(value.number);
                            taken.fetch_add(1, Ordering::Relaxed);
                        }
                        None if finished => break,
                        None => thread::yield_now(),
                    }
                }
                assert_eq!(last, Some(VALUES - 1), "the newest value is never lost");
            });
        });
        drop(mailbox);
        assert!(taken.load(Ordering::Relaxed) >= 1);
        assert!(dropped(&drops).iter().all(|&n| n == 1), "every value is dropped exactly once, taken or displaced");
    }
}
