use axiom_kernel::{Binding, Location, Money, Snapshot, Source, Span};

const BASE: &str = "use std
base USD
entity me : person
entity shop
entity ann
account checking : bank
account savings : bank
opening 2026-02-01
  checking 1000 USD
  savings 100 EUR
2026-02-01 EUR = 2 USD
";

fn book(lines: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{lines}"))],
        "2026-02-06".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn balance(s: &Snapshot, account: &str, unit: &str) -> Money {
    s.run().balance(
        s.book().names().get(account).unwrap(),
        s.book().names().get(unit).unwrap(),
        s.at(),
    )
}

#[test]
fn absent_header_keeps_the_written_endpoint_binding_and_safe_rename() {
    let s = book("2026-02-05 -> checking 100 USD\n  shop 40 USD\n  ann ...\n");
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), Money::from(1100));
    assert_eq!(s.run().postings.len(), 2);
    let source = &s.book().sources()[0];
    let start = (source.text().find("-> checking").unwrap() + 3) as u32;
    let at = Location {
        file: 0,
        span: Span { start, end: start },
    };
    let reference = s.book().reference_at(0, start).unwrap();
    assert_eq!(
        reference.binding(),
        Some(Binding::Global(s.book().names().get("checking").unwrap()))
    );
    assert_eq!(&source.text()[reference.location.span.range()], "checking");
    assert_eq!(s.prepare_rename(at).unwrap().placeholder, "checking");
    let edits: Vec<_> = s
        .rename(at, "wallet")
        .unwrap()
        .into_iter()
        .map(|e| e.edit)
        .collect();
    let text = axiom_syntax::apply(source.text(), &edits).unwrap();
    assert!(text.contains("-> wallet 100 USD"));
    let renamed = Snapshot::new(vec![source.with_text(text)], s.at());
    clean(&renamed);
    assert_eq!(balance(&renamed, "wallet", "USD"), Money::from(1100));
}

#[test]
fn suffix_words_remain_declared_or_implicit_endpoints_in_both_arrow_directions() {
    for name in ["for", "due"] {
        for declared in [false, true] {
            let prefix = if declared {
                format!("account {name} : bank\nopening 2026-02-01\n  {name} 1000 USD\n")
            } else {
                String::new()
            };
            for (arrow, checking, other) in [("<-", 1100, 900), ("->", 900, 1100)] {
                let s = book(&format!(
                    "{prefix}2026-02-05 checking {arrow} {name} 100 USD\n"
                ));
                clean(&s);
                assert_eq!(balance(&s, "checking", "USD"), Money::from(checking));
                if declared {
                    assert_eq!(balance(&s, name, "USD"), Money::from(other));
                }
            }
        }
    }
}

#[test]
fn pending_and_priced_incoming_splits_keep_their_direction_and_amounts() {
    let pending = book("2026-02-05 -> checking 100 USD\n  shop (40 USD)\n  ann ...\n");
    clean(&pending);
    assert_eq!(balance(&pending, "checking", "USD"), Money::from(1060));
    assert_eq!(pending.run().payments.len(), 1);
    assert_eq!(pending.run().postings.len(), 1);
    let priced = book("2026-02-05 -> checking 100 USD @ 2 EUR\n  shop 40 USD\n  ann ...\n");
    clean(&priced);
    assert_eq!(balance(&priced, "checking", "USD"), Money::from(1100));
    assert_eq!(priced.run().postings.len(), 2);
}

#[test]
fn an_inferred_header_total_keeps_its_purpose_and_law_amount() {
    let s = book(
        "purpose receipts : spending\n  law record\n    on flow\n    count value(amount, USD) as received\n2026-02-05 -> checking #receipts\n  shop 40 USD\n  ann 60 USD\n",
    );
    clean(&s);
    assert_eq!(balance(&s, "checking", "USD"), Money::from(1100));
    assert!(
        s.run()
            .postings
            .iter()
            .all(|p| s.book().text(p.attribution.purpose) == "receipts")
    );
    assert_eq!(
        s.run().tallies.values().copied().sum::<Money>(),
        Money::from(100)
    );
}

#[test]
fn invalid_headers_and_amount_first_components_leave_no_partial_money() {
    for line in [
        "->\n  shop 40 USD\n  ann 60 USD\n",
        "-> ? USD\n  shop 40 USD\n  ann 60 USD\n",
        "<- checking 100 USD\n  shop 40 USD\n  ann ...\n",
        "-> checking 100 USD\n  shop 40 USD\n  60 USD ann\n",
        "-> checking 100 USD\n  40 USD <- shop\n  ann ...\n",
        "-> checking 100 USD\n  (40 USD) shop\n  ann ...\n",
    ] {
        let s = book(&format!("2026-02-05 {line}"));
        assert!(s.run().has_errors(), "{line}");
        assert_eq!(balance(&s, "checking", "USD"), Money::from(1000));
        assert_eq!(balance(&s, "savings", "EUR"), Money::from(100));
        assert!(s.run().postings.is_empty());
        assert!(s.run().payments.is_empty());
        assert!(s.run().claims.is_empty());
    }
}

#[test]
fn retained_endpoint_tokens_keep_their_existing_native_meaning() {
    // These declared spellings are existing native extensions, rejected by v5.
    for name in ["CASH", "Checking", "\"Cash Account\""] {
        let s = book(&format!(
            "account {name} : bank\nopening 2026-02-01\n  {name} 1000 USD\n2026-02-05 -> {name} 100 USD\n  shop 40 USD\n  ann ...\n"
        ));
        clean(&s);
        assert_eq!(balance(&s, name, "USD"), Money::from(1100));
    }
    let unknown_party = book("2026-02-05 -> ? 100 USD\n  shop 40 USD\n  ann ...\n");
    clean(&unknown_party);
    assert_eq!(
        balance(&unknown_party, "checking", "USD"),
        Money::from(1000)
    );
    assert_eq!(unknown_party.run().postings.len(), 2);
    let unknown_amount = book("2026-02-05 checking <- ? USD\n  <- shop 40 USD\n  <- ann 60 USD\n");
    clean(&unknown_amount);
    assert_eq!(
        balance(&unknown_amount, "checking", "USD"),
        Money::from(1100)
    );
}
