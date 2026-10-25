//! Borrowed cooperative cancellation. Ordinary callers specialize to Never;
//! interrupted operations return an administrative error and publish no value.
use std::{
    fmt,
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Cancelled;
impl fmt::Display for Cancelled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("analysis cancelled")
    }
}
impl std::error::Error for Cancelled {}

pub trait Control: Sync {
    /// Cancellation stays set for the lifetime of one operation.
    fn cancelled(&self) -> bool;
    #[inline]
    fn checkpoint(&self) -> Result<(), Cancelled> {
        if self.cancelled() {
            Err(Cancelled)
        } else {
            Ok(())
        }
    }
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Never;
impl Control for Never {
    #[inline]
    fn cancelled(&self) -> bool {
        false
    }
}
pub struct Cancellation<'a> {
    callback: &'a (dyn Fn() -> bool + Sync),
    stopped: AtomicBool,
}
impl<'a> Cancellation<'a> {
    pub fn new(callback: &'a (dyn Fn() -> bool + Sync)) -> Self {
        Self {
            callback,
            stopped: AtomicBool::new(false),
        }
    }
}
impl Control for Cancellation<'_> {
    fn cancelled(&self) -> bool {
        if self.stopped.load(Ordering::Relaxed) {
            return true;
        }
        if !(self.callback)() {
            return false;
        }
        self.stopped.store(true, Ordering::Relaxed);
        true
    }
}

impl<C: Control + ?Sized> Control for &C {
    #[inline]
    fn cancelled(&self) -> bool {
        (**self).cancelled()
    }
}
