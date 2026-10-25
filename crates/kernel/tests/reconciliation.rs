use axiom_kernel::{ledger::Disposition, *};

fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", source)],
        "2026-12-31".parse().unwrap(),
    )
}
fn balance(snapshot: &Snapshot, account: &str) -> Money {
    snapshot.run().balance(
        snapshot.book().names().get(account).unwrap(),
        snapshot.book().base(),
        snapshot.at(),
    )
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
}

#[test]
fn refused_gaps_report_only_changes_and_keep_statement_windows() {
    let snapshot = book(
        "account checking : bank
opening 2026-01-01
  checking 1000 USD
2026-01-02 checking = 1000 USD
2026-01-10 checking = 955 USD
2026-01-20 checking = 955 USD
2026-01-25 checking <- employer 100 USD
2026-01-30 checking = 1055 USD
2026-02-01 checking = 1045 USD
",
    );
    let errors: Vec<_> = snapshot
        .run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Assertion)
        .collect();
    assert_eq!(errors.len(), 2);
    assert!(errors[0].message.contains("new difference -45"));
    assert!(errors[1].message.contains("new difference -10"));
    assert_eq!(balance(&snapshot, "checking"), money("1100"));
    assert_eq!(snapshot.run().statements[4].previous, Some(3));
    assert_eq!(errors[1].related.len(), 1, "no posting in the last window");
}

#[test]
fn accepting_a_gap_posts_a_law_visible_transfer_and_checks_later_statements() {
    let snapshot = book(
        "account wallet : cash
  law visits
    on out
    count 1 USD as visits
opening 2026-01-01
  wallet 390.90 USD
2026-01-02 wallet = 367.90 USD !
2026-01-03 wallet = 367.90 USD
",
    );
    clean(&snapshot);
    assert_eq!(balance(&snapshot, "wallet"), money("367.90"));
    assert_eq!(snapshot.run().postings.len(), 1);
    assert_eq!(snapshot.run().postings[0].known_amount().value, money("23"));
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("visits").unwrap(), 2026),
        Some(Money::ONE)
    );
    assert!(matches!(
        snapshot.run().statements[0].disposition,
        Disposition::Adjusted { .. }
    ));
    assert_eq!(
        snapshot.run().statements[1].disposition,
        Disposition::Matched
    );
}

#[test]
fn a_gap_via_an_account_resolves_its_path_and_respects_debt_display_signs() {
    let snapshot = book(
        "account assets/checking : bank
account visa : credit-card
opening 2026-01-01
  assets/checking 1000 USD
  visa 100 USD
2026-01-02 visa = 75 USD via checking
",
    );
    clean(&snapshot);
    assert_eq!(balance(&snapshot, "visa"), -money("75"));
    assert_eq!(balance(&snapshot, "assets/checking"), money("975"));
    assert_eq!(
        snapshot.run().postings[0].from.label(),
        snapshot.book().names().get("assets/checking").unwrap()
    );
}

#[test]
fn market_growth_has_no_basis_and_market_losses_leave_basis_with_survivors() {
    let snapshot = book(
        "account investment : brokerage
opening 2026-01-01
  investment 100 USD
2026-01-02 investment = 150 USD via market
2026-01-03 investment = 120 USD via market
",
    );
    clean(&snapshot);
    let run = snapshot.run();
    assert_eq!(balance(&snapshot, "investment"), money("120"));
    assert_eq!(
        run.parcels
            .live()
            .map(|at| run.parcels.basis(at).unwrap())
            .sum::<Money>(),
        money("100")
    );
    assert_eq!(
        run.postings
            .iter()
            .map(|p| p.gain(run).unwrap())
            .sum::<Money>(),
        Money::ZERO
    );
    assert!(
        run.parcels
            .live()
            .any(|at| run.parcels.basis(at).unwrap() != run.parcels.quantity[at])
    );
}

#[test]
fn an_unresolved_flow_does_not_produce_false_statement_errors() {
    let snapshot = book(
        "account checking : bank
account cash : cash
opening 2026-01-01
  checking 1000 USD
2026-01-02 checking -> cash ? USD
2026-01-03 checking -> shop ? USD
2026-01-04 checking = 800 USD
2026-01-05 checking = 800 USD
",
    );
    assert!(
        !snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Assertion)
    );
    assert_eq!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Information)
            .count(),
        1
    );
    assert!(
        snapshot
            .run()
            .statements
            .iter()
            .all(|s| s.disposition == Disposition::Unchecked)
    );
}

#[test]
fn accepting_a_gap_does_not_invent_a_solution_for_an_unknown_payment() {
    let snapshot = book(
        "account checking : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> shop ? USD
2026-01-03 checking = 80 USD !
2026-01-04 checking <- client 10 USD
2026-01-05 checking = 90 USD
",
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Inference && d.severity == Severity::Error)
    );
    assert_eq!(balance(&snapshot, "checking"), money("90"));
    assert!(
        !snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Assertion && d.severity == Severity::Error)
    );
}

#[test]
fn inference_uses_statement_windows_and_keeps_an_unaccepted_earlier_gap() {
    let snapshot = book(
        "account checking : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking = 90 USD
2026-01-03 checking -> shop ? USD
2026-01-04 checking = 70 USD
",
    );
    assert_eq!(snapshot.run().postings[0].known_amount().value, money("20"));
    assert_eq!(balance(&snapshot, "checking"), money("80"));
    assert_eq!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count(),
        1
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code == Code::Assertion)
    );
}
