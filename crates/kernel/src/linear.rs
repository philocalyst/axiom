//! Exact sparse affine constraints. Both journal inference and compound-flow
//! balance targets use this cold solver; ordinary known transfers bypass it.
use crate::Money;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
use std::collections::BTreeMap;
type Rational = BigRational;
#[derive(Default, Clone)]
pub(crate) struct Equation {
    pub terms: BTreeMap<usize, Rational>,
    pub value: Rational,
}
pub(crate) fn rational(n: Money) -> Rational {
    Rational::new(
        BigInt::from(n.mantissa()),
        BigInt::from(10_u32).pow(n.scale()),
    )
}
pub(crate) fn add_term(terms: &mut BTreeMap<usize, Rational>, key: usize, value: Rational) {
    let entry = terms.entry(key).or_default();
    *entry += value;
    if entry.is_zero() {
        terms.remove(&key);
    }
}
pub(crate) fn quantum(n: Rational, precision: u32) -> Option<Money> {
    let scaled = n * Rational::from_integer(BigInt::from(10_u32).pow(precision));
    if !scaled.is_integer() {
        return None;
    }
    Money::try_from_i128_with_scale(scaled.to_integer().to_i128()?, precision).ok()
}
pub(crate) fn solve_controlled(
    rows: Vec<Equation>,
    variables: usize,
    precision: u32,
    control: impl axiom_syntax::Control + Copy,
) -> Vec<Result<Money, &'static str>> {
    let mut pivots = BTreeMap::<usize, Equation>::new();
    let mut inconsistent = false;
    for mut row in rows {
        if control.cancelled() {
            return Vec::new();
        }
        loop {
            if control.cancelled() {
                return Vec::new();
            }
            let Some((&column, coefficient)) = row.terms.first_key_value() else {
                if !row.value.is_zero() {
                    inconsistent = true;
                }
                break;
            };
            let coefficient = coefficient.clone();
            if let Some(pivot) = pivots.get(&column) {
                for (&key, value) in &pivot.terms {
                    if control.cancelled() {
                        return Vec::new();
                    }
                    add_term(&mut row.terms, key, -(value * &coefficient));
                }
                row.value -= &pivot.value * &coefficient;
            } else {
                for value in row.terms.values_mut() {
                    if control.cancelled() {
                        return Vec::new();
                    }
                    *value /= &coefficient;
                }
                row.value /= &coefficient;
                pivots.insert(column, row);
                break;
            }
        }
        // An inconsistent assertion is not a license to pick a nearby answer.
        // The ledger will also show the actual/expected assertion difference.
        // Check fully reduced rows before they are moved into the pivot map.
        if pivots.len() > variables {
            inconsistent = true;
        }
    }
    let mut values = BTreeMap::<usize, Rational>::new();
    for (&column, row) in pivots.iter().rev() {
        if control.cancelled() {
            return Vec::new();
        }
        let mut value = row.value.clone();
        let mut complete = true;
        for (&other, coefficient) in &row.terms {
            if control.cancelled() {
                return Vec::new();
            }
            if other == column {
                continue;
            }
            if let Some(known) = values.get(&other) {
                value -= coefficient * known;
            } else {
                complete = false;
                break;
            }
        }
        if complete {
            values.insert(column, value);
        }
    }
    (0..variables).map(|column| {
        if inconsistent { Err("balance equations disagree") }
        else if let Some(value) = values.remove(&column) {
            quantum(value, precision).ok_or("inferred amount is not an exact multiple of the commodity's quantum")
        } else { Err("amount is underdetermined: state it or add an independent balance assertion; a cycle cannot choose its own amounts") }
    }).collect()
}
