use axiom_kernel::{
    forecast::{Spec, forecast},
    query::{Query, View},
    *,
};
use std::sync::atomic::AtomicBool;
const PEOPLE: &str = "use std\nuse us/401k\nuse us/529\nentity me : person\nentity jordan : person\nentity riley : person\nentity family : household\nentity acme : employer\nentity bluefin : employer\nentity fidelity : org\n";
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{PEOPLE}{source}"))],
        "2026-03-31".parse().unwrap(),
    )
}
fn symbol(book: &Book, name: &str) -> Sym {
    book.names().get_in(Namespace::Value, name).unwrap()
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
#[test]
fn address_words_supply_roles_and_omitted_leaf_kinds_without_changing_identity() {
    let s = snapshot(
        "account me/acme/401k at fidelity\naccount family/riley/529 : 529-plan at fidelity\naccount family/mortgage\nopening 2026-01-01\n  me/401k 100 USD\n  riley/529 20 USD\n  mortgage 50 USD\n",
    );
    clean(&s);
    let book = s.book();
    let plan = symbol(book, "me/acme/401k");
    assert!(book.is_a(plan, "401k"));
    assert_eq!(book.owner(plan), symbol(book, "me"));
    assert_eq!(book.property(plan, "employer"), Some("acme"));
    let college = symbol(book, "family/riley/529");
    assert_eq!(book.owner(college), symbol(book, "family"));
    assert_eq!(book.property(college, "beneficiary"), Some("riley"));
    let debt = symbol(book, "family/mortgage");
    assert!(book.is_debt(debt));
    assert_eq!(s.run().balance(debt, book.base(), s.at()), Money::from(-50));
    assert_eq!(book.resolve_name("me/fidelity/401k", None), Ok(Some(plan)));
    assert_eq!(book.text(plan), "me/acme/401k");
    assert_eq!(book.names().text(symbol(book, "me/401k")), "me/401k");
    let q = s.query(&Query {
        view: View::Register,
        target: Some("acme/fidelity/401k".into()),
        ..Default::default()
    });
    assert_eq!(q.rows.len(), 1);
    let glob = s.query(&Query {
        view: View::Balance,
        target: Some("me/*".into()),
        ..Default::default()
    });
    assert_eq!(glob.title, "Balances");
    assert_eq!(glob.rows.len(), 1);

    let source = &book.sources()[0];
    let alias = source.text().find("me/401k 100").unwrap() as u32;
    assert!(
        book.references()
            .iter()
            .any(|r| r.location.span.start == alias + 3
                && r.symbol() == Some(plan)
                && !r.is_declaration())
    );
}
#[test]
fn role_lines_and_ordinary_tree_paths_keep_their_own_meaning() {
    let s = snapshot(
        "account jordan/401k\n  employer bluefin\naccount assets/bank/checking\naccount me/mortgage : bank\naccount family/unclassified\nopening 2026-01-01\n  checking 10 USD\n",
    );
    clean(&s);
    let book = s.book();
    assert_eq!(
        book.owner(symbol(book, "jordan/401k")),
        symbol(book, "jordan")
    );
    assert_eq!(
        book.property(symbol(book, "jordan/401k"), "employer"),
        Some("bluefin")
    );
    assert!(book.is_a(symbol(book, "assets/bank/checking"), "bank"));
    assert!(!book.is_debt(symbol(book, "me/mortgage")));
    assert_eq!(
        book.text(book.definitions()[&symbol(book, "family/unclassified")].kind),
        "asset"
    ); // explicit colon beats leaf inference
    assert_eq!(
        book.resolve_name("bank/checking", None),
        Ok(Some(symbol(book, "assets/bank/checking")))
    );
}
#[test]
fn placement_never_guesses_and_insufficient_capacities_are_errors() {
    for source in [
        "account riley/529-plan\n",
        "account jordan/riley/401k\n",
        "account riley/401k\n  owner jordan\n",
    ] {
        let s = snapshot(source);
        assert!(!s.book().diagnostics().is_empty(), "{source}");
    }
    let s = snapshot("account riley/529-plan\n");
    let p = symbol(s.book(), "riley/529-plan");
    assert_eq!(s.book().property(p, "beneficiary"), None);
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::AmbiguousName)
    );
}
#[test]
fn dated_addresses_disambiguate_open_siblings_and_reject_unknown_words() {
    let s = snapshot(
        "account family/checking : bank\naccount jordan/bluefin/401k\naccount me/acme/401k\n  opened 2026-06-01\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> 401k 1 USD ^ticket/401k\n2026-01-03 checking -> 2 USD\n  -> 401k 1 USD\n  -> shop ...\n",
    );
    clean(&s);
    let book = s.book();
    let jordan = symbol(book, "jordan/bluefin/401k");
    assert_eq!(
        book.resolve_name("^ticket/401k", None),
        Ok(book.names().get_in(Namespace::Value, "^ticket/401k"))
    );
    assert_eq!(
        book.resolve_name("401k", Some("2026-01-02".parse().unwrap())),
        Ok(Some(jordan))
    );
    let source = book.sources()[0].text();
    let at = source.find("-> 401k 1").unwrap() as u32 + 3;
    assert!(
        book.references()
            .iter()
            .any(|reference| reference.location.span.start == at
                && reference.symbol() == Some(jordan))
    );

    let part_at = source.rfind("-> 401k 1").unwrap() as u32 + 3;
    assert!(
        book.references()
            .iter()
            .any(|reference| reference.location.span.start == part_at
                && reference.symbol() == Some(jordan))
    );
    assert_eq!(s.run().balance(jordan, book.base(), s.at()), Money::from(2));
    assert_eq!(
        book.resolve_name("401k", Some("2026-07-01".parse().unwrap())),
        Err(Code::AmbiguousName)
    );
    assert_eq!(
        book.resolve_name("fidelity/401k", None),
        Err(Code::UnknownName)
    );
    assert_eq!(
        book.resolve_name("jordanq/401k", None),
        Err(Code::UnknownName)
    );
    let unknown = snapshot("account me/acme/401k\n2026-01-02 me -> jordanq/401k 1 USD\n");
    assert!(
        unknown
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::UnknownName)
    );
}
#[test]
fn compiled_fields_compound_legs_and_forecasts_use_the_same_canonical_holding() {
    let body = "account family/checking : bank\naccount me/acme/401k at fidelity\ncontract save with acme\n  10 USD monthly on 1 into HOLDING\n  from 2026-02-01\n  until 2026-03-31\naccount trigger : bank\n  law observe\n    on in\n    count me/401k.balance as observed\n    count -me/401k.balance as negative-observed\nopening 2026-01-01\n  family/checking 100 USD\n2026-01-02 checking -> 20 USD\n  -> HOLDING 10 USD\n  -> shop ...\n2026-01-03 trigger <- donor 1 USD\n";
    let short = snapshot(&body.replace("HOLDING", "me/401k"));
    let full = snapshot(&body.replace("HOLDING", "me/acme/401k"));
    clean(&short);
    clean(&full);
    let book = short.book();
    let plan = symbol(book, "me/acme/401k");
    assert_eq!(
        book.promises()
            .streams(
                book.promises()
                    .iter()
                    .find(|p| book.text(p.name) == "save")
                    .unwrap()
            )
            .next()
            .unwrap()
            .1
            .header
            .holding,
        plan
    );
    assert_eq!(
        short
            .run()
            .counted(book.names().get("observed").unwrap(), 2026),
        Some(Money::from(10))
    );
    assert_eq!(
        short
            .run()
            .counted(book.names().get("negative-observed").unwrap(), 2026),
        Some(Money::from(-10))
    );
    for s in [&short, &full] {
        let observed = Snapshot::new(s.book().sources().to_vec(), "2026-01-31".parse().unwrap());
        let value = forecast(
            &observed,
            &Spec {
                until: "2026-06-30".parse().unwrap(),
                paths: 2,
                infer: false,
                ..Default::default()
            },
            &AtomicBool::new(false),
        );
        assert!(!value.cancelled);
        assert_eq!(value.bands.last().unwrap().worth, Money::from(111));
        assert_eq!(value.bands.last().unwrap().committed, Money::from(81));
    }
}
#[test]
fn kind_names_precede_account_abbreviations_while_locals_still_shadow() {
    let s = snapshot(
        "account family/bank : bank\naccount family/checking : bank\n  law kind-and-local\n    on in\n    require self is bank\n    let bank = self\n    require self is bank\n    count value(bank.balance, USD) as observed\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking <- donor 1 USD\n",
    );
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(11))
    );
}
#[test]
fn a_path_unrelated_to_any_address_remains_an_implicit_party() {
    let s = snapshot(
        "account family/checking : bank\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking -> fidelity/hq 1 USD\n",
    );
    clean(&s);
    assert_eq!(s.run().postings.len(), 1);
}

#[test]
fn owner_kind_restrictions_apply_to_both_placed_words_and_explicit_lines() {
    for declaration in [
        "account family/riley/plan",
        "account college : plan\n  owner family\n  beneficiary riley",
    ] {
        let s = snapshot(&format!(
            "kind plan : asset\n  owner person\n  has beneficiary person\n{declaration}\n"
        ));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::WrongKind)
        );
    }
}
#[test]
fn validated_roles_are_lexical_facts_and_dated_alias_overrides_keep_source_precedence() {
    for (declaration, full, short) in [
        ("account me/acme/401k", "me/acme/401k", "me/401k"),
        (
            "account pension : 401k\n  employer acme",
            "pension",
            "pension",
        ),
    ] {
        let source = format!(
            "{declaration}\n  dynamic acme\n  law inspect\n    on in\n    let acme = 1 USD\n    let bluefin = 2 USD\n    require self.employer is employer\n    count self.dynamic as dynamic-observed\n2026-01-02 {short} <- donor 1 USD\n2026-02-01 {short} now employer bluefin until 2026-02-28\n2026-02-01 {full} now employer acme until 2026-02-15\n2026-02-02 {short} <- donor 1 USD\n2026-02-16 {short} <- donor 1 USD\n2026-03-02 {short} <- donor 1 USD\n"
        );
        let s = snapshot(&source);
        clean(&s);
        let b = s.book();
        let p = symbol(b, full);
        assert_eq!(
            s.run()
                .counted(b.names().get("dynamic-observed").unwrap(), 2026),
            Some(Money::from(4))
        );
        for (date, expected) in [
            ("2026-01-02", "acme"),
            ("2026-02-02", "acme"),
            ("2026-02-16", "bluefin"),
            ("2026-03-02", "acme"),
        ] {
            assert!(
                matches!(b.property_at(p,"employer",date.parse().unwrap()),Some(PropertyRef::Value(expr::Value::Name(name))) if b.text(name)==expected),
                "{full} at {date}"
            );
        }
    }
}

#[test]
fn invalid_address_windows_are_diagnosed_instead_of_becoming_unbounded() {
    let s = snapshot("account family/checking : bank\n  opened 2026-02-30\n");
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::InvalidDate)
    );
}
