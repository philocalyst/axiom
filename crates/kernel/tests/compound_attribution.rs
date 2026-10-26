use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};

const BASE: &str = "use std\nbase USD\nentity me : person\n  born 1960-01-01\nentity jordan : person\n  born 2000-01-01\nentity ann : org\nentity vendor : org\naccount checking : bank\naccount other : bank\n  owner jordan\npurpose tagged : spending\n  law parents\n    on flow\n    count value(amount, USD) as parents\n  law older\n    on flow\n    when owner.age >= 50y\n    count value(amount, USD) as older\n";
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("attribution.ax", source)],
        "2026-02-06".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn tally(s: &Snapshot, line: &str, owner: &str) -> Money {
    s.run()
        .tallies
        .iter()
        .filter(|(key, _)| s.book().text(key.line) == line && s.book().text(key.owner) == owner)
        .map(|(_, amount)| *amount)
        .sum()
}
fn flow(s: &Snapshot, owner: &str) -> Money {
    s.query(&Query {
        view: View::Flow,
        target: Some("tagged".into()),
        owner: Some(owner.into()),
        ..Default::default()
    })
    .cells
    .iter()
    .filter_map(|cell| match cell {
        Cell::Amount { value, .. } => Some(*value),
        _ => None,
    })
    .sum()
}

#[test]
fn implicit_components_bind_their_owner_after_their_normalized_ends() {
    for header in ["me <- ann", "ann ->"] {
        let s = snapshot(&format!(
            "{BASE}2026-02-03 {header} 300 USD #tagged\n  -> checking 80 USD\n  -> vendor 120 USD\n  -> other 100 USD\n"
        ));
        clean(&s);
        let header = s
            .book()
            .events()
            .iter()
            .find(|e| matches!(e.action, Action::Compound(_)))
            .unwrap();
        assert_eq!(header.attribution.owner, Sym(0));
        assert_eq!(tally(&s, "parents", "me"), Money::from(200));
        assert_eq!(tally(&s, "parents", "jordan"), Money::from(100));
        assert_eq!(tally(&s, "older", "me"), Money::from(200));
        assert_eq!(tally(&s, "older", "jordan"), Money::ZERO);
        let owners: Vec<_> = s
            .run()
            .postings
            .iter()
            .map(|p| s.book().text(p.attribution.owner))
            .collect();
        assert_eq!(owners, ["me", "me", "jordan"]);
        assert_eq!(flow(&s, "me"), Money::from(-40));
        assert_eq!(flow(&s, "jordan"), Money::from(100));
    }
}

#[test]
fn lexical_leg_ownership_overrides_header_ownership_without_changing_physical_title() {
    for (header, leg, mine, theirs) in [
        (" for me", "", 300, 0),
        (" for jordan", "", 0, 300),
        (" for me", " for jordan", 220, 80),
        (" for jordan", " for me", 80, 220),
        ("", " for jordan", 120, 180),
    ] {
        let s = snapshot(&format!(
            "{BASE}2026-02-03 me <- ann 300 USD #tagged{header}\n  -> checking 80 USD{leg}\n  -> vendor 120 USD\n  -> other 100 USD\n"
        ));
        clean(&s);
        assert_eq!(
            tally(&s, "parents", "me"),
            Money::from(mine),
            "{header}: {leg}"
        );
        assert_eq!(
            tally(&s, "parents", "jordan"),
            Money::from(theirs),
            "{header}: {leg}"
        );
        let checking = s.book().names().get("checking").unwrap();
        let other = s.book().names().get("other").unwrap();
        assert_eq!(
            s.run().balance(checking, s.book().base(), s.at()),
            Money::from(80)
        );
        assert_eq!(
            s.run().balance(other, s.book().base(), s.at()),
            Money::from(100)
        );
    }
}

#[test]
fn outside_activity_keeps_book_actor_even_when_jordans_zero_witness_titles_fulfillment() {
    for jordan in [80, 0] {
        let s = snapshot(&format!(
            "{BASE}2026-01-02 ann owes me 500 USD ^mine\n2026-01-02 ann owes jordan 500 USD ^theirs\n2026-02-03 me <- ann {} USD #tagged\n  -> other {jordan} USD\n  -> vendor 120 USD\n  -> checking 100 USD\n",
            220 + jordan
        ));
        clean(&s);
        assert_eq!(tally(&s, "parents", "me"), Money::from(220));
        assert_eq!(tally(&s, "parents", "jordan"), Money::from(jordan));
        assert_eq!(tally(&s, "older", "me"), Money::from(220));
        for (owner, expected) in [("me", 400), ("jordan", 380 - jordan)] {
            let remaining: Money = s
                .run()
                .claims
                .iter()
                .filter(|c| s.book().text(c.source.creditor) == owner)
                .map(|c| c.remaining(s.run()))
                .sum();
            assert_eq!(remaining, Money::from(expected));
        }
    }
}

#[test]
fn pending_originals_and_later_courses_keep_their_resolved_owner() {
    let source = format!(
        "{BASE}2026-02-03 me <- ann 100 USD #tagged\n  -> other (100 USD) ^pending\n2026-02-05 ^pending settled\n"
    );
    let s = snapshot(&source);
    clean(&s);
    let pending = s
        .run()
        .payments
        .iter()
        .find(|p| p.event().mode == Mode::Pending)
        .unwrap();
    assert_eq!(s.book().text(pending.event().attribution.owner), "jordan");
    assert_eq!(tally(&s, "parents", "jordan"), Money::from(100));
    assert_eq!(tally(&s, "older", "me"), Money::ZERO);
    let before = s.on("2026-02-04".parse().unwrap());
    clean(&before);
    assert_eq!(tally(&before, "parents", "jordan"), Money::ZERO);
    let returned = snapshot(&format!("{source}2026-02-06 ^pending returned\n"));
    clean(&returned);
    assert_eq!(tally(&returned, "parents", "jordan"), Money::from(200));
    assert_eq!(flow(&returned, "jordan"), Money::ZERO);
}

#[test]
fn contract_components_keep_the_enclosing_owner_and_source_expression_policy() {
    let declared = format!(
        "{BASE}contract pay with ann\n  300 USD monthly on 3 into other #tagged\n  from 2026-02-01\n2026-02-03 pay\n"
    );
    for (amount, expected) in [
        ("80 USD", 80),
        ("if owner is jordan then 80 USD else 40 USD", 40),
    ] {
        // The conditional is a native dated-source extension. Its existing source
        // expression context is deliberately independent of purpose attribution.
        let s = snapshot(&format!(
            "{declared}  -> checking {amount}\n  -> vendor 120 USD\n"
        ));
        clean(&s);
        assert_eq!(tally(&s, "parents", "jordan"), Money::from(300));
        assert_eq!(tally(&s, "parents", "me"), Money::ZERO);
        let checking = s.book().names().get("checking").unwrap();
        assert_eq!(
            s.run().balance(checking, s.book().base(), s.at()),
            Money::from(expected)
        );
        assert!(
            s.run()
                .postings
                .iter()
                .all(|p| s.book().text(p.attribution.owner) == "jordan")
        );
    }
}

#[test]
fn purpose_derived_effects_keep_the_resolved_occasion_owner() {
    let base = BASE.replace(
        "  law older",
        "  law rebate\n    on flow\n    derive ann -> vendor 10% of amount #fee\n  law older",
    );
    let s = snapshot(&format!(
        "{base}purpose fee : spending\n  law fees\n    on flow\n    count value(amount, USD) as fees\n2026-02-03 me <- ann 300 USD #tagged\n  -> checking 80 USD\n  -> vendor 120 USD\n  -> other 100 USD\n"
    ));
    clean(&s);
    assert_eq!(tally(&s, "fees", "me"), Money::from(20));
    assert_eq!(tally(&s, "fees", "jordan"), Money::from(10));
}

#[test]
fn a_nonowner_tie_does_not_choose_the_owner_of_pending_components() {
    let s = snapshot(&format!(
        "{BASE}2026-02-03 me <- ann 300 USD #tagged for vendor\n  -> checking 80 USD\n  -> vendor 120 USD\n  -> other (100 USD) ^pending\n2026-02-05 ^pending settled\n"
    ));
    clean(&s);
    let header = s
        .book()
        .events()
        .iter()
        .find(|e| matches!(e.action, Action::Compound(_)))
        .unwrap();
    assert_eq!(s.book().text(header.tie), "vendor");
    assert_eq!(header.attribution.owner, Sym(0));
    assert_eq!(tally(&s, "parents", "me"), Money::from(200));
    assert_eq!(tally(&s, "parents", "jordan"), Money::from(100));
    assert_eq!(tally(&s, "older", "me"), Money::from(200));
    let pending = s
        .run()
        .payments
        .iter()
        .find(|p| p.event().mode == Mode::Pending)
        .unwrap();
    assert_eq!(s.book().text(pending.event().attribution.owner), "jordan");
    assert_eq!(s.book().text(pending.event().tie), "vendor");
}
