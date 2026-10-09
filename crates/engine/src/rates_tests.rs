//! Policy conversions exercised through posted income, parcel basis and law evaluation.

use axiom_core::{Day, FileId};
use axiom_model::{Book, Source};
use axiom_syntax::Folder;

use crate::{Options, Run};

fn run_rates<R>(policy: &str, journal: &str, then: impl FnOnce(&Book, &Run) -> R) -> R {
    let system = format!(
        "system tax\nuse std\ncurrency USD\n{policy}\n\n\
param fx\n  2025 USD EUR 0.886\n  2026 USD EUR 0.8\n\n\
law wages\n  on in\n  when purpose is #wages\n  count amount as wages\n\n\
law gains\n  on gain\n  count gain as realized-gain\n"
    );
    let project = format!(
        "use std\nuse tax\nbase USD\nentity me : person\n  lives tax\n\
entity bank : bank\n  checking : deposit\nentity employer : org\nentity merchant : org\n{journal}"
    );
    let sources: Vec<_> = [
        ("std.ax", include_str!("../../systems/src/std.ax"), true),
        ("tax.ax", system.as_str(), true),
        ("axiom.ax", project.as_str(), false),
    ]
    .into_iter()
    .enumerate()
    .map(|(i, (path, text, embedded))| {
        let (file, parsed) = axiom_syntax::parse(FileId(i as u16), text, Folder::of(path));
        assert!(parsed.is_empty(), "{path}: {parsed:?}");
        Source { path, file, embedded }
    })
    .collect();
    let (book, built) = axiom_model::build(&sources);
    assert!(built.iter().all(|d| !d.is_error()), "{built:?}");
    let today = Day::from_ymd(2026, 1, 31).unwrap();
    let run = crate::run(&book, Options { today, relaxed: false });
    then(&book, &run)
}

fn tally(book: &Book, run: &Run, name: &str, year: i32) -> i64 {
    run.effects
        .iter()
        .filter(|effect| effect.day.year() == year && book.name(effect.name) == name)
        .map(|effect| effect.amount.qty.0)
        .sum()
}

#[test]
fn foreign_wages_use_the_owners_yearly_rate_instead_of_the_spot_quote() {
    let journal = "2025-01-01 EUR = 1.25 USD\n2025-06-01 checking <- employer 1_000 EUR #wages\n";
    run_rates("rates param fx", journal, |book, run| {
        assert!(run.diagnostics.iter().all(|d| !d.is_error()), "{:?}", run.diagnostics);
        assert_eq!(tally(book, run, "wages", 2025), 112_867);
    });
    run_rates("rates spot", journal, |book, run| assert_eq!(tally(book, run, "wages", 2025), 125_000));
}

#[test]
fn gain_laws_use_the_policy_for_historical_basis_and_current_proceeds() {
    let journal = "2025-01-01 EUR = 1.25 USD\n2026-01-01 EUR = 1.5 USD\n\
2025-06-01 checking <- employer 1_000 EUR #wages\n2026-01-02 checking -> merchant 500 EUR #groceries\n";
    run_rates("rates param fx", journal, |book, run| {
        assert!(run.diagnostics.iter().all(|d| !d.is_error()), "{:?}", run.diagnostics);
        assert_eq!(tally(book, run, "realized-gain", 2026), 6_066);
    });
}

#[test]
fn a_missing_policy_row_is_reported_without_falling_back_to_spot() {
    let journal = "2025-01-01 CAD = 0.75 USD\n2025-06-01 checking <- employer 1_000 CAD #wages\n";
    run_rates("rates param fx", journal, |book, run| {
        assert_eq!(tally(book, run, "wages", 2025), 0);
        assert!(run.diagnostics.iter().any(|d| d.code == "no-param-row"), "{:?}", run.diagnostics);
    });
}

#[test]
fn a_budget_warning_keeps_the_latest_total_in_its_window() {
    let text = "base USD\ncommodity USD\n  precision 2\npurpose food\nbudget food 100 USD monthly\n\
entity me\n  checking : asset\nentity grocer\n\
2025-09-05 checking -> grocer 101 USD #food\n2025-09-30 checking -> grocer 26.01 USD #food\n\
2025-09-30 checking <- grocer 10 USD #food\n";
    crate::source_tests::with_run(text, Day::from_ymd(2025, 9, 30).unwrap(), |book, run| {
        let budget = book.budgets.iter().next().unwrap().1;
        let violations: Vec<_> = run.violations.iter().filter(|v| v.law == budget.law).collect();
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].day, Day::from_ymd(2025, 9, 5).unwrap());
        let message = &run.diagnostics[violations[0].diagnostic as usize].message;
        assert!(message.contains("117.01 USD"), "{message}");
        assert_eq!(run.headroom.iter().find(|h| h.law == budget.law).unwrap().counted.qty.0, 11_701);
    });
}
