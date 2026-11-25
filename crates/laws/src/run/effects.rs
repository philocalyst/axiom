//! What a fire of a law leaves, as counts and as things to say, and what has been said already.
//!
//! A law is asked about an occasion and returns its [`Effects`]: what it counts, what it owes, what it compared, what it
//! broke, what it could not figure. Those are turned into counts and into [`Say`]s: a diagnostic, an obligation, a
//! reading. Nothing is said as it is made. The fires of a stratum are made apart, and what they leave is put in order
//! first; a [`Say`] is the diagnostic or the entry already made, and the run only has to put it where it belongs.
//! [`Told`] is what a law has said of itself, so that it says it once: a requirement broken is reported once a window, a
//! figure that could not be had once for the year and the reason. All of it is a law's own, and so a law's component
//! can keep it; the one thing that is not a law's, a figure taken from an earlier year's row, is for the run to say.

use std::collections::HashSet;

use axiom_engine::Place;
use axiom_syntax::{Code, Diagnostic, Span};

use super::{Moment, Shared, window};
use crate::eval::Effects;
use crate::ir::{LawId, Sym, Trigger};
use crate::outcome::{Owed, Reading};
use crate::tally::{Count, Pos};
use crate::value::Fault;

/// A violation is identified by its law, step and subject, and the window it was found in: the year, or the month for
/// a law that runs each month.
type Reported = (LawId, u32, Place, axiom_core::Day);

/// One thing a fire left to say, in the order the fires came.
pub(super) enum Say {
    Diagnostic(Diagnostic),
    Owed(Owed),
    Consumed(crate::assets::Consumed),
    /// What a requirement compared last: later readings of the same law, step, subject and year replace it.
    Reading(Reading),
    /// A figure taken from an earlier year's row: param, the year asked, keys, the year used.
    Stale { param: u32, asked: i32, keys: [Option<Sym>; 3], used: i32 },
}

/// A [`Say`], and where in the order of firing it was made.
pub(super) struct Item {
    pub at: Pos,
    pub said: Say,
}

/// What a law has said of itself.
#[derive(Default)]
pub(super) struct Told {
    reported: HashSet<Reported>,
    /// The `always` conditions that do not hold now: one is reported when it breaks, and again only after it held.
    failing: HashSet<(LawId, u32, Place)>,
    faulted: HashSet<(LawId, String, i32)>,
    /// The parts a law consumed more from than they had, by law, asset and part: said once.
    pub overdrawn: HashSet<(LawId, usize, usize)>,
}

impl Shared<'_> {
    /// What the effects of a law asked about `subject` at `moment` come to: the counts it made, mirrored where a member's
    /// count is the household's too, and what is to be said, each in the order it was made.
    pub(super) fn settle(&self, told: &mut Told, law: LawId, subject: Place, moment: Moment, effects: Effects) -> (Vec<Count>, Vec<Say>) {
        let l = self.laws.law(law);
        let owner = self.owner_for(l, subject);
        // What a law counts from flows, or from the parts of an asset, is dated; a closing's counts come from other tallies.
        let closing = !l.trigger.on_flows() && l.consumes().is_none();
        let mut counts = Vec::new();
        for &(tally, amount) in &effects.counts {
            let count = Count { law, subject, owner, row: moment.row, gain: moment.gain, day: moment.day, year: moment.year, tally, amount, closing };
            counts.push(count);
            counts.extend(self.house(&count).map(|house| Count { owner: house, ..count }));
            counts.extend(self.attributed(&count).map(|person| Count { owner: person, ..count }));
        }
        let mut says = Vec::new();
        for o in &effects.owes {
            says.push(Say::Owed(Owed {
                owner: self.resident.place,
                year: moment.year,
                law,
                name: self.laws.sym(o.name).to_owned(),
                to: o.to,
                amount: o.amount,
                due: o.due,
                penalty: o.penalty,
                row: moment.row,
            }));
            if o.penalty {
                says.push(Say::Diagnostic(self.priced(law, moment, o)));
            }
        }
        for (step, bound) in &effects.readings {
            let reading = Reading { law, step: *step as u32, subject, owner, year: moment.year, counted: bound.counted, limit: bound.limit, floor: bound.floor, day: moment.day };
            says.push(Say::Reading(reading));
        }
        if l.trigger == Trigger::Always {
            // A condition that holds again is a new episode when it next breaks.
            let broken: Vec<u32> = effects.violations.iter().map(|v| v.step as u32).collect();
            told.failing.retain(|&(failed, step, place)| (failed, place) != (law, subject) || broken.contains(&step));
        }
        for v in &effects.violations {
            let step = v.step as u32;
            let fresh = match l.trigger {
                Trigger::Always => told.failing.insert((law, step, subject)),
                trigger => told.reported.insert((law, step, subject, window(trigger, moment))),
            };
            if fresh {
                says.push(Say::Diagnostic(self.violation(law, subject, moment, v)));
            }
        }
        for (span, fault) in &effects.faults {
            says.extend(self.fault(told, law, moment.year, *span, *fault).map(Say::Diagnostic));
        }
        says.extend(effects.stale.iter().map(|&(param, asked, keys, used)| Say::Stale { param, asked, keys, used }));
        (counts, says)
    }

    /// A step that could not be figured, said once for the law, the year and the reason.
    pub(super) fn fault(&self, told: &mut Told, law: LawId, year: i32, span: Span, fault: Fault) -> Option<Diagnostic> {
        let text = self.fault_text(fault);
        if !told.faulted.insert((law, text.clone(), year)) {
            return None;
        }
        let l = self.laws.law(law);
        let d = Diagnostic::warning(Code::Figure, format!("law `{}` could not be figured for {year}: {text}", l.name))
            .at(l.at.file, span, "this step was skipped")
            .with(l.at.file, l.at.span, format!("law `{}` of {}", l.name, self.laws.system_name(l.system)));
        Some(match fault {
            Fault::Unset { place, slot } => d.help(self.unset_help(place, slot)),
            _ => d,
        })
    }
}
