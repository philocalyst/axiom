//! A fixed ring of slots that carries every value, in order, from one thread to another: the reader of stdin hands
//! the request thread its messages through it.
//!
//! Unlike a mailbox nothing may be displaced, so a full ring refuses a value and the sender waits. The ring is a row of
//! slots, and the slots' own state is the only thing the two sides share: the sender fills them in order, each only if
//! it is empty, and the receiver empties them in the same order. Each side keeps its own place in the row (there is no
//! shared head and tail to agree on), which is sound because there is one sender and one receiver, held to it as
//! `Mailbox` holds its ends: `split` borrows the ring mutably, and neither end can be cloned.
//!
//! The slot the receiver is looking at is empty exactly when everything the sender has sent has been received: the
//! sender fills slot `i + 1` only after slot `i`, so an empty slot never has a full one behind it that is ahead of its
//! turn. A full slot in front of the sender means it has gone all the way round and the receiver has not caught up.
//! Ownership of each value is that of `Slot`: the exchange that stores it hands it over to the exchange that takes it.

use crate::slot::Slot;

pub(crate) struct Ring<T, const N: usize> {
    slots: [Slot<T>; N],
}

impl<T, const N: usize> Ring<T, N> {
    pub(crate) const fn new() -> Ring<T, N> {
        const { assert!(N > 0, "a ring has a slot") };
        Ring { slots: [const { Slot::new() }; N] }
    }

    /// The two ends of the ring. They borrow it, so there is only one pair of them until both are gone.
    pub(crate) fn split(&mut self) -> (Sender<'_, T, N>, Receiver<'_, T, N>) {
        (Sender { slots: &self.slots, next: 0 }, Receiver { slots: &self.slots, next: 0 })
    }
}

/// The end that sends.
pub(crate) struct Sender<'a, T, const N: usize> {
    slots: &'a [Slot<T>; N],
    /// The slot the next value goes in.
    next: usize,
}

impl<T, const N: usize> Sender<'_, T, N> {
    /// Sends `value`, or gives it back if the ring is full.
    pub(crate) fn send(&mut self, value: T) -> Result<(), T> {
        match self.slots[self.next].fill(Box::new(value)) {
            Ok(()) => {
                self.next = (self.next + 1) % N;
                Ok(())
            }
            Err(value) => Err(*value),
        }
    }
}

/// The end that receives.
pub(crate) struct Receiver<'a, T, const N: usize> {
    slots: &'a [Slot<T>; N],
    /// The slot the next value comes out of.
    next: usize,
}

impl<T, const N: usize> Receiver<'_, T, N> {
    /// The oldest value that has been sent and not received, if there is one.
    pub(crate) fn receive(&mut self) -> Option<T> {
        let value = self.slots[self.next].take()?;
        self.next = (self.next + 1) % N;
        Some(*value)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU8, Ordering};
    use std::thread;

    use super::*;

    #[test]
    fn a_full_ring_refuses_and_values_come_out_in_the_order_they_went_in() {
        let mut ring = Ring::<u32, 3>::new();
        let (mut sender, mut receiver) = ring.split();
        assert_eq!(receiver.receive(), None);
        assert_eq!((sender.send(1), sender.send(2), sender.send(3)), (Ok(()), Ok(()), Ok(())));
        assert_eq!(sender.send(4), Err(4), "full");
        assert_eq!(receiver.receive(), Some(1));
        assert_eq!(sender.send(4), Ok(()), "room for one");
        assert_eq!(sender.send(5), Err(5));
        assert_eq!((receiver.receive(), receiver.receive(), receiver.receive()), (Some(2), Some(3), Some(4)));
        assert_eq!(receiver.receive(), None);
    }

    /// A value that counts its drops.
    #[derive(Debug)]
    struct Counted<'a>(&'a AtomicU8);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn a_ring_that_is_dropped_frees_what_is_left_in_it_and_a_refused_value_comes_back_whole() {
        let (kept, refused) = (AtomicU8::new(0), AtomicU8::new(0));
        {
            let mut ring = Ring::<Counted<'_>, 1>::new();
            let (mut sender, _receiver) = ring.split();
            assert!(sender.send(Counted(&kept)).is_ok());
            let back = sender.send(Counted(&refused)).expect_err("the ring is full");
            assert_eq!(refused.load(Ordering::Relaxed), 0, "given back, not dropped");
            drop(back);
        }
        assert_eq!((kept.load(Ordering::Relaxed), refused.load(Ordering::Relaxed)), (1, 1));
    }

    #[test]
    fn two_threads_send_and_receive_hundreds_of_thousands_of_values_without_loss_or_reorder() {
        const VALUES: usize = 300_000;
        let mut ring = Ring::<usize, 8>::new();
        let (mut sender, mut receiver) = ring.split();
        thread::scope(|scope| {
            scope.spawn(|| {
                for number in 0..VALUES {
                    let mut value = number;
                    while let Err(back) = sender.send(value) {
                        value = back;
                        thread::yield_now();
                    }
                }
            });
            scope.spawn(|| {
                for expected in 0..VALUES {
                    loop {
                        match receiver.receive() {
                            Some(number) => {
                                assert_eq!(number, expected);
                                break;
                            }
                            None => thread::yield_now(),
                        }
                    }
                }
            });
        });
    }
}
