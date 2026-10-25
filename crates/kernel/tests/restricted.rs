use axiom_kernel::*;

fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn remaining(snapshot: &Snapshot, subject: &str) -> Money {
    let subject = snapshot.book().names().get(subject).unwrap();
    snapshot
        .run()
        .parcels
        .live()
        .filter(|&at| snapshot.run().parcels.tie[at] == subject)
        .map(|at| snapshot.run().parcels.quantity[at])
        .sum()
}

#[test]
fn permitted_funds_go_first_and_internal_transfers_keep_them_tied() {
    let snapshot = snapshot(
        "use std
purpose garden : spending
entity foundation : grant
  grant-purpose garden
  until 2026-01-05
  law funded
    on spend
    count amount as funded
account checking : bank
account savings : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking <- foundation 100 USD
2026-01-03 checking -> savings 50 USD
2026-01-04 checking -> nursery 100 USD #garden
2026-01-05 checking -> cafe 10 USD #dining
",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    assert_eq!(remaining(&snapshot, "foundation"), Money::ZERO);
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("funded").unwrap(), 2026),
        Some(money("100"))
    );
    assert_eq!(
        snapshot
            .run()
            .positions
            .iter()
            .map(|position| position.balance)
            .sum::<Money>(),
        money("90")
    );
}

#[test]
fn refused_funds_remain_available_but_their_actual_spending_is_judged_once() {
    let snapshot = snapshot(
        "use std
purpose garden : spending
entity foundation : grant
  grant-purpose garden
  law funded
    on spend
    count amount as funded
account checking : bank
2026-01-02 checking <- foundation 100 USD
2026-01-03 checking -> cafe 25 USD #dining
",
    );
    let violations: Vec<_> = snapshot
        .run()
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == Code::Law)
        .collect();
    assert_eq!(violations.len(), 1);
    assert!(violations[0].message.contains("outside its purpose"));
    assert_eq!(remaining(&snapshot, "foundation"), money("75"));
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("funded").unwrap(), 2026),
        Some(money("25"))
    );
}

#[test]
fn permission_probes_leave_neither_penalties_nor_counts_in_the_ledger() {
    let snapshot = snapshot(
        "purpose garden : spending
purpose dining : spending
entity foundation : restricted
  law purpose
    on spend
    count amount as evaluated
    require purpose is garden else owe 1 USD to authority by date(year, 4, 15) as penalty
account checking : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking <- foundation 100 USD
2026-01-03 checking -> cafe 25 USD #dining
",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    assert_eq!(remaining(&snapshot, "foundation"), money("100"));
    assert!(snapshot.run().claims.is_empty());
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("evaluated").unwrap(), 2026),
        Some(Money::ZERO)
    );
    assert!(snapshot.run().effects.is_empty());
}

#[test]
fn a_deadline_reads_the_market_quantity_of_tied_lots_across_accounts() {
    let snapshot = snapshot(
        "entity foundation : restricted
  law deadline
    by 2026-01-05
    count remaining as left
account checking : bank
account savings : bank
2026-01-02 checking <- foundation 100 USD
2026-01-03 checking -> savings 40 USD
2026-01-04 savings -> vendor 15 USD
",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("left").unwrap(), 2026),
        Some(money("85"))
    );
}

#[test]
fn attributing_a_flow_to_an_owner_does_not_select_a_nonexistent_parcel_tie() {
    let snapshot = snapshot(
        "entity studio
account business : bank
  owner studio
account personal : bank
opening 2026-01-01
  business 500 USD
  personal 1000 USD
2026-01-02 business -> merchant 100 USD for studio
2026-01-03 personal -> business 200 USD for studio
",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    let business = snapshot.book().names().get("business").unwrap();
    assert_eq!(
        snapshot
            .run()
            .balance(business, snapshot.book().base(), snapshot.at()),
        money("600")
    );
    assert!(
        snapshot
            .run()
            .parcels
            .live()
            .all(|index| snapshot.run().parcels.tie[index] == Sym(0))
    );
}

#[test]
fn explicitly_holding_for_the_destination_owner_releases_the_carried_tie() {
    let snapshot = snapshot(
        "entity foundation : restricted
account checking : bank
account savings : bank
2026-01-02 checking <- foundation 100 USD
2026-01-03 checking -> savings 40 USD for me
",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    assert_eq!(remaining(&snapshot, "foundation"), money("60"));
}
