//! A loan's arithmetic, exact.
//!
//! `loan 320_000 USD on 2024-02-20 at 5.875% over 30y` is an annuity: one payment, the same every period, that pays the
//! interest of the period and what is left of it off the principal, so that nothing is owed after the last. With `r`
//! the rate of one period and `n` the number of payments, the payment is `P·r / (1 − (1 + r)⁻ⁿ)`.
//!
//! Everything here is whole numbers, and there are two roundings, each half to even and each once:
//!
//! 1. **the payment**. With `r = a/b` the payment is `P·a·(a+b)ⁿ / (b·((a+b)ⁿ − bⁿ))`, one fraction of whole numbers,
//!    which is worked out in full ([`Big`]; a power of a ratio's parts outgrows every machine word within a few
//!    periods) and rounded to the quantum once, at the end;
//! 2. **each period's interest**: the balance times the rate of a period, to the quantum.
//!
//! The last payment is whatever is left, so rounding never leaves a balance owed after the loan is paid, or one overpaid.

use std::cmp::Ordering;

use axiom_core::{Qty, Ratio};

/// A whole number of any size, least significant limb first, with no zero limb at the end.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Big(Vec<u64>);

impl Big {
    fn from_u128(n: u128) -> Big {
        Big::trimmed(vec![n as u64, (n >> 64) as u64])
    }

    fn trimmed(mut limbs: Vec<u64>) -> Big {
        while limbs.last() == Some(&0) {
            limbs.pop();
        }
        Big(limbs)
    }

    fn mul(&self, other: &Big) -> Big {
        let mut out = vec![0u64; self.0.len() + other.0.len()];
        for (i, &a) in self.0.iter().enumerate() {
            let mut carry = 0u128;
            for (j, &b) in other.0.iter().enumerate() {
                let t = out[i + j] as u128 + a as u128 * b as u128 + carry;
                out[i + j] = t as u64;
                carry = t >> 64;
            }
            out[i + other.0.len()] = carry as u64;
        }
        Big::trimmed(out)
    }

    /// `self` to the `n`th power, by squaring.
    fn pow(&self, mut n: u32) -> Big {
        let (mut base, mut power) = (self.clone(), Big::from_u128(1));
        while n > 0 {
            if n & 1 == 1 {
                power = power.mul(&base);
            }
            base = base.mul(&base);
            n >>= 1;
        }
        power
    }

    /// `self − other`, where `self` is not less.
    fn sub(&self, other: &Big) -> Big {
        let mut out = self.0.clone();
        let mut borrow = false;
        for (i, limb) in out.iter_mut().enumerate() {
            let (d, first) = limb.overflowing_sub(other.0.get(i).copied().unwrap_or(0));
            let (d, second) = d.overflowing_sub(borrow as u64);
            (*limb, borrow) = (d, first || second);
        }
        Big::trimmed(out)
    }
}

impl Ord for Big {
    fn cmp(&self, other: &Big) -> Ordering {
        self.0.len().cmp(&other.0.len()).then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }
}

impl PartialOrd for Big {
    fn partial_cmp(&self, other: &Big) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `n / d` rounded half to even, if it fits in 63 bits. The whole part is found bit by bit: the largest `q` with `q·d ≤ n`.
fn quotient(n: &Big, d: &Big) -> Option<u64> {
    let times = |q: u64| d.mul(&Big::from_u128(q as u128));
    if times(1 << 63) <= *n {
        return None;
    }
    let mut q = 0u64;
    for bit in (0..63).rev() {
        if times(q | 1 << bit) <= *n {
            q |= 1 << bit;
        }
    }
    let rest = n.sub(&times(q));
    let up = match rest.cmp(&d.sub(&rest)) {
        Ordering::Greater => true,
        Ordering::Equal => q & 1 == 1,
        Ordering::Less => false,
    };
    Some(q + up as u64)
}

/// The payment that pays `open` off in `periods` payments at `rate` a period, rounded once to the quantum. None where
/// the arithmetic does not hold: a negative balance or rate, no payments, or a payment too large to count.
pub(crate) fn payment(open: Qty, rate: Ratio, periods: u32) -> Option<Qty> {
    if open.0 < 0 || rate.num < 0 || periods == 0 {
        return None;
    }
    if rate.num == 0 {
        return open.times(Ratio::new(1, periods as i64)?);
    }
    let (a, b) = (rate.num as u128, rate.den as u128);
    let grown = Big::from_u128(a + b).pow(periods);
    let whole = grown.sub(&Big::from_u128(b).pow(periods));
    let n = grown.mul(&Big::from_u128(open.0 as u128 * a));
    let d = whole.mul(&Big::from_u128(b));
    i64::try_from(quotient(&n, &d)?).ok().map(Qty)
}

/// The interest of one period on `open`. A rate of at most one keeps it within the balance, which is within a quantity.
pub(crate) fn interest(open: Qty, rate: Ratio) -> Qty {
    open.times(rate).expect("the interest of a period at a rate of at most one is within the balance")
}

/// What is owed, at what rate a payment, what each payment is and how many are left.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct State {
    pub open: Qty,
    pub rate: Ratio,
    pub payment: Qty,
    pub left: u32,
}

/// What one payment paid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Paid {
    pub interest: Qty,
    pub principal: Qty,
}

impl State {
    /// The loan the day it is made: all of it owed, with the payment that pays it in `payments` payments.
    pub fn start(principal: Qty, rate: Ratio, payments: u32) -> Option<State> {
        Some(State { open: principal, rate, payment: payment(principal, rate, payments)?, left: payments })
    }

    /// A payment falls due: the interest of the period first, then the rest of the payment off the principal. The last
    /// payment is what is left, and a payment that does not cover the interest pays no principal.
    pub fn pay(self) -> (State, Paid) {
        let interest = interest(self.open, self.rate);
        let due = if self.left <= 1 { self.open + interest } else { self.payment };
        let principal = (due - interest).clamp(Qty::ZERO, self.open);
        let open = self.open - principal;
        let left = if open.is_zero() { 0 } else { self.left.saturating_sub(1) };
        (State { open, left, ..self }, Paid { interest, principal })
    }

    /// Principal paid beyond the payment, held to what is owed: the payment stays and the loan ends sooner.
    pub fn prepay(self, amount: Qty) -> State {
        let open = self.open - amount.clamp(Qty::ZERO, self.open);
        let left = if open.is_zero() { 0 } else { self.left_to_clear(open) };
        State { open, left, ..self }
    }

    /// A new rate a payment: the payment is worked out again, to pay what is left in the payments left. A rate whose
    /// payment cannot be worked out changes nothing.
    pub fn rerate(self, rate: Ratio) -> State {
        match payment(self.open, rate, self.left) {
            Some(payment) if self.left > 0 => State { rate, payment, ..self },
            _ => State { rate, ..self },
        }
    }

    /// How many payments of the payment pay off `open`: the first that covers what is owed, by the loan's own
    /// recurrence, which rounds where a payment does. At most the payments there were.
    fn left_to_clear(&self, open: Qty) -> u32 {
        let mut open = open;
        for needed in 1..self.left {
            let interest = interest(open, self.rate);
            if open + interest <= self.payment {
                return needed;
            }
            open -= (self.payment - interest).clamp(Qty::ZERO, open);
        }
        self.left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rate(num: i64, den: i64) -> Ratio {
        Ratio::new(num, den).unwrap()
    }

    /// The payment of a loan at a yearly rate paid monthly.
    fn monthly(principal: i64, yearly: Ratio, months: u32) -> Qty {
        payment(Qty(principal), yearly.checked_mul(rate(1, 12)).unwrap(), months).unwrap()
    }

    #[test]
    fn the_payment_follows_from_the_terms_to_the_cent() {
        // 279,000.00 USD at 6.75% over 30 years: the landlord example's 1,809.59 USD.
        assert_eq!(monthly(27_900_000, rate(675, 10_000), 360), Qty(180_959));
        // 320,000.00 USD at 5.875% over 30 years: the condo's 1,892.92 USD.
        assert_eq!(monthly(32_000_000, rate(5875, 100_000), 360), Qty(189_292));
        // And the family's car, 16,976.91 USD at 4.9% over 30 months.
        assert_eq!(monthly(1_697_691, rate(49, 1000), 30), Qty(60_242));
    }

    #[test]
    fn a_payment_is_rounded_once_and_half_to_even() {
        // No interest: 100.00 over 8 is 12.50; 100.01 over 2 is 50.005, which goes to the even 50.00; 100.03 to 50.02.
        assert_eq!(payment(Qty(10_000), Ratio::ZERO, 8), Some(Qty(1_250)));
        assert_eq!(payment(Qty(10_001), Ratio::ZERO, 2), Some(Qty(5_000)));
        assert_eq!(payment(Qty(10_003), Ratio::ZERO, 2), Some(Qty(5_002)));
        // One period at 1%: the whole balance and the interest, 101.00.
        assert_eq!(payment(Qty(10_000), rate(1, 100), 1), Some(Qty(10_100)));
        // The same, from a balance whose interest is half a quantum: 1.50 at 1% is 0.015, and 1.50 + 0.015 rounds to even.
        assert_eq!(payment(Qty(150), rate(1, 100), 1), Some(Qty(152)));
        assert_eq!(payment(Qty(250), rate(1, 100), 1), Some(Qty(252)));
    }

    #[test]
    fn what_cannot_be_counted_is_none() {
        assert_eq!(payment(Qty(-1), rate(1, 100), 12), None);
        assert_eq!(payment(Qty(100), rate(-1, 100), 12), None);
        assert_eq!(payment(Qty(100), rate(1, 100), 0), None);
    }

    #[test]
    fn interest_is_the_balance_times_the_rate_and_rounds_half_to_even() {
        let r = rate(1, 200);
        assert_eq!([100, 300, 500, 700].map(|open| interest(Qty(open), r)), [Qty(0), Qty(2), Qty(2), Qty(4)]);
    }

    fn paid_off(state: State) -> Vec<(Paid, Qty)> {
        let mut state = state;
        let mut paid = Vec::new();
        while !state.open.is_zero() {
            let (next, p) = state.pay();
            paid.push((p, next.open));
            state = next;
        }
        paid
    }

    #[test]
    fn a_loan_is_paid_off_by_its_last_payment_whatever_rounding_left() {
        for (principal, yearly, months) in [(9_999, rate(4, 100), 7), (3_000_000, rate(5, 100), 36), (32_000_000, rate(6, 100), 360)] {
            let state = State::start(Qty(principal), yearly.checked_mul(rate(1, 12)).unwrap(), months).unwrap();
            let paid = paid_off(state);
            assert_eq!(paid.len(), months as usize);
            assert_eq!(paid.iter().map(|(p, _)| p.principal).sum::<Qty>(), Qty(principal));
            let level = state.payment;
            assert!(paid[..paid.len() - 1].iter().all(|(p, _)| p.interest + p.principal == level));
            let last = paid.last().unwrap().0;
            assert!((last.interest + last.principal - level).0.abs() <= months as i64, "the last payment absorbs the rounding");
        }
    }

    #[test]
    fn the_first_payment_of_the_landlords_loan_splits_as_the_books_have_it() {
        let state = State::start(Qty(27_900_000), rate(675, 10_000).checked_mul(rate(1, 12)).unwrap(), 360).unwrap();
        let (next, paid) = state.pay();
        assert_eq!((paid.interest, paid.principal, next.open), (Qty(156_938), Qty(24_021), Qty(27_875_979)));
    }

    #[test]
    fn a_new_rate_works_the_payment_out_again_over_what_is_left() {
        let state = State::start(Qty(10_000_000), rate(6, 100).checked_mul(rate(1, 12)).unwrap(), 120).unwrap();
        let (state, _) = state.pay();
        let cheaper = state.rerate(rate(3, 100).checked_mul(rate(1, 12)).unwrap());
        assert!(cheaper.payment < state.payment && cheaper.left == state.left);
        assert_eq!(cheaper.payment, payment(state.open, cheaper.rate, state.left).unwrap());
    }

    #[test]
    fn a_prepayment_ends_the_loan_sooner_and_leaves_the_payment_alone() {
        let state = State::start(Qty(1_200_000), rate(1, 100), 12).unwrap();
        let ahead = state.prepay(Qty(600_000));
        assert_eq!((ahead.payment, ahead.open), (state.payment, Qty(600_000)));
        assert!(ahead.left < state.left && ahead.left > 0);
        assert_eq!(paid_off(ahead).len() as u32, ahead.left);
        assert_eq!(state.prepay(Qty(9_000_000)).left, 0, "more than is owed pays it off and no more");
    }
}
