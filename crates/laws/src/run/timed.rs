//! Laws that are judged on a day rather than on a flow: `by`, `each month`, `each year`, and the closing.
//!
//! None of them needs a subscription or an agenda (DESIGN §2.7). A `by` law names its day; an `each` law's days are the
//! ends of the months or years from the first flow to the horizon. Each of those days is a point on a line, so the laws
//! are laid out in the order of the days, and within a day in the order of what they read, and then asked once each,
//! over the tallies as they stood that day.
//!
//! These stay in order, and on one thread. They are few (a law for each deadline, a day each month or year), and what
//! they count is read by the laws after them: a closing reads the tallies the `each` laws counted, and an `each` law
//! counts what a later closing reads, so each has to see exactly what the laws before it left.

use axiom_core::Day;
use axiom_engine::Place;
use axiom_model::Period;
use axiom_syntax::Span;

use super::{Moment, Run, Shared};
use crate::depreciation::Over;
use crate::eval::{Eval, Occasion, Sight};
use crate::ir::{Law, LawId, Trigger};
use crate::value::{Fault, Val};

impl Run<'_> {
    /// Runs `law` for `subject` on the occasion, from its step `first`, and applies what it leaves.
    pub(super) fn fire(&mut self, law: LawId, subject: Place, moment: Moment, occ: Occasion, waived: bool, first: usize) {
        let l = self.laws.law(law);
        let owner = self.shared.owner_for(l, subject);
        let sight = Sight { book: self.book, laws: self.laws, store: &self.store, held: &self.shared.held, sourcing: &self.shared.sourcing };
        let mut eval = Eval::new(sight, l, owner, subject, (moment.day, moment.year), occ);
        eval.waived = waived;
        eval.first = first;
        eval.asof = (!l.trigger.on_flows()).then_some(moment.day);
        let effects = eval.fire();
        let (counts, says) = self.shared.settle(&mut self.told, law, subject, moment, effects);
        counts.into_iter().for_each(|count| self.store.add(count));
        says.into_iter().for_each(|say| self.say(say));
    }

    /// A step that could not be figured, said once for the law, the year and the reason.
    fn fault(&mut self, law: LawId, year: i32, span: Span, fault: Fault) {
        self.diagnostics.extend(self.shared.fault(&mut self.told, law, year, span, fault));
    }

    /// The `by` and `each` laws on the days they are set for, up to the horizon.
    pub(super) fn timed(&mut self) {
        // A law that consumes is asked about each part of an asset, in the order of the days ([`super::assets`]).
        let set = (0..self.laws.laws.len()).filter(|&i| matches!(self.laws.laws[i].trigger, Trigger::By | Trigger::Each(_)) && self.laws.laws[i].consumes().is_none()).collect();
        let mut due: Vec<(Day, usize, LawId, Place)> = Vec::new();
        for (rank, law) in self.shared.ranked(set).into_iter().enumerate() {
            let l = self.laws.law(law);
            for subject in self.shared.subjects(l) {
                let days = match l.trigger {
                    Trigger::Each(period) => self.period_ends(period),
                    _ => self.named(law, subject).into_iter().collect(),
                };
                due.extend(days.into_iter().filter(|&d| self.governs(l, d)).map(|d| (d, rank, law, subject)));
            }
        }
        due.sort();
        for (day, _, law, subject) in due {
            let over = match self.laws.law(law).trigger {
                Trigger::Each(period) => Some(Over { first: period.window(day).0, last: day, sold: false }),
                _ => None,
            };
            self.fire(law, subject, Moment::on(day, day.year()), Occasion { over, ..Occasion::default() }, false, 0);
        }
    }

    /// Whether the law is in force on the day: a system's only on the days its residence covers.
    fn governs(&self, law: &Law, day: Day) -> bool {
        (law.owner != crate::ir::Owner::System && !law.extension) || self.shared.resident.governs(law.system, day)
    }

    /// The last day of every month or year from the first flow to the horizon.
    fn period_ends(&self, period: Period) -> Vec<Day> {
        let Some(&first) = self.book.flows.day.first() else { return Vec::new() };
        let mut ends = Vec::new();
        let mut end = period.window(first).1;
        while end <= self.through {
            ends.push(end);
            end = period.window(end.add_days(1)).1;
        }
        ends
    }

    /// The day a `by` law names for its subject, if it names one by the horizon. A subject that does not say (an
    /// optional date nobody wrote) leaves the law with nothing to wait for.
    fn named(&mut self, law: LawId, subject: Place) -> Option<Day> {
        let l = self.laws.law(law);
        let owner = self.shared.owner_for(l, subject);
        let sight = Sight { book: self.book, laws: self.laws, store: &self.store, held: &self.shared.held, sourcing: &self.shared.sourcing };
        let got = Eval::new(sight, l, owner, subject, (self.through, self.through.year()), Occasion::default()).get(l.by?);
        match got {
            Ok(Val::Day(day)) => Some(day).filter(|&d| d <= self.through),
            Ok(_) => {
                self.fault(law, self.through.year(), l.at.span, Fault::Type("`by` takes a date"));
                None
            }
            Err(Fault::Unset { .. }) => None,
            Err(fault) => {
                self.fault(law, self.through.year(), l.at.span, fault);
                None
            }
        }
    }

    /// The day an `each year by` law names for a year, which the expression reads as `year`.
    fn due(&mut self, law: LawId, year: i32) -> Option<Day> {
        let l = self.laws.law(law);
        let owner = self.shared.resident.place;
        let sight = Sight { book: self.book, laws: self.laws, store: &self.store, held: &self.shared.held, sourcing: &self.shared.sourcing };
        let got = Eval::new(sight, l, owner, owner, (Day::from_ymd(year, 1, 1)?, year), Occasion::default()).get(l.by?);
        match got {
            Ok(Val::Day(day)) => Some(day),
            Ok(_) => {
                self.fault(law, year, l.at.span, Fault::Type("`by` takes a date"));
                None
            }
            Err(fault) => {
                self.fault(law, year, l.at.span, fault);
                None
            }
        }
    }

    /// The resident's closing laws, in the order of what they read and write.
    fn closing_order(&self) -> Vec<LawId> {
        let closing = (0..self.laws.laws.len()).filter(|&i| matches!(self.laws.laws[i].trigger, Trigger::Closing { .. } | Trigger::Annual) && self.shared.resident.lives_under(self.laws.laws[i].system)).collect();
        self.shared.ranked(closing)
    }

    /// For each year with anything counted, the closing laws of the systems that governed it, on their days.
    pub(super) fn closings(&mut self) {
        let order = self.closing_order();
        if order.is_empty() {
            return;
        }
        let mut years: Vec<i32> = self.store.keys().map(|k| k.1).collect();
        years.sort_unstable();
        years.dedup();
        let owner = self.shared.resident.place;
        for year in years {
            let mut latest = Day::MIN;
            for &law in &order {
                let l = self.laws.law(law);
                if !self.shared.resident.touches(l.system, year) {
                    continue;
                }
                let on = match l.trigger {
                    Trigger::Closing { month, day } => Day::from_ymd(year + 1, month, day),
                    _ => self.due(law, year),
                };
                let Some(on) = on else { continue };
                latest = latest.max(on);
                if on <= self.through {
                    self.fire(law, owner, Moment::on(on, year), Occasion::default(), false, 0);
                }
            }
            if latest != Day::MIN {
                self.closings.push(crate::outcome::Closing { year, day: latest, ran: latest <= self.through });
            }
        }
    }
}

impl Shared<'_> {
    /// The laws of `left` in the order of what they read and write: ties by declaration order.
    pub(super) fn ranked(&self, mut left: Vec<usize>) -> Vec<LawId> {
        let mut order = Vec::new();
        while !left.is_empty() {
            let ready = left.iter().copied().find(|&b| !left.iter().any(|&a| a != b && self.laws.laws[b].reads.iter().any(|r| self.laws.laws[a].writes.contains(r))));
            let next = ready.unwrap_or(left[0]);
            order.push(LawId(next as u32));
            left.retain(|&i| i != next);
        }
        order
    }
}
