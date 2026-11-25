//! What the laws say: a requirement broken, a penalty priced, a figure that could not be had.

use axiom_core::Qty;
use axiom_engine::Place;
use axiom_syntax::{Code, Diagnostic, Span};

use super::{LawId, Moment, Shared};
use crate::assets::PartKind;
use crate::eval::{Bound, OweOut, Violation};
use crate::ir::{Law, Sym, Trigger};
use crate::value::{Fault, Miss};

impl Shared<'_> {
    fn show(&self, q: Qty) -> String {
        self.book.show(q, self.book.base)
    }

    /// A `require` or `warn` that did not hold: what it compared, where it was found, and the law that says so.
    pub(super) fn violation(&self, law: LawId, subject: Place, moment: Moment, v: &Violation) -> Diagnostic {
        let l = self.laws.law(law);
        let (headline, label) = self.wording(l, subject, moment, v);
        let d = if v.warn { Diagnostic::warning(Code::Warn, headline) } else { Diagnostic::error(Code::Require, headline) };
        let law_label = format!("law `{}` of {}", l.name, self.laws.system_name(l.system));
        let d = match moment.at {
            Some(at) => d.at(at.file, at.span, label).with(l.at.file, l.at.span, law_label),
            None => {
                // Nothing written caused it: the law is where it is found, and the subject is what it was found for.
                let (who, declared) = (self.book.place_name(subject), self.book.places[subject.0 as usize].declared);
                d.at(l.at.file, l.at.span, format!("{law_label}, checked for {who} on {}", moment.day)).with(declared.file, declared.span, format!("{who} is declared here"))
            }
        };
        self.explained(d, l)
    }

    /// The headline of a broken requirement, with the figures it compared, and the label for the flow that broke it.
    fn wording(&self, l: &Law, subject: Place, moment: Moment, v: &Violation) -> (String, String) {
        let (day, year, who) = (moment.day, moment.year, self.book.place_name(subject));
        let message = v.message.clone().unwrap_or_else(|| format!("law `{}` does not hold", l.name));
        match (v.reading, v.found) {
            (Some(Bound { counted, limit, floor: false }), _) => {
                let (counted_text, limit_text) = (self.show(counted), self.show(limit));
                let headline = format!("{message}: {counted_text} of {limit_text} in {year}");
                let label = format!("this took {who}'s {year} total to {counted_text}, over {limit_text}");
                if counted > limit {
                    let over = self.show(counted - limit);
                    (format!("{headline}, {over} over"), format!("{label} by {over}"))
                } else {
                    (headline, label)
                }
            }
            (Some(Bound { counted, limit, floor: true }), _) => {
                let (counted_text, limit_text) = (self.show(counted), self.show(limit));
                let headline = format!("{message}: {counted_text} against a minimum of {limit_text} in {year}");
                let label = format!("{who}'s {year} total stood at {counted_text} on {day}, short of {limit_text}");
                if counted < limit { (format!("{headline}, short by {}", self.show(limit - counted)), label) } else { (headline, label) }
            }
            (None, Some(found)) if !found.is_zero() => (format!("{message}: {}", self.show(found)), format!("{who} stood at {} on {day}", self.show(found))),
            _ => {
                let broke = match (l.trigger, moment.row) {
                    (Trigger::Spend, Some(row)) => format!("this spent {who}'s money on #{}", self.book.purpose_name(self.book.flows.purpose[row as usize])),
                    _ => format!("this broke `{}` for {who}", l.name),
                };
                (format!("{message} on {day}"), broke)
            }
        }
    }

    /// A penalty a requirement priced instead of failing: owed with the return, said so it is not a surprise.
    pub(super) fn priced(&self, law: LawId, moment: Moment, o: &OweOut) -> Diagnostic {
        let l = self.laws.law(law);
        let owed = format!("{} owed to {} as {}, due {}", self.show(o.amount), self.book.place_name(o.to), self.laws.sym(o.name), o.due);
        let mut d = Diagnostic::note(Code::Priced, o.message.as_ref().map_or_else(|| owed.clone(), |m| format!("{m}: {owed}")));
        if let Some(at) = moment.at {
            d = d.at(at.file, at.span, format!("this priced it, in {}", moment.year));
        }
        d = d.with(l.at.file, l.at.span, format!("law `{}` of {}", l.name, self.laws.system_name(l.system)));
        self.explained(d, l)
    }

    /// A `consume` that asked for more basis than its part had left, so that it took what there was.
    pub(super) fn exhausted(&self, law: LawId, (asset, part): (usize, usize), span: Span, (wanted, taken): (Qty, Qty)) -> Diagnostic {
        let l = self.laws.law(law);
        let held = &self.assets.held[asset];
        let bought = held.parts[part];
        let what = match bought.kind {
            PartKind::Acquisition => "the purchase".to_owned(),
            PartKind::Improvement => format!("the improvement in service on {}", bought.day),
        };
        let who = self.book.place_name(held.place);
        let d = Diagnostic::error(Code::Consume, format!("law `{}` consumes {} of {what} of {who}, which had {} of its basis left", l.name, self.show(wanted), self.show(taken)))
            .at(l.at.file, span, "this takes more than is left")
            .with(l.at.file, l.at.span, format!("law `{}` of {}", l.name, self.laws.system_name(l.system)))
            .note_that(format!("{what} cost {}, and the laws had already consumed {} of it", self.show(bought.cost), self.show(bought.cost - taken)));
        self.explained(d, l)
    }

    /// What the law's own text says of itself: why it holds, and what to do when it does not.
    fn explained(&self, mut d: Diagnostic, l: &Law) -> Diagnostic {
        if let Some(note) = l.doc.note() {
            d = d.note_that(note.to_owned());
        }
        if let Some(fix) = l.doc.fix() {
            d = d.help(fix.to_owned());
        }
        d
    }

    fn keys_text(&self, keys: [Option<Sym>; 3]) -> String {
        keys.iter().flatten().map(|&k| self.laws.sym(k)).collect::<Vec<_>>().join(" ")
    }

    pub(super) fn fault_text(&self, fault: Fault) -> String {
        match fault {
            Fault::Row { param, year, keys, miss } => {
                let p = self.laws.param(param);
                let keys_text = self.keys_text(keys);
                match miss {
                    Miss::Early(earliest) => format!("no row of `{}` for {}: the earliest is {earliest}", p.name, format!("{year} {keys_text}").trim_end()),
                    Miss::Keys => {
                        let sets: Vec<String> = p.key_sets().iter().map(|s| s.iter().map(|&k| self.laws.sym(k)).collect::<Vec<_>>().join(" ")).collect();
                        format!("no row of `{}` has the keys `{keys_text}`: it has rows for {}", p.name, sets.join(", "))
                    }
                }
            }
            Fault::Unset { place, slot } => format!("`{}` is not set on {}", self.laws.sym(slot), self.book.place_name(place)),
            Fault::Price { unit, day } => format!("no price of {} on {day}", self.book.unit_name(unit)),
            Fault::NoBusiness => "the owner owns no business: declare one, as `entity studio : sole-proprietorship` with `owner me`".to_owned(),
            Fault::Type(s) => s.to_owned(),
            Fault::Unmodelled(s) => format!("{s}; not evaluated here"),
        }
    }

    /// What to write for a slot nobody set: the line, with the type of its value.
    pub(super) fn unset_help(&self, place: Place, slot: Sym) -> String {
        let (who, name) = (self.book.place_name(place), self.laws.sym(slot));
        let declared = self.book.kind_of(place).and_then(|kind| kind.slots.iter().find(|declared| declared.name.0 == slot.0));
        let ty = declared.map_or(String::new(), |declared| format!(", whose value is {}", self.book.show_type(&declared.ty)));
        format!("write `{name} VALUE` under `{who}`{ty}")
    }

    pub(super) fn stale_note(&self, param: u32, asked: i32, keys: [Option<Sym>; 3], used: i32) -> Diagnostic {
        let p = self.laws.param(param);
        Diagnostic::note(
            Code::StaleFigure,
            format!("no row of `{}` for {}: the latest is {used}, and it is used", p.name, [asked.to_string(), self.keys_text(keys)].join(" ").trim_end()),
        )
        .at(p.file, p.at, format!("`{}` of {}", p.name, self.laws.system_name(p.system)))
        .help(format!("add a row for {asked} once the figure is published"))
    }
}
