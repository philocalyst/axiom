//! Books written as source text, run through parse, model and engine.
//!
//! What the engine does with a flow depends on what the model made of the line
//! that wrote it (an entity as the source, a fee leg, a window a flow was
//! recognized for), so the behaviour that turns on both is tested from `.ax`
//! text to `Run`.
#![allow(clippy::inconsistent_digit_grouping)]

use axiom_core::{Day, FileId, Qty};
use axiom_model::{Book, Source};
use axiom_syntax::Folder;

use crate::{Holding, Options, Run};

pub(crate) fn day(year: i32, month: u32, day: u32) -> Day {
    Day::from_ymd(year, month, day).unwrap()
}

/// Compiles `text` as a project of one file, which must have no errors.
pub(crate) fn with_book<R>(text: &str, then: impl FnOnce(&Book) -> R) -> R {
    let (file, parsed) = axiom_syntax::parse(FileId(0), text, Folder::default());
    // A line written the v4 way, which some of these tests are about, says so once and nothing else.
    assert!(parsed.iter().all(|found| found.code == "v4-syntax"), "the source does not parse: {parsed:?}");
    let (book, built) = axiom_model::build(&[Source { path: "axiom.ax", file, embedded: false }]);
    assert!(built.iter().all(|diagnostic| !diagnostic.is_error()), "the book has errors: {built:?}");
    then(&book)
}

/// Folds `text` through `today`.
pub(crate) fn with_run<R>(text: &str, today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_book(text, |book| then(book, &crate::run(book, Options { today, relaxed: false })))
}

fn with_hsa_run<R>(text: &str, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_run_sources(
        &[
            ("std.ax", include_str!("../../systems/src/std.ax"), true),
            ("us.ax", include_str!("../../systems/src/us.ax"), true),
            ("us/hsa.ax", include_str!("../../systems/src/us/hsa.ax"), true),
            ("axiom.ax", text, false),
        ],
        day(2026, 4, 15),
        then,
    )
}

/// Builds several native source sites, as a project with embedded systems.
fn with_run_sources<'s, R>(
    written: &[(&'s str, &'s str, bool)],
    today: Day,
    then: impl FnOnce(&Book<'s>, &Run) -> R,
) -> R {
    let sources: Vec<_> = written
        .iter()
        .enumerate()
        .map(|(index, &(path, text, embedded))| {
            let (file, parsed) = axiom_syntax::parse(FileId(index as u16), text, Folder::of(path));
            assert!(parsed.iter().all(|found| found.code == "v4-syntax"), "{path} does not parse: {parsed:?}");
            Source { path, file, embedded }
        })
        .collect();
    let (book, built) = axiom_model::build(&sources);
    assert!(built.iter().all(|diagnostic| !diagnostic.is_error()), "the book has errors: {built:?}");
    then(&book, &crate::run(&book, Options { today, relaxed: false }))
}

/// What `place` holds of `unit`, as the run ends.
fn holding<'r>(book: &Book, run: &'r Run, place: &str, unit: &str) -> Option<&'r Holding> {
    let (place, unit) = (book.place(place).unwrap(), book.commodity(unit).unwrap());
    run.holdings.iter().find(|holding| holding.place == place && holding.unit == unit)
}

#[test]
fn computed_assertion_amount_is_evaluated_during_reconciliation() {
    let text = r"base USD
commodity USD
  precision 2
opening 2026-01-30
  assets/checking 50 USD
2026-01-31 assets/checking = 50% of 100 USD
entity me
  assets/checking : asset
";
    with_run(text, day(2026, 1, 31), |book, run| {
        assert!(run.diagnostics.is_empty(), "the computed assertion evaluates and matches: {:?}", run.diagnostics);
        assert_eq!(holding(book, run, "assets/checking", "USD").unwrap().qty().0, 5_000);
    });
}

#[test]
fn a_computed_assertion_reports_its_evaluated_value_when_it_does_not_match() {
    let text = r"base USD
commodity USD
  precision 2
opening 2026-01-30
  assets/checking 40 USD
2026-01-31 assets/checking = 50% of 100 USD
entity me
  assets/checking : asset
";
    with_run(text, day(2026, 1, 31), |_, run| {
        let mismatch = run
            .diagnostics
            .iter()
            .find(|diagnostic| diagnostic.code == "assertion")
            .expect("the evaluated 50 USD assertion disagrees with the 40 USD balance");
        assert!(mismatch.message.contains("50.00 USD"), "{mismatch:?}");
        assert!(run.diagnostics.iter().all(|diagnostic| diagnostic.code != "assertion-expression"));
    });
}

#[test]
fn computed_asset_assertions_evaluate_in_asset_subject_context() {
    let text = "\
base USD
commodity USD
  precision 2
kind property : thing
  has land amount
asset condo : property
  land 120 USD
2026-01-31 condo = 100% of self.land
";
    with_run(text, day(2026, 1, 31), |book, run| {
        let asset = book.asset("condo").unwrap();
        let land = book.names.get("land").unwrap();
        assert_eq!(
            book.own(asset, land, day(2026, 1, 31)),
            Some(axiom_model::Value::Amount(axiom_model::Amount::new(axiom_core::Qty(120_00), book.base)))
        );
        assert!(run.diagnostics.iter().any(|diagnostic| diagnostic.code == "assertion"));
        assert!(
            run.diagnostics.iter().all(|diagnostic| diagnostic.code != "assertion-expression"),
            "asset `self.land` must not be evaluated as a Place: {:?}",
            run.diagnostics
        );
    });
}

#[test]
fn a_written_contract_occurrence_posts_its_materialized_flows_once() {
    let text = r"base USD
commodity USD
  precision 2
entity lumen
contract payroll with lumen
  6_173 USD monthly on 15 into checking
  from 2026-01-01
  until 2026-01-31
2026-01-15 payroll
entity me
  checking : asset
";
    with_run(text, day(2026, 1, 15), |book, run| {
        let checking = book.place("checking").unwrap();
        let usd = book.commodity("USD").unwrap();
        let held = run
            .holdings
            .iter()
            .find(|holding| (holding.place, holding.unit) == (checking, usd))
            .expect("the written occurrence posts cash into checking");
        assert_eq!(held.qty().0, 617_300, "the occurrence posts exactly once");
        assert_eq!(run.promises.len(), 1);
        let promise = run.promises[0];
        assert_eq!(promise.due, day(2026, 1, 15));
        assert_eq!(promise.kept.map(|(when, _)| when), Some(day(2026, 1, 15)));
        let promised = run.promise_flows(&promise);
        assert_eq!(promised.len(), 1);
        assert_eq!(promised[0].flow.arrive.qty.0, 617_300);
        assert_eq!(promised[0].txn.source_txn(), promise.kept.map(|(_, txn)| txn));
        assert!(run.monitor_complete, "the fold monitors every promise and claim");
    });
}

#[test]
fn temporal_peak_and_low_keep_intraday_extrema() {
    let text = r#"base USD
commodity USD
  precision 2
opening 2026-01-01
  checking 100 USD
2026-02-01 incoming -> checking 100 USD
2026-02-01 checking -> reserve 50 USD
entity me
  checking : asset
    law intraday-history
      always
      warn peak(balance, year) <= 150 USD "intraday peak exceeded"
      warn low(balance, year) >= 150 USD "intraday low fell short"
  reserve : asset
  incoming : asset
"#;

    with_run(text, day(2026, 12, 31), |book, run| {
        // The output history is deliberately end-of-day, while a temporal
        // law observes each intermediate state on the day it runs. This is
        // the oracle that prevents U30 from replacing the sampler with a
        // direct `Steps::extremes` read: those histories see 150 USD, but the
        // law sees the transient 200 USD before the transfer leaves.
        let checking = book.place("checking").unwrap();
        let usd = book.commodity("USD").unwrap();
        let (position, _) = run
            .histories
            .positions()
            .find(|(_, position)| (position.place, position.unit) == (checking, usd))
            .expect("checking has a balance history");
        let eod = run.histories.steps(position).extremes();
        let year = axiom_core::calendar::Window::containing(axiom_core::Period::Year, day(2026, 12, 31)).days();
        assert_eq!(eod.peak(year), Some(Qty(150_00)));
        assert_eq!(eod.low(year), Some(Qty(100_00)));

        assert_eq!(
            run.violations.iter().map(|violation| violation.cause).collect::<Vec<_>>(),
            [crate::Cause::Flow(axiom_core::Id::new(1)), crate::Cause::Flow(axiom_core::Id::new(1))],
            "the outgoing flow sees the earlier 200 USD peak and 100 USD low, not only its current 150 USD balance; got {:?}",
            run.violations.iter().map(|violation| &run.diagnostics[violation.diagnostic as usize]).collect::<Vec<_>>()
        );
        let messages: Vec<_> = run
            .violations
            .iter()
            .map(|violation| run.diagnostics[violation.diagnostic as usize].message.as_str())
            .collect();
        assert!(messages.iter().any(|message| message.contains("intraday peak exceeded")));
        assert!(messages.iter().any(|message| message.contains("intraday low fell short")));
        let low = run
            .violations
            .iter()
            .map(|violation| &run.diagnostics[violation.diagnostic as usize])
            .find(|diagnostic| diagnostic.message.contains("intraday low fell short"))
            .expect("the low warning has its own persistent step identity");
        assert!(
            low.labels.iter().any(|label| label.text.contains("100.00 USD")),
            "the low is the balance after the opening, not the undefined pre-opening zero: {low:?}"
        );
    });
}

#[test]
fn temporal_owner_balance_ignores_the_in_flight_state_of_an_internal_transfer() {
    let text = r#"base USD
commodity USD
  precision 2
law owner-floor
  always
  warn value(low(balance, year), USD) >= 100 USD "the owner's total fell"
opening 2025-12-31
  checking 100 USD
2026-02-01 checking -> savings 100 USD
entity me
  checking : asset
  savings : asset
"#;

    with_run(text, day(2026, 12, 31), |book, run| {
        let law = book.law("owner-floor").expect("the owner law is compiled");
        assert!(run.checks[law.index()] > 0, "the project owner law ran on its holdings");
        assert!(
            run.violations.is_empty(),
            "the owner's combined holdings remain 100 USD throughout the transfer: {:?}",
            run.violations.iter().map(|violation| &run.diagnostics[violation.diagnostic as usize]).collect::<Vec<_>>()
        );
    });
}

#[test]
fn temporal_days_count_an_inclusive_residence_before_the_first_flow() {
    let std = "\
system std
kind person : entity
";
    let text = "\
use std
base USD
commodity USD
entity me : person
  lives std from 2026-01-01 until 2026-01-10
  law residence-days
    each year
    warn days(self.lives is std, year) == 10 \"residence days must include both endpoints\"
";

    with_run_sources(&[("std.ax", std, true), ("axiom.ax", text, false)], day(2026, 12, 31), |book, run| {
        assert!(
            run.violations.is_empty(),
            "the ten-day residence is counted from its first day through its inclusive last day: {:?}",
            run.violations
        );
        let law = book.law("residence-days").unwrap();
        assert_eq!(run.checks[law.index()], 1, "the residence law ran once at year close");
    });
}

#[test]
fn place_entity_tests_follow_endpoint_role_and_account_owner() {
    let text = r#"base USD
commodity USD
  precision 2
kind wallet : asset
  law from-is-counterparty
    on in
    when from is market
    warn 0 < 0 "outside source matches its named party"
  law from-is-owner
    on out
    when from is me
    warn 0 < 0 "an owned account matches its owner, not an outside party"
  law owner-is-owner
    on out
    when self.owner is me
    warn 0 < 0 "an account still matches its owner"
  law to-is-counterparty
    on out
    when to is payer
    warn 0 < 0 "outside recipient matches its named kind"
kind payer : entity
entity tax-office : payer
2026-01-01 market -> checking 10 USD
2026-01-02 checking -> tax-office 4 USD
entity me
  checking : wallet
"#;

    with_run(text, day(2026, 1, 2), |book, run| {
        let by_message: Vec<_> = run
            .violations
            .iter()
            .map(|violation| (run.diagnostics[violation.diagnostic as usize].message.as_str(), violation.cause))
            .collect();
        assert_eq!(
            by_message,
            [
                ("outside source matches its named party", crate::Cause::Flow(axiom_core::Id::new(0))),
                (
                    "an owned account matches its owner, not an outside party",
                    crate::Cause::Flow(axiom_core::Id::new(1))
                ),
                ("an account still matches its owner", crate::Cause::Flow(axiom_core::Id::new(1))),
                ("outside recipient matches its named kind", crate::Cause::Flow(axiom_core::Id::new(1))),
            ],
            "an Outside place matches its endpoint entity, while an account matches its owner"
        );
        let me = book.entity("me").unwrap();
        let market = book.entity("market").unwrap();
        assert_ne!(book.entities[market].place.unwrap(), book.entities[me].place.unwrap());
    });
}

/// What a tally of the `us` system counted in `text`, each count in whole cents: the owner's own home and a rental it lets.
fn counted_in_us(text: &str, tally: &str) -> Vec<i64> {
    let sources = [
        ("std.ax", include_str!("../../systems/src/std.ax"), true),
        ("us.ax", include_str!("../../systems/src/us.ax"), true),
        ("us/rental.ax", include_str!("../../systems/src/us/rental.ax"), true),
        ("axiom.ax", text, false),
    ];
    with_run_sources(&sources, day(2026, 4, 15), |book, run| {
        let counted = run.effects.iter().filter(|effect| book.name(effect.name) == tally);
        counted.map(|effect| effect.amount.qty.0).collect()
    })
}

#[test]
fn the_interest_of_a_home_is_itemized_once_whoever_wrote_it_and_a_rentals_is_a_rental_cost() {
    let text = r"base USD
use us/rental
entity me : person
  born 1988-02-10
  lives us
  checking : deposit
entity lender : lender
entity plumber : contractor
asset house : home
asset flat : rental-home
  in-service 2024-01-01
  land 10_000 USD
contract mortgage with lender
  loan 100_000 USD on 2025-01-01 at 6% over 10y for house
  monthly on 1 from checking
opening 2025-01-01
  checking 50_000 USD
2025-01-15 checking -> lender 1_000 USD #interest of house
2025-01-20 checking -> lender 400 USD #interest of flat
2025-01-22 checking -> plumber 250 USD #repair of house
2025-01-25 checking -> plumber 300 USD #repair of flat
2025-02-01 mortgage
";
    // The loan's first payment has 500.00 of interest (6% of 100,000.00 for a month) and the line written by hand 1,000.00:
    // each is counted once, as a deduction of the home, and the flat's 400.00 is a cost of renting it and no deduction.
    // Repairs follow the same property scope: the flat's repair is a rental expense; the personal home's repair is not.
    assert_eq!(counted_in_us(text, "itemized"), [1_000_00, 500_00]);
    assert_eq!(counted_in_us(text, "rental-expenses"), [400_00, 300_00]);
}

#[test]
fn hsa_basis_zero_contribution_and_against_medical_reimbursement() {
    let source = |withdrawal: &str| {
        format!(
            r"base USD
use std
use us/hsa
kind clinic : org
  purpose medical
entity me : person
  born 1988-02-10
  lives us
  checking : deposit
    owner me
  hsa : hsa
    owner me
    coverage self-only
entity dentist : clinic
opening 2024-12-31
  checking 1_240 USD
2025-01-02 checking -> hsa 1_240 USD
2025-05-09 checking -> dentist 620 USD ^bill #medical
{withdrawal}
"
        )
    };

    let bare = source("2025-11-05 hsa -> checking 620 USD ! \"unlinked withdrawal\"");
    with_hsa_run(&bare, |book, run| {
        let gain = run
            .gains
            .iter()
            .find(|gain| gain.day == day(2025, 11, 5))
            .expect("the zero-basis contribution realizes its full amount");
        assert_eq!((gain.basis.0, gain.proceeds.0, gain.gain().0), (0, 62_000, 62_000));
        assert!(
            run.effects.iter().any(|effect| {
                book.name(effect.name) == "distributions"
                    && effect.amount.qty.0 == 62_000
                    && effect.consequence == crate::Consequence::Count
            }),
            "the unlinked HSA withdrawal remains taxable income"
        );
        assert!(
            run.violations.iter().any(|violation| {
                run.diagnostics[violation.diagnostic as usize].code == "nonqualified-hsa-penalty"
                    && violation.verdict.is_waived()
            }),
            "the ! waives the 124 USD penalty while preserving the distribution"
        );
        assert!(run.effects.iter().all(|effect| !effect.is_penalty()));
    });

    let linked = source("2025-11-05 hsa -> checking 620 USD against ^bill");
    with_hsa_run(&linked, |book, run| {
        let gain = run
            .gains
            .iter()
            .find(|gain| gain.day == day(2025, 11, 5))
            .expect("the linked reimbursement still realizes the HSA's taxable basis-zero amount");
        assert_eq!((gain.basis.0, gain.proceeds.0, gain.gain().0), (0, 62_000, 62_000));
        assert!(
            !run.effects
                .iter()
                .any(|effect| { book.name(effect.name) == "distributions" && effect.amount.qty.0 == 62_000 }),
            "the linked qualified reimbursement is excluded from taxable distributions"
        );
        assert!(
            !run.violations
                .iter()
                .any(|violation| { run.diagnostics[violation.diagnostic as usize].code == "nonqualified-hsa-penalty" }),
            "the original medical purpose qualifies the linked reimbursement"
        );
    });
}

// ─── Paying out of an envelope ──────────────────────────────────────────────

const ENVELOPES: &str = r"base USD
commodity USD
  precision 2
kind envelope : entity
  restricted

purpose car-maintenance
entity car-repair

entity trip-fund : envelope
  via assets/savings
entity car-fund : envelope
  via assets/savings

opening 2025-09-01
  checking 2_000 USD

2025-09-06 checking -> savings 500 USD for trip-fund
2025-09-07 checking -> savings 200 USD for car-fund
entity me
  assets/checking : asset
  assets/savings : asset
";

/// The parcels of `savings` that are tied, as `(entity, quantity)`.
fn tied(book: &Book, run: &Run) -> Vec<(String, i64)> {
    let lots = &holding(book, run, "savings", "USD").unwrap().lots;
    let name = |lot: &crate::Parcel| book.name(book.entities[lot.tied.unwrap()].path).to_string();
    lots.iter().map(|lot| (name(lot), lot.qty.0)).collect()
}

#[test]
fn a_payment_out_of_an_envelope_takes_that_envelopes_parcels() {
    let text = format!("{ENVELOPES}2025-10-01 car-fund -> car-repair 150 USD #car-maintenance\n");
    with_run(&text, day(2025, 12, 31), |book, run| {
        assert_eq!(tied(book, run), [("trip-fund".into(), 500_00), ("car-fund".into(), 50_00)]);
    });
}

#[test]
fn custom_kind_defaults_inherit_and_nearer_kind_values_override() {
    let text = r#"base USD
commodity USD
  precision 2
kind flagged-account : asset
  has marked bool
  marked true

  law mark
    on in
    when self.marked
    require not self.marked "the inherited kind default is active"
kind inherited-account : flagged-account
kind overridden-account : flagged-account
  marked false
opening 2026-01-01
  checking 20 USD
2026-01-01 checking -> inherited 1 USD
2026-01-01 checking -> overridden 1 USD
entity me
  checking : asset
  inherited : inherited-account
  overridden : overridden-account
"#;
    with_run(text, day(2026, 1, 1), |_, run| {
        assert_eq!(
            run.violations.iter().map(|violation| violation.day).collect::<Vec<_>>(),
            [day(2026, 1, 1)],
            "the child inherits true while its nearer kind's false default suppresses the law"
        );
    });
}

#[test]
fn an_envelope_that_runs_out_is_topped_up_from_what_is_not_tied() {
    let text = format!(
        "{ENVELOPES}2025-09-20 checking -> savings 300 USD\n2025-10-01 car-fund -> car-repair 250 USD #car-maintenance\n"
    );
    with_run(&text, day(2025, 12, 31), |book, run| {
        assert_eq!(tied(book, run), [("trip-fund".into(), 500_00)]);
        let savings = holding(book, run, "savings", "USD").unwrap();
        assert_eq!(savings.qty().0, 500_00 + 250_00, "the last 50 came from the 300 that was not tied");
    });
}

#[test]
fn an_overspent_envelope_leaves_the_other_envelopes_alone() {
    let text = format!("{ENVELOPES}2025-10-01 car-fund -> car-repair 250 USD #car-maintenance\n");
    with_run(&text, day(2025, 12, 31), |book, run| {
        assert_eq!(tied(book, run), [("trip-fund".into(), 500_00)]);
        assert_eq!(
            holding(book, run, "savings", "USD").unwrap().plain.0,
            -50_00,
            "the account owes 50 to nobody's money"
        );
    });
}

#[test]
fn a_payment_written_out_of_an_envelope_is_judged_by_its_laws_not_dodged() {
    let text = r#"base USD
commodity USD
  precision 2
kind envelope : entity
  restricted
  has grant-purpose purpose
  law purpose
    on spend
    require purpose is self.grant-purpose "envelope money spent on something else"

purpose car-maintenance
purpose dining

entity restaurant
entity mechanic

entity car-fund : envelope
  via assets/savings
  grant-purpose car-maintenance

opening 2025-09-01
  checking 2_000 USD

2025-09-07 checking -> savings 200 USD for car-fund
2025-10-10 savings -> restaurant 20 USD #dining
2025-10-20 savings -> mechanic 150 USD #car-maintenance
entity me
  assets/checking : asset
  assets/savings : asset
"#;
    with_run(text, day(2025, 12, 31), |book, run| {
        let broken: Vec<_> =
            run.violations.iter().map(|v| run.diagnostics[v.diagnostic as usize].message.as_str()).collect();
        assert_eq!(broken.len(), 1, "only the dinner is outside the envelope's purpose: {broken:?}");
        let lots = &holding(book, run, "savings", "USD").unwrap().lots;
        assert_eq!(lots[0].qty.0, 30_00, "both payments came out of the 200 that was tied");
    });
}

// ─── What a member counts, the household's return reads ─────────────────────

#[test]
fn what_a_members_own_laws_count_is_also_a_line_of_the_households_year() {
    let text = r#"base USD
commodity USD
  precision 2
kind person : entity
kind household : entity
kind ira : asset
  /// Each person has a limit of their own.
  law limit
    on in
    count value(amount, USD) as contributions
    require value(tally(contributions), USD) <= 700 USD "over the limit"

law close
  each year
  count tally(contributions) as reported

entity family : household
  assets/checking : asset
    owner family
entity alex : person
  member family
  assets/alex-ira : ira
    owner alex
entity jordan : person
  member family

  assets/jordan-ira : ira
    owner jordan

opening 2025-01-01
  checking 5_000 USD

2025-04-01 checking -> alex-ira 500 USD
2025-04-02 checking -> jordan-ira 500 USD
"#;
    with_run(text, day(2026, 1, 31), |book, run| {
        let name = |entity: axiom_core::Id<axiom_model::Entity>| book.name(book.entities[entity].path);
        let counted: Vec<_> = run.effects.iter().map(|e| (book.name(e.name), name(e.owner), e.amount.qty.0)).collect();
        assert_eq!(
            counted,
            [("contributions", "alex", 500_00), ("contributions", "jordan", 500_00), ("reported", "family", 1_000_00),],
            "the return reads both, and each limit only its own person's"
        );
        assert!(run.violations.is_empty(), "each is under 700.00: {:?}", run.violations);
    });
}

// ─── The facts of a closing day come before the closing ─────────────────────

/// A year's payments toward an estimate, judged by a law that closes the year on
/// January 15.
const CLOSING: &str = r#"base USD
commodity USD
  precision 2
purpose estimate
  law paid
    on flow
    count value(amount, USD) as paid
entity treasury
entity estimated

law close
  each year closing 01-15
  require value(tally(paid), USD) <= 120 USD "over the estimate"

opening 2025-01-01
  checking 1_000 USD

2025-06-01 checking -> treasury 100 USD #estimate for 2025
entity me
  assets/checking : asset
"#;

/// The last payment is dated on the closing day, and written after the flow of a later day.
#[test]
fn a_payment_dated_on_the_closing_day_counts_wherever_the_journal_writes_it() {
    let text = format!(
        "{CLOSING}2026-03-01 checking -> treasury 10 USD #estimate\n2026-01-15 checking -> treasury 50 USD #estimate for 2025\n"
    );
    with_run(&text, day(2026, 3, 31), |_, run| {
        let said = run.violations.iter().map(|v| run.diagnostics[v.diagnostic as usize].message.as_str());
        let messages: Vec<_> = said.collect();
        assert_eq!(messages.len(), 1, "{messages:?}");
        assert!(messages[0].contains("150.00 USD in 2025 against a limit of 120.00 USD"), "{}", messages[0]);
    });
}

/// A law that closes on February 29 judges a year on the 28th in a year that has no 29th.
#[test]
fn a_february_29_closing_falls_on_the_28th_in_a_year_without_a_29th() {
    let text = CLOSING.replace("closing 01-15", "closing 02-29").replace("<= 120 USD", "<= 30 USD");
    let text = format!("{text}2027-06-01 checking -> treasury 40 USD #estimate for 2027\n");
    with_run(&text, day(2028, 3, 31), |_, run| {
        let judged: Vec<_> = run.violations.iter().map(|v| v.day.to_string()).collect();
        assert_eq!(judged, ["2026-02-28", "2028-02-29"], "the 100.00 USD of 2025, then the 40.00 USD of 2027");
    });
}

/// Periods close up to the journal's last fact, or to today if that is later, and the run says where it stopped.
#[test]
fn the_run_says_the_last_day_it_folded() {
    let text = format!("{CLOSING}2026-03-01 checking -> estimated 10 USD\n");
    with_run(&text, day(2026, 1, 1), |_, run| assert_eq!(run.horizon, day(2026, 3, 1)));
    with_run(&text, day(2026, 6, 1), |_, run| assert_eq!(run.horizon, day(2026, 6, 1)));
}

/// The journal's 100.00 USD payment, as a 50.00 USD one on the closing day that the journal does not hold.
fn payment_on_the_closing_day(book: &Book) -> axiom_model::Flow {
    let mut flow = book.flows[axiom_core::Id::new(1)].clone();
    flow.day = day(2026, 1, 15);
    flow.out.qty = axiom_core::Qty(50_00);
    flow.arrive = flow.out;
    flow
}

/// A withdrawal, or a planned payment, made on the day a year closes is a fact
/// of that day: it comes before the closing when the ledger stops short of it.
#[test]
fn a_flow_applied_on_a_day_whose_closings_are_still_to_come_is_counted_by_them() {
    with_book(CLOSING, |book| {
        let plan = crate::Plan::new(book);
        let mut ledger = plan.start(Options { today: day(2026, 1, 15), relaxed: false });
        ledger.advance_to_closing(day(2026, 1, 15));
        ledger.apply(&payment_on_the_closing_day(book));
        ledger.advance(day(2026, 1, 15));
        assert_eq!(ledger.recorded().violations.len(), 1);
    });
}

/// A pre-closing checkpoint resumes at the same boundary, so a hypothetical
/// payment on its day still reaches that day's law exactly once.
#[test]
fn a_view_checkpoint_preserves_closings_after_same_day_flows() {
    with_book(CLOSING, |book| {
        let day = day(2026, 1, 15);
        let plan = crate::Plan::new(book);
        let mut before_close = plan.start(Options { today: day, relaxed: false });
        before_close.advance_to_closing(day);
        let checkpoint = before_close.checkpoint();

        let mut resumed = plan.resume(&checkpoint, Options { today: day, relaxed: false });
        resumed.apply(&payment_on_the_closing_day(book));
        resumed.advance(day);

        assert_eq!(resumed.recorded().violations.len(), 1, "the same-day payment is judged at closing");
        assert_eq!(resumed.finish().checks[0], 1, "resuming does not close the year twice");
    });
}

#[test]
fn advancing_to_an_earlier_day_keeps_the_checkpoint_boundary() {
    with_book(CLOSING, |book| {
        let day = day(2026, 1, 15);
        let plan = crate::Plan::new(book);
        let mut ledger = plan.start(Options { today: day, relaxed: false });
        ledger.advance_to_closing(day);
        ledger.advance(day.add_days(-1));
        let checkpoint = ledger.checkpoint();

        let mut resumed = plan.resume(&checkpoint, Options { today: day, relaxed: false });
        resumed.apply(&payment_on_the_closing_day(book));
        resumed.advance(day);
        assert_eq!(resumed.finish().checks[0], 1, "an older advance must not close the checkpoint's day");
    });
}

#[test]
fn resuming_after_an_applied_flow_keeps_its_cause_sequence() {
    with_book(CLOSING, |book| {
        let day = day(2026, 1, 15);
        let plan = crate::Plan::new(book);
        let mut ledger = plan.start(Options { today: day, relaxed: false });
        ledger.advance_to_closing(day);
        ledger.apply(&payment_on_the_closing_day(book));
        assert_eq!(ledger.clock.applied, 1);
        let checkpoint = ledger.checkpoint();

        let mut resumed = plan.resume(&checkpoint, Options { today: day, relaxed: false });
        assert_eq!(resumed.clock.applied, 1);
        resumed.apply(&payment_on_the_closing_day(book));
        resumed.advance(day);
        assert_eq!(resumed.clock.applied, 2, "the resumed ledger continues the cause sequence");
    });
}

/// Once the day is closed a flow dated on it is late for its closings, like a
/// journal flow written after them would be: the fold does not travel back.
#[test]
fn a_flow_applied_on_a_day_already_closed_is_late_for_its_closings() {
    with_book(CLOSING, |book| {
        let plan = crate::Plan::new(book);
        let mut ledger = plan.start(Options { today: day(2026, 1, 15), relaxed: false });
        ledger.advance(day(2026, 1, 15));
        ledger.apply(&payment_on_the_closing_day(book));
        ledger.advance(day(2026, 12, 31));
        assert!(ledger.recorded().violations.is_empty());
    });
}

// ─── A tally of another year ────────────────────────────────────────────────

/// What was paid in a year, and each year's law reading the year before it.
const YEARS: &str = r"base USD
commodity USD
  precision 2
purpose estimate
  law paid
    on flow
    count value(amount, USD) as paid
entity treasury

law look-back
  each year
  count tally(paid, year - 1) as before
  count tally(paid) as this

opening 2025-01-01
  checking 1_000 USD

2025-06-01 checking -> treasury 100 USD #estimate
2026-06-01 checking -> treasury 30 USD #estimate
entity me
  assets/checking : asset
";

#[test]
fn a_tally_is_read_for_the_year_asked_and_for_this_one_without_asking() {
    with_run(YEARS, day(2026, 12, 31), |book, run| {
        let read = run.effects.iter().filter(|e| book.name(e.name) != "paid");
        let counted: Vec<_> = read.map(|e| (book.name(e.name), e.day.year(), e.amount.qty.0)).collect();
        assert_eq!(
            counted,
            [("this", 2025, 100_00), ("before", 2026, 100_00), ("this", 2026, 30_00)],
            "2025 has no year before it with anything in it, and 2026 reads the 100.00 USD of 2025"
        );
    });
}

// ─── An improvement adds an asset part without adding another asset ─────────

/// Opening cost and a later improvement are separate basis parts; the cash paid
/// for the improvement leaves checking but does not create another condo unit.
const REBASED: &str = r"base USD
commodity USD
  precision 2
kind property : thing
purpose improvement : capital
  of asset
entity contractor
asset condo : property

opening 2025-01-01
  checking 5_000 USD
  condo basis 1_000 USD since 2024-01-01

2025-02-15 checking -> contractor 100 USD #improvement of condo
entity me
  assets/checking : asset
";

/// The opening cost and improvement remain separate attributable asset parts;
/// the improvement is also an ordinary cash payment.
#[test]
fn an_improvement_adds_basis_without_changing_the_asset_quantity() {
    with_run(REBASED, day(2025, 6, 1), |book, run| {
        let errors: Vec<_> = run.diagnostics.iter().filter(|d| d.is_error()).map(|d| &d.message).collect();
        assert!(errors.is_empty(), "{errors:?}");
        let asset = book.asset("condo").unwrap();
        let parts = run.assets[asset.index()].parts();
        assert_eq!(parts.len(), 2, "opening cost and improvement stay attributable");
        assert_eq!(
            parts.iter().map(|part| (part.cost.0, part.basis.0)).collect::<Vec<_>>(),
            [(100_000, 100_000), (10_000, 10_000)]
        );
        assert_eq!(holding(book, run, "assets/checking", "USD").unwrap().qty().0, 4_900_00);
    });
}

const PART_DEPRECIATION: &str = r"base USD
commodity USD
  precision 2
kind property : thing
  has in-service date
  law depreciation
    each month
    consume 10 USD
purpose purchase : capital
  of asset
purpose improvement : capital
  of asset
purpose sale : capital
  of asset
entity seller
entity buyer
asset condo : property
  in-service 2025-01-01

opening 2025-01-01
  checking 2_000 USD

2025-01-02 checking -> seller 1_000 USD #purchase of condo
entity me
  assets/checking : asset
";

#[test]
fn timed_asset_law_consumes_each_service_clock_part() {
    let text = format!("{PART_DEPRECIATION}2025-02-15 checking -> seller 120 USD #improvement of condo\n");
    with_run(&text, day(2025, 2, 28), |book, run| {
        let errors: Vec<_> = run
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        let asset = book.asset("condo").unwrap();
        let parts = run.assets[asset.index()].parts();
        assert_eq!(parts.len(), 2);
        assert_eq!(run.adjustments.len(), 3, "January purchase part, then both February parts");
        assert_eq!(parts.iter().map(|part| part.basis.0).collect::<Vec<_>>(), [98_000, 11_000]);
        assert_eq!(parts.iter().map(|part| part.cost.0).collect::<Vec<_>>(), [100_000, 12_000]);
        let declaration = &book.assets[asset];
        let holding = run
            .holdings
            .iter()
            .find(|holding| holding.place == declaration.place && holding.unit == declaration.unit)
            .unwrap();
        assert_eq!(holding.qty().0, 1, "an improvement adds basis without another unit");
        assert_eq!(holding.lots.iter().map(|lot| lot.basis.0).sum::<i64>(), 109_000);
    });
}

#[test]
fn sale_consumes_through_its_day_before_realizing_asset_gain() {
    let text = format!("{PART_DEPRECIATION}2025-02-15 buyer -> checking 1_500 USD #sale of condo\n");
    with_run(&text, day(2025, 2, 28), |book, run| {
        let asset = book.asset("condo").unwrap();
        let [gain] = run.gains[..] else { panic!("sale gain: {:?}", run.gains) };
        assert_eq!(gain.basis.0, 98_000, "Jan close and sale-date partial February consumption happen first");
        assert_eq!(gain.proceeds.0, 150_000);
        assert_eq!(gain.gain().0, 52_000);
        assert!(run.assets[asset.index()].disposed.is_some());
        assert_eq!(run.adjustments.len(), 2);
    });
}

#[test]
fn mid_month_straight_line_closes_half_of_sale_month_before_gain() {
    let text = r"base USD
commodity USD
  precision 2
kind property : thing
  has in-service date
  law depreciation
    each month
    let amount = straight-line(self.cost, 12m, self.in-service, month, mid-month)
    consume amount
    count amount as depreciation
purpose purchase : capital
  of asset
purpose sale : capital
  of asset
entity seller
entity buyer
asset condo : property
  in-service 2025-01-01

opening 2025-01-01
  checking 2_000 USD

2025-01-02 checking -> seller 1_200 USD #purchase of condo
2025-02-15 checking <- buyer  1_500 USD #sale of condo
entity me
  assets/checking : asset
";
    with_run(text, day(2025, 2, 28), |book, run| {
        let errors: Vec<_> = run
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert!(errors.is_empty(), "{errors:?}");
        let asset = book.asset("condo").unwrap();
        let [gain] = run.gains[..] else { panic!("sale gain: {:?}", run.gains) };
        assert_eq!(run.adjustments.len(), 2, "January's first half and the terminal sale month");
        assert_eq!(gain.basis.0, 110_000, "the sale-month terminal half-month is consumed before gain");
        assert_eq!(gain.gain().0, 40_000);
        assert!(run.assets[asset.index()].disposed.is_some());
    });
}

/// The assertion trace for the cash account includes the improvement payment:
/// unlike a retired `.basis` endpoint, an improvement is a real cash flow.
#[test]
fn a_cash_assertion_explains_the_payment_which_funded_an_improvement() {
    let text = format!("{REBASED}2025-03-01 assets/checking = 4_800 USD\n");
    with_run(&text, day(2025, 6, 1), |_, run| {
        let assertion = run.diagnostics.iter().find(|d| &*d.code == "assertion").expect("the assertion fails");
        let listed: Vec<_> = assertion.labels.iter().map(|label| label.text.as_str()).collect();
        assert!(
            listed.iter().any(|text| text.contains("improvement"))
                || listed.iter().any(|text| text.contains("contractor")),
            "{listed:?}"
        );
    });
}

// ─── Which parcel of a currency is spent ────────────────────────────────────

/// Two purchases of euros on different days, and half of what they made spent, in an account that says nothing
/// about lots. `kind` is what the euros are: legal tender, or a thing kept for what it will fetch.
fn spent_euros(kind: &str) -> String {
    format!(
        r"base USD
commodity USD
  precision 2
kind currency : commodity
  select fifo
kind good : commodity
commodity EUR : {kind}
  precision 2

purpose food
entity grocer

opening 2025-01-01
  checking 5_000 USD

2025-01-05 checking 1_100 USD -> wallet 1_000 EUR
2025-02-05 checking 1_150 USD -> wallet 1_000 EUR
2025-03-01 EUR = 1.2 USD
2025-03-01 wallet -> grocer 1_500 EUR #food
entity me
  assets/checking : asset
  assets/wallet : asset
"
    )
}

#[test]
fn a_currency_is_spent_oldest_first_wherever_it_is_held() {
    with_run(&spent_euros("currency"), day(2025, 3, 31), |book, run| {
        assert!(run.diagnostics.iter().all(|d| d.code != "ambiguous-lots"), "{:?}", run.diagnostics);
        let lots = &holding(book, run, "wallet", "EUR").unwrap().lots;
        assert_eq!(lots.iter().map(|lot| (lot.qty.0, lot.basis.0)).collect::<Vec<_>>(), [(500_00, 575_00)]);
    });
}

#[test]
fn anything_else_that_differs_is_still_ambiguous_without_a_policy() {
    with_run(&spent_euros("good"), day(2025, 3, 31), |_, run| {
        assert!(run.diagnostics.iter().any(|d| d.code == "ambiguous-lots"));
    });
}

// ─── Claims made by itemized payments and separate Owes statements ─────────

#[test]
fn an_itemized_paid_for_split_keeps_the_header_and_each_legs_due_override() {
    for text in [
        r"base USD
commodity USD
  precision 2
purpose rent
entity ben
entity cleo
entity landlord
opening 2025-02-01
  checking 5_000 USD

2025-03-01 checking 3_150 USD -> #rent due 2025-03-08
  landlord 1_050 USD #rent
  landlord 1_050 USD #rent for ben
  landlord 1_050 USD #rent for cleo due 2025-03-15
entity me
  assets/checking : asset
",
        r"base USD
commodity USD
  precision 2
purpose rent
entity ben
entity cleo
entity landlord
opening 2025-02-01
  checking 5_000 USD

2025-03-01 checking -> 3_150 USD #rent due 2025-03-08
  -> landlord 1_050 USD #rent
  -> landlord 1_050 USD #rent for ben
  -> landlord 1_050 USD #rent for cleo due 2025-03-15
entity me
  assets/checking : asset
",
    ] {
        with_book(text, |book| {
            let checking = book.place("checking").unwrap();
            let landlord = book.entity("landlord").unwrap();
            let ben = book.entity("ben").unwrap();
            let cleo = book.entity("cleo").unwrap();
            let (_, txn) = book.txns.iter().find(|(_, txn)| txn.day == day(2025, 3, 1)).unwrap();
            let program = &book.journal_programs[txn.program.expect("split retains its sparse group")];
            let Some(group) = program.group.as_deref() else { panic!("one grouped split: {:?}", program.group) };
            let axiom_model::Heading::Source { end, total } = group.header else {
                panic!("one-sided split has no independently posted header: {:?}", group.header)
            };
            assert_eq!(end.place, checking);
            assert!(matches!(
                total,
                Some(axiom_model::Quantity::Amount(axiom_model::Expr::Literal(amount)))
                    if amount.qty.0 == 315_000 && amount.unit == book.base
            ));
            assert_eq!(group.legs.len(), 3);

            let legs: Vec<_> = group
                .legs
                .iter()
                .map(|leg| {
                    let flow = &book.flows[axiom_core::Id::new(txn.flows.start().index() as u32 + leg.flow)];
                    let detail = flow.detail.map(|id| book.details[id]);
                    (flow.to, flow.payee, detail.and_then(|detail| detail.hold), detail.and_then(|detail| detail.due))
                })
                .collect();
            assert_eq!(
                legs,
                [
                    (book.entities[landlord].place.unwrap(), Some(landlord), None, Some(day(2025, 3, 8))),
                    (book.entities[landlord].place.unwrap(), Some(landlord), Some(ben), Some(day(2025, 3, 8))),
                    (book.entities[landlord].place.unwrap(), Some(landlord), Some(cleo), Some(day(2025, 3, 15))),
                ],
                "header due date inherits to legs; itemized paid-for parties and the final leg override are retained"
            );
        });
    }
}

#[test]
fn separate_owes_statements_keep_each_debtor_and_due_day() {
    let text = r"base USD
commodity USD
  precision 2
purpose rent
entity ben
entity cleo
entity landlord
opening 2025-02-01
  checking 5_000 USD

2025-03-01 ben owes landlord 1_050 USD due 2025-03-08 #rent
2025-03-01 cleo owes landlord 1_050 USD due 2025-03-15 #rent
entity me
  assets/checking : asset
";
    with_run(text, day(2025, 4, 1), |_, run| {
        let overdue: Vec<_> =
            run.diagnostics.iter().filter(|d| d.code == "overdue").map(|d| d.message.as_str()).collect();
        assert_eq!(
            overdue,
            [
                "ben still owes 1,050.00 USD, 24 days past its due day 2025-03-08",
                "cleo still owes 1,050.00 USD, 17 days past its due day 2025-03-15",
            ]
        );
    });
}

// ─── The fee legs of an exchange ────────────────────────────────────────────

const TRADES: &str = r"base USD
commodity USD
  precision 2
commodity VTI
  precision 0
purpose fees

opening 2024-01-01
  checking 5_000 USD
  broker   10 VTI basis 1_000 USD since 2020-01-01
entity me
  assets/broker : asset
  assets/checking : asset
";

#[test]
fn a_fee_leg_of_a_sale_comes_off_its_proceeds() {
    let text = format!("{TRADES}2025-03-01 broker 10 VTI -> checking 1_500 USD\n  - 10 USD #fees\n");
    with_run(&text, day(2025, 12, 31), |book, run| {
        let [sale] = run.gains[..] else { panic!("one disposal: {:?}", run.gains) };
        assert_eq!((sale.proceeds.0, sale.basis.0, sale.gain().0), (1_490_00, 1_000_00, 490_00));
        let usd = holding(book, run, "checking", "USD").unwrap().qty().0;
        assert_eq!(usd, 5_000_00 + 1_490_00, "the fee is withheld from proceeds");
    });
}

#[test]
fn a_fee_leg_of_a_purchase_is_part_of_what_the_shares_cost() {
    let text = format!("{TRADES}2025-04-01 checking 2_000 USD -> broker 7 VTI\n  5 USD #fees\n");
    with_run(&text, day(2025, 12, 31), |book, run| {
        let lots = &holding(book, run, "broker", "VTI").unwrap().lots;
        let bought: Vec<_> = lots.iter().map(|lot| (lot.qty.0, lot.basis.0)).collect();
        assert_eq!(bought, [(10, 1_000_00), (7, 1_995_00 + 5_00)], "1,995.00 for the shares and 5.00 to buy them");
    });
}

#[test]
fn a_purchase_that_states_its_basis_keeps_it() {
    let text = format!("{TRADES}2025-04-01 checking 2_000 USD -> broker 7 VTI basis 1_990 USD\n  5 USD #fees\n");
    with_run(&text, day(2025, 12, 31), |book, run| {
        let lots = &holding(book, run, "broker", "VTI").unwrap().lots;
        assert_eq!(lots.last().unwrap().basis.0, 1_990_00);
    });
}

/// Conversions with a fee paid beside them, written as a split, as `examples/08-expat` writes its Wise transfers.
const WISE: &str = r"base USD
commodity USD
  precision 2
commodity EUR
  precision 2
purpose fees
entity wise
opening 2025-06-01
  us-checking 20_000 USD
2025-06-27 EUR = 1.1660 USD
2025-07-08 EUR = 1.1673 USD
entity me
  assets/us-checking : asset
  assets/girokonto : asset
";

/// 9,500.00 USD sent through Wise: a 55.10 USD fee leg, and the euros the rest bought.
const SENT: &str = "2025-06-27 us-checking 9_500.00 USD ->\n  wise 55.10 USD #fees\n  girokonto 8_100.26 EUR\n";

#[test]
fn a_fee_leg_beside_the_exchange_leg_of_a_split_is_part_of_what_the_euros_cost() {
    // The README of example 08: the fee is part of what the euros cost, so their basis is 9,500.00 USD and not 9,444.90.
    with_run(&format!("{WISE}{SENT}"), day(2025, 12, 31), |book, run| {
        let euros = &holding(book, run, "girokonto", "EUR").unwrap().lots;
        assert_eq!(euros.iter().map(|lot| (lot.qty.0, lot.basis.0)).collect::<Vec<_>>(), [(8_100_26, 9_500_00)]);
        assert_eq!(
            holding(book, run, "us-checking", "USD").unwrap().qty().0,
            20_000_00 - 9_500_00,
            "the fee is paid once"
        );
    });
}

#[test]
fn a_fee_leg_beside_the_exchange_leg_of_a_sale_comes_off_what_it_fetched() {
    // 900.00 EUR leave: 4.77 of them the fee (5.57 USD on the day) and 895.23 the exchange, which fetched 1,027.63 USD.
    let sold = "2025-07-08 girokonto 900.00 EUR ->\n  wise 4.77 EUR #fees\n  us-checking 1_027.63 USD\n";
    with_run(&format!("{WISE}{SENT}{sold}"), day(2025, 12, 31), |_, run| {
        let sale = run.gains.iter().find(|gain| gain.qty.0 == 895_23).expect("the exchange is a disposal");
        assert_eq!((sale.proceeds.0, sale.basis.0), (1_027_63 - 5_57, 1_049_93), "the sale's gain is less by the fee");
    });
}

#[test]
fn a_leg_that_arrives_beside_an_exchange_is_no_cost_of_it() {
    // Where the split's source is paid, a leg is money coming in, not a fee the source pays.
    let sold = "2025-07-08 -> us-checking 900.00 USD\n  wise 5.00 USD #fees\n  girokonto 800.00 EUR\n";
    with_run(&format!("{WISE}{SENT}{sold}"), day(2025, 12, 31), |_, run| {
        let sale = run.gains.iter().find(|gain| gain.qty.0 == 800_00).expect("the exchange is a disposal");
        assert_eq!(sale.proceeds.0, 895_00);
    });
}

#[test]
fn wash_sale_carries_a_loss_into_a_later_replacement_lot() {
    for text in [
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking 1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01
  fidelity-brokerage 5.000 VTI basis 330 USD since 2026-01-02

2026-01-20 checking 250 USD -> fidelity-brokerage 2.500 VTI basis 125 USD
2026-02-05 fidelity-brokerage 10.000 VTI -> checking 500 USD
2026-02-20 checking 250 USD -> fidelity-brokerage 2.500 VTI basis 125 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking           1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01
  fidelity-brokerage 5.000 VTI basis 330 USD since 2026-01-02

2026-01-20 checking                      -> fidelity-brokerage 2.500 VTI @ 100.00 USD basis 125 USD
2026-02-05 fidelity-brokerage 10.000 VTI -> checking                     @ 50.00 USD
2026-02-20 checking                      -> fidelity-brokerage 2.500 VTI @ 100.00 USD basis 125 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
    ] {
        with_run(text, day(2026, 2, 28), |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
            let mut sales: Vec<_> = run.gains.iter().filter(|gain| gain.day == day(2026, 2, 5)).collect();
            sales.sort_by_key(|gain| gain.acquired);
            assert_eq!(sales.len(), 2);
            assert_eq!(
                sales.iter().map(|gain| (gain.proceeds.0, gain.basis.0, gain.gain().0)).collect::<Vec<_>>(),
                [(25_000, 27_000, -2_000), (25_000, 33_000, -8_000)],
                "each of the two sold parcels carries its own loss amount"
            );
            let carried: Vec<_> = run
                .adjustments
                .iter()
                .filter_map(|adjustment| match adjustment.kind {
                    crate::AdjustmentKind::Carried { from, to: Some(to) } => Some((from, to, adjustment.amount.0)),
                    _ => None,
                })
                .collect();
            assert_eq!(carried.len(), 2, "prior and future replacement portions are each matched once: {carried:?}");
            assert_eq!(
                carried.iter().map(|(_, _, amount)| *amount).collect::<Vec<_>>(),
                [1_000, 1_000],
                "the first $20 parcel loss is split over the prior and future replacement shares"
            );
            let broker = holding(book, run, "assets/fidelity-brokerage", "VTI").unwrap();
            assert_eq!(broker.lots.len(), 2);
            assert_eq!(
                broker.lots.iter().map(|lot| (lot.qty.0, lot.basis.0)).collect::<Vec<_>>(),
                [(2_500, 13_500), (2_500, 13_500)],
                "each 2.5-share replacement gets only its apportioned $10 loss"
            );
            assert!(
                broker.lots.iter().all(|lot| lot.wash_matched),
                "both matched quantities stay ineligible for future replacement matches"
            );
            assert_eq!(
                broker.lots.iter().map(|lot| (lot.acquired, lot.held_since)).collect::<Vec<_>>(),
                [(day(2026, 1, 20), day(2026, 1, 1)), (day(2026, 2, 20), day(2026, 1, 1)),],
                "matched replacement shares retain their purchase date and tack the sold lot's holding period"
            );
            assert_eq!(
                run.pending_carries.len(),
                1,
                "the unmatched second lot loss remains pending through its window"
            );
            assert_eq!((run.pending_carries[0].quantity.0, run.pending_carries[0].amount.0), (5_000, 8_000));
        });
    }
}

#[test]
fn wash_sale_replacement_capacity_is_not_reused_by_a_later_sale() {
    for text in [
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking 1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01

2026-01-15 fidelity-brokerage 2.500 VTI -> checking 125 USD
2026-01-20 checking 250 USD -> fidelity-brokerage 2.500 VTI basis 125 USD
2026-02-01 fidelity-brokerage 2.500 VTI -> checking 125 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking           1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01

2026-01-15 fidelity-brokerage 2.500 VTI -> checking                     @ 50.00 USD
2026-01-20 checking                     -> fidelity-brokerage 2.500 VTI @ 100.00 USD basis 125 USD
2026-02-01 fidelity-brokerage 2.500 VTI -> checking                     @ 50.00 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
    ] {
        with_run(text, day(2026, 2, 1), |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
            let carried: Vec<_> = run
                .adjustments
                .iter()
                .filter_map(|adjustment| match adjustment.kind {
                    crate::AdjustmentKind::Carried { from: _, to: Some(to) } => Some((to, adjustment.amount.0)),
                    _ => None,
                })
                .collect();
            assert_eq!(
                carried.iter().map(|(_, amount)| *amount).collect::<Vec<_>>(),
                [1_000],
                "the replacement shares match the first sale only"
            );
            let broker = holding(book, run, "assets/fidelity-brokerage", "VTI").unwrap();
            assert_eq!(
                broker
                    .lots
                    .iter()
                    .map(|lot| (lot.qty.0, lot.basis.0, lot.acquired, lot.held_since, lot.wash_matched))
                    .collect::<Vec<_>>(),
                [(2_500, 13_500, day(2026, 1, 20), day(2026, 1, 1), true)],
                "a later loss does not add basis to or retack the already-matched replacement shares"
            );
            let remaining: i64 = run.pending_carries.iter().map(|carry| carry.amount.0).sum();
            assert_eq!(remaining, 1_000, "the second sale's loss remains pending");
        });
    }
}

#[test]
fn wash_sale_allocates_each_loss_to_distinct_replacement_shares() {
    for text in [
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking 1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01
  fidelity-brokerage 5.000 VTI basis 330 USD since 2026-01-02

2026-01-20 checking 500 USD -> fidelity-brokerage 10.000 VTI basis 500 USD
2026-02-05 fidelity-brokerage 10.000 VTI -> checking 500 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking           1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01
  fidelity-brokerage 5.000 VTI basis 330 USD since 2026-01-02

2026-01-20 checking                      -> fidelity-brokerage 10.000 VTI @ 50.00 USD basis 500 USD
2026-02-05 fidelity-brokerage 10.000 VTI -> checking                      @ 50.00 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
    ] {
        with_run(text, day(2026, 2, 6), |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
            let mut sales: Vec<_> = run.gains.iter().filter(|gain| gain.day == day(2026, 2, 5)).collect();
            sales.sort_by_key(|gain| gain.acquired);
            assert_eq!(
                sales.iter().map(|gain| (gain.proceeds.0, gain.basis.0, gain.gain().0)).collect::<Vec<_>>(),
                [(25_000, 27_000, -2_000), (25_000, 33_000, -8_000)],
                "the replacement cost is allocated to the two original loss lots in FIFO order"
            );
            let carried: Vec<_> = run
                .adjustments
                .iter()
                .filter_map(|adjustment| match adjustment.kind {
                    crate::AdjustmentKind::Carried { to: Some(_), .. } => Some(adjustment.amount.0),
                    _ => None,
                })
                .collect();
            assert_eq!(carried, [2_000, 8_000]);
            let broker = holding(book, run, "assets/fidelity-brokerage", "VTI").unwrap();
            let mut replacement: Vec<_> =
                broker.lots.iter().map(|lot| (lot.qty.0, lot.basis.0, lot.acquired, lot.held_since)).collect();
            replacement.sort_by_key(|lot| lot.3);
            assert_eq!(
                replacement,
                [
                    (5_000, 27_000, day(2026, 1, 20), day(2026, 1, 1)),
                    (5_000, 33_000, day(2026, 1, 20), day(2026, 1, 2)),
                ],
                "each five-share tranche gets its own loss basis and holding-period start"
            );
            assert!(run.pending_carries.is_empty());
        });
    }
}

#[test]
fn reselling_a_tacked_replacement_preserves_the_original_holding_period() {
    for text in [
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking 1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01

2026-01-15 fidelity-brokerage 2.500 VTI -> checking 125 USD
2026-01-20 checking 250 USD -> fidelity-brokerage 2.500 VTI basis 125 USD
2026-02-01 fidelity-brokerage 5.000 VTI -> checking 250 USD
2026-02-05 checking 500 USD -> fidelity-brokerage 5.000 VTI basis 250 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
        r"base USD
commodity USD
  precision 2
kind security : commodity
kind brokerage : asset
  law wash-sale
    on gain
    when amount.unit is security
    when gain < empty
    carry -gain to amount.unit within 30d
commodity VTI : security
  precision 3
opening 2026-01-01
  checking           1_000 USD
  fidelity-brokerage 5.000 VTI basis 270 USD since 2026-01-01

2026-01-15 fidelity-brokerage 2.500 VTI -> checking                     @ 50.00 USD
2026-01-20 checking                     -> fidelity-brokerage 2.500 VTI @ 100.00 USD basis 125 USD
2026-02-01 fidelity-brokerage 5.000 VTI -> checking                     @ 50.00 USD
2026-02-05 checking                     -> fidelity-brokerage 5.000 VTI @ 100.00 USD basis 250 USD
entity me
  assets/checking : asset
  assets/fidelity-brokerage : brokerage
    select fifo

",
    ] {
        with_run(text, day(2026, 2, 6), |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
            let broker = holding(book, run, "assets/fidelity-brokerage", "VTI").unwrap();
            assert_eq!(
                broker
                    .lots
                    .iter()
                    .map(|lot| (lot.qty.0, lot.basis.0, lot.acquired, lot.held_since, lot.wash_matched))
                    .collect::<Vec<_>>(),
                [
                    (2_500, 13_500, day(2026, 2, 5), day(2026, 1, 1), true),
                    (2_500, 13_500, day(2026, 2, 5), day(2026, 1, 1), true),
                ],
                "replacement shares inherit the original start, rather than the resold lot's purchase date"
            );
            assert_eq!(
                run.adjustments
                    .iter()
                    .filter_map(|adjustment| match adjustment.kind {
                        crate::AdjustmentKind::Carried { to: Some(_), .. } => Some(adjustment.amount.0),
                        _ => None,
                    })
                    .collect::<Vec<_>>(),
                [1_000, 1_000, 1_000]
            );
            assert!(run.pending_carries.is_empty());
        });
    }
}

// ─── Value recognized ahead of the window it belongs to ─────────────────────

const INSURANCE: &str = r"base USD
commodity USD
  precision 2
purpose insurance
budget insurance 1_200 USD yearly
purpose rent
budget rent 100 USD monthly
entity insurer
entity landlord

opening 2025-09-01
  checking 5_000 USD
entity me
  assets/checking : asset
";

/// What the limits read in each window, as `(first day, counted)`, for a purpose budget.
fn read(book: &Book, run: &Run, purpose: &str) -> Vec<(String, i64)> {
    let purpose = book.purpose(purpose).unwrap();
    let budget = book
        .budgets
        .iter()
        .find(|(_, budget)| budget.purpose == purpose)
        .map(|(_, budget)| budget)
        .expect("a budget for the purpose");
    let readings = run.headroom.iter().filter(|reading| reading.law == budget.law);
    readings.map(|reading| (reading.days.first().to_string(), reading.counted.qty.0)).collect()
}

fn broken<'r>(book: &Book, run: &'r Run) -> Vec<&'r str> {
    let named = |v: &&crate::Violation| book.budgets.iter().any(|(_, budget)| budget.law == v.law);
    run.violations.iter().filter(named).map(|v| run.diagnostics[v.diagnostic as usize].message.as_str()).collect()
}

#[test]
fn native_budget_limit_is_evaluated_from_its_linked_budget() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 100 USD monthly
entity landlord
opening 2025-09-01
  checking 500 USD
2025-09-05 checking -> landlord 101 USD #food
entity me
  checking : asset
";
    with_run(text, day(2025, 9, 30), |book, run| {
        assert!(run.diagnostics.iter().all(|diagnostic| diagnostic.code != "assertion-expression"));
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let violations: Vec<_> = run.violations.iter().filter(|violation| violation.law == budget.law).collect();
        assert_eq!(violations.len(), 1, "the native monthly budget should fire once: {violations:?}");
        let message = &run.diagnostics[violations[0].diagnostic as usize].message;
        assert!(
            message.contains("101.00 USD") && message.contains("100.00 USD"),
            "the generated law must read the linked Budget limit: {}",
            message
        );
        let headroom = run.headroom.iter().find(|read| read.law == budget.law).expect("budget comparison reading");
        assert_eq!(headroom.counted.qty.0, 101_00);
        assert_eq!(headroom.limit.qty.0, 100_00);
    });
}

#[test]
fn native_share_budget_reads_the_other_purpose_total() {
    let text = r"base USD
commodity USD
  precision 2
purpose earnings
purpose fun
budget fun 10% of #earnings monthly
entity employer
entity cinema
2025-09-01 checking <- employer 1_000 USD #earnings
2025-09-05 checking -> cinema   120 USD   #fun
entity me
  checking : asset
";
    with_run(text, day(2025, 9, 30), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native share budget declaration");
        let violations: Vec<_> = run.violations.iter().filter(|violation| violation.law == budget.law).collect();
        assert_eq!(violations.len(), 1, "the 10% allowance is exceeded: {violations:?}");
        let message = &run.diagnostics[violations[0].diagnostic as usize].message;
        assert!(
            message.contains("120.00 USD") && message.contains("100.00 USD"),
            "the generated law must scale #earnings by the linked rate: {message}"
        );
        let headroom = run.headroom.iter().find(|read| read.law == budget.law).expect("budget comparison reading");
        assert_eq!(headroom.counted.qty.0, 120_00);
        assert_eq!(headroom.limit.qty.0, 100_00);
    });
}

#[test]
fn native_carry_budget_compares_cumulative_spending_to_cumulative_allowance() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 100 USD monthly carries
entity grocer
opening 2025-09-01
  checking 1_000 USD
2025-09-05 checking -> grocer 120 USD #food
2025-10-05 checking -> grocer 120 USD #food
entity me
  checking : asset
";
    with_run(text, day(2025, 10, 31), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let violations: Vec<_> = run.violations.iter().filter(|violation| violation.law == budget.law).collect();
        assert_eq!(violations.len(), 2, "the overspend is reported in each affected month: {violations:?}");
        let messages: Vec<_> = violations
            .iter()
            .map(|violation| run.diagnostics[violation.diagnostic as usize].message.as_str())
            .collect();
        assert!(
            messages.iter().any(|message| message.contains("120.00 USD") && message.contains("100.00 USD")),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|message| message.contains("240.00 USD") && message.contains("200.00 USD")),
            "{messages:?}"
        );

        let mut readings: Vec<_> = run
            .headroom
            .iter()
            .filter(|reading| reading.law == budget.law)
            .map(|reading| (reading.days.first().to_string(), reading.counted.qty.0, reading.limit.qty.0))
            .collect();
        readings.sort();
        assert_eq!(readings, [("2025-09-01".into(), 120_00, 100_00), ("2025-10-01".into(), 240_00, 200_00)]);
    });
}

#[test]
fn native_carry_budget_rechecks_computed_limits_at_each_historical_period() {
    let text = r"base USD
commodity USD
  precision 2
purpose fun
budget fun (10% of total(in, month)) monthly carries
entity employer
entity cinema
2025-09-01 checking <- employer 1_000 USD
2025-09-05 checking -> cinema   120 USD   #fun
2025-10-01 checking <- employer 2_000 USD
2025-10-05 checking -> cinema   220 USD   #fun
entity me
  checking : asset
";
    with_run(text, day(2025, 10, 31), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let violations: Vec<_> = run.violations.iter().filter(|violation| violation.law == budget.law).collect();
        assert_eq!(violations.len(), 2, "the allowance is evaluated once per historical month: {violations:?}");
        let messages: Vec<_> = violations
            .iter()
            .map(|violation| run.diagnostics[violation.diagnostic as usize].message.as_str())
            .collect();
        assert!(
            messages.iter().any(|message| message.contains("120.00 USD") && message.contains("100.00 USD")),
            "{messages:?}"
        );
        assert!(
            messages.iter().any(|message| message.contains("340.00 USD") && message.contains("300.00 USD")),
            "{messages:?}"
        );
    });
}

#[test]
fn native_carry_budget_restores_terms_after_a_temporary_change() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 100 USD monthly carries
entity grocer
2025-09-05 checking -> grocer 120 USD #food
2025-10-01 #food now budget 200 USD monthly until 2025-10-31
2025-10-05 checking -> grocer 210 USD #food
2025-11-05 checking -> grocer 90 USD #food
entity me
  checking : asset
";
    with_run(text, day(2025, 11, 30), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let mut readings: Vec<_> = run
            .headroom
            .iter()
            .filter(|reading| reading.law == budget.law)
            .map(|reading| (reading.days.first().to_string(), reading.counted.qty.0, reading.limit.qty.0))
            .collect();
        readings.sort();
        assert_eq!(
            readings,
            [
                ("2025-09-01".into(), 120_00, 100_00),
                ("2025-10-01".into(), 330_00, 300_00),
                ("2025-11-01".into(), 420_00, 400_00),
            ],
            "the dated allowance applies through October, then the earlier terms resume"
        );
    });
}

#[test]
fn native_carry_budget_splits_periods_at_dated_cadence_changes() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 100 USD monthly carries
entity grocer
opening 2025-01-01
  checking 2_000 USD
2025-01-15 #food now budget 1_000 USD yearly carries
2025-04-01 #food now budget 100 USD monthly carries
2025-01-05 checking -> grocer 120 USD #food
2025-01-20 checking -> grocer 200 USD #food
2025-03-05 checking -> grocer 100 USD #food
2025-04-05 checking -> grocer 101 USD #food
entity me
  checking : asset
";
    with_run(text, day(2025, 4, 30), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let mut readings: Vec<_> = run
            .headroom
            .iter()
            .filter(|reading| reading.law == budget.law)
            .map(|reading| (reading.days.first(), reading.days.last(), reading.counted.qty.0, reading.limit.qty.0))
            .collect();
        readings.sort();
        assert!(readings.contains(&(day(2025, 1, 1), day(2025, 1, 31), 12_000, 10_000)), "{readings:?}");
        assert!(readings.contains(&(day(2025, 1, 15), day(2025, 12, 31), 42_000, 110_000)), "{readings:?}");
        assert!(readings.contains(&(day(2025, 4, 1), day(2025, 4, 30), 52_100, 120_000)), "{readings:?}");
        assert_eq!(run.violations.iter().filter(|violation| violation.law == budget.law).count(), 1);
    });
}

#[test]
fn native_carry_setting_is_inherited_when_a_dated_change_omits_it() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 100 USD monthly
entity grocer
opening 2025-01-01
  checking 1_000 USD
2025-02-01 #food now budget 100 USD monthly carries
2025-03-01 #food now budget 100 USD monthly
2025-01-05 checking -> grocer 120 USD #food
2025-02-05 checking -> grocer 80 USD #food
2025-03-05 checking -> grocer 110 USD #food
entity me
  checking : asset
";
    with_run(text, day(2025, 3, 31), |book, run| {
        let (_, budget) = book.budgets.iter().next().expect("native budget declaration");
        let mut readings: Vec<_> = run
            .headroom
            .iter()
            .filter(|reading| reading.law == budget.law)
            .map(|reading| (reading.days.first(), reading.counted.qty.0, reading.limit.qty.0))
            .collect();
        readings.sort();
        assert_eq!(
            readings,
            [(day(2025, 1, 1), 12_000, 10_000), (day(2025, 2, 1), 8_000, 10_000), (day(2025, 3, 1), 19_000, 20_000),],
            "a dated restatement inherits `carries` when it does not restate that property"
        );
    });
}

#[test]
fn native_carry_budget_limit_overflow_is_a_fault_not_wrapped_arithmetic() {
    let text = r"base USD
commodity USD
  precision 2
purpose food
budget food 1_000_000_000_000_000 USD yearly carries
entity grocer
opening 2025-01-01
  checking 10 USD
2025-01-05 checking -> grocer 1 USD #food
2125-01-05 checking -> grocer 1 USD #food
entity me
  checking : asset
";
    with_run(text, day(2125, 1, 31), |_, run| {
        assert!(
            run.diagnostics.iter().any(|diagnostic| diagnostic.code == "arithmetic"),
            "summing more than i64::MAX quanta of dated allowances must fault, not wrap: {:?}",
            run.diagnostics
        );
    });
}

#[test]
fn a_running_position_total_that_overflows_is_reported_and_skipped() {
    with_run_sources(
        &[
            ("std.ax", include_str!("../../systems/src/std.ax"), true),
            ("r13-sum-overflow.ax", include_str!("../../../tests/mistakes/robust/r13-sum-overflow.ax"), false),
        ],
        day(2026, 4, 30),
        |book, run| {
            let arithmetic: Vec<_> =
                run.diagnostics.iter().filter(|diagnostic| diagnostic.code == "arithmetic").collect();
            assert_eq!(arithmetic.len(), 8, "each overflowing daily flow is skipped: {arithmetic:#?}");
            assert!(run.diagnostics.iter().all(|diagnostic| diagnostic.code == "arithmetic"));
            let checking = holding(book, run, "checking", "USD").expect("the last representable balance remains held");
            assert_eq!(checking.qty(), Qty(9_200_000_000_000_100_000));
        },
    );
}

#[test]
fn a_self_transfer_debits_before_crediting_the_same_position() {
    let mut text = String::from("base USD\nuse std\n\n");
    let first = day(2026, 1, 8);
    for offset in 0..92 {
        let (year, month, day) = Day(first.0 + offset).ymd();
        text.push_str(&format!("{year:04}-{month:02}-{day:02} opening-source -> checking 1_000_000_000_000_000 USD\n"));
    }
    text.push_str(
        "2026-04-10 me/checking -> me/checking 1_000_000_000_000_000 USD\n\nentity me : person\n  checking : deposit\nentity opening-source : org\n",
    );

    with_run_sources(
        &[("std.ax", include_str!("../../systems/src/std.ax"), true), ("axiom.ax", &text, false)],
        day(2026, 4, 10),
        |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| diagnostic.code != "arithmetic"), "{:?}", run.diagnostics);
            let checking = holding(book, run, "checking", "USD").expect("the checking position remains held");
            assert_eq!(checking.qty(), Qty(9_200_000_000_000_000_000));
        },
    );
}

#[test]
fn a_flow_recognized_for_next_year_is_in_next_years_headroom_before_anything_else_lands_there() {
    let text = format!("{INSURANCE}2025-12-12 checking -> insurer 1_140 USD #insurance for 2026\n");
    with_run(&text, day(2026, 2, 14), |book, run| {
        let years = read(book, run, "insurance");
        assert_eq!(years, [("2025-01-01".into(), 0), ("2026-01-01".into(), 1_140_00)]);
        assert!(broken(book, run).is_empty());
    });
}

#[test]
fn a_native_budget_warning_tracks_its_latest_total_after_the_limit_breaks() {
    let text = format!(
        "{INSURANCE}2025-12-12 checking -> insurer 1_300 USD #insurance for 2026\n2026-01-05 checking -> insurer 50 USD #insurance\n"
    );
    with_run(&text, day(2026, 2, 14), |book, run| {
        let broken = broken(book, run);
        assert_eq!(broken.len(), 1, "{broken:?}");
        assert!(
            broken[0].contains("1,350.00 USD in 2026 against a limit of 1,200.00 USD, over by 150.00 USD"),
            "{}",
            broken[0]
        );
        assert_eq!(read(book, run, "insurance").last().unwrap().1, 1_350_00, "and the reading goes on counting");
    });
}

#[test]
fn a_range_reaches_each_month_it_covers_up_to_where_the_fold_has_got() {
    // 121 days from December to March: 31, 31, 28 and 31 of them.
    let text = format!("{INSURANCE}2025-12-01..2026-03-31 checking -> landlord 1_200 USD #rent\n");
    with_run(&text, day(2026, 1, 31), |book, run| {
        let months = read(book, run, "rent");
        assert_eq!(months, [("2025-12-01".into(), 307_44), ("2026-01-01".into(), 307_44)], "February is not here yet");
        assert_eq!(broken(book, run).len(), 2);
    });
    with_run(&text, day(2026, 6, 30), |book, run| {
        let months = read(book, run, "rent");
        let counted: Vec<_> = months.iter().map(|(_, counted)| *counted).collect();
        assert_eq!(counted, [307_44, 307_44, 277_68, 307_44], "the shares add up to the 1,200.00 USD");
        assert_eq!(broken(book, run).len(), 4);
    });
}

#[test]
fn a_planned_flow_reaches_the_months_ahead_as_its_ledger_advances() {
    let text = format!("{INSURANCE}2025-12-01 checking -> landlord 50 USD #rent\n");
    with_book(&text, |book| {
        let plan = crate::Plan::new(book);
        let mut ledger = plan.start(Options { today: day(2025, 12, 31), relaxed: false });
        ledger.advance(day(2025, 12, 31));
        // The rent flow again, 81 days from the tenth of January: 22, 28 and 31 of them.
        let mut prepaid = book.flows.iter().find(|(_, flow)| flow.day == day(2025, 12, 1)).unwrap().1.clone();
        prepaid.day = day(2026, 1, 10);
        prepaid.recognized = axiom_core::Days::new(day(2026, 1, 10), day(2026, 3, 31)).unwrap();
        prepaid.out.qty = axiom_core::Qty(1_200_00);
        prepaid.arrive = prepaid.out;
        let mut fork = ledger.fork();
        fork.apply(&prepaid);
        assert_eq!(fork.recorded().violations.len(), 1, "January, where the flow lands");
        fork.advance(day(2026, 3, 31));
        assert_eq!(fork.recorded().violations.len(), 3, "and February and March as the fork gets there");
    });
}

#[test]
fn computed_journal_amounts_are_evaluated_before_a_flow_lands() {
    let text = r"base USD
commodity USD
  precision 2
opening 2026-01-01
  checking 20 USD
2026-01-02 checking -> savings 50% of 20 USD
entity me
  checking : asset
  savings : asset
";
    with_run(text, day(2026, 1, 2), |book, run| {
        assert!(run.diagnostics.is_empty(), "computed journal amount: {:?}", run.diagnostics);
        assert_eq!(holding(book, run, "checking", "USD").unwrap().qty().0, 1_000);
        assert_eq!(holding(book, run, "savings", "USD").unwrap().qty().0, 1_000);
        let posted = run.posted.last().expect("the computed transfer is posted");
        assert_eq!((posted.out.0, posted.arrive.0), (1_000, 1_000));
    });
}

#[test]
fn inference_does_not_treat_a_computed_flow_placeholder_as_zero() {
    let text = r"base USD
commodity USD
  precision 2
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> savings 50% of 20 USD
2026-01-03 checking -> savings ? USD
2026-01-04 checking = 70 USD
entity me
  checking : asset
  savings : asset
";
    with_run(text, day(2026, 1, 4), |_, run| {
        assert!(
            run.diagnostics.iter().any(|diagnostic| diagnostic.code == "cannot-infer"),
            "the computed 10 USD movement must make the neighboring unknown opaque to the zero-placeholder solver: {:?}",
            run.diagnostics
        );
    });
}

#[test]
fn inference_counts_a_future_kept_contract_occurrence_with_a_residual_leg() {
    let text = r"base USD
commodity USD
  precision 2
entity me
  checking : asset
entity employer
entity irs
entity cash
contract paycheck with employer
  8_000 USD monthly on 13 into me
  -> irs 880 USD
  -> checking ...
  from 2026-02-01
opening 2026-02-01
  checking 1_000 USD
2026-02-08 checking -> cash ? USD
2026-02-13 paycheck
2026-02-14 checking = 7_120 USD
";
    with_run(text, day(2026, 2, 14), |book, run| {
        assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
        let cash = holding(book, run, "cash", "USD").expect("the unknown transfer reaches cash");
        assert_eq!(cash.qty().0, 100_000);
        assert_eq!(holding(book, run, "checking", "USD").unwrap().qty().0, 712_000);
    });
}

#[test]
fn a_computed_exchange_keeps_the_explicit_other_side() {
    for text in [
        r"base USD
commodity USD
  precision 2
commodity EUR
  precision 2
opening 2026-01-01
  checking 20 USD
2026-01-02 checking 10 USD -> wallet 50% of 20 EUR
entity me
  checking : asset
  wallet : asset
",
        r"base USD
commodity USD
  precision 2
commodity EUR
  precision 2
opening 2026-01-01
  checking 20 USD
2026-01-02 checking 10 USD -> wallet 50% of 20 EUR
entity me
  checking : asset
  wallet : asset
",
    ] {
        with_run(text, day(2026, 1, 2), |book, run| {
            assert!(run.diagnostics.is_empty(), "computed exchange: {:?}", run.diagnostics);
            assert_eq!(holding(book, run, "checking", "USD").unwrap().qty().0, 1_000);
            assert_eq!(holding(book, run, "wallet", "EUR").unwrap().qty().0, 1_000);
            let posted = run.posted.last().expect("the computed exchange is posted");
            assert_eq!((posted.out.0, posted.arrive.0), (1_000, 1_000));
        });
    }
}

/// A contract's laws, which no flow used to fire: the ones that judge are read as each of its occurrences posts.
#[test]
fn a_law_written_in_a_contract_judges_what_it_promises_and_reads_what_left() {
    let text = r#"base USD
commodity USD
  precision 2
commodity VTI
entity lender
opening 2026-01-01
  checking 10_000.00 USD
contract rent with lender
  1_000.00 USD monthly on 1 from checking
  from 2026-01-01
  law small
    on flow
    warn value(amount, USD) <= 500.00 USD "too much"
contract invest with lender
  buy VTI for 100.00 USD monthly on 15 from checking
  from 2026-01-01
  law spent
    on flow
    warn amount.unit is USD "what is judged is what left"
2026-01-02 VTI = 100.00 USD
2026-01-01 rent
2026-01-15 invest 5 VTI
entity me
  checking : asset
"#;
    with_run(text, day(2026, 1, 31), |_, run| {
        let codes: Vec<_> = run.diagnostics.iter().map(|diagnostic| diagnostic.code.as_ref()).collect();
        assert!(codes.contains(&"small"), "1,000.00 is more than 500.00: {codes:?}");
        assert!(!codes.contains(&"spent"), "the buy spent USD, and what it got is not what the law reads: {codes:?}");
    });
}
