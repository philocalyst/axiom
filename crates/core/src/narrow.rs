//! Narrowing: inference as intersection of finite types (DESIGN §2.4).
//!
//! Once a book is compiled, every set something may be drawn from is finite and densely numbered: the places, the
//! entities, the lots of a position, the claims open with a party. So a *type* over one of them is a set of numbers,
//! and the questions inference asks are set operations on machine words:
//!
//! * a refinement is an intersection: one `AND` per 64 candidates;
//! * `a <: b` is `a & !b == 0`;
//! * how many inhabit a type is a popcount, and the one that does, if one does, is a trailing-zero count.
//!
//! A [`Cascade`] runs refinements in order and stops at the first that leaves exactly one candidate: an account
//! inferred from its party, a lot from its acquisition date, a claim from its code, then its exact amount, then its
//! age. If the refinements run out with several left, the caller has a policy (FIFO takes the lowest rank) or an
//! ambiguity to report, with every candidate named. Nothing is ever picked because it came first in a file.

/// A set of up to `64 × W` numbered candidates, one bit each.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Bits {
    words: Box<[u64]>,
}

impl Bits {
    /// The empty set over `len` candidates.
    pub fn none(len: usize) -> Bits {
        Bits { words: vec![0; len.div_ceil(64)].into() }
    }

    /// Every one of `len` candidates.
    pub fn all(len: usize) -> Bits {
        let mut bits = Bits::none(len);
        bits.words.fill(!0);
        if !len.is_multiple_of(64)
            && let Some(last) = bits.words.last_mut()
        {
            *last = (1u64 << (len % 64)) - 1;
        }
        bits
    }

    /// The candidates for which `keep` holds: a refinement written as a predicate.
    pub fn from_fn(len: usize, mut keep: impl FnMut(usize) -> bool) -> Bits {
        let mut bits = Bits::none(len);
        for i in 0..len {
            if keep(i) {
                bits.insert(i);
            }
        }
        bits
    }

    pub fn insert(&mut self, i: usize) {
        self.words[i / 64] |= 1 << (i % 64);
    }

    pub fn contains(&self, i: usize) -> bool {
        self.words.get(i / 64).is_some_and(|w| w >> (i % 64) & 1 == 1)
    }

    /// `self ∩ other`, in place.
    pub fn and(&mut self, other: &Bits) {
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a &= b;
        }
    }

    /// `self ∪ other`, in place.
    pub fn or(&mut self, other: &Bits) {
        for (a, b) in self.words.iter_mut().zip(&other.words) {
            *a |= b;
        }
    }

    /// `self ⊆ other`: every candidate of `self` is one of `other`.
    pub fn within(&self, other: &Bits) -> bool {
        self.words.iter().zip(&other.words).all(|(a, b)| a & !b == 0)
    }

    pub fn count(&self) -> u32 {
        self.words.iter().map(|w| w.count_ones()).sum()
    }

    /// The one candidate, if exactly one remains.
    pub fn unique(&self) -> Option<usize> {
        (self.count() == 1).then(|| self.first().expect("one candidate"))
    }

    /// The lowest-numbered candidate: the policy "first by rank", when ranks are the numbering.
    pub fn first(&self) -> Option<usize> {
        self.words.iter().enumerate().find(|(_, w)| **w != 0).map(|(i, w)| i * 64 + w.trailing_zeros() as usize)
    }

    pub fn iter(&self) -> impl Iterator<Item = usize> + '_ {
        self.words.iter().enumerate().flat_map(|(i, &w)| {
            let mut w = w;
            std::iter::from_fn(move || {
                (w != 0).then(|| {
                    let bit = w.trailing_zeros() as usize;
                    w &= w - 1;
                    i * 64 + bit
                })
            })
        })
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }
}

/// What narrowing came to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Narrowed {
    /// Exactly one candidate fits, and the step that left it alone.
    One { candidate: usize, by: usize },
    /// Nothing fits at all, after the step that emptied the set.
    None { by: usize },
    /// Every refinement was applied and several remain: a policy decides, or the ambiguity is reported.
    Many(Bits),
}

/// One refinement of a cascade.
///
/// A `Must` is a constraint: what it leaves is what may be, and if it leaves nothing, nothing fits, which is said
/// ("the code names no open claim"). A `Prefer` is a default, as CUE's `*a | b` is: it narrows to what it leaves when
/// it leaves something, and otherwise passes the candidates on untouched ("no claim carries the payment's code, so
/// the code says nothing about which"). Either may be absent, when the case gives it nothing to test.
#[derive(Clone, Copy, Debug)]
pub enum Step<'a> {
    Must(&'a Bits),
    Prefer(&'a Bits),
}

/// Refinements applied in order, stopping at the first that leaves one candidate. Nothing is picked because it came
/// first in a file: if several remain when the steps run out, the caller's policy decides (the oldest, by rank), or
/// the ambiguity is reported with every candidate named.
pub struct Cascade {
    candidates: Bits,
}

impl Cascade {
    pub fn new(candidates: Bits) -> Cascade {
        Cascade { candidates }
    }

    pub fn run<'a>(mut self, steps: impl IntoIterator<Item = Option<Step<'a>>>) -> Narrowed {
        if let Some(one) = self.candidates.unique() {
            return Narrowed::One { candidate: one, by: 0 };
        }
        if self.candidates.is_empty() {
            return Narrowed::None { by: 0 };
        }
        for (i, step) in steps.into_iter().enumerate() {
            let by = i + 1;
            match step {
                None => continue,
                Some(Step::Must(bits)) => self.candidates.and(bits),
                Some(Step::Prefer(bits)) => {
                    let mut narrowed = self.candidates.clone();
                    narrowed.and(bits);
                    if narrowed.is_empty() {
                        continue;
                    }
                    self.candidates = narrowed;
                }
            }
            match self.candidates.count() {
                0 => return Narrowed::None { by },
                1 => return Narrowed::One { candidate: self.candidates.first().expect("one"), by },
                _ => {}
            }
        }
        Narrowed::Many(self.candidates)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sets_over_many_words() {
        let evens = Bits::from_fn(130, |i| i % 2 == 0);
        let thirds = Bits::from_fn(130, |i| i % 3 == 0);
        let mut both = evens.clone();
        both.and(&thirds);
        assert_eq!(both.iter().take(4).collect::<Vec<_>>(), [0, 6, 12, 18]);
        assert!(both.within(&evens) && !evens.within(&both));
        assert_eq!(Bits::all(130).count(), 130);
        assert_eq!(Bits::from_fn(130, |i| i == 129).unique(), Some(129));
    }

    #[test]
    fn a_claim_is_settled_by_code_then_amount_then_age() {
        // Four open claims with a party. A payment names no code, matches two by amount; age decides by policy.
        let open = Bits::all(4);
        let by_amount = Bits::from_fn(4, |i| i == 1 || i == 3);
        match Cascade::new(open.clone()).run([None, Some(Step::Prefer(&by_amount))]) {
            Narrowed::Many(left) => assert_eq!(left.first(), Some(1), "oldest first is the policy"),
            other => panic!("{other:?}"),
        }
        let by_code = Bits::from_fn(4, |i| i == 2);
        assert_eq!(Cascade::new(open.clone()).run([Some(Step::Prefer(&by_code))]), Narrowed::One { candidate: 2, by: 1 });
        // A code no claim carries is a default with nothing to choose: amount and age still decide.
        let nobody = Bits::none(4);
        assert_eq!(Cascade::new(open.clone()).run([Some(Step::Prefer(&nobody)), Some(Step::Prefer(&by_code))]), Narrowed::One { candidate: 2, by: 2 });
        // As a constraint it says that nothing fits.
        assert_eq!(Cascade::new(open).run([Some(Step::Must(&nobody))]), Narrowed::None { by: 1 });
    }
}
