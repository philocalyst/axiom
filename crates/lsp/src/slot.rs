//! A slot that hands a value from one thread to another without a lock: the only place in the crate that is `unsafe`.
//!
//! A slot holds nothing, or the one `Box` that was last put in it. Every way in or out is a single atomic exchange of
//! the pointer, so at any moment a pointer is in exactly one place: in the slot, or owned (as a `Box`) by the thread
//! whose exchange took it out. Nobody ever looks through a pointer that is in the slot, so there is nothing to protect
//! with hazard pointers or epochs, and nothing to fall out of step: whoever holds the `Box` is the only one who can
//! reach the value.
//!
//! This holds for any number of threads using one slot. The wrappers (`Mailbox`, `Ring`) add what a slot does not say:
//! which threads, and in which order.

use std::marker::PhantomData;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};

pub(crate) struct Slot<T> {
    /// Null, or a pointer that `Box::into_raw` made and nothing has turned back into a `Box` since.
    held: AtomicPtr<T>,
    /// The slot owns the `T` it holds: it can be sent when `T` can, and its drop glue may drop a `T`.
    owns: PhantomData<T>,
}

// SAFETY: sharing a `&Slot<T>` lets any thread exchange boxes through it. An exchange moves a `T` from one thread to
// another and never lends a `&T` (the pointer is not read through while it is in the slot), so no `T` is ever used by
// two threads at once. Moving a `T` between threads is sound exactly when `T: Send`.
unsafe impl<T: Send> Sync for Slot<T> {}

impl<T> Slot<T> {
    pub(crate) const fn new() -> Slot<T> {
        Slot { held: AtomicPtr::new(ptr::null_mut()), owns: PhantomData }
    }

    /// Puts `value` in, whatever is there: the value that was in the slot, if there was one, is the caller's now.
    pub(crate) fn put(&self, value: Box<T>) -> Option<Box<T>> {
        // `AcqRel`: the release half publishes the writes that built `value` to the thread whose exchange takes it out;
        // the acquire half makes the writes that built the displaced value visible here, where it is now owned.
        let displaced = self.held.swap(Box::into_raw(value), Ordering::AcqRel);
        // SAFETY: `displaced` is null, or was stored by an earlier `put` or `fill` from a `Box::into_raw`. The swap
        // removed it from the slot, and a swap returns each stored pointer to exactly one caller, so this is the only
        // owner and the only `from_raw` of it.
        unsafe { reclaim(displaced) }
    }

    /// Puts `value` in if the slot is empty; if it is not, gives `value` back.
    pub(crate) fn fill(&self, value: Box<T>) -> Result<(), Box<T>> {
        let raw = Box::into_raw(value);
        match self.held.compare_exchange(ptr::null_mut(), raw, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => Ok(()),
            // SAFETY: the exchange failed, so `raw` was never stored. It is still the pointer `into_raw` returned a
            // line ago and no other thread has seen it, so rebuilding the box is the one `from_raw` of it.
            Err(_) => Err(unsafe { Box::from_raw(raw) }),
        }
    }

    /// Takes what is in the slot, leaving it empty.
    pub(crate) fn take(&self) -> Option<Box<T>> {
        // SAFETY: as in `put`: the swap removes the pointer from the slot and hands it to this caller alone. `AcqRel`
        // pairs the acquire half with the release half of the exchange that stored it, so the value is seen whole.
        unsafe { reclaim(self.held.swap(ptr::null_mut(), Ordering::AcqRel)) }
    }
}

impl<T> Drop for Slot<T> {
    /// A slot that is dropped frees what is left in it, once: `&mut self` means no exchange is in flight.
    fn drop(&mut self) {
        drop(self.take());
    }
}

/// The box a pointer taken out of a slot stands for, if it is not null.
///
/// # Safety
///
/// `raw` is null, or came from `Box::into_raw` and has not been passed to this function or to `Box::from_raw` since,
/// and nothing else will use it: the caller owns it from here.
unsafe fn reclaim<T>(raw: *mut T) -> Option<Box<T>> {
    // SAFETY: `raw` is not null, and the caller owns it, by this function's contract.
    (!raw.is_null()).then(|| unsafe { Box::from_raw(raw) })
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use super::*;

    /// A value that counts its drops.
    struct Counted<'a>(u32, &'a AtomicUsize);

    impl Drop for Counted<'_> {
        fn drop(&mut self) {
            self.1.fetch_add(1, Ordering::Relaxed);
        }
    }

    #[test]
    fn a_slot_gives_back_what_was_put_in_it_once() {
        let drops = AtomicUsize::new(0);
        let slot = Slot::new();
        assert!(slot.take().is_none());
        assert!(slot.put(Box::new(Counted(1, &drops))).is_none());
        let first = slot.put(Box::new(Counted(2, &drops))).expect("the first value is displaced");
        assert_eq!(first.0, 1);
        assert_eq!(drops.load(Ordering::Relaxed), 0, "a displaced value is the caller's, not dropped");
        drop(first);
        assert_eq!(slot.take().expect("the second value").0, 2);
        assert!(slot.take().is_none(), "taken once");
        assert_eq!(drops.load(Ordering::Relaxed), 2);
    }

    #[test]
    fn fill_only_fills_an_empty_slot_and_gives_the_value_back_otherwise() {
        let drops = AtomicUsize::new(0);
        let slot = Slot::new();
        assert!(slot.fill(Box::new(Counted(1, &drops))).is_ok());
        let back = slot.fill(Box::new(Counted(2, &drops))).expect_err("the slot is full");
        assert_eq!(back.0, 2);
        assert_eq!(slot.take().expect("the first value stayed").0, 1);
        assert!(slot.fill(back).is_ok(), "empty again");
        assert_eq!(drops.load(Ordering::Relaxed), 1, "only the first was dropped");
    }

    #[test]
    fn a_slot_that_is_dropped_frees_what_is_left_in_it_once() {
        let drops = AtomicUsize::new(0);
        drop(Slot::<Counted<'_>>::new());
        let slot = Slot::new();
        assert!(slot.put(Box::new(Counted(1, &drops))).is_none());
        drop(slot);
        assert_eq!(drops.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn a_slot_can_be_shared_when_its_value_can_be_sent() {
        fn shared<T: Sync>() {}
        shared::<Slot<String>>();
        shared::<Slot<Box<[u8]>>>();
    }
}
