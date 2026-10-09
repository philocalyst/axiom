//! Views over books written as source text, run through the whole pipeline.
//!
//! What a view should say depends on what the engine made of a flow, so the
//! behaviour that turns on it is tested from `.ax` text to report.

use std::borrow::Cow;

use axiom_core::{Day, FileId, Id, Loc, Qty};
use axiom_engine::{Options, Run};
use axiom_model::{Book, Source};

use crate::tests::{lines, show};
use crate::{FlowBy, Query, SourcePosition, SourceProvider};

fn day(y: i32, m: u32, d: u32) -> Day {
    Day::from_ymd(y, m, d).unwrap()
}

const STD: &str = include_str!("../../systems/src/std.ax");

/// Compiles `text` as a project of one file, runs it through `today`, and
/// hands the book and the run to `then`. The book must have no errors.
pub(crate) fn with_run<R>(text: &str, today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_sources(&[("axiom.ax", text)], today, then)
}

fn with_std<R>(text: &str, today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_sources(&[("systems/std.ax", STD), ("axiom.ax", text)], today, then)
}

fn with_sources<R>(texts: &[(&str, &str)], today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    let mut parsed_files = Vec::with_capacity(texts.len());
    let mut syntax_diagnostics = Vec::new();
    for (index, (_, text)) in texts.iter().enumerate() {
        let file_id = FileId(u16::try_from(index).expect("few test source files"));
        let (file, parsed) = axiom_syntax::parse(file_id, text, axiom_syntax::Folder::default());
        syntax_diagnostics.extend(parsed);
        parsed_files.push(file);
    }
    assert!(
        syntax_diagnostics.iter().all(|found| found.code == "v4-syntax"),
        "the source does not parse: {syntax_diagnostics:?}"
    );
    let sources: Vec<_> =
        texts.iter().zip(parsed_files).map(|((path, _), file)| Source { path, file, embedded: false }).collect();
    let (book, built) = axiom_model::build(&sources);
    assert!(built.iter().all(|diagnostic| !diagnostic.is_error()), "the book has errors: {built:?}");
    let run = axiom_engine::run(&book, Options { today, relaxed: false });
    then(&book, &run)
}

/// The rows of the first section of the report `query` asks for.
fn rows(book: &Book, run: &Run, query: Query) -> Vec<String> {
    lines(&crate::tests::report(book, run, &query, None).expect("the query resolves").sections[0])
}

struct BorrowedSources<'a> {
    path: &'a str,
    text: &'a str,
}

impl SourceProvider for BorrowedSources<'_> {
    fn locate(&self, path: &str, line: usize) -> Option<Loc> {
        if path != self.path || line == 0 {
            return None;
        }
        let mut start = 0;
        for (index, part) in self.text.split_inclusive('\n').enumerate() {
            if index + 1 == line {
                let end = start + part.trim_end_matches(['\n', '\r']).len();
                return Some(Loc::new(FileId(0), start as u32, end as u32));
            }
            start += part.len();
        }
        None
    }

    fn describe(&self, loc: Loc) -> Option<SourcePosition<'_>> {
        let (start, end) = (loc.start as usize, loc.end as usize);
        if loc.file != FileId(0)
            || start > end
            || end > self.text.len()
            || !self.text.is_char_boundary(start)
            || !self.text.is_char_boundary(end)
        {
            return None;
        }
        let line = self.text[..start].bytes().filter(|byte| *byte == b'\n').count();
        let line_start = self.text[..start].rfind('\n').map_or(0, |at| at + 1);
        let column = self.text[line_start..start].chars().count() + 1;
        Some(SourcePosition { path: self.path, line: line + 1, column })
    }
}

#[test]
fn why_source_lines_resolve_in_the_report_layer_with_borrowed_windows_paths() {
    let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
entity grocer
purpose food
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> grocer 5 USD #food
";
    let provider = BorrowedSources { path: r"C:\ledger\january.ax", text: source };
    let line = source.lines().position(|text| text.starts_with("2026-01-02")).unwrap() + 1;
    with_run(source, day(2026, 1, 3), |book, run| {
        let target = format!(r"C:\ledger\january.ax:{line}");
        let query = Query::Why { target: &target };
        let context = crate::tests::context(book, Options { today: run.today, relaxed: book.relaxed }, None).unwrap();
        let report = context.report_with_sources(&query, &provider).unwrap();
        assert_eq!(crate::tests::cell(&report.title), "Why this line");
        assert!(crate::tests::lines(&report.sections[0])[0].contains("flow: checking → grocer"));
        assert!(crate::resolve_source_line(&query, &provider).is_some());
        let unknown = Query::Why { target: r"C:\ledger\missing.ax:1" };
        assert_eq!(crate::resolve_source_line(&unknown, &provider), None);
    });
}

/// A parent purpose's total can be zero while two child purposes remain useful
/// facts. Keep the hierarchy visible from those nonzero child rows.
#[test]
fn purpose_tree_keeps_offsetting_children_in_separate_directions() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  checking : asset
entity grocer
entity diner

purpose food
purpose groceries : food
purpose dining : food

opening 2026-01-01
  checking 500.00 USD

2026-01-02 checking -> grocer 50.00 USD #groceries
2026-01-03 checking <- diner  50.00 USD #dining
";

    with_run(source, day(2026, 1, 4), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        let amount = |direction: &str, purpose: &str| {
            let section = report
                .sections
                .iter()
                .find(|section| {
                    section.heading.as_ref().is_some_and(|heading| crate::tests::cell(heading) == direction)
                })
                .expect("direction section");
            section
                .rows
                .iter()
                .find(|row| {
                    row.cells.first().is_some_and(|cell| matches!(cell, crate::Cell::Name(name) if *name == purpose))
                })
                .and_then(|row| row.cells.get(1))
        };
        let crate::Cell::Amount { qty: groceries, .. } = amount("Spending", "groceries").unwrap() else {
            panic!("groceries has a nonzero amount cell")
        };
        let crate::Cell::Amount { qty: dining, .. } = amount("Income", "dining").unwrap() else {
            panic!("dining has a nonzero amount cell")
        };
        assert_eq!((*groceries, *dining), (Qty(5_000), Qty(5_000)));
        for direction in ["Income", "Spending"] {
            let crate::Cell::Amount { qty: parent, .. } = amount(direction, "food").unwrap() else {
                panic!("food has a nonzero direction subtotal")
            };
            assert_eq!(*parent, Qty(5_000));
        }
    });
}

/// A flow's primary owner is only a convenient route label. Account shares
/// determine the amount each owner's statement and party view carry.
#[test]
fn flow_reports_allocate_shared_account_movements_to_effective_owners() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  checking : asset
    owner me 60%, theo 40%
entity theo
entity grocer

purpose groceries

opening 2026-01-01
  checking 500.00 USD

2026-01-10 checking -> grocer 100.00 USD #groceries
";

    with_run(source, day(2026, 2, 1), |book, run| {
        for by in [FlowBy::Period(axiom_model::Period::Month), FlowBy::Party] {
            let expected_of = if by == FlowBy::Party { "grocer" } else { "groceries" };
            let report = crate::tests::report(
                book,
                run,
                &Query::Flow { by, from: Some(day(2026, 1, 1)), to: None },
                Some("theo"),
            )
            .unwrap();
            let fact = report
                .sections
                .iter()
                .flat_map(|section| &section.facts)
                .find(|fact| fact.of.as_deref() == Some(expected_of))
                .expect("the scoped owner has one purpose/party fact");
            assert_eq!(fact.entity, "theo");
            assert_eq!(fact.value.qty, Qty(4_000));
        }

        let everyone = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        let gross = everyone
            .sections
            .iter()
            .flat_map(|section| &section.facts)
            .find(|fact| fact.of.as_deref() == Some("groceries"))
            .expect("the everyone view has the same groceries fact");
        assert_eq!(gross.value.qty, Qty(10_000));

        let theo = crate::tests::report(book, run, &Query::Why { target: "theo" }, None).unwrap();
        assert_eq!(
            lines(&theo.sections[0]),
            ["checking | 160.00 USD"],
            "why for an owner reports only that owner's 40% of the shared place"
        );
    });
}

#[test]
fn owner_scoped_flow_rows_carry_rounding_across_small_postings() {
    let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
    owner me 60%, theo 40%
entity theo
entity grocer
purpose groceries
opening 2026-01-01
  checking 1.00 USD
2026-01-10 checking -> grocer 0.01 USD #groceries
2026-01-11 checking -> grocer 0.01 USD #groceries
2026-02-10 checking -> grocer 0.01 USD #groceries
2026-02-11 checking -> grocer 0.01 USD #groceries
2026-03-10 checking -> grocer 0.01 USD #groceries
2026-03-11 checking -> grocer 0.01 USD #groceries
2026-04-10 checking -> grocer 0.01 USD #groceries
2026-04-11 checking -> grocer 0.01 USD #groceries
";

    with_run(source, day(2026, 5, 15), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            Some("theo"),
        )
        .unwrap();
        let groceries: Vec<_> = report
            .sections
            .iter()
            .flat_map(|section| &section.facts)
            .filter(|fact| fact.of.as_deref() == Some("groceries"))
            .map(|fact| fact.value.qty)
            .collect();
        assert_eq!(groceries.iter().copied().sum::<Qty>(), Qty(3));
    });
}

#[test]
fn owner_flow_shares_conserve_signed_movement_across_zero_and_filtered_ranges() {
    let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
    owner me 60%, theo 40%
entity theo
entity payroll
entity grocer
purpose salary
purpose groceries
opening 2026-01-01
  checking 0 USD
2026-01-02 checking <- payroll 0.01 USD #salary
2026-01-03 checking -> grocer  0.02 USD #groceries
";

    with_run(source, day(2026, 1, 4), |book, run| {
        for owner in ["me", "theo"] {
            let statement = crate::tests::report(
                book,
                run,
                &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
                Some(owner),
            )
            .unwrap();
            let sum = |concept: &str, purpose: &str| {
                statement
                    .sections
                    .iter()
                    .flat_map(|section| &section.facts)
                    .filter(|fact| fact.concept == concept && fact.of.as_deref() == Some(purpose))
                    .map(|fact| fact.value.qty)
                    .sum::<Qty>()
            };
            let register = crate::tests::report(
                book,
                run,
                &Query::Register { place: "checking", from: None, to: None },
                Some(owner),
            )
            .unwrap();
            let closing = register.sections[0]
                .rows
                .last()
                .and_then(|row| row.cells.last())
                .and_then(|cell| match cell {
                    crate::Cell::Amount { qty, .. } => Some(*qty),
                    crate::Cell::Blank => Some(Qty::ZERO),
                    _ => None,
                })
                .expect("the final register balance is a typed amount");
            assert_eq!(sum("income", "salary") - sum("spending", "groceries"), closing, "owner {owner}");
            let before_filter = crate::tests::report(
                book,
                run,
                &Query::Register { place: "checking", from: None, to: Some(day(2026, 1, 2)) },
                Some(owner),
            )
            .unwrap();
            let opening_at_filter = before_filter.sections[0]
                .rows
                .last()
                .and_then(|row| row.cells.last())
                .and_then(|cell| match cell {
                    crate::Cell::Amount { qty, .. } => Some(*qty),
                    crate::Cell::Blank => Some(Qty::ZERO),
                    _ => None,
                })
                .unwrap_or(Qty::ZERO);

            let party = crate::tests::report(
                book,
                run,
                &Query::Flow { by: FlowBy::Party, from: Some(day(2026, 1, 1)), to: None },
                Some(owner),
            )
            .unwrap();
            let party_net = party
                .sections
                .iter()
                .flat_map(|section| &section.facts)
                .filter(|fact| fact.concept == "income")
                .map(|fact| fact.value.qty)
                .sum::<Qty>()
                - party
                    .sections
                    .iter()
                    .flat_map(|section| &section.facts)
                    .filter(|fact| fact.concept == "spending")
                    .map(|fact| fact.value.qty)
                    .sum::<Qty>();
            assert_eq!(party_net, closing, "party view owner {owner}");

            let filtered = crate::tests::report(
                book,
                run,
                &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 3)), to: None },
                Some(owner),
            )
            .unwrap();
            let filtered_spending = filtered
                .sections
                .iter()
                .flat_map(|section| &section.facts)
                .filter(|fact| fact.concept == "spending" && fact.of.as_deref() == Some("groceries"))
                .map(|fact| fact.value.qty)
                .sum::<Qty>();
            assert_eq!(filtered_spending, opening_at_filter - closing, "filtered owner {owner}");
        }
    });
}

/// Party detail remains useful when separate counterparties offset in the
/// spending total. The compact backing grid must retain each row independently.
#[test]
fn party_flow_keeps_offsetting_counterparty_rows() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  checking : asset
entity grocer
entity diner

purpose food
purpose groceries : food
purpose dining : food

opening 2026-01-01
  checking 500.00 USD

2026-01-02 checking -> grocer 50.00 USD #groceries
2026-01-03 checking <- diner  50.00 USD #dining
";

    with_run(source, day(2026, 1, 4), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Party, from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        let amount = |direction: &str, party: &str| {
            let mut active = false;
            report.sections[0].rows.iter().find_map(|row| {
                match row.cells.first() {
                    Some(crate::Cell::Word(word)) => active = *word == direction,
                    Some(crate::Cell::Text(name)) if active && name.as_ref() == party => return row.cells.get(1),
                    _ => (),
                }
                None
            })
        };
        let crate::Cell::Amount { qty: paid, .. } = amount("Spending", "grocer").unwrap() else {
            panic!("grocer keeps its spending row")
        };
        let crate::Cell::Amount { qty: refund, .. } = amount("Income", "diner").unwrap() else {
            panic!("diner keeps its offsetting income row")
        };
        assert_eq!((*paid, *refund), (Qty(5_000), Qty(5_000)));
    });
}

#[test]
fn decoded_flow_descriptions_stay_borrowed_in_report_cells() {
    let source = r#"base USD
commodity USD
  precision 2

entity me
  checking : asset
entity cafe

opening 2026-01-01
  checking 100 USD

2026-01-02 checking -> cafe 5 USD "line one\nline two"
"#;
    with_run(source, day(2026, 1, 3), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        assert!(report.sections.iter().flat_map(|section| &section.rows).any(|row| {
            row.cells
                .iter()
                .any(|cell| matches!(cell, crate::Cell::Text(Cow::Borrowed(text)) if *text == "line one\nline two"))
        }));
    });
}

/// A month with only a measure still starts the default flow window. Otherwise
/// a measure-only project would be reported in a synthetic day at `today`.
#[test]
fn a_measure_only_book_anchors_flow_to_its_first_measure() {
    let source = "\
base USD
commodity USD
  precision 2
entity me
entity halcyon
commodity HR : measure

2026-03-04 me worked 6 HR for halcyon
";

    with_run(source, day(2026, 4, 10), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: None, to: None },
            None,
        )
        .unwrap();
        let measures = report
            .sections
            .iter()
            .find(|section| crate::tests::heading(section) == Some("Measures"))
            .expect("measure section");
        let headers: Vec<_> = measures.columns.iter().map(|column| crate::tests::cell(&column.title)).collect();
        let march = headers.iter().position(|header| header == "2026-03").unwrap();
        let april = headers.iter().position(|header| header == "2026-04").unwrap();
        assert!(march < april, "the earlier measure anchors the displayed range");
        assert!(measures.rows.iter().any(|row| {
            row.cells.iter().any(|cell| crate::tests::cell(cell) == "HR")
                && row
                    .cells
                    .iter()
                    .any(|cell| matches!(cell, crate::Cell::Amount { qty, unit: "HR", .. } if !qty.is_zero()))
        }));
    });
}

/// A contract may share its name with its party. Bare targets select the
/// contract, and `entity:NAME` keeps the party register addressable.
#[test]
fn register_resolves_a_contract_sharing_its_partys_name() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  checking : asset
  savings : asset
    owner figma
entity figma

opening 2026-01-01
  savings 50 USD

contract figma with figma
  15 USD monthly on 3 from checking

asset laptop : thing
";

    with_run(source, day(2026, 1, 5), |book, run| {
        let register = |place| {
            let query = Query::Register { place, from: None, to: None };
            crate::tests::report(book, run, &query, None).unwrap()
        };
        // The contract has written nothing yet, so its register says so; the party is at the end of the opening of its
        // savings, which the contract's register does not list.
        let contract = register("figma");
        assert!(contract.sections[0].rows.is_empty());
        assert_eq!(crate::tests::cell(&contract.sections[0].notes[0]), "Nothing happened under figma in this window.");
        let party = register("entity:figma");
        let rows = lines(&party.sections[0]);
        assert_eq!(rows.len(), 1, "{rows:?}");
        assert!(rows[0].contains("opening → savings"), "{rows:?}");

        let why_contract = crate::tests::report(book, run, &Query::Why { target: "figma" }, None).unwrap();
        assert_eq!(crate::tests::heading(&why_contract.sections[0]), Some("Contract"));
        let why_party = crate::tests::report(book, run, &Query::Why { target: "entity:figma" }, None).unwrap();
        assert_eq!(crate::tests::heading(&why_party.sections[0]), Some("Places"));

        let why_asset = crate::tests::report(book, run, &Query::Why { target: "asset:laptop" }, None).unwrap();
        assert_eq!(crate::tests::cell(&why_asset.title), "Why laptop");
        assert_eq!(crate::tests::heading(&why_asset.sections[0]), Some("Asset"));
    });
}

// ─── Asset basis ────────────────────────────────────────────────────────────

/// Cost basis is retained beside a holding, while reports value it at market.
const MARKET_VALUE: &str = "\
base USD
use std
commodity UNH : stock
entity me
  broker : asset
  checking : asset

opening 2025-01-01
  broker 10 UNH basis 1_000 USD since 2024-01-01
  checking 5_000 USD

2025-01-01 UNH = 150 USD
";

/// What the shares fetch is their price, whatever their historical cost.
#[test]
fn a_holding_is_valued_at_its_price_not_its_basis() {
    with_std(MARKET_VALUE, day(2025, 6, 1), |book, run| {
        let balance = Query::Balance { globs: vec![], at: None, value: true, monthly: false };
        let report = crate::tests::report(book, run, &balance, None).unwrap();
        let worth = lines(&report.sections[1]);
        assert_eq!(worth[2], "=Net worth | 6,500.00 USD", "1,500 of shares and 5,000 of cash");
        assert!(lines(&report.sections[0]).contains(&"=broker | 1,500.00 USD".to_string()));
    });
}

#[test]
fn a_register_shows_an_exchange_as_two_typed_movements() {
    let source = format!("{MARKET_VALUE}2025-02-01 checking 150 USD -> broker 1 UNH @ 150 USD\n");
    with_std(&source, day(2025, 6, 1), |book, run| {
        let register = Query::Register { place: "broker", from: None, to: None };
        assert_eq!(
            rows(book, run, register),
            ["2025-01-01 | opening |  |  | 10 UNH | 10 UNH", "2025-02-01 | checking |  |  | 1 UNH | 11 UNH",]
        );
    });
}

#[test]
fn a_register_lists_an_exchange_inside_one_place_at_both_of_its_ends() {
    for source in [
        "\
base USD
commodity USD
  precision 2
commodity GBP
  precision 2

entity me
  assets/wise : asset

opening 2025-01-01
  wise 1_000 USD

2025-02-01 wise 500 USD -> wise 400 GBP
",
        "\
base USD
commodity USD
  precision 2
commodity GBP
  precision 2

entity me
  assets/wise : asset

opening 2025-01-01
  wise 1_000 USD

2025-02-01 wise -> wise 400 GBP @ 1.25 USD
",
    ] {
        with_run(source, day(2025, 6, 1), |book, run| {
            let register = Query::Register { place: "wise", from: None, to: None };
            assert_eq!(
                rows(book, run, register),
                [
                    "2025-01-01 | opening |  |  | 1,000.00 USD | 1,000.00 USD",
                    "2025-02-01 | wise |  |  | -500.00 USD | 500.00 USD",
                    "2025-02-01 | wise |  |  | 400.00 GBP | 400.00 GBP",
                ]
            );
        });
    }
}

// ─── Laws ───────────────────────────────────────────────────────────────────

#[test]
fn why_a_law_says_the_day_a_closing_law_judges_the_year() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  assets/checking : asset

/// Figures the year's return.
law return
  each year closing 04-15
  count 1 USD as returns

law audit
  each year
  count 1 USD as audits
";
    with_run(source, day(2026, 6, 1), |book, run| {
        let when = |law| {
            let report = crate::tests::report(book, run, &Query::Why { target: law }, None).unwrap();
            lines(&report.sections[0]).into_iter().find(|row| row.starts_with("When")).unwrap()
        };
        assert_eq!(when("return"), "When | each year closing 04-15");
        assert_eq!(when("audit"), "When | each year");
    });
}

// ─── Reusable flow projections ────────────────────────────────────────────

/// Journal flows remain useful source templates for projections and
/// hypothetical withdrawals; there is no separate v3 plan declaration.
const FLOW_SOURCES: &str = "\
base USD
commodity USD
  precision 2
entity insurer
entity repairer
entity me
  checking : asset
  savings : asset
purpose insurance
purpose depreciation
opening 2025-12-01
  checking 2_000.00 USD
2026-01-15 checking -> insurer 1_200.00 USD for 2026 #insurance
2026-01-01 checking -> savings 100.00 USD basis 90.00 USD
2026-01-28 checking -> repairer 3.00 USD basis 3.00 USD #depreciation
";

pub(crate) const NATIVE_CONTRACTS: &str = "\
base USD
commodity USD
  precision 2
entity landlord-co
entity employer-co
entity garage
entity me
  checking : asset
purpose salary
purpose rent
purpose repair
opening 2026-01-01
  checking 12_000 USD
2026-01-15 checking <- employer-co 5_000 USD #salary
2026-02-15 checking <- employer-co 5_000 USD #salary
2026-03-15 checking <- employer-co 5_000 USD #salary
2026-04-15 checking <- employer-co 5_000 USD #salary
contract monthly-rent with landlord-co
  1_800 USD monthly on 1 from checking #rent
  from 2026-05-01
  until 2026-06-30
contract payday with employer-co
  5_000 USD monthly on 15 into checking #salary
  from 2026-05-15
  until 2026-06-15
contract repair-reserve with garage
  40_000 USD monthly on 2 from checking #repair
  from 2026-05-02
  until 2026-05-02
";

const KEPT_CONTRACT_RESIDUAL: &str = "\
base USD
entity employer
entity me
  checking : asset
  retirement : asset
  tax : asset
purpose services
purpose withholding
purpose match
contract salary with employer
  8_000 USD monthly on 15 into me #services
  tax 880 USD #withholding
  checking ...
  also employer -> retirement 138 USD #match
  from 2026-01-01
  until 2026-01-31
2026-01-15 salary
  tax 880 USD #withholding
  checking ...
";

#[test]
fn kept_contract_register_and_flow_use_materialized_residual_amounts() {
    with_std(KEPT_CONTRACT_RESIDUAL, day(2026, 1, 15), |book, run| {
        assert_eq!(run.promises.len(), 1);
        assert!(run.promised_flows.iter().any(|runtime| runtime.flow.out.qty == Qty(712_000)));
        let occurrence: Vec<_> = crate::history::all_postings(book, run)
            .filter(|posting| matches!(posting.id, crate::history::PostingId::Occurrence { .. }))
            .collect();
        let sequence: Vec<_> = crate::history::all_postings(book, run).map(|posting| posting.sequence(run)).collect();
        assert!(
            sequence.windows(2).all(|pair| pair[0] <= pair[1]),
            "postings preserve journal offset order: {sequence:?}"
        );
        assert_eq!(occurrence.len(), 4);
        assert!(
            occurrence
                .iter()
                .any(|posting| matches!(posting.id, crate::history::PostingId::Occurrence { source: None, .. })),
            "the template-only match has occurrence identity, not a made-up journal row"
        );
        assert_eq!(
            occurrence
                .iter()
                .filter(|posting| matches!(posting.id, crate::history::PostingId::Occurrence { source: Some(_), .. }))
                .count(),
            2,
            "written rows keep their source identities"
        );

        let checking = book.place("checking").unwrap();
        let cash: Qty = crate::history::all_postings(book, run)
            .filter(|posting| posting.is_real_on(day(2026, 1, 15)))
            .flat_map(|posting| posting.changes_at(checking))
            .filter(|amount| amount.unit == book.base)
            .map(|amount| amount.qty)
            .sum();
        assert_eq!(cash, Qty(712_000), "the written residual is replaced by the amount the occurrence posted");

        let register =
            crate::tests::report(book, run, &Query::Register { place: "checking", from: None, to: None }, None)
                .unwrap();
        let rendered = lines(&register.sections[0]);
        assert!(rendered.iter().any(|row| row.contains("7,120.00 USD")), "{rendered:?}");
        let why = crate::tests::report(book, run, &Query::Why { target: "checking" }, None).unwrap();
        assert!(
            why.sections.iter().flat_map(lines).any(|row| row.contains("7,120.00 USD")),
            "place diagnostics use the materialized receipt: {:?}",
            why.sections.iter().map(lines).collect::<Vec<_>>()
        );
        let why_contract = crate::tests::report(book, run, &Query::Why { target: "contract:salary" }, None).unwrap();
        assert!(
            why_contract.sections.iter().flat_map(lines).any(|row| row.contains("7,120.00 USD")),
            "contract diagnostics use the materialized residual"
        );

        let flow = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        let fact = |purpose| {
            flow.sections
                .iter()
                .flat_map(|section| &section.facts)
                .find(|fact| fact.of.as_deref() == Some(purpose))
                .expect("the contract occurrence contributes this purpose")
                .value
                .qty
        };
        assert_eq!(fact("services"), Qty(800_000));
        assert_eq!(fact("withholding"), Qty(88_000));
    });
}

#[test]
fn forecast_habits_and_kept_deposit_occurrences_keep_synthetic_rows_typed() {
    const BOOK: &str = "\
base USD
use std
entity me : person
  checking : deposit
  escrow : asset
entity landlord : org
entity grocer : org
purpose lease-payment
purpose market-food
";
    const CONTRACT: &str = "\
contract lease with landlord
  100 USD monthly on 1 into checking #lease-payment
  deposit 100 USD into escrow
  from 2026-01-01
  until 2026-03-01
";
    const JAN: &str = "\
opening 2026-01-01
  checking 10_000 USD
2026-01-01 lease
2026-01-05 checking -> grocer 20 USD #market-food
";
    const FEB: &str = "\
2026-02-01 lease
2026-02-05 checking -> grocer 20 USD #market-food
";
    const MAR: &str = "\
2026-03-01 lease
2026-03-05 checking -> grocer 20 USD #market-food
";

    with_sources(
        &[
            ("systems/std.ax", STD),
            ("axiom.ax", BOOK),
            ("contracts.ax", CONTRACT),
            ("journal/2026/01.ax", JAN),
            ("journal/2026/02.ax", FEB),
            ("journal/2026/03.ax", MAR),
        ],
        day(2026, 3, 10),
        |book, run| {
            let promise = run
                .promises
                .iter()
                .find(|promise| promise.kept.is_some())
                .expect("a journal occurrence keeps the lease contract");
            let transaction = promise.kept.unwrap().1;
            let synthetic_ordinals: Vec<_> = promise
                .flows
                .ids()
                .filter_map(|id| {
                    let flow = &run.promised_flows[id.index()];
                    flow.txn.source_txn().is_none().then_some(flow.ordinal)
                })
                .collect();
            assert!(synthetic_ordinals.len() >= 2, "deposit and tab movement rows have no written journal source");
            assert!(
                synthetic_ordinals.windows(2).any(|pair| pair[0] == pair[1]),
                "deposit movements share the sentinel ordinal"
            );
            let expected_synthetic: Vec<_> =
                promise.flows.ids().filter(|&id| run.promised_flows[id.index()].txn.source_txn().is_none()).collect();

            let all: Vec<_> = crate::history::all_postings(book, run).collect();
            let occurrence: Vec<_> = all
            .iter()
            .copied()
            .filter(|posting| matches!(posting.id, crate::history::PostingId::Occurrence { transaction: found, .. } if found == transaction))
            .collect();
            assert_eq!(occurrence.len(), run.promise_flows(promise).len());
            let ids: std::collections::BTreeSet<_> = occurrence
                .iter()
                .filter_map(|posting| match posting.id {
                    crate::history::PostingId::Occurrence { flow, .. } => Some(flow),
                    _ => None,
                })
                .collect();
            assert_eq!(ids.len(), occurrence.len(), "runtime-flow identity separates repeated sentinel ordinals");
            assert!(
                occurrence
                    .iter()
                    .any(|posting| matches!(posting.id, crate::history::PostingId::Occurrence { source: None, .. })),
                "synthetic deposit movements retain occurrence identity without a fabricated journal row"
            );
            let actual_synthetic: Vec<_> = occurrence
                .iter()
                .filter_map(|posting| match posting.id {
                    crate::history::PostingId::Occurrence { flow, source: None, .. } => Some(flow),
                    _ => None,
                })
                .collect();
            let retained_source_less: Vec<_> =
                actual_synthetic.iter().copied().filter(|id| expected_synthetic.contains(id)).collect();
            assert_eq!(retained_source_less, expected_synthetic, "same-ordinal synthetic rows keep source order");
            for posting in &occurrence {
                if let crate::history::PostingId::Occurrence { flow, .. } = posting.id {
                    assert_eq!(posting.out().qty, run.promised_flows[flow.index()].flow.out.qty);
                }
            }
            let sequence: Vec<_> = all.iter().map(|posting| posting.sequence(run)).collect();
            assert!(
                sequence.windows(2).all(|pair| pair[0] <= pair[1]),
                "runtime ordering remains monotone: {sequence:?}"
            );

            let forecast =
                crate::tests::report(book, run, &Query::Forecast { until: Some(day(2026, 6, 30)), paths: 1 }, None)
                    .expect("history-based habits and kept contracts can be forecast together");
            assert!(forecast.sections.iter().any(|section| crate::tests::heading(section) == Some("What recurs")));
            assert!(
                forecast.sections.iter().any(|section| crate::tests::heading(section) == Some("Contract occurrences"))
            );
        },
    );
}

#[test]
fn native_annual_premium_is_spread_across_months() {
    with_run(FLOW_SOURCES, day(2026, 3, 31), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None },
            None,
        )
        .unwrap();
        let insurance = lines(&report.sections[0])
            .into_iter()
            .find(|row| row.contains("insurance"))
            .expect("the source premium is classified under insurance");
        assert_eq!(insurance.trim_start(), "=insurance | 101.92 USD | 92.05 USD | 101.92 USD | 295.89 USD");
    });
}

#[test]
fn native_sales_report_realized_short_and_long_gains() {
    for source in [
        "\
base USD
use std
commodity VTI : stock
entity me
  checking : asset
  short-term : asset
  long-term : asset

opening 2024-01-05
  long-term 5 VTI basis 1_000 USD
opening 2025-12-01
  short-term 2 VTI basis 600 USD

2026-02-12 short-term 2 VTI -> checking 1_000 USD @ 500 USD
2026-03-03 long-term 5 VTI -> checking 1_800 USD @ 360 USD
",
        "\
base USD
use std
commodity VTI : stock
entity me
  checking : asset
  short-term : asset
  long-term : asset

opening 2024-01-05
  long-term 5 VTI basis 1_000 USD
opening 2025-12-01
  short-term 2 VTI basis 600 USD

2026-02-12 short-term 2 VTI -> checking @ 500 USD
2026-03-03 long-term 5 VTI  -> checking @ 360 USD
",
    ] {
        with_std(source, day(2026, 3, 3), |book, run| {
            let report = crate::tests::report(book, run, &Query::Gains { year: Some(2026) }, None).unwrap();
            let section = &report.sections[0];
            let realized: Vec<_> = section
                .rows
                .iter()
                .filter_map(|row| match (&row.cells[0], &row.cells[6], &row.cells[7]) {
                    (crate::Cell::Day(sold), crate::Cell::Amount { qty, unit, .. }, crate::Cell::Text(term))
                        if *unit == "USD" =>
                    {
                        Some((*sold, *qty, term.as_ref()))
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(realized, [(day(2026, 2, 12), Qty(40_000), "short"), (day(2026, 3, 3), Qty(80_000), "long")]);
            let total = section
                .rows
                .iter()
                .find(|row| matches!(&row.cells[0], crate::Cell::Text(label) if label == "Total"))
                .expect("the short and long term gains have an aggregate");
            assert!(matches!(
                &total.cells[6],
                crate::Cell::Amount {
                    qty: Qty(120_000),
                    unit,
                    ..
                } if *unit == "USD"
            ));
        });
    }
}

pub(crate) const NATIVE_LOAN: &str = "\
base USD
commodity USD
  precision 2
kind vehicle : thing
entity bank
asset car : vehicle
entity me
  checking : asset
opening 2026-01-01
  checking 12_000 USD
contract car-loan with bank
  loan 3_000 USD on 2026-01-01 at 0% over 3m for car
  monthly on 1 from checking
";

#[test]
fn native_forecast_fixtures_build_as_contracts_not_plans() {
    with_run(NATIVE_CONTRACTS, day(2026, 4, 15), |book, _| {
        assert_eq!(book.contracts.len(), 3);
        assert!(book.contracts.iter().all(|(_, contract)| contract.terms.is_some()));
    });
}

#[test]
fn native_contract_terms_project_paychecks_once_and_preserve_overdrafts() {
    with_run(NATIVE_CONTRACTS, day(2026, 4, 15), |book, run| {
        let report =
            crate::tests::report(book, run, &Query::Forecast { until: Some(day(2026, 6, 30)), paths: 0 }, None)
                .unwrap();
        let section = |heading: &str| {
            report.sections.iter().find(|section| crate::tests::heading(section) == Some(heading)).unwrap()
        };
        let occurrences = section("Contract occurrences");
        let mut rows: Vec<_> = occurrences
            .rows
            .iter()
            .filter_map(|row| match (&row.cells[0], &row.cells[2], &row.cells[3]) {
                (crate::Cell::Text(name), crate::Cell::Amount { qty, .. }, crate::Cell::Day(day)) => {
                    Some((name.as_ref(), *qty, *day))
                }
                _ => None,
            })
            .collect();
        rows.sort_by_key(|row| row.2);
        assert_eq!(
            rows.iter().map(|(_, qty, day)| (*qty, *day)).collect::<Vec<_>>(),
            [
                (Qty(180_000), day(2026, 5, 1)),
                (Qty(4_000_000), day(2026, 5, 2)),
                (Qty(500_000), day(2026, 5, 15)),
                (Qty(180_000), day(2026, 6, 1)),
                (Qty(500_000), day(2026, 6, 15)),
            ],
            "the contract replaces the matching historical paycheck and adds the rent and repair reserve: {rows:?}"
        );
        let liquid = section("Liquid net worth");
        let crate::Cell::Amount { qty: ending, .. } = liquid.rows.last().unwrap().cells[1] else {
            panic!("forecast end is a typed amount")
        };
        assert_eq!(ending, Qty(-160_000));
        assert!(
            lines(section("Problems ahead")).iter().any(|row| row.contains("overdrawn")),
            "the 40,000 USD repair reserve exceeds checking's available cash"
        );
    });
}

#[test]
fn native_loan_fixture_builds_a_typed_loan_contract() {
    with_run(NATIVE_LOAN, day(2026, 1, 1), |book, _| {
        let loan = &book.contracts[book.contract("car-loan").unwrap()];
        assert!(loan.terms.is_some());
        assert!(loan.loan.is_some(), "loan terms must lower to the typed loan model");
    });
}

#[test]
fn native_loan_forecast_stops_after_the_typed_principal_is_repaid() {
    with_run(NATIVE_LOAN, day(2026, 1, 1), |book, run| {
        let report =
            crate::tests::report(book, run, &Query::Forecast { until: Some(day(2026, 6, 30)), paths: 0 }, None)
                .unwrap();
        let occurrences = report
            .sections
            .iter()
            .find(|section| crate::tests::heading(section) == Some("Contract occurrences"))
            .unwrap();
        let repayments: Vec<_> = occurrences
            .rows
            .iter()
            .filter_map(|row| match (&row.cells[0], &row.cells[2], &row.cells[3]) {
                (crate::Cell::Text(name), crate::Cell::Amount { qty, .. }, crate::Cell::Day(day))
                    if name.contains("car-loan") =>
                {
                    Some((*qty, *day))
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            repayments,
            [(Qty(100_000), day(2026, 2, 1)), (Qty(100_000), day(2026, 3, 1)), (Qty(100_000), day(2026, 4, 1)),],
            "a 3,000 USD interest-free loan over three months has three 1,000 USD payments"
        );
    });
}

#[test]
fn a_projected_flow_keeps_its_detail_and_moves_its_recognition_period() {
    with_run(FLOW_SOURCES, day(2026, 3, 1), |book, _| {
        let template = |index| &book.flows[Id::new(index)];
        let usd = |flow: &axiom_model::Flow| flow.out;

        let premium = template(2);
        assert_eq!((premium.recognized.first(), premium.recognized.last()), (day(2026, 1, 1), day(2026, 12, 31)));
        let next = crate::synth::planned(premium, day(2027, 1, 15), usd(premium), usd(premium));
        assert_eq!(next.day, day(2027, 1, 15));
        assert_eq!((next.recognized.first(), next.recognized.last()), (day(2027, 1, 1), day(2027, 12, 31)));

        let deposit = template(1);
        let next = crate::synth::planned(deposit, day(2026, 5, 1), usd(deposit), usd(deposit));
        assert_eq!(next.detail, deposit.detail);
        assert!(book.flow_ref(&next).detail().basis.is_some());

        let depreciation = template(3);
        let next = crate::synth::planned(depreciation, day(2026, 5, 28), usd(depreciation), usd(depreciation));
        assert!(book.flow_ref(&next).detail().basis.is_some());
        assert_eq!(crate::places::route(book, &next), "checking → repairer");
    });
}

/// A native asset law consumes basis over time, and a yearly law recaptures
/// the amount counted by those monthly events.
const DEPRECIATING: &str = "\
base USD
commodity USD
  precision 2
kind property : thing
entity treasury
entity payor
purpose wages
asset house : property
  law depreciation
    each month
    let d = 300 USD
    consume d
    count d as depreciation
entity me
  checking : asset
opening 2026-01-01
  house              basis 120_000 USD
  checking 5_000 USD
law recapture
  each year
  owe tally(depreciation) * 25% to treasury as recapture
2026-01-05 checking <- payor 100 USD #wages
";

/// The native asset law lowers the house's basis and recognizes the expense:
/// Two historical month ends have already consumed 600.00 USD of basis; ten
/// forecast month ends bring the year's 900.00 USD recapture to its full
/// value, while no cash leaves checking for depreciation.
#[test]
fn native_asset_law_forecast_changes_basis_without_moving_cash() {
    with_run(DEPRECIATING, day(2026, 3, 15), |book, run| {
        let house = book.asset("house").unwrap();
        let house_state = run.assets.iter().find(|state| state.asset == house).unwrap();
        assert_eq!(house_state.total_basis(), Ok(Qty(11_940_000)));
        assert!(
            run.holdings
                .iter()
                .all(|holding| { holding.place != book.assets[house].place || holding.unit != book.base })
        );
        let historical_tally: Qty = run
            .effects
            .iter()
            .filter_map(|effect| {
                (book.name(effect.name) == "depreciation"
                    && matches!(effect.consequence, axiom_engine::Consequence::Count))
                .then_some(effect.amount.qty)
            })
            .sum();
        assert_eq!(historical_tally, Qty(60_000));
        let consumed: Vec<_> = run
            .adjustments
            .iter()
            .filter_map(|adjustment| match adjustment.kind {
                axiom_engine::AdjustmentKind::Consumed { asset, .. } if asset == house => {
                    Some((adjustment.day, adjustment.amount))
                }
                _ => None,
            })
            .collect();
        assert_eq!(consumed, [(day(2026, 1, 31), Qty(30_000)), (day(2026, 2, 28), Qty(30_000))]);

        let forecast = Query::Forecast { until: Some(day(2026, 12, 31)), paths: 1 };
        let report = crate::tests::report(book, run, &forecast, None).unwrap();
        let section =
            |heading: &str| report.sections.iter().find(|s| crate::tests::heading(s) == Some(heading)).unwrap();
        let outlook = lines(section("Liquid net worth"));
        assert_eq!(outlook[0], "2026-03-15 | 5,100.00 USD | 5,100.00 USD");
        assert_eq!(
            outlook.last().unwrap(),
            "2026-12-31 | 4,200.00 USD | 5,100.00 USD",
            "5,100 less the 900 recaptured over the calendar year"
        );
        assert_eq!(lines(section("Obligations coming due")), ["2026-12-31 | recapture | treasury | 900.00 USD"]);
        assert!(lines(section("Problems ahead")).is_empty(), "the house is not overdrawn");
    });
}

/// A withdrawal that `available` invents is not a plan: it says nothing about
/// period, envelope or basis, whatever the flow it borrows its line from said.
#[test]
fn a_hypothetical_flow_borrows_only_the_transaction_and_the_line() {
    with_run(FLOW_SOURCES, day(2026, 3, 1), |book, _| {
        let deposit = &book.flows[Id::new(1)];
        let flow =
            crate::synth::hypothetical(deposit, day(2026, 4, 2), deposit.to, deposit.from, deposit.out, deposit.out);
        assert_eq!((flow.txn, flow.loc), (deposit.txn, deposit.loc));
        assert_eq!(
            (flow.detail, flow.recognized.first(), flow.recognized.last()),
            (None, day(2026, 4, 2), day(2026, 4, 2))
        );
    });
}

// ─── Taxes before the return closes ─────────────────────────────────────────

/// A tally counted as the year goes, and a tax figured from it on April 15 of
/// the next. The last flow is in 2027, so the journal itself reaches into the
/// year after the one taxed.
const RETURN_SYSTEM: &str = "\
system sample-return
use std

entity me : person
  filing single
  lives sample-return
  checking : asset
entity employer
entity treasury : government

law count-pay
  on in
  count amount as pay

law return
  each year closing 04-15
  owe tally(pay) * 10% to treasury as income-tax
";

const RETURN: &str = "\
base USD
use sample-return

purpose salary

2026-03-01 checking <- employer 1_000 USD #salary
2026-09-01 checking <- employer 1_000 USD #salary
2027-01-05 checking <- employer 500 USD   #salary
";

fn with_return<R>(system: &str, today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_system_project(system, RETURN, today, then)
}

fn with_system_project<R>(system: &str, project: &str, today: Day, then: impl FnOnce(&Book, &Run) -> R) -> R {
    with_sources(&[("systems/std.ax", STD), ("systems/sample-return.ax", system), ("axiom.ax", project)], today, then)
}

#[test]
fn tax_says_the_return_is_not_closed_and_leaves_what_it_owes_out_instead_of_at_zero() {
    with_return(RETURN_SYSTEM, day(2027, 3, 1), |book, run| {
        let tax = Query::Tax { year: Some(2026) };
        let report = crate::tests::report(book, run, &tax, None).unwrap();
        let [counted, owed] = &report.sections[..] else { panic!("two sections: {}", show(&report)) };
        assert_eq!(lines(counted), ["=sample-return |  |", "  pay | 2,000.00 USD | 2 sources"]);
        assert!(owed.rows.is_empty(), "no line of the return is figured yet");
        assert_eq!(
            owed.notes.iter().map(crate::tests::cell).collect::<Vec<_>>(),
            ["The 2026 return closes on 2027-04-15; what it owes is not figured yet; the tallies are counted so far."]
        );
    });
}

#[test]
fn tax_after_the_return_closes_shows_what_it_owes() {
    with_return(RETURN_SYSTEM, day(2027, 4, 20), |book, run| {
        let tax = Query::Tax { year: Some(2026) };
        let report = crate::tests::report(book, run, &tax, None).unwrap();
        let [_, owed] = &report.sections[..] else { panic!("two sections: {}", show(&report)) };
        assert_eq!(lines(owed)[1], "  income-tax | treasury | 2027-04-15 | 200.00 USD | period end");
        assert!(owed.notes.iter().all(|note| !crate::tests::cell(note).contains("not figured")), "{:?}", owed.notes);
    });
}

/// A day asked of a run that goes on past it says what a run that stopped there says: the histories and the re-fold of a past
/// day (claims, lots, what is available) are the fold's own state on that day, before today, on it and after it.
#[test]
fn a_past_day_asked_of_a_later_run_is_what_a_run_that_stopped_there_says() {
    with_return(RETURN_SYSTEM, day(2027, 3, 1), |book, later| {
        let options = |today| Options { today, relaxed: book.relaxed };
        let context = crate::tests::context(book, options(later.today), None).unwrap();
        for at in [day(2026, 10, 1), day(2026, 12, 31), day(2027, 2, 1)] {
            let stopped = crate::tests::context(book, options(at), None).unwrap();
            for (asked, today) in [
                (
                    Query::Balance { globs: vec![], at: Some(at), value: false, monthly: false },
                    Query::Balance { globs: vec![], at: None, value: false, monthly: false },
                ),
                (
                    Query::Balance { globs: vec![], at: Some(at), value: false, monthly: true },
                    Query::Balance { globs: vec![], at: None, value: false, monthly: true },
                ),
                (
                    Query::Register { place: "checking", from: None, to: Some(at) },
                    Query::Register { place: "checking", from: None, to: None },
                ),
                (Query::Claims { at: Some(at) }, Query::Claims { at: None }),
                (Query::Lots { place: None, at: Some(at) }, Query::Lots { place: None, at: None }),
            ] {
                let (past, now) = (context.report(&asked).unwrap(), stopped.report(&today).unwrap());
                assert_eq!(show(&past), show(&now), "{asked:?} at {at}");
            }
        }
    });
}

/// A forecast resumed from a context keeps what the run already owed (a fee from a flow before today, and one from the pad of
/// today's own assertion) and takes the closing of the day it stands on once. The law closes the year it is in with `each year`:
/// `each year closing 12-31` would close the 2026 year on 2027-12-31 (LANGUAGE §8), so no forecast to 2027-03-01 could include
/// its tax; `each year` closes it on today's own closing, which the resumed ledger takes once, after the obligations the run
/// already had before it.
#[test]
fn a_context_forecast_keeps_historical_and_same_day_obligations_once() {
    let system = "\
system context-return
use std

entity me : person
  filing single
  lives context-return
  checking : deposit
entity employer
entity treasury : government

law year-end-tax
  each year
  owe tally(pay) * 10% to treasury by date(year + 1, 1, 15) as year-end-tax
";
    let source = "\
base USD
use context-return
entity reserve
entity grocer
purpose salary
  law count-pay
    on flow
    count amount as pay

law historical-fee
  on out
  when from is checking
  require amount < empty else owe 5 USD to treasury by date(2027, 2, 15) as historical-fee

law pad-fee
  on in
  when from is reserve
  owe 2 USD to treasury by date(2027, 3, 1) as pad-fee

2026-01-05 checking <- employer 100 USD #salary
2026-02-01 checking -> grocer   10 USD  #food
2026-12-31 checking =  100 USD          via reserve
";

    with_sources(
        &[("systems/std.ax", STD), ("systems/context-return.ax", system), ("axiom.ax", source)],
        day(2026, 12, 31),
        |book, run| {
            let context =
                crate::tests::context(book, Options { today: run.today, relaxed: book.relaxed }, None).unwrap();
            let query = Query::Forecast { until: Some(day(2027, 3, 1)), paths: 0 };
            let shared = context.report(&query).unwrap();

            let owed = shared
                .sections
                .iter()
                .find(|section| crate::tests::heading(section) == Some("Obligations coming due"))
                .unwrap();
            assert_eq!(
                lines(owed),
                [
                    "2027-01-15 | year-end-tax | treasury | 10.00 USD",
                    "2027-02-15 | historical-fee | treasury | 5.00 USD",
                    "2027-03-01 | pad-fee | treasury | 2.00 USD",
                ],
                "the prefix includes the old flow and pre-close pad, while the year-end close is resumed once"
            );
        },
    );
}

/// A party that was to pay by a deadline and did not owes it: `claims` lists what it owes, with the day it was due and the
/// contract's own line for what it is.
#[test]
fn a_due_day_nothing_kept_is_listed_as_a_claim_on_the_party() {
    let text = "\
base USD
commodity USD
  precision 2
entity tenant
entity me
  checking : asset
opening 2026-01-01
  checking 10_000 USD
contract lease with tenant
  1_000 USD monthly on 1 into checking
  from 2026-02-01
  due 5d
";
    with_run(text, day(2026, 3, 10), |book, run| {
        let claims = rows(book, run, Query::Claims { at: None });
        assert_eq!(claims.len(), 2, "one claim and the total: {claims:?}");
        assert_eq!(claims[0], "!tenant | @1 | 1,000.00 USD | 2026-02-17 | 21d | 2026-02-01 | overdue 37d");
    });
}

#[test]
fn a_context_checkpoint_keeps_same_day_closings_pending_for_a_withdrawal() {
    with_run(YEAR_END_RETURN, day(2026, 6, 1), |book, run| {
        let context = crate::tests::context(book, Options { today: run.today, relaxed: book.relaxed }, None).unwrap();
        let query = Query::Available { at: Some(day(2026, 12, 31)) };
        let shared = context.report(&query).unwrap();
        let reach = shared
            .sections
            .iter()
            .find(|section| crate::tests::heading(section) == Some("What it would take to reach the rest"))
            .unwrap();
        assert_eq!(
            lines(reach)[0],
            "ira | 30d | 10,000.00 USD | 2,000.00 USD | 8,000.00 USD | driven by income-tax 2,000.00 USD"
        );
    });
}

#[test]
fn a_context_scopes_views_to_the_named_owner() {
    let source = "\
base USD
commodity USD
  precision 2

entity me
  assets/mine : asset
    owner me
  assets/theirs : asset
    owner jordan
entity jordan


opening 2026-01-01
  mine   100 USD
  theirs 200 USD
";
    with_run(source, day(2026, 1, 2), |book, run| {
        let make = |owner| {
            crate::tests::context(book, Options { today: run.today, relaxed: book.relaxed }, Some(owner)).unwrap()
        };
        let query = Query::Balance { globs: vec![], at: None, value: false, monthly: false };
        let mine = make("me").report(&query).unwrap();
        let jordan = make("jordan").report(&query).unwrap();
        assert!(show(&mine).contains("mine | 100.00 USD"));
        assert!(!show(&mine).contains("theirs | 200.00 USD"));
        assert!(show(&jordan).contains("theirs | 200.00 USD"));
        assert!(!show(&jordan).contains("mine | 100.00 USD"));

        let register =
            crate::tests::report(book, run, &Query::Register { place: "jordan", from: None, to: None }, Some("me"))
                .unwrap();
        assert!(!show(&register).contains("200.00 USD"));
        let explanation = crate::tests::report(book, run, &Query::Why { target: "jordan" }, Some("me")).unwrap();
        assert!(!show(&explanation).contains("theirs | 200.00 USD"));
    });
}

/// One of two returns has closed: what it owes is listed, and the total is what
/// is owed so far.
#[test]
fn tax_with_one_return_closed_and_one_not_totals_what_is_owed_so_far() {
    let state = "\nlaw state-return\n  each year closing 06-15\n  owe tally(pay) * 5% to treasury as state-tax\n";
    with_return(&format!("{RETURN_SYSTEM}{state}"), day(2027, 5, 1), |book, run| {
        let tax = Query::Tax { year: Some(2026) };
        let report = crate::tests::report(book, run, &tax, None).unwrap();
        let [_, owed] = &report.sections[..] else { panic!("two sections: {}", show(&report)) };
        assert_eq!(
            lines(owed),
            [
                "=sample-return |  |  |  |",
                "  income-tax | treasury | 2027-04-15 | 200.00 USD | period end",
                "=Total owed so far |  |  | 200.00 USD |",
            ]
        );
        assert_eq!(
            crate::tests::cell(&owed.notes[0]),
            "The 2026 return closes on 2027-06-15; what it owes is not figured yet; the tallies are counted so far."
        );
    });
}

// ─── Budgets ────────────────────────────────────────────────────────────────

/// A monthly budget that nothing touched in February, and one that nothing
/// touched at all.
const ENVELOPES: &str = "\
base USD
commodity USD
  precision 2

entity diner
purpose dining
purpose clothing
budget dining 150 USD monthly
budget clothing 80 USD monthly
entity me
  checking : asset

opening 2026-01-01
  checking 1_000 USD

2026-01-10 checking -> diner 120 USD #dining
";

/// The year is its months so far, each one read: a month no flow reached is
/// wholly unspent, not missing.
#[test]
fn a_years_budget_reads_every_month_so_far_even_those_nothing_touched() {
    with_run(ENVELOPES, day(2026, 2, 14), |book, run| {
        let budget = Query::Budget { at: Some(day(2026, 1, 1)), by: axiom_model::Period::Year };
        assert_eq!(
            rows(book, run, budget),
            [
                "#clothing | budget | 2026 | 0.00 USD | 160.00 USD | 160.00 USD | 0%",
                "~   |  | 2026-01 | 0.00 USD | 80.00 USD | 80.00 USD | 0%",
                "~   |  | 2026-02 | 0.00 USD | 80.00 USD | 80.00 USD | 0%",
                "#dining | me | 2026 | 120.00 USD | 300.00 USD | 180.00 USD | 40%",
                "~   |  | 2026-01 | 120.00 USD | 150.00 USD | 30.00 USD | 80%",
                "~   |  | 2026-02 | 0.00 USD | 150.00 USD | 150.00 USD | 0%",
            ]
        );
    });
}

#[test]
fn native_budget_rows_include_empty_months_and_keep_yearly_caps() {
    const SOURCE: &str = "\
base USD
entity grocer
entity insurer
purpose meals
budget meals 500 USD monthly
purpose coverage
budget coverage 1_000 USD yearly
entity me
  checking : deposit

opening 2026-01-01
  checking 5_000 USD

2026-01-10 checking -> grocer 84.20 USD #meals
2026-02-02 checking -> grocer 120.00 USD #meals
2026-02-03 checking -> insurer 1_200 USD #coverage
";
    with_std(SOURCE, day(2026, 3, 31), |book, run| {
        assert_eq!(
            rows(book, run, Query::Budget { at: Some(day(2026, 2, 10)), by: axiom_model::Period::Month },),
            [
                "!#coverage | me | 2026 | 1,200.00 USD | 1,000.00 USD | -200.00 USD | 120%",
                "#meals | me | 2026-02 | 120.00 USD | 500.00 USD | 380.00 USD | 24%",
            ]
        );
        assert_eq!(
            rows(book, run, Query::Budget { at: Some(day(2026, 2, 10)), by: axiom_model::Period::Year },),
            [
                "!#coverage | me | 2026 | 1,200.00 USD | 1,000.00 USD | -200.00 USD | 120%",
                "#meals | me | 2026 | 204.20 USD | 1,500.00 USD | 1,295.80 USD | 1021/75%",
                "~   |  | 2026-01 | 84.20 USD | 500.00 USD | 415.80 USD | 16.84%",
                "~   |  | 2026-02 | 120.00 USD | 500.00 USD | 380.00 USD | 24%",
                "~   |  | 2026-03 | 0.00 USD | 500.00 USD | 500.00 USD | 0%",
            ]
        );
    });
}

#[test]
fn an_unused_budget_stays_in_the_selected_owner_scope() {
    let source = "\
base USD
entity jordan
purpose meals
budget meals 500 USD monthly
";
    with_run(source, day(2026, 2, 14), |book, run| {
        let query = Query::Budget { at: Some(day(2026, 2, 10)), by: axiom_model::Period::Month };
        let jordan = crate::tests::report(book, run, &query, Some("jordan")).unwrap();
        let everyone = crate::tests::report(book, run, &query, None).unwrap();
        assert!(matches!(jordan.sections[0].rows[0].cells[0], crate::Cell::Purpose("meals")));
        assert_eq!(
            lines(&everyone.sections[0]),
            ["#meals | budget | 2026-02 | 0.00 USD | 500.00 USD | 500.00 USD | 0%"]
        );
        assert_eq!(lines(&jordan.sections[0]), ["#meals | jordan | 2026-02 | 0.00 USD | 500.00 USD | 500.00 USD | 0%"]);
    });
}

/// A euro spent in a shop with no rate for it has no worth on its day. `balance --value` leaves it out of every total and
/// says nothing of it in a note: the places of the balance sheet are what a value is of, and a flow's end in an income or an
/// expense place is in none of them.
#[test]
fn a_value_says_nothing_of_the_flows_it_could_not_price() {
    let source = "\
base USD
commodity USD
  precision 2
commodity EUR
  precision 2
entity me
  checking : asset
entity shop
purpose food
opening 2026-01-01
  checking 1_000 EUR
  checking 500 USD
2026-02-01 checking -> shop 10 EUR #food
2026-03-01 checking -> shop 20 EUR #food
2026-03-10 checking -> shop 5 EUR #food ^s1
2026-03-12 checking -> shop 7 USD #food
2026-03-20 ^s1 returned
";
    with_run(source, day(2026, 3, 31), |book, run| {
        for at in [day(2026, 1, 15), day(2026, 2, 15), day(2026, 3, 5), day(2026, 3, 19), day(2026, 3, 20)] {
            let query = Query::Balance { globs: vec![], at: Some(at), value: true, monthly: false };
            let report = crate::tests::report(book, run, &query, None).unwrap();
            let notes: Vec<_> = report.sections[0].notes.iter().map(crate::tests::cell).collect();
            assert!(notes.iter().all(|note| !note.contains("flows have no price")), "{at}: {notes:?}");
        }
    });
}

#[test]
fn an_unpriced_year_budget_keeps_month_rows_and_marks_the_missing_total() {
    let source = "\
base USD
use std
entity jordan
purpose meals
budget meals 50 EUR monthly
";
    with_std(source, day(2026, 2, 14), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Budget { at: Some(day(2026, 2, 10)), by: axiom_model::Period::Year },
            Some("jordan"),
        )
        .unwrap();
        let section = &report.sections[0];
        assert_eq!(
            lines(section),
            [
                "~   |  | 2026-01 | 0.00 EUR | 50.00 EUR | 50.00 EUR | 0%",
                "~   |  | 2026-02 | 0.00 EUR | 50.00 EUR | 50.00 EUR | 0%",
            ],
            "the unavailable EUR/USD rate must not make the annual amount look like zero"
        );
        assert!(matches!(section.rows[0].cells[0], crate::Cell::Blank));
        assert_eq!(
            section.notes.iter().map(crate::tests::cell).collect::<Vec<_>>(),
            ["1 budget total left out for lack of a price."]
        );
    });
}

#[test]
fn a_future_budget_window_does_not_invent_headroom_past_the_run() {
    with_run("base USD\npurpose meals\nbudget meals 50 USD monthly\n", day(2026, 3, 31), |book, run| {
        let report = crate::tests::report(
            book,
            run,
            &Query::Budget { at: Some(day(2027, 2, 1)), by: axiom_model::Period::Year },
            None,
        )
        .unwrap();
        let section = &report.sections[0];
        assert!(section.rows.is_empty());
        assert_eq!(
            section.notes.iter().map(crate::tests::cell).collect::<Vec<_>>(),
            ["The requested budget window is beyond the run horizon."]
        );
    });
}

// ─── Looking ahead to the day a return closes ───────────────────────────────

/// An account whose withdrawals count as income (it has only its opening
/// balance: no flow of the journal touches it), and a return that taxes the
/// year's income on April 15 of the next.
const IRA: &str = "\
base USD
commodity USD
  precision 2

kind retirement : asset
  liquidity 30d
  law count-withdrawals
    on out
    count amount as income

entity treasury
entity employer
purpose salary

entity me
  checking : asset
  ira : retirement

opening 2026-01-01
  checking  1_000 USD
  ira      10_000 USD

law return
  each year closing 04-15
  owe tally(income) * 20% to treasury as income-tax

2026-01-05 checking <- employer 100 USD #salary
";

/// Drawing the account down in June makes income in 2026, and the 2026 return
/// closes in April 2027: the tax on the withdrawal is a cost of making it.
#[test]
fn available_runs_the_books_to_the_day_the_return_closes_to_price_a_withdrawal() {
    with_run(IRA, day(2026, 6, 1), |book, run| {
        let available = Query::Available { at: None };
        let report = crate::tests::report(book, run, &available, None).unwrap();
        let reach =
            report.sections.iter().find(|s| crate::tests::heading(s) == Some("What it would take to reach the rest"));
        assert_eq!(
            lines(reach.unwrap())[0],
            "ira | 30d | 10,000.00 USD | 2,000.00 USD | 8,000.00 USD | driven by income-tax 2,000.00 USD"
        );
    });
}

/// The IRA again, with a return that is figured on the last day of the year it
/// judges, the day the withdrawal below is made.
const YEAR_END_RETURN: &str = "\
base USD
commodity USD
  precision 2

kind retirement : asset
  liquidity 30d
  law count-withdrawals
    on out
    count amount as income

entity treasury
entity employer
purpose salary

entity me
  checking : asset
  ira : retirement

opening 2026-01-01
  checking  1_000 USD
  ira      10_000 USD

law return
  each year
  owe tally(income) * 20% to treasury as income-tax

2026-01-05 checking <- employer 100 USD #salary
";

/// What is drawn on the day a year ends is a fact of that day, and the law that
/// figures the year on that day comes after it: the withdrawal is priced with the
/// tax it makes, as it is on any other day of the year.
#[test]
fn a_withdrawal_on_the_last_day_of_the_year_is_taxed_by_the_law_that_closes_the_year() {
    for today in [day(2026, 6, 1), day(2026, 12, 31)] {
        with_run(YEAR_END_RETURN, today, |book, run| {
            let report = crate::tests::report(book, run, &Query::Available { at: None }, None).unwrap();
            let reach = report
                .sections
                .iter()
                .find(|s| crate::tests::heading(s) == Some("What it would take to reach the rest"))
                .unwrap();
            assert_eq!(
                lines(reach)[0],
                "ira | 30d | 10,000.00 USD | 2,000.00 USD | 8,000.00 USD | driven by income-tax 2,000.00 USD",
                "on {today}"
            );
        });
    }
}

/// A salary each month, taxed by a return that closes in April 2027.
const SALARY_SYSTEM: &str = "\
system salary-system
use std

entity me : person
  filing single
  lives salary-system
  checking : asset
entity employer
entity treasury : government

law count-pay
  on in
  count amount as pay

law return
  each year closing 04-15
  owe tally(pay) * 10% to treasury as income-tax
";

const SALARY: &str = "\
base USD
use salary-system
purpose salary

contract payroll with employer
  1_000 USD monthly on 5 into checking #salary
  from 2026-02-05

2026-01-05 checking <- employer 1_000 USD #salary
";

/// A year from today ends in January 2027, three months before the return of
/// 2026 closes: the forecast goes on to that day, to show what the year owes.
#[test]
fn the_forecast_goes_on_to_the_next_closing_day_when_it_is_close_after_its_horizon() {
    with_system_project(SALARY_SYSTEM, SALARY, day(2026, 1, 10), |book, run| {
        let forecast = |until| Query::Forecast { until, paths: 1 };
        let report = crate::tests::report(book, run, &forecast(None), None).unwrap();
        assert_eq!(crate::tests::cell(&report.title), "Forecast to 2027-04-15");
        let owed = report.sections.iter().find(|s| crate::tests::heading(s) == Some("Obligations coming due")).unwrap();
        assert_eq!(lines(owed), ["2027-04-15 | income-tax | treasury | 1,200.00 USD"]);

        // What was asked for is what is shown.
        let asked = crate::tests::report(book, run, &forecast(Some(day(2027, 1, 10))), None).unwrap();
        assert_eq!(crate::tests::cell(&asked.title), "Forecast to 2027-01-10");
    });
}

/// Farther than a few months, the next closing day is another year's business.
#[test]
fn the_forecast_stops_at_a_year_when_the_next_closing_day_is_far() {
    with_system_project(SALARY_SYSTEM, SALARY, day(2026, 5, 10), |book, run| {
        let report = crate::tests::report(book, run, &Query::Forecast { until: None, paths: 1 }, None).unwrap();
        assert_eq!(crate::tests::cell(&report.title), "Forecast to 2027-05-10");
    });
}

// ─── Accepted gaps ──────────────────────────────────────────────────────────

/// One gap of each kind: a revaluation, a gap accepted as unexplained, and a
/// gap that came out of another account.
const GAPS: &str = "\
base USD
commodity USD
  precision 2

entity me
  assets/k : asset
  assets/checking : asset

opening 2025-01-01
  k        10_000 USD
  checking  5_000 USD

2025-03-31 k = 9_000 USD via market
2025-06-30 k = 9_500 USD !
2025-09-30 k = 9_800 USD via checking
";

#[test]
fn a_register_says_where_each_gap_came_from() {
    with_run(GAPS, day(2025, 12, 31), |book, run| {
        let register = Query::Register { place: "k", from: None, to: None };
        assert_eq!(
            rows(book, run, register),
            [
                "2025-01-01 | opening |  |  | 10,000.00 USD | 10,000.00 USD",
                "2025-03-31 | market |  | revalued via market | -1,000.00 USD | 9,000.00 USD",
                "2025-06-30 | ? |  | unexplained gap, accepted with ! | 500.00 USD | 9,500.00 USD",
                "2025-09-30 | checking |  | gap via checking | 300.00 USD | 9,800.00 USD",
            ]
        );
    });
}

#[test]
fn the_line_of_an_assertion_says_where_its_gap_came_from() {
    with_run(GAPS, day(2025, 12, 31), |book, run| {
        let words: Vec<String> = book
            .asserts
            .iter()
            .map(|assertion| {
                let line = Query::Line { loc: assertion.loc };
                lines(&crate::tests::report(book, run, &line, None).unwrap().sections[0])[0].clone()
            })
            .collect();
        assert!(words[0].starts_with("assertion: k = 9,000.00 USD, revalued via market"), "{words:?}");
        assert!(words[1].starts_with("assertion: k = 9,500.00 USD, unexplained gap, accepted with !"));
        assert!(words[2].starts_with("assertion: k = 9,800.00 USD, gap via checking"));
    });
}

/// The gap is a flow from its counter place, so that place's register lists it too.
#[test]
fn the_register_of_a_gaps_counter_place_lists_it_as_well() {
    with_run(GAPS, day(2025, 12, 31), |book, run| {
        let register = |place| Query::Register { place, from: None, to: None };
        assert_eq!(
            rows(book, run, register("checking")).last().unwrap(),
            "2025-09-30 | k |  | gap via checking | -300.00 USD | 4,700.00 USD"
        );
        assert_eq!(
            rows(book, run, register("market")),
            ["2025-03-31 | k → market |  | revalued via market | 1,000.00 USD"]
        );
    });
}

#[test]
fn balances_apply_assertion_pads_through_each_requested_day() {
    with_run(GAPS, day(2025, 12, 31), |book, run| {
        let whose = crate::view::Whose::default();
        let plan = axiom_engine::Plan::new(book);
        let view = crate::view::View::new(&plan, &whose, run, run.today);
        let days = [day(2025, 1, 1), day(2025, 3, 31), day(2025, 6, 30), day(2025, 9, 30)];
        let balances = crate::balances::Balances::of(view, &days);
        let place = book.place("assets/k").unwrap();
        let balances: Vec<_> =
            (0..days.len()).map(|column| balances.subtree(book, column, place).get(book.base)).collect();
        assert_eq!(balances, [Qty(1_000_000), Qty(900_000), Qty(950_000), Qty(980_000)]);
    });
}

#[test]
fn balances_preserve_stock_splits_and_returned_flow_edges() {
    let source = "\
base USD
commodity USD
  precision 2
commodity FAST

entity me
  assets/broker : asset
  assets/checking : asset
entity payer
purpose pay

opening 2025-01-01
  broker 10 FAST

2025-01-02 checking <-       payer   100 USD ^deposit
2025-01-03 FAST     split    2 for 1
2025-01-04 ^deposit returned
";
    with_run(source, day(2025, 1, 5), |book, run| {
        let whose = crate::view::Whose::default();
        let plan = axiom_engine::Plan::new(book);
        let view = crate::view::View::new(&plan, &whose, run, run.today);
        let days = [day(2025, 1, 1), day(2025, 1, 2), day(2025, 1, 3), day(2025, 1, 4)];
        let balances = crate::balances::Balances::of(view, &days);
        let broker = book.place("assets/broker").unwrap();
        let checking = book.place("assets/checking").unwrap();
        let fast = book.commodity("FAST").unwrap();
        let amount = |column, place, unit| balances.subtree(book, column, place).get(unit);
        assert_eq!(amount(0, broker, fast), Qty(10));
        assert_eq!(amount(1, broker, fast), Qty(10));
        assert_eq!(amount(2, broker, fast), Qty(20));
        assert_eq!(amount(1, checking, book.base), Qty(10_000));
        assert_eq!(amount(2, checking, book.base), Qty(10_000));
        assert_eq!(amount(3, checking, book.base), Qty::ZERO);
    });
}

/// The house is bought from checking, one dated period-end law consumes basis,
/// and a later repair exercises replay beyond the current Run. The first
/// balance remains $1,000 cash plus one house with $99,700 of basis.
const DEPRECIATION: &str = "\
base USD
use std
entity seller
entity repairer
asset house : property
  law depreciation
    each month
    when year == 2025 and month == 2
    let d = 300 USD
    consume d
    count d as depreciation
entity me
  checking : deposit

opening 2025-01-01
  checking 101_000 USD

2025-01-01 checking -> seller 100_000 USD #purchase of house
2026-05-01 checking -> repairer 1 USD #repair of house
";

#[test]
fn basis_consumption_and_later_days_preserve_the_native_purchase_economics() {
    with_std(DEPRECIATION, day(2026, 4, 16), |book, run| {
        let asset = book.asset("house").unwrap();
        let state = &run.assets[asset.index()];
        assert_eq!(state.total_cost(), Ok(Qty(10_000_000)));
        assert_eq!(state.total_basis(), Ok(Qty(9_970_000)));
        let consumed: Qty = run
            .adjustments
            .iter()
            .filter_map(|adjustment| match adjustment.kind {
                axiom_engine::AdjustmentKind::Consumed { asset: found, .. } if found == asset => {
                    Some(adjustment.amount)
                }
                _ => None,
            })
            .sum();
        assert_eq!(consumed, Qty(30_000));

        let balance = Query::Balance { globs: vec![], at: None, value: false, monthly: false };
        assert_eq!(rows(book, run, balance), ["=checking | 1,000.00 USD", "=house | 1 house",]);

        let plan = axiom_engine::Plan::new(book);
        let whose = crate::view::Whose::default();
        let view = crate::view::View::new(&plan, &whose, run, run.today);
        let days = [day(2025, 1, 1), day(2025, 2, 28), day(2026, 4, 16), day(2026, 5, 1)];
        let balances = crate::balances::Balances::of(view, &days);
        let checking = book.place("checking").unwrap();
        let house = book.place("house").unwrap();
        let house_unit = book.assets[asset].unit;
        assert_eq!(balances.subtree(book, 0, checking).get(book.base), Qty(100_000));
        assert_eq!(balances.subtree(book, 1, checking).get(book.base), Qty(100_000));
        assert_eq!(
            balances.subtree(book, 2, checking).get(book.base),
            Qty(100_000),
            "the $1,000 balance stands before the May repair"
        );
        assert_eq!(
            balances.subtree(book, 3, checking).get(book.base),
            Qty(99_900),
            "the May repair lowers cash by exactly $1"
        );
        for column in 0..days.len() {
            assert_eq!(balances.subtree(book, column, house).get(house_unit), Qty(1));
        }
    });
}

/// Three parties that owe the book's owner on one day, written in the opposite order to their names.
const OWED: &str = "\
use std
base USD
entity me : person
  checking : deposit
entity ann : org
entity bob : org
entity cy : org
2026-01-01 market -> checking 100 USD
2026-01-02 cy owes me 30 USD
2026-01-02 bob owes me 20 USD
2026-01-02 ann owes me 10 USD
";

/// A claim tab is made when its claim is lowered, in the order the journal is read: that is nothing a reader sees,
/// so every report that lists claims lists them by whom they are with.
#[test]
fn claims_are_listed_by_whom_they_are_with_and_not_in_the_order_their_tabs_were_made() {
    with_std(OWED, day(2026, 2, 1), |book, run| {
        let tabs = book.places.values().filter(|place| matches!(place.role, axiom_model::Role::Tab(_)));
        let made: Vec<_> = tabs.map(|place| book.name(place.path)).collect();
        assert_eq!(made, ["cy", "bob", "ann"], "the tree has the tabs in the order the claims were recorded");

        let balance = Query::Balance { globs: vec![], at: None, value: false, monthly: false };
        let held = ["=checking | 100.00 USD", "=ann | 10.00 USD", "=bob | 20.00 USD", "=cy | 30.00 USD"];
        assert_eq!(rows(book, run, balance), held);

        let first_cell =
            |query| rows(book, run, query).into_iter().map(|row| row.split(" | ").next().unwrap().to_string());
        let owed: Vec<_> = first_cell(Query::Claims { at: None }).take(3).collect();
        assert_eq!(owed, ["ann", "bob", "cy"], "claims made and due on one day: by whom they are with");
        let parcels = first_cell(Query::Lots { place: None, at: None });
        let parcels: Vec<_> = parcels.filter(|name| ["ann", "bob", "cy"].contains(&name.as_str())).collect();
        assert_eq!(parcels, ["ann", "bob", "cy"]);
    });
}

/// Two claims on one party, one of them written off on a later day.
const WRITTEN_OFF: &str = "\
use std
base USD
entity me : person
  checking : deposit
entity ann : org
2026-01-01 market -> checking 1_000 USD
2026-01-02 ann owes me 300 USD due 2026-02-01 ^i1
2026-01-03 ann owes me 200 USD due 2026-02-01 ^i2
2026-02-15 ^i1 waived \"not collected\"
";

/// A claim that is written off is no longer owed: `claims` lists what is left, and so does `balance`.
#[test]
fn a_written_off_claim_is_not_listed_as_owed_or_counted_in_the_balance() {
    with_std(WRITTEN_OFF, day(2026, 3, 1), |book, run| {
        let owed = rows(book, run, Query::Claims { at: None });
        assert!(owed.iter().any(|row| row.contains("^i2") && row.contains("200.00 USD")), "{owed:?}");
        assert!(owed.iter().all(|row| !row.contains("^i1")), "{owed:?}");
        let balance = Query::Balance { globs: vec![], at: None, value: false, monthly: false };
        assert_eq!(rows(book, run, balance), ["=checking | 1,000.00 USD", "=ann | 200.00 USD"]);
    });
}

/// Before the day it is forgiven it is owed, as it was.
#[test]
fn a_claim_is_owed_until_the_day_it_is_written_off() {
    with_std(WRITTEN_OFF, day(2026, 2, 14), |book, run| {
        let owed = rows(book, run, Query::Claims { at: None });
        assert!(owed.iter().any(|row| row.contains("^i1") && row.contains("300.00 USD")), "{owed:?}");
    });
}

/// `why ^code` lists what happened to the claim, and a waiver is one of the events.
#[test]
fn why_a_claims_code_says_the_day_it_was_waived_and_what_was_forgiven() {
    with_std(WRITTEN_OFF, day(2026, 3, 1), |book, run| {
        let report =
            crate::tests::report(book, run, &Query::Why { target: "^i1" }, None).expect("the code names a claim");
        let events = lines(&report.sections[1]);
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(events[0].contains("2026-02-15") && events[0].contains("waived, 300.00 USD forgiven"), "{events:?}");
    });
}

#[test]
fn a_purpose_whose_flows_came_to_nothing_has_no_row() {
    let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
entity shop
purpose candy
purpose pastry
opening 2026-01-01
  checking 100 USD
2026-01-05 checking -> shop 0 USD #candy
2026-01-06 checking -> shop 5 USD #pastry
";
    with_run(source, day(2026, 2, 1), |book, run| {
        let query =
            Query::Flow { by: FlowBy::Period(axiom_model::Period::Month), from: Some(day(2026, 1, 1)), to: None };
        let report = crate::tests::report(book, run, &query, None).unwrap();
        let named = |purpose: &str| {
            report
                .sections
                .iter()
                .flat_map(|section| &section.rows)
                .any(|row| matches!(row.cells.first(), Some(crate::Cell::Name(name)) if *name == purpose))
        };
        assert!(named("pastry"), "what moved is a row");
        assert!(!named("candy"), "a flow of nothing moved nothing, and a purpose that moved nothing is no row");
    });
}

// ─── What the owner owes ────────────────────────────────────────────────────

/// A repair bill of 1,200.00, made on the 5th of March and partly paid on the 12th by a payment that carries its code.
const BILL: &str = "\
use std
base USD
entity me : person
  checking : deposit
entity landlord : org
purpose repairs
2026-01-01 market -> checking 5_000 USD
2026-03-05 me owes landlord 1_200 USD due 2026-04-04 #repairs ^bill-7
2026-03-12 checking -> landlord 500 USD ^bill-7
";

/// What `claims` says the owner owes on `at`: a bill is a parcel, so it is open by what is left of it on that day, with the day it
/// was made and the day it falls due.
fn owed_on(book: &Book, run: &Run, at: Day) -> Vec<String> {
    let report = crate::tests::report(book, run, &Query::Claims { at: Some(at) }, None).expect("claims are asked");
    let owed = report
        .sections
        .iter()
        .find(|section| section.heading.as_ref().is_some_and(|h| crate::tests::cell(h) == "Owed by you"));
    owed.map_or_else(Vec::new, |section| lines(section))
}

#[test]
fn a_bill_is_open_by_what_its_parcel_holds_on_the_day_asked() {
    with_std(BILL, day(2026, 3, 31), |book, run| {
        assert_eq!(
            owed_on(book, run, day(2026, 3, 31)),
            [
                "landlord | ^bill-7 | 700.00 USD | 2026-03-05 | 26d | 2026-04-04 | in 4d",
                "=Total |  | 700.00 USD |  |  |  |"
            ]
        );
        let before = owed_on(book, run, day(2026, 3, 5));
        assert!(before[0].contains("^bill-7 | 1,200.00 USD"), "on the day it was made it was owed whole: {before:?}");
        assert!(owed_on(book, run, day(2026, 3, 4)).is_empty(), "nothing was owed before the bill was made");
    });
}

/// A bill is not held: `lots` lists the parcels of what the owner has, and a debt is not among them.
#[test]
fn a_bill_is_no_lot() {
    with_std(BILL, day(2026, 3, 31), |book, run| {
        let lots = crate::tests::report(book, run, &Query::Lots { place: None, at: None }, None).unwrap();
        assert!(lots.sections[0].rows.iter().all(|row| !crate::tests::cell(&row.cells[0]).contains("landlord")));
    });
}
