use axiom_kernel::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(text: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", text)], day(at))
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn loan(s: &Snapshot) -> Sym {
    s.book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap()
}
fn balances(s: &Snapshot, cash: &str, debt: &str) {
    clean(s);
    assert_eq!(
        s.run().balance(
            s.book().names().get("checking").unwrap(),
            s.book().base(),
            s.at()
        ),
        money(cash)
    );
    assert_eq!(
        s.run().balance(loan(s), s.book().base(), s.at()),
        -money(debt)
    );
}
const FIXED: &str = include_str!("fixtures/loan-terms/loan-fixed.ax");
const RESET: &str = include_str!("fixtures/loan-terms/loan-reset.ax");
#[test]
fn nested_recast_changes_payment_while_shortening_keeps_it() {
    let recast = snapshot(
        include_str!("fixtures/loan-terms/loan-recast.ax"),
        "2026-04-01",
    );
    let shorten = snapshot(
        include_str!("fixtures/loan-terms/loan-shorten.ax"),
        "2026-04-01",
    );
    balances(&recast, "999368.67", "101072.84");
    balances(&shorten, "999048.11", "100752.28");
    let payments = |s: &Snapshot| s.book().loan_schedule(loan(s)).unwrap().payments().count();
    assert_eq!(payments(&recast), 36);
    assert_eq!(payments(&shorten), 33);
    let april = recast
        .book()
        .loan_schedule(loan(&recast))
        .unwrap()
        .payment(day("2026-04-01"))
        .unwrap();
    assert_eq!(
        (april.interest, april.principal),
        (money("519.42"), money("2810.65"))
    );
}
#[test]
fn periodic_rates_and_payment_counts_come_from_cadence() {
    let fixed = snapshot(FIXED, "2026-04-01");
    balances(&fixed, "1009048.11", "110802.28");
    let rated = snapshot(
        include_str!("fixtures/loan-terms/loan-rate.ax"),
        "2026-03-01",
    );
    balances(&rated, "1012537.79", "114014.91");
    let quarterly = snapshot(
        include_str!("fixtures/loan-terms/loan-quarterly.ax"),
        "2026-05-01",
    );
    balances(&quarterly, "997996.80", "101458.78");
    assert_eq!(
        quarterly
            .book()
            .loan_schedule(loan(&quarterly))
            .unwrap()
            .payments()
            .count(),
        12
    );
}
#[test]
fn reset_uses_latest_dated_index_and_same_day_lender_rate_wins() {
    let s = snapshot(RESET, "2026-08-01");
    balances(&s, "994399.62", "98361.18");
    let changed = snapshot(
        &format!("{RESET}2026-08-01 home-loan now at 9%\n"),
        "2026-08-01",
    );
    clean(&changed);
    let august = changed
        .book()
        .loan_schedule(loan(&changed))
        .unwrap()
        .payment(day("2026-08-01"))
        .unwrap();
    assert_eq!(
        (august.interest, august.principal, august.remaining),
        (money("760.99"), money("3028.57"), money("98437.33"))
    );
    let last = snapshot(
        include_str!("fixtures/loan-terms/loan-reset-last-due.ax"),
        "2029-01-01",
    );
    clean(&last);
    let last_payment = last
        .book()
        .loan_schedule(loan(&last))
        .unwrap()
        .payment(day("2029-01-01"))
        .unwrap();
    assert_eq!(
        (
            last_payment.interest,
            last_payment.principal,
            last_payment.remaining
        ),
        (money("16.97"), money("3703.63"), Money::ZERO)
    );
    let yearly = snapshot(
        include_str!("fixtures/loan-terms/loan-reset-year.ax"),
        "2026-08-01",
    );
    balances(&yearly, "994399.62", "98361.18");
}
#[test]
fn a_missing_index_keeps_the_valid_prefix_and_does_not_poison_earlier_runs() {
    let source = RESET.replace(
        "  2020-01-01 2%\n  2026-01-01 5.5%\n  2027-01-01 7%",
        "  2026-09-01 5.5%",
    );
    let before = snapshot(&source, "2026-07-01");
    // The source includes later facts; fold to the earlier day explicitly.
    let run = evaluate(before.book(), day("2026-07-01"));
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    let schedule = before.book().loan_schedule(loan(&before)).unwrap();
    assert_eq!(schedule.payments().count(), 6);
    assert!(schedule.payment(day("2026-07-01")).is_some());
    assert!(schedule.payment(day("2026-08-01")).is_none());
    let after = evaluate(before.book(), day("2026-08-01"));
    assert!(
        after
            .diagnostics
            .iter()
            .any(|d| d.message.contains("no positive constant rate"))
    );
}
#[test]
fn loan_options_are_closed_and_duplicates_are_diagnosed() {
    for option in [
        "prepay mystery",
        "prepay recasts\n    prepay shortens",
        "day-count act/365",
        "resets 0m from 2026-08-01 to idx + 2%",
        "resets 1y from 2026-01-01 to idx + 2%",
        "resets 1y from 2026-08-01 to idx + 2% cap -1%",
        "resets 1y from 2026-08-01 to idx + 2% cap 1% cap 2%",
    ] {
        let s = snapshot(
            &FIXED.replace("for condo\n", &format!("for condo\n    {option}\n")),
            "2026-04-01",
        );
        assert!(s.run().has_errors(), "accepted {option}");
    }
}
#[test]
fn parameter_rows_use_full_dates_and_stable_same_day_restatements() {
    let source = "account checking\nparam cutoff\n  2026 1 USD\n  2026-06-15 2 USD\n  2026-06-15 3 USD\n  2027 4 USD\nlaw read\n  on in\n  count cutoff[date] as selected\n2026-06-14 client -> checking 1 USD\n2026-06-15 client -> checking 1 USD\n";
    let s = snapshot(source, "2026-06-15");
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("selected").unwrap(), 2026),
        Some(money("4"))
    );
}
#[test]
fn reset_index_does_not_capture_caller_dependent_parameter_expressions() {
    for expression in ["(4% + 1.5%)", "(amount / 1 USD)"] {
        let source = RESET.replace("2026-01-01 5.5%", &format!("2026-01-01 {expression}"));
        let s = snapshot(&source, "2026-08-01");
        assert!(s.run().has_errors());
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("no positive constant rate"))
        );
    }
}

#[test]
fn an_unrequested_missing_index_does_not_invent_an_error_or_another_payment() {
    let source = RESET
        .replace(
            "  2020-01-01 2%\n  2026-01-01 5.5%\n  2027-01-01 7%",
            "  2026-09-01 5.5%",
        )
        .replace("2026-08-01 home-loan\n", "");
    balances(&snapshot(&source, "2026-08-01"), "998096.22", "101465.90");
}
