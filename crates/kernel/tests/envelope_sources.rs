use axiom_kernel::{Money, Snapshot, Source};

#[test]
fn declared_custody_uses_the_shared_partial_address_resolver() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "use std\nkind jar : bank\n  has employer employer\nentity acme : employer\naccount me/acme/jar\nentity fund : envelope\n  via me/jar\nopening 2026-01-01\n  me/jar 100 USD for fund\n2026-01-02 fund -> vendor 40 USD\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot.run().balance(
            snapshot.book().names().get("me/acme/jar").unwrap(),
            snapshot.book().base(),
            snapshot.at(),
        ),
        Money::from(60)
    );
}

const BASE: &str = "use std\nbase USD\naccount checking : bank\naccount savings : bank\naccount second : bank\nentity vendor\nentity fund : envelope\n  via savings\nentity other : envelope\n  via savings\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> savings 200 USD for fund\n2026-01-02 checking -> savings 300 USD for other\n";
fn snapshot(lines: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("test.ax", format!("{BASE}{lines}"))],
        "2026-01-06".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}
fn balance(snapshot: &Snapshot, account: &str, value: i32) {
    assert_eq!(
        snapshot.run().balance(
            snapshot.book().names().get(account).unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        Money::from(value)
    );
}
fn tied(snapshot: &Snapshot, account: &str, entity: &str) -> Money {
    let book = snapshot.book();
    let run = snapshot.run();
    run.parcels
        .live()
        .filter(|&at| {
            run.positions[run.parcels.position[at] as usize]
                .key
                .place
                .label()
                == book.names().get(account).unwrap()
                && run.parcels.tie[at] == book.names().get(entity).unwrap()
        })
        .map(|at| run.parcels.quantity[at])
        .sum()
}
#[test]
fn explicit_source_selects_its_own_parcels_and_preserves_other_envelopes() {
    for (extra, amount, left) in [
        ("", 150, 50),
        ("2026-01-03 checking -> savings 100 USD\n", 250, 0),
        ("", 250, 0),
    ] {
        let s = snapshot(&format!("{extra}2026-01-04 fund -> vendor {amount} USD\n"));
        balance(
            &s,
            "savings",
            500 + if extra.is_empty() { 0 } else { 100 } - amount,
        );
        assert_eq!(tied(&s, "savings", "fund"), Money::from(left));
        assert_eq!(tied(&s, "savings", "other"), Money::from(300));
        let post = s.run().postings.last().unwrap();
        assert_eq!(s.book().text(post.from.label()), "savings");
        assert_eq!(
            s.book().text(s.book().events().last().unwrap().from),
            "fund"
        );
    }
}
#[test]
fn via_chooses_one_custody_account_and_internal_transfers_keep_the_tie() {
    let s = snapshot(
        "2026-01-03 checking -> second 100 USD for fund\n2026-01-04 fund -> vendor 250 USD\n",
    );
    balance(&s, "second", 100);
    balance(&s, "savings", 250);
    assert_eq!(tied(&s, "second", "fund"), Money::from(100));
    let s = snapshot("2026-01-04 fund -> second 150 USD\n");
    balance(&s, "second", 150);
    balance(&s, "savings", 350);
    assert_eq!(tied(&s, "second", "fund"), Money::from(150));
    let at = s
        .run()
        .parcels
        .live()
        .find(|&at| {
            s.run().parcels.tie[at] == s.book().names().get("fund").unwrap()
                && s.run().positions[s.run().parcels.position[at] as usize]
                    .key
                    .place
                    == axiom_kernel::ledger::Place::Account(s.book().names().get("second").unwrap())
        })
        .unwrap();
    assert_eq!(s.run().parcels.acquired[at], "2026-01-02".parse().unwrap());
    assert_eq!(s.run().parcels.basis(at).unwrap(), Money::from(150));
}
#[test]
fn returned_envelope_source_restores_physical_cash_as_untied_money() {
    let s = snapshot("2026-01-04 fund -> vendor 150 USD ^pay\n2026-01-05 ^pay returned\n");
    balance(&s, "savings", 500);
    assert_eq!(tied(&s, "savings", "fund"), Money::from(50));
    assert_eq!(s.book().text(s.run().payments[0].event().from), "savings");
    assert_eq!(
        s.book().text(s.run().postings.last().unwrap().to.label()),
        "savings"
    );
}
#[test]
fn affine_envelope_source_projects_against_physical_statements() {
    let s = snapshot(
        "2026-01-04 fund -> vendor ? USD ^pay\n2026-01-05 savings = 350 USD\n2026-01-06 ^pay returned\n2026-01-06 savings = 500 USD\n",
    );
    balance(&s, "savings", 500);
    assert_eq!(
        s.run().payments[0].event().quantity.unwrap().value,
        Money::from(150)
    );
}
#[test]
fn explicit_spender_priority_precedes_exact_and_pro_rata_policy() {
    for policy in ["exact", "prorata"] {
        let source = BASE.replace(
            "account savings : bank",
            &format!("account savings : bank\n  select {policy}"),
        );
        let source = format!(
            "{source}2026-01-03 checking -> savings 100 USD\n2026-01-04 fund -> vendor 100 USD\n"
        );
        let s = Snapshot::new(
            vec![Source::new("test.ax", source)],
            "2026-01-06".parse().unwrap(),
        );
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(tied(&s, "savings", "fund"), Money::from(100));
        assert_eq!(tied(&s, "savings", "other"), Money::from(300));
    }
}
#[test]
fn mixed_units_do_not_cross_relieve_and_laws_see_physical_custody() {
    let s = snapshot(
        "entity client\n2026-01-01 EUR = 1.2 USD\n2026-01-03 savings <- client 100 EUR for fund\n2026-01-04 fund -> vendor 50 EUR\n",
    );
    balance(&s, "savings", 500);
    assert_eq!(
        s.run().balance(
            s.book().names().get("savings").unwrap(),
            s.book().names().get("EUR").unwrap(),
            s.at()
        ),
        Money::from(50)
    );
    let source=BASE.replace("entity fund : envelope", "kind audited-envelope : envelope\n  law spent\n    on spend\n    require from != savings \"physical envelope source\"\nentity fund : audited-envelope");
    let s = Snapshot::new(
        vec![Source::new(
            "test.ax",
            format!(
                "{source}law context\n  on out\n  when from == savings\n  require from != savings \"physical savings source\"\n2026-01-04 fund -> vendor 150 USD\n"
            ),
        )],
        "2026-01-06".parse().unwrap(),
    );
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .collect::<Vec<_>>(),
        ["physical savings source", "physical envelope source"]
    );
    balance(&s, "savings", 350);
}
#[test]
fn later_compound_failure_rolls_back_earlier_envelope_relief() {
    let s = Snapshot::new(
        vec![Source::new(
            "test.ax",
            format!(
                "{BASE}account full : bank\nopening 2026-01-01\n  full 79228162514264337593543950335 USD\n2026-01-04 fund -> 2 USD\n  -> vendor 1 USD\n  -> full 1 USD\n"
            ),
        )],
        "2026-01-06".parse().unwrap(),
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == axiom_kernel::Code::Overflow),
        "{:?}",
        s.run().diagnostics
    );
    balance(&s, "savings", 500);
    assert_eq!(tied(&s, "savings", "fund"), Money::from(200));
    assert_eq!(s.run().postings.len(), 2);
}
#[test]
fn dated_via_properties_do_not_rebind_the_declared_custody_endpoint() {
    let s = snapshot(
        "2026-01-04 fund -> vendor 150 USD ^pay\n2026-01-05 fund now via second\n2026-01-06 ^pay returned\n2026-01-06 fund -> vendor 10 USD\n",
    );
    balance(&s, "savings", 490);
    balance(&s, "second", 0);
}
#[test]
fn envelope_shortfalls_are_plain_custody_debt_and_receipts_retire_them() {
    for extra in ["", "2026-01-02 savings -> vendor 300 USD\n"] {
        for repayment in [
            "2026-01-05 ^pay returned\n",
            "2026-01-05 savings <- client 250 USD\n",
        ] {
            let s = snapshot(&format!(
                "entity client\n{extra}2026-01-04 fund -> vendor 250 USD ^pay\n{repayment}"
            ));
            let run = s.run();
            let savings = s.book().names().get("savings").unwrap();
            let parcels: Money = run
                .parcels
                .live()
                .filter(|&at| {
                    run.positions[run.parcels.position[at] as usize]
                        .key
                        .place
                        .label()
                        == savings
                })
                .map(|at| run.parcels.quantity[at])
                .sum();
            let expected = if extra.is_empty() { 500 } else { 200 };
            balance(&s, "savings", expected);
            assert_eq!(parcels, Money::from(expected));
            let basis: Money = run
                .parcels
                .live()
                .filter(|&at| {
                    run.positions[run.parcels.position[at] as usize]
                        .key
                        .place
                        .label()
                        == savings
                })
                .map(|at| run.parcels.basis(at).unwrap())
                .sum();
            assert_eq!(basis, Money::from(expected));
        }
    }
}
#[test]
fn positive_tied_inventory_can_exceed_net_custody_and_all_excludes_plain_debt() {
    for (lines, expected, held) in [
        (
            "2026-01-04 fund -> vendor 450 USD\n2026-01-05 other -> vendor 200 USD\n",
            -150,
            100,
        ),
        (
            "2026-01-04 fund -> vendor 250 USD\n2026-01-05 other all USD -> vendor\n",
            -50,
            0,
        ),
        (
            "2026-01-03 checking -> savings 100 USD\n2026-01-04 fund all USD -> vendor\n",
            0,
            300,
        ),
        (
            "2026-01-03 checking -> savings 100 USD\n2026-01-04 fund all USD ->\n  -> vendor 150 USD\n  -> checking ...\n",
            0,
            300,
        ),
        (
            "2026-01-04 me -> vendor 250 USD\n  <- fund 150 USD\n  <- checking ...\n",
            350,
            300,
        ),
    ] {
        let s = snapshot(lines);
        balance(&s, "savings", expected);
        assert_eq!(tied(&s, "savings", "other"), Money::from(held));
        for (p, position) in s.run().positions.iter().enumerate() {
            let parcels: Money = s
                .run()
                .parcels
                .live()
                .filter(|&at| s.run().parcels.position[at] as usize == p)
                .map(|at| s.run().parcels.quantity[at])
                .sum();
            if position.key.place.label() == s.book().names().get("savings").unwrap() {
                assert_eq!(parcels, position.balance);
            }
        }
    }
}
#[test]
fn a_tied_receipt_keeps_its_parcels_and_the_existing_plain_debt() {
    let s = snapshot(
        "entity client\n2026-01-04 fund -> vendor 250 USD\n2026-01-05 savings <- client 100 USD for fund\n",
    );
    balance(&s, "savings", 350);
    assert_eq!(tied(&s, "savings", "fund"), Money::from(100));
    assert_eq!(tied(&s, "savings", "other"), Money::from(300));
    let savings = s.book().names().get("savings").unwrap();
    let plain: Money = s
        .run()
        .parcels
        .live()
        .filter(|&at| {
            s.run().positions[s.run().parcels.position[at] as usize]
                .key
                .place
                .label()
                == savings
                && s.run().parcels.tie[at] == axiom_kernel::Sym(0)
        })
        .map(|at| s.run().parcels.quantity[at])
        .sum();
    assert_eq!(plain, Money::from(-50));
}
#[test]
fn unknown_prefix_inventory_is_not_trusted_across_accounts_or_law_effects() {
    for law in [
        "",
        "\n  law transfer\n    on flow\n    when from == checking and date == 2026-01-04\n    derive client -> savings 100 USD",
    ] {
        let base = BASE.replace(
            "account checking : bank",
            &format!("account checking : bank{law}"),
        );
        let source = format!(
            "{base}entity client\n2026-01-03 fund -> vendor 250 USD\n2026-01-04 checking -> vendor ? USD\n2026-01-05 other all USD -> vendor\n2026-01-06 checking = 400 USD\n"
        );
        let s = Snapshot::new(
            vec![Source::new("test.ax", source)],
            "2026-01-06".parse().unwrap(),
        );
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.code == axiom_kernel::Code::Inference
                    && d.message.contains("unresolved amount")),
            "{:?}",
            s.run().diagnostics
        );
        assert!(
            s.run()
                .postings
                .iter()
                .all(|p| !(s.book().text(p.from.label()) == "checking"
                    && s.book().text(p.to.label()) == "vendor"))
        );
    }
}
#[test]
fn known_prefix_all_uses_the_existing_inventory_fold_during_inference() {
    let s = snapshot(
        "2026-01-03 fund -> vendor 250 USD\n2026-01-04 other all USD -> vendor\n2026-01-05 checking -> vendor ? USD\n2026-01-06 checking = 400 USD\n2026-01-06 savings = -50 USD\n",
    );
    balance(&s, "checking", 400);
    balance(&s, "savings", -50);
    assert_eq!(
        s.run()
            .postings
            .iter()
            .find(|p| s.book().text(p.from.label()) == "savings"
                && p.day == "2026-01-04".parse().unwrap())
            .unwrap()
            .known_amount()
            .value,
        Money::from(300)
    );
}
#[test]
fn custody_inheritance_is_resolved_and_invalid_custody_never_posts() {
    let source = BASE.replace(
        "entity fund : envelope\n  via savings",
        "kind savings-envelope : envelope\n  via savings\nentity fund : savings-envelope",
    );
    let s = Snapshot::new(
        vec![Source::new(
            "test.ax",
            format!("{source}2026-01-04 fund -> vendor 150 USD\n"),
        )],
        "2026-01-06".parse().unwrap(),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "savings", 350);
    for via in ["missing", "vendor"] {
        let source = BASE.replace(
            "entity fund : envelope\n  via savings",
            &format!("entity fund : envelope\n  via {via}"),
        );
        let s = Snapshot::new(
            vec![Source::new(
                "test.ax",
                format!(
                    "{source}2026-01-04 fund -> vendor 150 USD ^pay\n2026-01-05 ^pay returned\n"
                ),
            )],
            "2026-01-06".parse().unwrap(),
        );
        balance(&s, "savings", 500);
        assert_eq!(s.run().postings.len(), 2);
        assert!(s.run().payments.is_empty());
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("via must name one physical account"))
        );
    }
}
#[test]
fn ordinary_overdraft_receipts_and_all_are_independent_of_unused_custody_names() {
    for tied_receipt in [false, true] {
        let mut previous = None;
        for unused in ["", "entity unused : envelope\n  via savings\n"] {
            let source = format!(
                "use std\nbase USD\naccount cash : bank\naccount savings : bank\nentity client\nentity vendor\nentity fund : envelope\n{unused}opening 2026-01-01\n  cash 100 USD\n2026-01-02 cash -> vendor 150 USD\n2026-01-03 cash <- client 100 USD{}\n2026-01-04 cash all USD -> savings\n",
                if tied_receipt { " for fund" } else { "" }
            );
            let mut states = Vec::new();
            for (at, cash, savings, held) in [
                ("2026-01-02", -50, 0, 0),
                ("2026-01-03", 50, 0, if tied_receipt { 100 } else { 0 }),
                (
                    "2026-01-04",
                    if tied_receipt { -50 } else { 0 },
                    if tied_receipt { 100 } else { 50 },
                    if tied_receipt { 100 } else { 0 },
                ),
            ] {
                let s = Snapshot::new(
                    vec![Source::new("test.ax", source.clone())],
                    at.parse().unwrap(),
                );
                assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
                balance(&s, "cash", cash);
                balance(&s, "savings", savings);
                assert_eq!(
                    tied(
                        &s,
                        if at == "2026-01-04" {
                            "savings"
                        } else {
                            "cash"
                        },
                        "fund"
                    ),
                    Money::from(held)
                );
                for name in ["cash", "savings"] {
                    let account = s.book().names().get(name).unwrap();
                    let cash: Money = s
                        .run()
                        .positions
                        .iter()
                        .enumerate()
                        .filter(|(_, p)| p.key.place.label() == account)
                        .map(|(p, _)| s.run().plain_cash(p))
                        .sum();
                    let (quantity, basis) = s
                        .run()
                        .lots()
                        .filter(|lot| {
                            s.run().positions[lot.position as usize].key.place.label() == account
                        })
                        .fold((cash, cash), |(q, b), lot| {
                            (q + lot.quantity, b + lot.basis().unwrap())
                        });
                    assert_eq!(quantity, s.run().balance(account, s.book().base(), s.at()));
                    assert_eq!(basis, quantity);
                }
                let mut parcels: Vec<_> = s
                    .run()
                    .parcels
                    .live()
                    .map(|i| {
                        let p = &s.run().positions[s.run().parcels.position[i] as usize];
                        (
                            s.book().text(p.key.place.label()).to_owned(),
                            s.book().text(s.run().parcels.tie[i]).to_owned(),
                            s.run().parcels.quantity[i],
                            s.run().parcels.basis(i).unwrap(),
                            s.run().parcels.acquired[i],
                        )
                    })
                    .collect();
                parcels.sort();
                states.push(parcels);
            }
            if let Some(previous) = &previous {
                assert_eq!(previous, &states);
            }
            previous = Some(states);
        }
    }
}
#[test]
fn market_loss_and_negative_opening_share_signed_plain_custody() {
    for start in [
        "opening 2026-01-01\n  cash 100 USD\n2026-01-02 cash -> market 150 USD\n",
        "opening 2026-01-01\n  cash -50 USD\n",
    ] {
        let source = format!(
            "use std\nbase USD\naccount cash : bank\naccount savings : bank\nentity client\nentity fund : envelope\n{start}2026-01-03 cash <- client 100 USD for fund\n2026-01-04 cash all USD -> savings\n"
        );
        let s = Snapshot::new(
            vec![Source::new("test.ax", source)],
            "2026-01-06".parse().unwrap(),
        );
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        balance(&s, "cash", -50);
        balance(&s, "savings", 100);
        assert_eq!(tied(&s, "savings", "fund"), Money::from(100));
    }
}
