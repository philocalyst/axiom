use axiom_kernel::{
    forecast::{Spec, forecast},
    query::{Cell, Query, View},
    *,
};
use std::sync::atomic::AtomicBool;
fn day(s: &str) -> Day {
    s.parse().unwrap()
}
fn money(s: &str) -> Money {
    scalar::decimal(s).unwrap()
}
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("axiom.ax", text)], day("2026-12-31"))
}
fn balance(s: &Snapshot, account: &str, unit: &str) -> Money {
    s.run().balance(
        s.book().names().get(account).unwrap(),
        s.book().names().get(unit).unwrap(),
        s.at(),
    )
}
fn inventory(s: &Snapshot, position: usize, basis: bool) -> Money {
    s.run().plain_cash(position)
        + s.run()
            .lots()
            .filter(|lot| lot.position as usize == position)
            .map(|lot| {
                if basis {
                    lot.basis().unwrap()
                } else {
                    lot.quantity
                }
            })
            .sum::<Money>()
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:#?}", s.run().diagnostics);
}
#[test]
fn a_measure_retains_native_units_without_a_financial_law_occasion() {
    let s = snapshot(include_str!("fixtures/measure-laws.ax"));
    clean(&s);
    assert!(s.run().positions.is_empty());
    assert!(s.run().claims.is_empty());
    let counted: Money = s
        .run()
        .tallies
        .iter()
        .filter(|(key, _)| key.year == 2026 && s.book().text(key.line) == "deductions")
        .map(|(_, amount)| *amount)
        .sum();
    // Work/use observations retain their units; financial on-flow laws do not fire.
    assert_eq!(counted, Money::ZERO);
    assert_eq!(s.run().postings.len(), 1);
    let observation = &s.run().postings[0];
    assert_eq!(
        observation.known_amount(),
        Quantity::new(Money::from(3), s.book().names().get("MI").unwrap()),
    );
    assert!(matches!(
        observation.cause,
        ledger::PostingCause::Measured(MeasureAction::Use)
    ));
}
#[test]
fn transfers_conserve_value_and_namespaces_do_not_alias() {
    let s = snapshot(
        "account brokerage : brokerage\naccount savings : bank\nentity rent\npurpose rent : spending\ncontract rent with rent\n  10 USD monthly from savings\n  from 2026-01-01\nopening 2026-01-01\n  brokerage 100 USD\n2026-01-02 brokerage -> savings 30 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "brokerage", "USD"), money("70"));
    assert_eq!(balance(&s, "savings", "USD"), money("30"));
    let names = &s.book().names();
    assert_ne!(
        names.get_in(Namespace::Kind, "brokerage"),
        names.get_in(Namespace::Value, "brokerage")
    );
    assert_ne!(
        names.get_in(Namespace::Contract, "rent"),
        names.get_in(Namespace::Purpose, "rent")
    );
}
#[test]
fn lot_transfer_keeps_cost_and_acquisition_and_fifo_sale_is_exact() {
    let s = snapshot(
        "account cash : bank\naccount broker : brokerage\naccount other : brokerage\ncommodity ABC : security\n  precision 0\nopening 2026-01-01\n  cash 5000 USD\n2026-01-02 cash -> broker 10 ABC @ 100 USD\n2026-02-02 cash -> broker 10 ABC @ 200 USD\n2026-03-01 broker -> other 15 ABC\n2026-04-01 other 15 ABC -> cash @ 300 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "cash", "USD"), money("6500"));
    assert_eq!(balance(&s, "broker", "ABC"), money("5"));
    assert_eq!(balance(&s, "other", "ABC"), Money::ZERO);
    let sale = s.run().postings.last().unwrap();
    assert_eq!(sale.basis(s.run()).unwrap(), money("2000"));
    assert_eq!(sale.gain(s.run()).unwrap(), money("2500"));
    let live: Vec<_> = s
        .run()
        .parcels
        .live()
        .filter(|&i| {
            s.run().positions[s.run().parcels.position[i] as usize]
                .key
                .unit
                == s.book().names().get("ABC").unwrap()
        })
        .collect();
    assert_eq!(live.len(), 1);
    assert_eq!(s.run().parcels.acquired[live[0]], day("2026-02-02"));
}
#[test]
fn debt_payments_never_create_fictitious_parcels() {
    let s = snapshot(
        "account checking : bank\naccount visa : credit-card\nopening 2026-01-01\n  checking 500 USD\n2026-01-02 visa -> shop 100 USD\n2026-01-03 checking -> visa 25 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "visa", "USD"), money("-75"));
    assert_eq!(balance(&s, "checking", "USD"), money("475"));
    assert!(s.run().parcels.live().all(|i| {
        s.book().text(
            s.run().positions[s.run().parcels.position[i] as usize]
                .key
                .place
                .label(),
        ) != "visa"
    }));
}
#[test]
fn overdraft_repayment_keeps_inventory_equal_to_positive_balance() {
    let s = snapshot(
        "account checking : bank\nopening 2026-01-01\n  checking 50 USD\n2026-01-02 checking -> shop 80 USD\n2026-01-03 checking <- employer 100 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("70"));
    let total: Money = (0..s.run().positions.len())
        .map(|p| inventory(&s, p, false))
        .sum();
    assert_eq!(total, money("70"));
}
#[test]
fn foreign_income_keeps_its_observed_quantity_without_a_price() {
    let s = snapshot("account checking : bank\n2026-01-01 checking <- client 100 EUR\n");
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::MissingPrice)
    );
    assert_eq!(s.run().postings.len(), 1);
    assert_eq!(balance(&s, "checking", "EUR"), money("100"));
    assert_eq!(s.run().net_worth(s.book(), s.at()), Err(Code::MissingPrice));
}
#[test]
fn a_price_applies_for_its_whole_valid_day_and_not_before() {
    let s = snapshot(
        "account checking : bank\n2026-01-01 checking <- client 100 EUR\n2026-01-01 EUR = 1.10 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "EUR"), money("100"));
    assert_eq!(s.run().postings[0].basis(s.run()).unwrap(), money("110"));
    let before = snapshot(
        "account checking : bank\n2026-01-01 checking <- client 100 EUR\n2026-01-02 EUR = 1.10 USD\n",
    );
    assert_eq!(before.run().postings.len(), 1);
    assert_eq!(balance(&before, "checking", "EUR"), money("100"));
    assert!(
        before
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::MissingPrice)
    );
}
#[test]
fn invalid_exchange_price_cannot_mint_holdings() {
    for price in ["0", "-1"] {
        let s = snapshot(&format!(
            "account broker : brokerage\ncommodity ABC\nopening 2026-01-01\n  broker 100 USD\n2026-01-02 broker <- 10 ABC @ {price} USD\n"
        ));
        assert!(s.run().has_errors());
        assert_eq!(balance(&s, "broker", "USD"), money("100"));
        assert!(
            !s.run()
                .positions
                .iter()
                .any(|p| s.book().text(p.key.unit) == "ABC")
        );
    }
}
#[test]
fn a_split_shortfall_retains_every_observed_leg() {
    let s = snapshot(
        "account broker : brokerage\ncommodity ABC\nopening 2026-01-01\n  broker 100 USD\n2026-01-02 broker <- 10 ABC @ 10 USD\n2026-01-03 broker -> 14 ABC\n  -> one 4 ABC\n  -> two 10 ABC\n",
    );
    assert!(s.run().has_errors());
    assert_eq!(balance(&s, "broker", "ABC"), money("-4"));
    assert_eq!(s.run().postings.len(), 3);
}
#[test]
fn an_invalid_later_endpoint_rolls_back_earlier_split_legs() {
    let s = snapshot(
        "account checking : bank\naccount savings : bank\nasset building : thing\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> 20 USD\n  -> savings 10 USD\n  -> building 10 USD\n",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::WrongKind)
    );
    assert_eq!(balance(&s, "checking", "USD"), money("100"));
    assert_eq!(balance(&s, "savings", "USD"), Money::ZERO);
    assert!(s.run().postings.is_empty());
}
#[test]
fn partial_pending_settlements_and_returns_keep_auditable_balances() {
    let s = snapshot(
        "account checking : bank\nopening 2026-01-01\n  checking 200 USD\n2026-01-02 checking -> vendor (100 USD) ^check\n2026-01-03 ^check settled 40 USD\n2026-01-04 ^check settled 60 USD\n2026-01-05 ^check returned\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("200"));
    assert_eq!(s.run().payments[0].remaining(), money("100"));
    assert_eq!(s.run().payments[0].settled(), Money::ZERO);
}
#[test]
fn a_payment_reduces_only_the_claim_it_names_first() {
    let s = snapshot(
        "account checking : bank\n2026-01-01 client owes me 100 USD due 30d ^a\n2026-01-02 client owes me 100 USD due 30d ^b\n2026-01-03 checking <- client 40 USD ^b\n",
    );
    clean(&s);
    assert_eq!(s.run().claims[0].remaining(s.run()), money("100"));
    assert_eq!(s.run().claims[1].remaining(s.run()), money("60"));
    assert_eq!(balance(&s, "checking", "USD"), money("40"));
}
#[test]
fn restricted_money_keeps_its_tie_through_transfers() {
    let s = snapshot(
        "entity grant : restricted\naccount checking : bank\naccount savings : bank\n2026-01-01 checking <- grant 100 USD\n2026-01-02 checking -> savings 40 USD\n",
    );
    clean(&s);
    let tied = s
        .run()
        .parcels
        .live()
        .filter(|&i| s.run().parcels.tie[i] == s.book().names().get("grant").unwrap())
        .map(|i| s.run().parcels.quantity[i])
        .sum::<Money>();
    assert_eq!(tied, money("100"));
    let table = s.query(&Query {
        view: View::Available,
        ..Query::default()
    });
    let row = table.rows.iter().position(|row| matches!(&table.cells[row.cells.start as usize], Cell::Text(label) if label == "Available to spend")).unwrap();
    assert!(matches!(&table.row(row).unwrap()[4], Cell::Amount {value,..} if value.is_zero()));
}
#[test]
fn source_hash_and_anchors_have_different_jobs() {
    let a = snapshot("account checking : bank\n2026-01-01 checking <- acme 10 USD ^pay\n");
    let b = snapshot(
        "// a comment\naccount checking : bank\n2026-01-01 checking <- acme 20 USD ^pay\n",
    );
    assert_ne!(a.revision(), b.revision());
    assert_eq!(a.book().events()[0].anchor, b.book().events()[0].anchor);
}
#[test]
fn edits_are_atomic_versioned_and_undoable() {
    let mut session = Session::new(
        vec![Source::new("a.ax", "account checking : bank\n")],
        day("2026-01-01"),
    );
    let original = session.snapshot();
    let change = session
        .apply(
            original.revision(),
            &[FileEdit {
                file: 0,
                edit: Edit {
                    span: Span::new(0, 0),
                    text: "// hi\n".into(),
                },
            }],
        )
        .unwrap();
    assert_ne!(change.before, change.after);
    assert!(session.apply(original.revision(), &[]).is_err());
    assert_eq!(
        original.book().sources()[0].text(),
        "account checking : bank\n"
    );
    assert!(session.undo());
    assert_eq!(session.snapshot().revision(), original.revision());
    assert!(session.redo());
}
#[test]
fn preview_replaces_the_file_without_duplicate_declarations() {
    let s = snapshot("account checking : bank\n");
    let p = s.preview(
        "axiom.ax",
        "account checking : bank\n2026-01-01 checking <- acme 10 USD\n",
    );
    clean(&p);
    assert_eq!(p.book().sources().len(), 1);
    assert_eq!(balance(&p, "checking", "USD"), money("10"));
    assert!(s.book().events().is_empty());
}
#[test]
fn dates_recur_from_the_original_calendar_day() {
    let s = snapshot(
        "account checking : bank\ncontract bill\n  10 USD monthly on 31 from checking\n  from 2026-01-31\n  until 2026-04-30\n",
    );
    let days: Vec<_> = s
        .book()
        .scheduled_days(
            s.book()
                .promises()
                .regular(&s.book().promises()[0])
                .unwrap()
                .1,
            day("2026-01-01"),
            day("2026-12-31"),
        )
        .collect();
    assert_eq!(
        days,
        vec![
            day("2026-01-31"),
            day("2026-02-28"),
            day("2026-03-31"),
            day("2026-04-30")
        ]
    );
}
#[test]
fn forecasting_promises_is_repeatable_and_uses_the_same_fold() {
    let s = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank\nopening 2026-01-01\n  checking 100 USD\ncontract bill\n  10 USD monthly on 1 from checking\n  from 2026-02-01\n  until 2026-04-01\n",
        )],
        day("2026-01-31"),
    );
    let spec = Spec {
        until: day("2026-04-30"),
        paths: 4,
        infer: false,
        ..Spec::default()
    };
    let a = forecast(&s, &spec, &AtomicBool::new(false));
    let b = forecast(&s, &spec, &AtomicBool::new(false));
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        serde_json::to_value(&b).unwrap()
    );
    assert_eq!(a.bands.last().unwrap().median, money("70"));
    assert!(!a.diagnostics.iter().any(|d| d.code == Code::Missed));
}
#[test]
fn laws_use_the_same_unit_checked_expression_language() {
    let s = snapshot(
        "account checking : bank\nentity acme : employer\nlaw income\n  on in\n  when from is employer\n  count amount as wages\n  require false and (1 / 0 > 1) == false\n2026-01-01 checking <- acme 100 USD\n",
    );
    assert_eq!(
        s.run().tallies.values().copied().sum::<Money>(),
        money("100")
    );
    assert!(
        !s.run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("division by zero"))
    );
}
#[test]
fn zero_rate_annuity_and_simd_summaries_have_independent_answers() {
    assert_eq!(
        ledger::annuity(money("1200"), Money::ZERO, 12),
        Some(money("100"))
    );
    let (mean, sd) = forecast::moments(&[1., 2., 3., 4., 5.]);
    assert_eq!(mean, 3.);
    assert!((sd - 2_f64.sqrt()).abs() < 1e-10);
}
#[test]
fn exact_incidence_equations_solve_knowledge_and_refuse_cycles() {
    let s = snapshot(
        "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> savings ? USD\n2026-01-03 savings = 37.25 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("62.75"));
    assert_eq!(balance(&s, "savings", "USD"), money("37.25"));
    let cycle = snapshot(
        "account a : bank\naccount b : bank\n2026-01-01 a -> b ? USD\n2026-01-02 b -> a ? USD\n2026-01-03 a = empty\n",
    );
    assert!(
        cycle
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Inference)
    );
}
#[test]
fn a_repaid_loan_never_restarts_and_principal_is_a_debt_position() {
    let s = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n2026-01-01 loan\n",
        )],
        day("2026-01-01"),
    );
    let result = forecast(
        &s,
        &Spec {
            until: day("2026-06-30"),
            paths: 1,
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert!(
        !result
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        result.diagnostics
    );
    assert_eq!(result.bands.last().unwrap().median, Money::ZERO);
}
#[test]
fn prebook_loan_opening_uses_the_remaining_schedule() {
    let s = snapshot(
        "account checking : bank\ncontract loan with lender\n  loan 300 USD on 2025-01-01 at 0% over 3m\n  monthly on 1 from checking\nopening 2026-01-01\n  checking 100 USD\n2026-02-01 loan\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("100"));
    let loan = s
        .book()
        .names()
        .get_in(Namespace::Contract, "loan")
        .unwrap();
    assert_eq!(s.run().balance(loan, s.book().base(), s.at()), Money::ZERO);
}
#[test]
fn kind_slots_validate_required_roles_and_types() {
    let good = snapshot(
        "kind pension : bank\n  has beneficiary person\n  has limit USD\nentity alex : person\naccount retirement : pension\n  beneficiary alex\n  limit 24500 USD\n",
    );
    clean(&good);
    let bad = snapshot(
        "kind pension : bank\n  has beneficiary person\n  has limit USD\nentity acme : employer\naccount retirement : pension\n  beneficiary acme\n",
    );
    assert!(
        bad.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::MissingRole)
    );
    assert!(
        bad.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::WrongKind)
    );
}
#[test]
fn yearly_laws_report_obligations_without_inventing_a_book_liability() {
    let s = snapshot(
        "account checking : bank\nentity irs\nlaw federal-tax\n  each year\n  owe total(in, year) * 10% to irs as federal-tax\n2025-02-01 checking <- client 1000 USD\n2026-01-15 checking -> irs 100 USD ^federal-tax\n2026-02-01 checking <- client 2000 USD\n",
    );
    clean(&s);
    assert_eq!(s.run().effects.len(), 2);
    assert_eq!(s.run().effects[0].quantity.value, money("100"));
    assert_eq!(s.run().effects[1].quantity.value, money("200"));
    assert!(s.run().claims.is_empty());
    assert!(s.run().effects.iter().all(|effect| effect.due.is_some()));
    assert_eq!(s.run().net_worth(s.book(), s.at()), Ok(money("2900")));
}
#[test]
fn returned_pending_payment_reopens_the_original_claim() {
    let s = snapshot(
        "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-01 me owes vendor 100 USD ^bill\n2026-01-02 checking -> vendor (100 USD) ^check\n2026-01-03 ^check settled\n2026-01-04 ^check returned\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("100"));
    assert_eq!(s.run().claims[0].remaining(s.run()), money("100"));
    assert_eq!(
        s.run().settlements.iter().map(|s| s.amount).sum::<Money>(),
        Money::ZERO
    );
}
#[test]
fn a_payment_does_not_settle_a_different_owners_claim() {
    let s = snapshot(
        "entity alice : person\nentity bob : person\naccount a : bank\n  owner alice\naccount b : bank\n  owner bob\nopening 2026-01-01\n  a 100 USD\n  b 100 USD\n2026-01-01 alice owes vendor 50 USD ^alice\n2026-01-02 b -> vendor 50 USD\n",
    );
    clean(&s);
    assert_eq!(s.run().claims[0].remaining(s.run()), money("50"));
}
#[test]
fn subquantum_claims_are_rejected_and_stable_variance_keeps_small_spreads() {
    let s = snapshot("2026-01-01 client owes me 0.001 USD\n");
    assert!(s.run().has_errors());
    assert!(s.run().claims.is_empty());
    let values = [1e12 + 1., 1e12 + 2., 1e12 + 3., 1e12 + 4.];
    let (_, sd) = forecast::moments(&values);
    assert!((sd - 1.25_f64.sqrt()).abs() < 1e-9);
}
#[test]
fn explicitly_paired_exchange_preserves_both_quantities() {
    let s = snapshot(
        "account cash : bank\naccount broker : brokerage\ncommodity ABC\nopening 2026-01-01\n  cash 100 USD\n2026-01-02 cash 100 USD -> broker 7 ABC\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "cash", "USD"), Money::ZERO);
    assert_eq!(balance(&s, "broker", "ABC"), money("7"));
    assert_eq!(
        s.run()
            .parcels
            .live()
            .map(|i| s.run().parcels.basis(i).unwrap())
            .sum::<Money>(),
        money("100")
    );
}
#[test]
fn hifo_uses_exact_cost_ranking_and_prorata_conserves_small_quanta() {
    let mut text = String::from(
        "account broker : brokerage\n  select prorata\ncommodity ABC\n  precision 0\nopening 2026-01-01\n  broker 500 USD\n",
    );
    for day in 2..=6 {
        text.push_str(&format!("2026-01-{day:02} broker <- 1 ABC @ 100 USD\n"));
    }
    text.push_str("2026-01-07 broker -> 2 ABC @ 100 USD\n");
    let s = snapshot(&text);
    clean(&s);
    assert_eq!(balance(&s, "broker", "ABC"), money("3"));
    assert_eq!(
        s.run()
            .parcels
            .live()
            .filter(|&i| s.run().positions[s.run().parcels.position[i] as usize]
                .key
                .unit
                == s.book().names().get("ABC").unwrap())
            .map(|i| s.run().parcels.basis(i).unwrap())
            .sum::<Money>(),
        money("300")
    );
    let hifo = snapshot(
        "account broker : brokerage\n  select hifo\ncommodity ABC\nopening 2026-01-01\n  broker 300 USD\n2026-01-02 broker <- 1 ABC @ 100 USD\n2026-01-03 broker <- 1 ABC @ 200 USD\n2026-01-04 broker -> 1 ABC @ 300 USD\n",
    );
    clean(&hifo);
    assert_eq!(
        hifo.run()
            .postings
            .last()
            .unwrap()
            .gain(hifo.run())
            .unwrap(),
        money("100")
    );
}

#[test]
fn openings_preserve_basis_and_do_not_trigger_income_laws() {
    let s = snapshot(
        "account broker : brokerage\ncommodity ABC\nlaw wages\n  on in\n  count amount as income\nopening 2026-01-01\n  broker 10 ABC basis 250 USD since 2020-02-29\n2026-01-02 broker -> 2 ABC @ 40 USD\n",
    );
    clean(&s);
    assert_eq!(s.run().postings.len(), 1);
    assert_eq!(s.run().postings[0].basis(s.run()).unwrap(), money("50"));
    assert_eq!(s.run().postings[0].gain(s.run()).unwrap(), money("30"));
    let opening = Snapshot::new(s.book().sources().to_vec(), day("2026-01-01"));
    assert!(opening.run().tallies.is_empty());
    assert!(
        s.run()
            .parcels
            .live()
            .filter(|&i| s.run().parcels.quantity[i] == money("8"))
            .all(|i| s.run().parcels.acquired[i] == day("2020-02-29"))
    );
}
#[test]
fn coverage_and_owner_queries_use_the_requested_window_and_book() {
    let s = snapshot(
        "account checking : bank\naccount other : bank\n  owner alex\nentity alex : person\npurpose rent : spending\nopening 2026-01-01\n  checking 1000 USD\n  other 200 USD\n2026-01-01 checking -> landlord 300 USD #rent for 2026-01\n",
    );
    clean(&s);
    let flow = s.query(&Query {
        view: View::Flow,
        from: Some(day("2026-01-02")),
        until: Some(day("2026-01-31")),
        ..Query::default()
    });
    assert!(flow.diagnostics.is_empty());
    let Cell::Amount { value, .. } = &flow.row(0).unwrap()[1] else {
        panic!("amount expected")
    };
    assert_eq!(*value, -money("300") * money("30") / money("31"));
    let own = s.query(&Query {
        owner: Some("alex".into()),
        ..Query::default()
    });
    assert_eq!(own.rows.len(), 1);
    let Cell::Amount { value, .. } = own.row(0).unwrap()[1] else {
        panic!("amount expected")
    };
    assert_eq!(value, money("200"));
    let unknown = s.query(&Query {
        owner: Some("missing".into()),
        ..Query::default()
    });
    assert!(unknown.rows.is_empty());
    assert_eq!(unknown.diagnostics[0].code, Code::UnknownName);
}
#[test]
fn forecast_months_do_not_drift_after_february() {
    let s = Snapshot::new(
        vec![Source::new("axiom.ax", "account checking : bank\n")],
        day("2026-01-31"),
    );
    let result = forecast(
        &s,
        &Spec {
            until: day("2026-04-30"),
            paths: 1,
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert_eq!(
        result
            .bands
            .iter()
            .map(|b| b.day.to_string())
            .collect::<Vec<_>>(),
        ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30"]
    );
}
#[test]
fn serialized_dates_and_extreme_calendar_steps_are_checked() {
    assert!(serde_json::from_str::<Day>("2147483647").is_err());
    assert!(serde_json::from_str::<Day>("-2147483648").is_err());
    assert!(Day::EPOCH.add_days(i64::MAX).is_none());
    assert!(Day::MAX.add_days(1).is_none());
    assert!("0000-01-01".parse::<Day>().is_err());
}
#[cfg(feature = "parallel")]
#[test]
fn parallel_forecasts_do_not_depend_on_worker_scheduling() {
    let s = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank\n2026-01-01 checking -> shop 10 USD\n2026-01-08 checking -> shop 20 USD\n2026-01-15 checking -> shop 30 USD\n",
        )],
        day("2026-01-15"),
    );
    let spec = Spec {
        until: day("2026-06-30"),
        paths: 17,
        seed: 42,
        ..Spec::default()
    };
    let run = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| serde_json::to_value(forecast(&s, &spec, &AtomicBool::new(false))).unwrap())
    };
    assert_eq!(run(1), run(4));
}
proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(64))]
    #[test]
    fn transfers_conserve_cash_and_inventory_through_overdrafts(amounts in proptest::collection::vec(-100_000_i64..100_000, 1..80)) {
        use std::fmt::Write;
        let mut source = String::from("account a : bank\naccount b : bank\nopening 2026-01-01\n  a 100 USD\n");
        for cents in amounts {
            let value = Money::new(cents, 2);
            let (from, to) = if cents < 0 { ("b", "a") } else { ("a", "b") };
            writeln!(source, "2026-01-02 {from} -> {to} {} USD", value.abs()).unwrap();
        }
        let s = snapshot(&source);
        clean(&s);
        proptest::prop_assert_eq!(balance(&s, "a", "USD") + balance(&s, "b", "USD"), money("100"));
        for (p, position) in s.run().positions.iter().enumerate() {
            let quantity = inventory(&s, p, false);
            proptest::prop_assert_eq!(quantity, position.balance);
            proptest::prop_assert_eq!(inventory(&s, p, true), quantity);
        }
    }
}

#[test]
fn simd_variance_preserves_spread_when_the_reported_mean_rounds() {
    let (_, deviation) = forecast::moments(&[1e16, 1e16 + 2., 1e16 + 2., 1e16 + 2.]);
    assert!((deviation - 0.75_f64.sqrt()).abs() < 1e-12);
}

#[test]
fn signed_opening_fragments_preserve_inventory_and_debt_statements_are_positive() {
    let s = snapshot(
        "account checking : bank\naccount visa : credit-card\nopening 2026-01-01\n  checking -100 USD\n  checking 150 USD\n  checking -10 USD\n  visa 50 USD\n2026-01-02 visa = 50 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), money("40"));
    assert_eq!(balance(&s, "visa", "USD"), -money("50"));
    assert_eq!(
        (0..s.run().positions.len())
            .filter(|&p| !s.run().positions[p].key.place.is_debt(s.book()))
            .map(|p| inventory(&s, p, false))
            .sum::<Money>(),
        money("40")
    );
    assert_eq!(s.run().net_worth(s.book(), s.at()), Ok(money("-10")));
}

#[test]
fn daily_observations_are_not_a_calendar_habit() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "sampling.ax",
            include_str!("fixtures/forecast-sampling.ax"),
        )],
        day("2026-01-03"),
    );
    let result = forecast(
        &snapshot,
        &Spec {
            until: day("2026-01-04"),
            paths: 32,
            seed: 19,
            ..Default::default()
        },
        &AtomicBool::new(false),
    );
    assert!(result.diagnostics.is_empty());
    assert_eq!(result.paths, 32);
    assert_eq!(result.bands.len(), 2);
    assert!(result.bands.iter().all(|b| b.committed == money("93")
        && b.worth == money("93")
        && b.low == money("93")
        && b.high == money("93")));
}
#[test]
fn historical_counter_sampler_takes_the_remainder_before_pointer_width() {
    let mut terminals: Vec<_> = (0..32)
        .map(|path| {
            let random =
                forecast::mix(19 ^ forecast::mix(path) ^ forecast::mix(0) ^ forecast::mix(0));
            93.0 - [1.0, 2.0, 4.0][(random % 3) as usize]
        })
        .collect();
    terminals.sort_by(f64::total_cmp);
    // Historical empirical policy proof; public forecasts now use calendar
    // habits and category histories, as the actual reference does.
    assert_eq!(forecast::moments(&terminals).0, 90.65625);
}
