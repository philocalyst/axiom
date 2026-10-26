use axiom_kernel::*;
use recognition::{Change, Direction, Piece};
use std::cell::Cell;
fn symbol(book: &Book, space: Namespace, name: &str) -> Sym {
    book.names().get_in(space, name).unwrap()
}
fn source(text: &str) -> Book {
    compile(vec![Source::new("axiom.ax", text)])
}

const CLASSIFICATION: &str = include_str!("fixtures/static-classification.ax");

#[test]
fn classification_is_complete_and_keeps_namespace_and_missing_definition_semantics() {
    assert_eq!(size_of::<Definition>(), 72);
    let book = source(CLASSIFICATION);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    for (space, name, claim, debt) in [
        (Namespace::Purpose, "promised", false, true),
        (Namespace::Purpose, "claimant", true, false),
        (Namespace::Value, "inherited", true, false),
        (Namespace::Value, "late", false, true),
        (Namespace::Value, "alice/card", false, true),
        (Namespace::Value, "claim", true, false),
        (Namespace::Value, "debt", false, true),
    ] {
        let name = symbol(&book, space, name);
        assert_eq!((book.is_claim(name), book.is_debt(name)), (claim, debt));
    }
    for name in ["missing", "missing/merchant"] {
        let name = symbol(&book, Namespace::Value, name);
        assert!(book.definitions().contains_key(&name));
        assert_eq!((book.is_claim(name), book.is_debt(name)), (false, false));
    }
    for name in ["claim", "debt", "income", "spending", "capital", "transfer"] {
        assert!(
            !book
                .definitions()
                .contains_key(&symbol(&book, Namespace::Value, name))
        );
    }
    assert_eq!(
        (book.is_claim(Sym(u32::MAX)), book.is_debt(Sym(u32::MAX))),
        (false, false)
    );
    assert_eq!(
        book.property(symbol(&book, Namespace::Value, "inherited"), "claim"),
        Some("false")
    );
}

#[test]
fn static_raw_classification_is_distinct_from_dated_controls() {
    let book = source(
        "entity static-claim\n  claim false\nentity dated-claim\n2026-01-15 static-claim now claim false\n2026-01-15 dated-claim now claim true\n",
    );
    let permanent = symbol(&book, Namespace::Value, "static-claim");
    let dated = symbol(&book, Namespace::Value, "dated-claim");
    for day in ["2026-01-10", "2026-01-20"] {
        let day: Day = day.parse().unwrap();
        assert!(book.is_claim(permanent));
        assert!(!book.is_claim(dated));
        assert_eq!(book.property(permanent, "claim"), Some("false"));
        assert_eq!(
            book.property_at(dated, "claim", day).is_some(),
            day >= "2026-01-15".parse().unwrap()
        );
    }
}

#[test]
fn legal_membership_remains_dated() {
    let book = source(
        "kind household : entity\nentity family1 : household\n  owner bob\nentity family2 : household\nentity bob : person\nentity alice : person\n  member family1\naccount checking\n  owner alice\n2026-01-15 alice now member family2\n",
    );
    let family1 = symbol(&book, Namespace::Value, "family1");
    let family2 = symbol(&book, Namespace::Value, "family2");
    let checking = symbol(&book, Namespace::Value, "checking");
    for (day, expected) in [("2026-01-10", [true, false]), ("2026-01-20", [false, true])] {
        let day = day.parse().unwrap();
        assert_eq!(
            [
                book.contains(family1, checking, day),
                book.contains(family2, checking, day)
            ],
            expected
        );
    }
    assert_eq!(book.owner(family1), family1);
}

#[test]
fn independent_purpose_memberships_keep_sign_priority_for_every_symbol() {
    let text = format!(
        "{CLASSIFICATION}\nkind spending : entity\nkind capital : spending\nkind transfer : capital\nkind income : transfer\nentity overlapping : income\n"
    );
    let book = source(&text);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let overlap = symbol(&book, Namespace::Value, "overlapping");
    for root in ["income", "spending", "capital", "transfer"] {
        assert!(book.is_a(overlap, root));
    }
    let run = evaluate(&book, "2026-03-31".parse().unwrap());
    let template = Cell::new(None);
    run.counted_pieces(&book, |piece| {
        template.set(Some(*piece));
        true
    })
    .for_each(drop);
    let template: Piece = template.get().unwrap();
    let mut names: Vec<_> = book.names().iter().map(|(name, _)| name).collect();
    names.push(Sym(u32::MAX));
    for purpose in names {
        for direction in [Direction::In, Direction::Out] {
            for change in [Change::Recognize, Change::TakeBack] {
                let expected = if book.is_a(purpose, "transfer") {
                    if change == Change::TakeBack { -1 } else { 1 }
                } else if (direction == Direction::Out)
                    == (book.is_a(purpose, "spending") || book.is_a(purpose, "capital"))
                {
                    1
                } else {
                    -1
                };
                assert_eq!(
                    Piece {
                        purpose,
                        direction: Some(direction),
                        change,
                        ..template
                    }
                    .sign(&book),
                    expected
                );
            }
        }
    }
}

#[test]
fn loan_classification_is_ready_for_compiled_schedule_and_funding_laws() {
    let book = source(
        "use std\naccount checking : bank\n  law funding\n    on in\n    require value(from.balance, USD) == 300 USD\n    require value(to.balance, USD) == 300 USD\nentity lender\ncontract home-loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n  from 2026-02-01\n2026-01-01 home-loan\n",
    );
    let loan = symbol(&book, Namespace::Contract, "home-loan");
    assert!(book.is_loan(loan));
    assert!(book.is_debt(loan));
    let run = evaluate(&book, "2026-01-01".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.postings.len(), 1);
    let invalid = source(
        "entity lender\ncontract bad-loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n",
    );
    let name = symbol(&invalid, Namespace::Contract, "bad-loan");
    assert!(!invalid.diagnostics().is_empty());
    assert!(!invalid.is_loan(name));
    assert!(!invalid.is_debt(name));
}
