use axiom_kernel::{Code, Location, Money, Namespace, Snapshot, Source, Span};
const BASE: &str = "base USD\npurpose auditfee : spending\npurpose auditbase : spending\naccount checking\naccount savings\nentity vendor\nentity client\nopening 2026-01-01\n  checking 10000 USD\n";
fn book(children: &str, occurrence: &str) -> Snapshot {
    snapshot(&format!(
        "{BASE}contract auditplan with vendor\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n{children}{occurrence}"
    ))
}
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-31".parse().unwrap(),
    )
}
fn balance(s: &Snapshot, name: &str) -> Money {
    s.run()
        .balance(s.book().names().get(name).unwrap(), s.book().base(), s.at())
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:#?}", s.run().diagnostics);
}
#[test]
fn items_keep_the_header_and_use_the_shared_conservation_program() {
    for (item, expected) in [
        ("+ 5 USD #auditfee", 9895),
        ("5 USD #auditfee", 9900),
        ("- 5 USD", 9905),
        ("- 5 USD #auditfee", 9905),
        ("+ 5% of 100 USD #auditfee", 9895),
    ] {
        let s = book(&format!("  {item}\n"), "2026-01-01 auditplan\n");
        clean(&s);
        assert_eq!(balance(&s, "checking"), Money::from(expected), "{item}");
        assert_eq!(
            s.book()
                .stream_amount(
                    s.book()
                        .promises()
                        .regular(s.book().promises().iter().next().unwrap())
                        .unwrap()
                        .1,
                    s.at()
                )
                .unwrap()
                .value,
            Money::from(100)
        );
    }
}
#[test]
fn an_occurrence_override_replaces_the_header_and_keeps_the_items() {
    let s = book("  + 5 USD #auditfee\n", "2026-01-01 auditplan 200 USD\n");
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(9795));
}
#[test]
fn computed_items_and_split_legs_share_one_pre_post_inventory_read() {
    let s = book(
        "  -> savings 40 USD\n  + 1% of checking.balance #auditfee\n",
        "2026-01-01 auditplan\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(9800));
    assert_eq!(balance(&s, "savings"), Money::from(40));
}
#[test]
fn metadata_and_items_before_the_header_cannot_replace_its_amount_or_holding() {
    let s = snapshot(&format!(
        "{BASE}contract auditplan with vendor\n  deposit 500 USD into savings\n  + 5 USD #auditfee\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n2026-01-01 auditplan\n"
    ));
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(9895));
    assert_eq!(balance(&s, "savings"), Money::ZERO);
}
#[test]
fn incoming_templates_keep_the_schedule_direction() {
    let s = snapshot(&format!(
        "{BASE}contract auditplan with vendor\n  100 USD monthly on 1 into checking\n  + 5 USD #auditfee\n2026-01-01 auditplan\n"
    ));
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(10105));
}
#[test]
fn deposits_validate_the_canonical_holding_without_posting_it() {
    let source = format!("{BASE}contract auditplan with vendor\n  100 USD monthly on 1 from checking\n  #auditbase\n  deposit 500 USD into savings\n2026-01-01 auditplan\n").replace("account savings\n", "account assets/savings\n");
    let s = snapshot(&source);
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(9900));
    assert_eq!(balance(&s, "assets/savings"), Money::ZERO);
    let promise = s.book().promises().iter().next().unwrap();
    assert_eq!(
        s.book().text(
            s.book()
                .promises()
                .regular(promise)
                .unwrap()
                .1
                .header
                .attribution
                .purpose
        ),
        "auditbase"
    );
    assert!(s.book().property(promise.name, "deposit").is_some());
    let source = &s.book().sources()[0];
    let start = source.text().find("savings\n").unwrap() as u32;
    let edits = s
        .rename(
            Location {
                file: 0,
                span: Span { start, end: start },
            },
            "reserve",
        )
        .unwrap();
    let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
    let renamed = source.with_text(axiom_syntax::apply(source.text(), &edits).unwrap());
    assert!(renamed.text().contains("deposit 500 USD into reserve"));
    let renamed = Snapshot::new(vec![renamed], s.at());
    clean(&renamed);
    assert_eq!(balance(&renamed, "checking"), Money::from(9900));
    assert_eq!(balance(&renamed, "assets/reserve"), Money::ZERO);
}
#[test]
fn invalid_deposits_leave_no_occurrence_or_derived_motion() {
    for child in [
        "deposit 0 USD",
        "deposit -500 USD",
        "deposit 500 USD from savings",
        "deposit 500 USD into vendor",
        "deposit 500 USD into missing",
        "deposit 500 USD\n  deposit 500 USD",
    ] {
        let s = book(
            &format!("  {child}\n  also -> savings 5 USD #auditfee\n"),
            "2026-01-01 auditplan\n",
        );
        assert!(s.run().has_errors(), "{child}");
        assert_eq!(balance(&s, "checking"), Money::from(10000), "{child}");
        assert_eq!(balance(&s, "savings"), Money::ZERO, "{child}");
        assert!(s.run().kept.is_empty());
    }
}
#[test]
fn invalid_deposit_does_not_generate_a_missed_receivable_or_reconstructed_loan() {
    for terms in [
        "100 USD monthly on 1 into checking\n  due 5d",
        "loan 1000 USD on 2025-01-01 at 0% over 5y\n  monthly from checking",
    ] {
        let s = snapshot(&format!(
            "{BASE}contract auditplan with client\n  {terms}\n  deposit 500 USD into vendor\n"
        ));
        assert!(s.run().has_errors());
        assert_eq!(balance(&s, "checking"), Money::from(10000));
        assert!(s.run().claims.is_empty());
        assert!(s.run().loans.is_empty());
        let name = s
            .book()
            .names()
            .get_in(Namespace::Contract, "auditplan")
            .unwrap();
        assert_eq!(s.run().balance(name, s.book().base(), s.at()), Money::ZERO);
    }
}
#[test]
fn a_duplicate_header_is_rejected_without_posting_either_schedule() {
    let s = book(
        "  200 USD monthly on 1 from checking\n",
        "2026-01-01 auditplan\n",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Unsupported)
    );
    assert_eq!(balance(&s, "checking"), Money::from(10000));
}

#[test]
fn a_zero_header_can_still_have_an_additional_item() {
    let s = snapshot(&format!(
        "{BASE}contract auditplan with vendor\n  empty monthly on 1 from checking\n  + 5 USD #auditfee\n2026-01-01 auditplan\n"
    ));
    clean(&s);
    assert_eq!(balance(&s, "checking"), Money::from(9995));
}
