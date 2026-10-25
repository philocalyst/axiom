use axiom_kernel::{
    ledger::Place,
    provenance::{SourceTemplate, TemplateHeader},
    *,
};
fn book(text: &str) -> Book {
    let book = compile(vec![Source::new("book.ax", text)]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    book
}
#[test]
fn latest_context_uses_date_then_written_order_and_includes_future_sources() {
    for (text, code) in [
        (
            include_str!("fixtures/latest-source/reverse-dates.ax"),
            "^future-z",
        ),
        (
            include_str!("fixtures/latest-source/ascending-dates.ax"),
            "^future-z",
        ),
        (
            include_str!("fixtures/latest-source/same-day.ax"),
            "^future-z",
        ),
        (
            include_str!("fixtures/latest-source/same-day-reversed.ax"),
            "^earlier-z",
        ),
    ] {
        let book = book(text);
        let ira = Place::Account(book.names().get("ira").unwrap());
        let source = book.last_touching(ira).unwrap();
        assert!(
            source
                .template()
                .codes()
                .iter()
                .any(|name| book.text(*name) == code)
        );
    }
}
#[test]
fn first_claim_clause_includes_the_fully_carved_header_without_posting_money() {
    let book = book(include_str!("fixtures/latest-source/fully-carved.ax"));
    let place = Place::Account(book.names().get("owed").unwrap());
    let source = book.last_touching(place).unwrap();
    let first = book.first_claim_source(source.event, place).unwrap();
    assert!(first.part.is_none());
    assert_eq!(first.header.due.unwrap().to_string(), "2026-02-01");
}
#[test]
fn inherited_keep_templates_are_runtime_motions_without_static_flow_declarations() {
    let book = book(include_str!("fixtures/inherited-header-code.ax"));
    let reserve = Place::Account(book.names().get("reserve").unwrap());
    assert!(book.last_touching(reserve).is_none());
    let source = book
        .authored_sources()
        .filter(|source| source.part.is_some())
        .last()
        .unwrap();
    assert_eq!(source.header.day.to_string(), "2026-02-01");
    assert_eq!(source.header.action, Action::Keep);
    assert!(source.part.is_some());
    let SourceTemplate::Part {
        header: TemplateHeader::Event(header),
        ..
    } = source.template()
    else {
        panic!("written invocation must remain explicit")
    };
    assert_eq!(header.anchor, source.header.anchor);
    assert!(
        source
            .template()
            .codes()
            .iter()
            .any(|name| book.text(*name) == "^latest")
    );
    let run = evaluate(&book, "2026-02-02".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(
        run.counted(book.names().get("kept").unwrap(), 2026),
        Some(Money::from(100))
    );
}

#[test]
fn written_keep_body_clauses_remain_static_sources() {
    let book = book(
        "base USD\nentity client\naccount checking : bank\naccount reserve : bank\ncontract fee with client\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n2026-02-01 fee ^latest\n  -> reserve 100 USD ^written\n",
    );
    let source = book
        .last_touching(Place::Account(book.names().get("reserve").unwrap()))
        .unwrap();
    assert_eq!(source.header.action, Action::Keep);
    assert!(source.part.is_some());
    assert!(source.is_flow_declaration(&book));
    assert!(
        source
            .template()
            .codes()
            .iter()
            .any(|name| book.text(*name) == "^written")
    );
}

#[test]
fn bare_keep_does_not_replace_an_earlier_authored_source() {
    let book = book(
        "base USD\nentity client\naccount checking : bank\ncontract fee with client\n  11 USD monthly on 1 into checking\n  from 2026-01-01\n2026-01-01 checking <- client 17 USD ^deposit\n2026-02-01 fee ^kept\n",
    );
    let source = book
        .last_touching(Place::Account(book.names().get("checking").unwrap()))
        .unwrap();
    assert_eq!(source.header.quantity.unwrap().value, Money::from(17));
    assert!(
        source
            .template()
            .codes()
            .iter()
            .any(|name| book.text(*name) == "^deposit")
    );
}

#[test]
fn a_keep_without_written_flow_clauses_has_no_static_claim_descriptor() {
    let book = book(
        "base USD\nentity client\naccount owed : receivable\ncontract fee with client\n  10 USD monthly on 1 into owed\n  from 2026-01-01\n2026-01-01 fee\n",
    );
    let source = book.authored_sources().next().unwrap();
    let place = Place::Account(book.names().get("owed").unwrap());
    assert!(book.first_claim_source(source.event, place).is_none());
    let run = evaluate(&book, "2026-01-02".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.claims.len(), 1);
    assert_eq!(run.claims[0].remaining(&run), Money::from(10));
}

#[test]
fn loan_origination_is_a_declared_debt_to_cash_source() {
    let book = book(
        "base USD\nentity lender\naccount checking : bank\ncontract home-loan with lender\n  loan 300 USD on 2026-01-15 at 0% over 3m\n  monthly on 1 from checking\n  from 2026-02-01\n2026-01-15 home-loan ^advance\n",
    );
    let source = book
        .last_touching(Place::Account(book.names().get("checking").unwrap()))
        .unwrap();
    assert!(source.is_flow_declaration(&book));
    assert!(source.part.is_none());
    assert!(
        source
            .template()
            .codes()
            .iter()
            .any(|name| book.text(*name) == "^advance")
    );
}

#[test]
fn an_unresolved_first_clause_still_owns_its_source_metadata() {
    let book = book(
        "base USD\naccount checking : bank\naccount owed : receivable\n2026-01-01 checking ->\n  -> owed ? USD due 2026-02-01\n  -> owed 20 USD due 2026-03-01\n",
    );
    let place = Place::Account(book.names().get("owed").unwrap());
    let last = book.last_touching(place).unwrap();
    let first = book.first_claim_source(last.event, place).unwrap();
    assert!(matches!(
        first.part.unwrap().1.amount,
        flow::Amount::Hole(_)
    ));
    assert_eq!(
        first
            .template()
            .metadata()
            .unwrap()
            .due
            .unwrap()
            .to_string(),
        "2026-02-01"
    );
}

#[test]
fn a_large_compound_keeps_the_first_clause_for_each_distinct_claim_place() {
    use std::fmt::Write;
    let mut text = String::from("base USD\naccount checking : bank\n");
    for place in 0..32 {
        writeln!(text, "account owed-{place} : receivable").unwrap();
    }
    text.push_str("2026-01-02 checking -> 256 USD\n");
    for round in 0..8 {
        let due = if round == 0 {
            "2026-02-01"
        } else {
            "2026-03-01"
        };
        for place in (0..32).rev() {
            writeln!(text, "  -> owed-{place} 1 USD due {due}").unwrap();
        }
    }
    let book = book(&text);
    for index in 0..32 {
        let place = Place::Account(book.names().get(&format!("owed-{index}")).unwrap());
        let last = book.last_touching(place).unwrap();
        let first = book.first_claim_source(last.event, place).unwrap();
        assert_eq!(
            first
                .template()
                .metadata()
                .unwrap()
                .due
                .unwrap()
                .to_string(),
            "2026-02-01"
        );
    }
}

#[test]
fn first_declared_native_claim_clause_keeps_zero_and_sibling_metadata() {
    for text in [
        include_str!("fixtures/latest-source/zero-first.ax"),
        include_str!("fixtures/latest-source/same-place-first.ax"),
    ] {
        let book = book(text);
        let place = Place::Claim {
            owner: book.names().get("me").unwrap(),
            party: book.names().get("client").unwrap(),
            incoming: true,
        };
        let last = book.last_touching(place).unwrap();
        let first = book.first_claim_source(last.event, place).unwrap();
        assert!(first.part.is_some());
        assert_eq!(
            first
                .template()
                .metadata()
                .unwrap()
                .due
                .unwrap()
                .to_string(),
            "2026-02-01"
        );
    }
}
#[test]
fn same_day_source_arrangement_is_preserved_across_files() {
    let defs = "base USD\naccount checking : bank\naccount savings : bank\n";
    let first = "2026-01-02 checking -> savings 1 USD ^first\n";
    let last = "2026-01-02 checking -> savings 2 USD ^last\n";
    for files in [
        vec![
            Source::new("defs.ax", defs),
            Source::new("a.ax", first),
            Source::new("z.ax", last),
        ],
        vec![
            Source::new("defs.ax", defs),
            Source::new("z.ax", last),
            Source::new("a.ax", first),
        ],
    ] {
        let book = compile(files);
        assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
        let source = book
            .last_touching(Place::Account(book.names().get("savings").unwrap()))
            .unwrap();
        let expected = book.sources().last().unwrap().text();
        assert_eq!(
            book.source(source.header.location.file).unwrap().text(),
            expected
        );
    }
}

#[test]
fn future_refill_is_other_activity_even_after_a_source_runs_dry() {
    use axiom_kernel::provenance::TouchKey;
    let book = book(
        "base USD\nentity vendor\nentity client\naccount slow : asset\nopening 2026-01-01\n  slow 90 USD\n2026-01-05 slow -> vendor 30 USD\n2026-02-05 slow -> vendor 30 USD\n2026-03-05 slow -> vendor 30 USD\n2026-04-20 slow <- client 100 USD\n",
    );
    let slow = Place::Account(book.names().get("slow").unwrap());
    let vendor = Place::Account(book.names().get("vendor").unwrap());
    let key = TouchKey {
        from: slow,
        to: vendor,
        payee: book.names().get("vendor").unwrap(),
    };
    let source = book.last_other_touching(slow, key).unwrap();
    assert_eq!(source.header.day.to_string(), "2026-04-20");
    let latest = book.last_touching(slow).unwrap();
    assert_eq!(source.id(), latest.id());
    let refill = TouchKey {
        from: Place::Account(book.names().get("client").unwrap()),
        to: slow,
        payee: book.names().get("client").unwrap(),
    };
    assert_eq!(
        book.last_other_touching(slow, refill)
            .unwrap()
            .header
            .day
            .to_string(),
        "2026-03-05"
    );
}
