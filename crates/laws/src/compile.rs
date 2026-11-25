//! Compiling a book's laws: scan every source, check every law and param, and settle who lives under what.
//!
//! The checks run in the order that lets each one assume the last: systems and what they `use`, params (shape and
//! values), the names tallies go by (every `tally NAME` line and every `count ... as NAME` in the book, so a law may read
//! one that a later file counts), and only then each law, lowered with all of that in hand: the systems' laws first, then
//! the project's, so that what a system says of a tally is never undone by what a project counts into it. A law with an
//! error is dropped and said so; the rest still run, so one typo does not silence the return.

use std::collections::{HashMap, HashSet};

use axiom_model::{At, Book, Known};
use axiom_syntax::{Code, Diagnostic, Edit, nearest};

use crate::ir::{Counters, Declared, Law, Laws, Origin, Owner, Sym, System, TallyId, Trigger};
use crate::lower::{Lowerer, law_at};
use crate::scan::{self, RawEffect, RawLaw, RawOwner, RawStepKind, RawTally, RawTrigger, Scan};

/// Reads every law and param of the book, checks them, and says what is wrong.
pub fn compile(book: &Book) -> (Laws, Vec<Diagnostic>) {
    let units: HashSet<String> = book.units.iter().map(|u| u.name.clone()).collect();
    let mut scan = scan::scan(book, &units);
    let mut diagnostics = std::mem::take(&mut scan.diagnostics);
    let mut laws = empty(book, &scan);
    crate::params::build(book, &mut laws, std::mem::take(&mut scan.params), &mut diagnostics);
    collect_tallies(&mut laws, &scan.laws);
    declare_tallies(&mut laws, std::mem::take(&mut scan.tallies), &mut diagnostics);
    let raw = std::mem::take(&mut scan.laws);
    let names: Vec<String> = raw.iter().map(|l| l.name.clone()).collect();
    // The project's laws are lowered after every system's, so that a tally a system counts is settled by the system
    // before the project counts into it. The laws keep the order they were written in.
    let systems_first = raw.iter().enumerate().filter(|(_, l)| l.system != Origin::Project).chain(raw.iter().enumerate().filter(|(_, l)| l.system == Origin::Project));
    let mut placed: Vec<usize> = Vec::new();
    for (at, law) in systems_first {
        let before = laws.laws.len();
        lower(book, &mut laws, law, &names, &mut diagnostics);
        if laws.laws.len() > before {
            placed.push(at);
        }
    }
    let mut lowered: Vec<(usize, Law)> = placed.into_iter().zip(std::mem::take(&mut laws.laws)).collect();
    lowered.sort_by_key(|&(at, _)| at);
    laws.laws = lowered.into_iter().map(|(_, law)| law).collect();
    cycles(&laws, &mut diagnostics);
    laws.strata = crate::strata::strata(&laws.laws);
    laws.resident = crate::resident::find(book, &laws);
    (laws, diagnostics)
}

fn empty(book: &Book, scan: &Scan) -> Laws {
    let mut systems: Vec<System> = book.systems().iter().map(|(_, info)| System { name: info.name.clone(), file: None, chain: Vec::new() }).collect();
    for def in &scan.systems {
        systems[def.system.index()].file.get_or_insert(def.file);
    }
    // What each uses, by the model's ids: a name no system has was said by the model already.
    let used = |uses: &scan::Uses| -> Vec<Origin> { uses.iter().filter_map(|(name, _, _)| book.system(name)).map(Origin::System).collect() };
    let mut direct: Vec<Vec<Origin>> = vec![Vec::new(); systems.len()];
    for def in &scan.systems {
        direct[def.system.index()].extend(used(&def.uses));
    }
    let project_uses = used(&scan.project);
    let direct_of = |origin: Origin| match origin {
        Origin::Project => project_uses.clone(),
        Origin::System(id) => direct[id.index()].clone(),
    };
    // The project's `use` lines are those of every file that names no system.
    let chain_of = |origin: Origin| {
        let mut chain = vec![origin];
        let mut queue = vec![origin];
        while let Some(at) = queue.pop() {
            for next in direct_of(at) {
                if !chain.contains(&next) {
                    chain.push(next);
                    queue.insert(0, next);
                }
            }
        }
        chain
    };
    for (id, _) in book.systems().iter() {
        systems[id.index()].chain = chain_of(Origin::System(id));
    }
    let project = System { name: "project".to_owned(), file: None, chain: chain_of(Origin::Project) };
    // The symbol table starts as the book's words, in the book's order, so that `Word(n)` is `Sym(n)`: a slot's value is
    // read from the book by the number a law interned its name as. Words only a law says come after.
    let syms = book.words.clone();
    let sym_ids = syms.iter().enumerate().map(|(i, word)| (word.clone(), Sym(i as u32))).collect();
    Laws {
        project,
        systems,
        laws: Vec::new(),
        params: Vec::new(),
        tallies: Vec::new(),
        tally_ids: HashMap::new(),
        tally_kinds: Vec::new(),
        tally_declared: Vec::new(),
        tally_home: Vec::new(),
        tally_counters: Vec::new(),
        syms,
        sym_ids,
        resident: None,
        strata: Vec::new(),
        asset_kind: book.known(Known::Asset),
        debt_kind: book.known(Known::Debt),
    }
}

/// Gives every tally a number, in the order the systems count them, and a home: the first system that counts it.
fn collect_tallies(laws: &mut Laws, raw: &[RawLaw]) {
    let effects = |law: &RawLaw, f: &mut dyn FnMut(&str, bool)| {
        let dated = !matches!(law.trigger, RawTrigger::Closing { .. } | RawTrigger::Annual(_));
        for step in &law.steps {
            match &step.kind {
                RawStepKind::Effect(RawEffect::Count { name, .. }) => f(&name.0, dated),
                RawStepKind::Require { otherwise, .. } => {
                    for e in otherwise {
                        if let RawEffect::Count { name, .. } = e {
                            f(&name.0, dated);
                        }
                    }
                }
                _ => {}
            }
        }
    };
    // The project's laws last: a tally a project adds to belongs, in a report, with the system that defines it.
    let ordered = raw.iter().filter(|l| l.system != Origin::Project).chain(raw.iter().filter(|l| l.system == Origin::Project));
    for law in ordered {
        let system = law.system;
        effects(law, &mut |name, dated| {
            if laws.tally_id(name).is_none() {
                laws.tally_ids.insert(name.to_owned(), TallyId(laws.tallies.len() as u32));
                laws.tallies.push(name.to_owned());
                laws.tally_kinds.push(None);
                laws.tally_declared.push(None);
                laws.tally_home.push(system);
                laws.tally_counters.push(Counters::Nobody);
            }
            if let Some(id) = laws.tally_id(name) {
                let counters = &mut laws.tally_counters[id.0 as usize];
                *counters = (*counters).max(if dated { Counters::Days } else { Counters::Closings });
            }
        });
    }
}

/// Reads the `tally` lines: each gives its tally the type it holds, the doc above it, and the system that declared it as
/// its home. A tally nobody counts exists from here on, and reads as empty.
///
/// The systems' lines are read before the project's, so that no order of files decides who declared it. A system may
/// declare a tally another counts into, and the other's counts are held to the type declared. A project may declare its
/// own tallies, but not one a system declares or counts: that tally is the system's, and the project counts into it.
/// Declared twice, a tally is an error, unless both lines are the same system's and say the same.
fn declare_tallies(laws: &mut Laws, raw: Vec<RawTally>, diagnostics: &mut Vec<Diagnostic>) {
    let ordered = raw.iter().filter(|t| t.system != Origin::Project).chain(raw.iter().filter(|t| t.system == Origin::Project));
    for tally in ordered {
        let id = laws.tally_id(&tally.name).unwrap_or_else(|| {
            let id = TallyId(laws.tallies.len() as u32);
            laws.tally_ids.insert(tally.name.clone(), id);
            laws.tallies.push(tally.name.clone());
            laws.tally_kinds.push(None);
            laws.tally_declared.push(None);
            laws.tally_home.push(tally.system);
            laws.tally_counters.push(Counters::Nobody);
            id
        });
        let at = At { file: tally.file, span: tally.name_span };
        let remove = vec![Edit { file: tally.file, span: tally.line, text: String::new() }];
        if let Some(first) = laws.declaration(id) {
            if first.system == tally.system && first.quantity == tally.holds {
                continue;
            }
            let same = first.system == tally.system;
            let d = Diagnostic::error(Code::Duplicate, format!("tally `{}` is declared twice", tally.name))
                .at(at.file, at.span, "declared again here")
                .with(first.at.file, first.at.span, "first declared here");
            let d = if same {
                d.help(format!("a tally is declared once: this line says it holds {}, the first says {}", tally.holds.noun(), first.quantity.noun()))
            } else {
                d.help(format!("a tally belongs to one system, {} here: count into it without declaring it", laws.system_name(first.system)))
            };
            diagnostics.push(d.choice("remove this line", remove));
            continue;
        }
        let home = laws.tally_home[id.0 as usize];
        if tally.system == Origin::Project && home != Origin::Project {
            let d = Diagnostic::error(Code::Duplicate, format!("tally `{}` is a tally of {} already", tally.name, laws.system_name(home)))
                .at(at.file, at.span, "declared here by the project")
                .note_that("a system's tally is that system's: its laws are held to what it says, whatever a project declares")
                .help("a project counts into a system's tally without declaring it");
            diagnostics.push(d.choice("remove this line", remove));
            continue;
        }
        laws.tally_declared[id.0 as usize] = Some(Declared { quantity: tally.holds, system: tally.system, at, holds: tally.holds_span, doc: tally.doc.clone() });
        laws.tally_kinds[id.0 as usize] = Some((tally.holds, at));
        laws.tally_home[id.0 as usize] = tally.system;
    }
}

fn lower(book: &Book, laws: &mut Laws, raw: &RawLaw, names: &[String], diagnostics: &mut Vec<Diagnostic>) {
    if let Some(step) = raw.steps.iter().find(|s| matches!(s.kind, RawStepKind::Unmodelled(_))) {
        let RawStepKind::Unmodelled(word) = &step.kind else { unreachable!("the step was found by its kind") };
        let d = Diagnostic::error(Code::NotYet, format!("law `{}` changes lots with `{word}`, which no law of this version can do", raw.name))
            .at(raw.file, step.span, "not read")
            .note_that("rather than leave the law out in silence, the check fails here: what it says is in none of the figures")
            .help("the lots stage owns the lots: write the change in the journal, as the sale or the split it is");
        diagnostics.push(d);
        return;
    }
    let owner = match &raw.owner {
        RawOwner::System => Owner::System,
        RawOwner::Kind(name) => match book.kind(name) {
            Some(k) => Owner::Kind(k),
            None => return,
        },
        RawOwner::Purpose(name) => match book.purpose(name) {
            Some(p) => Owner::Purpose(p),
            None => return,
        },
        RawOwner::Place(name) => match book.place(name) {
            Some(p) => Owner::Place(p),
            None => return,
        },
    };
    let trigger = match &raw.trigger {
        RawTrigger::In => Trigger::In,
        RawTrigger::Out => Trigger::Out,
        RawTrigger::Gain => Trigger::Gain,
        RawTrigger::Flow => Trigger::Flow,
        RawTrigger::Closing { month, day } => Trigger::Closing { month: *month, day: *day },
        RawTrigger::Always => Trigger::Always,
        RawTrigger::Spend => Trigger::Spend,
        RawTrigger::By(_) => Trigger::By,
        RawTrigger::Annual(_) => Trigger::Annual,
        RawTrigger::Each(period) => Trigger::Each(*period),
    };
    if let Some(d) = never_asked(raw, owner, trigger) {
        diagnostics.push(d);
        return;
    }
    if let Some(step) = raw.steps.iter().find(|s| matches!(s.kind, RawStepKind::Consume(_)))
        && !consumes_an_asset(book, owner, trigger)
    {
        diagnostics.push(
            Diagnostic::error(Code::Consume, format!("law `{}` takes basis, which only a law of an asset can do, once each period", raw.name))
                .at(raw.file, step.span, "this takes basis")
                .with(raw.file, raw.name_span, "this law is not asked about the parts of an asset")
                .help("write the law in the kind of the asset, or under the asset, and start it with `each month` or `each year`"),
        );
        return;
    }
    if let Some(step) = raw.steps.iter().find(|s| matches!(s.kind, RawStepKind::Carry { .. }))
        && trigger != Trigger::Gain
    {
        diagnostics.push(
            Diagnostic::error(Code::Carry, format!("law `{}` carries a loss, which only a law that watches gains can do", raw.name))
                .at(raw.file, step.span, "this carries a loss")
                .with(raw.file, raw.name_span, "this law is not asked about a sale")
                .help("start the law with `on gain`"),
        );
        return;
    }
    if let Some((target, span)) = &raw.overrides
        && !names.contains(target) {
            let mut d = Diagnostic::error(Code::UnknownName, format!("no law is called `{target}`")).at(raw.file, *span, format!("`{}` is said to win over it", raw.name));
            for near in nearest(target, names.iter().map(String::as_str)) {
                d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: raw.file, span: *span, text: near.to_owned() }]);
            }
            diagnostics.push(d);
            return;
        }
    if let Some(earlier) = laws.laws.iter().find(|l| l.system == raw.system && l.name == raw.name && l.owner == owner) {
        diagnostics.push(
            Diagnostic::error(Code::Duplicate, format!("law `{}` is declared twice in {}", raw.name, laws.system_name(raw.system)))
                .at(raw.file, raw.name_span, "declared again here")
                .with(earlier.at.file, earlier.at.span, "first declared here"),
        );
        return;
    }
    let chain = laws.system(raw.system).chain.clone();
    let by = match &raw.trigger {
        RawTrigger::By(day) | RawTrigger::Annual(day) => Some(day),
        _ => None,
    };
    let lowered = Lowerer::new(book, laws, raw, &chain, trigger, diagnostics).steps(&raw.steps, by);
    let Some(l) = lowered else { return };
    laws.laws.push(Law {
        name: raw.name.clone(),
        system: raw.system,
        owner,
        extension: raw.extends,
        trigger,
        overrides: raw.overrides.as_ref().map(|(n, _)| n.clone()),
        doc: raw.doc.clone(),
        at: law_at(raw),
        nodes: l.nodes,
        args: l.args,
        matchers: l.matchers,
        steps: l.steps,
        locals: l.locals,
        lets: l.lets,
        by: l.by,
        reads: l.reads,
        writes: l.writes,
    });
}

/// Whether a law is asked about the parts of an asset at the end of each period, which is what a `consume` needs.
fn consumes_an_asset(book: &Book, owner: Owner, trigger: Trigger) -> bool {
    let of_a_thing = match owner {
        Owner::Kind(k) => book.known(Known::Thing).is_some_and(|thing| book.kinds.is_a(k, thing)),
        Owner::Place(p) => book.is_asset(p),
        Owner::System | Owner::Purpose(_) => false,
    };
    of_a_thing && matches!(trigger, Trigger::Each(_))
}

/// A law set on an occasion its owner is never asked about would never run: the error that says so, and where it belongs.
fn never_asked(raw: &RawLaw, owner: Owner, trigger: Trigger) -> Option<Diagnostic> {
    let whose = match &raw.owner {
        RawOwner::System => "a system".to_owned(),
        RawOwner::Kind(name) => format!("the kind `{name}`"),
        RawOwner::Purpose(name) => format!("the purpose `{name}`"),
        RawOwner::Place(name) => format!("`{name}`"),
    };
    let (why, help) = match (owner, trigger) {
        (Owner::Kind(_) | Owner::Purpose(_) | Owner::Place(_), Trigger::Closing { .. } | Trigger::Annual) => (
            "a return closes for the one who files it, and a law written here is asked only about the flows and the days of what it is under",
            "move the law out to the top level of the file, where a system's or the project's laws close the return; to watch the flows here, start it with `on in`, `on out` or `on flow`",
        ),
        (Owner::Purpose(_), Trigger::Gain) => (
            "a gain has no purpose of its own: it is the price of what was sold over its basis",
            "write the law under the kind of what is sold, or at the top level with `on gain` and `when purpose is …`",
        ),
        (Owner::Purpose(_), Trigger::Always | Trigger::Spend | Trigger::By | Trigger::Each(_)) => (
            "a purpose is asked only about its flows, not about a balance or a day",
            "start the law with `on flow`, or write it under the place it watches",
        ),
        (Owner::System, Trigger::Always | Trigger::Spend) => (
            "this watches one place, and a law at the top level has none",
            "write the law under the kind or the place it watches",
        ),
        _ => return None,
    };
    let d = Diagnostic::error(Code::NeverAsked, format!("law `{}` of {whose} would never run: {why}", raw.name))
        .at(raw.file, raw.trigger_span, "never asked")
        .with(raw.file, raw.name_span, "this law")
        .help(help);
    Some(d)
}

/// Closing laws that read each other's tallies in a loop have no order to run in: say which. A closing law that reads a
/// tally it counts into is such a loop of one: what it reads is the tally without its own count, so the same name means
/// two things in the return, and every other law that reads the tally must come after it, read or not.
fn cycles(laws: &Laws, diagnostics: &mut Vec<Diagnostic>) {
    let closing: Vec<usize> = (0..laws.laws.len()).filter(|&i| matches!(laws.laws[i].trigger, Trigger::Closing { .. } | Trigger::Annual)).collect();
    for law in closing.iter().map(|&i| &laws.laws[i]) {
        for &tally in law.reads.iter().filter(|tally| law.writes.contains(tally)) {
            let name = laws.tally_name(tally);
            let d = Diagnostic::error(Code::LawCycle, format!("law `{}` reads `{name}` and counts into it", law.name))
                .at(law.at.file, law.at.span, "this law")
                .note_that(format!("what it reads is `{name}` without its own count: the name would mean two things on one return"))
                .help(format!("count what this law figures into a tally of its own, and have the law that sums `{name}` read that one, as each line of a form reads only the lines before it"));
            diagnostics.push(d);
        }
    }
    let after = |a: usize, b: usize| a != b && laws.laws[b].reads.iter().any(|r| laws.laws[a].writes.contains(r));
    // Kahn: what remains when nothing is ready is on, or behind, a cycle.
    let mut left: Vec<usize> = closing.clone();
    loop {
        let ready: Vec<usize> = left.iter().copied().filter(|&b| !left.iter().any(|&a| after(a, b))).collect();
        if ready.is_empty() {
            break;
        }
        left.retain(|i| !ready.contains(i));
    }
    if left.is_empty() {
        return;
    }
    let on_cycle: Vec<&Law> = left.iter().map(|&i| &laws.laws[i]).collect();
    let names: Vec<String> = on_cycle.iter().map(|l| format!("`{}`", l.name)).collect();
    let first = on_cycle[0];
    let mut d = Diagnostic::error(Code::LawCycle, format!("closing laws read each other in a loop: {}", names.join(", ")))
        .at(first.at.file, first.at.span, "one of them")
        .note_that("a closing law runs after the laws whose tallies it reads; a loop has no first one");
    for l in &on_cycle[1..] {
        d = d.with(l.at.file, l.at.span, "and this");
    }
    diagnostics.push(d);
}
