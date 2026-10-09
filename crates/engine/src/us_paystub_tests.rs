//! Gross owner-junction payroll and the US exclusion for pre-tax deferrals.

use axiom_core::{Day, FileId};
use axiom_model::Source;
use axiom_syntax::Folder;

#[test]
fn gross_payroll_excludes_only_the_typed_pre_tax_deferral() {
    let project = "\
base USD
use std
use us/401k
entity employer : employer
entity me : person
  born 1990-01-01
  lives us
  checking : deposit
  retirement : 401k
    employer employer
2025-01-02 me <- employer 8_000 USD #wages
  -> retirement 1_000 USD #pre-tax-deferral
  -> checking 7_000 USD
2025-01-03 checking -> retirement 500 USD #nondeductible basis 500 USD
";
    let sources: Vec<_> = [
        ("std.ax", include_str!("../../systems/src/std.ax"), true),
        ("us.ax", include_str!("../../systems/src/us.ax"), true),
        ("us/401k.ax", include_str!("../../systems/src/us/401k.ax"), true),
        ("axiom.ax", project, false),
    ]
    .into_iter()
    .enumerate()
    .map(|(index, (path, text, embedded))| {
        let (file, diagnostics) = axiom_syntax::parse(FileId(index as u16), text, Folder::of(path));
        assert!(diagnostics.is_empty(), "{path}: {diagnostics:?}");
        Source { path, file, embedded }
    })
    .collect();
    let (book, diagnostics) = axiom_model::build(&sources);
    assert!(diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{diagnostics:?}");
    let run = crate::run(&book, crate::Options { today: Day::from_ymd(2025, 1, 31).unwrap(), relaxed: false });
    assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
    let tally = |name| {
        run.effects
            .iter()
            .filter(|effect| book.name(effect.name) == name)
            .map(|effect| effect.amount.qty.0)
            .sum::<i64>()
    };
    assert_eq!(tally("wages"), 800_000);
    assert_eq!(tally("pretax"), 100_000);
    assert_eq!(tally("elective-deferrals"), 100_000);
    assert_eq!(tally("total-income"), 700_000);
}

#[test]
fn only_interest_received_from_outside_is_income() {
    for books in ["cash", "accrual"] {
        let project = format!(
            "\
base USD
use std
use us
entity me : person
  born 1990-01-01
  lives us
  books {books}
  checking : deposit
  savings : deposit
  house : asset
entity interest-source
entity mortgage-lender : lender
entity auto-lender : lender
entity ann
2025-01-01 savings <- interest-source 100 USD #interest
2025-01-02 checking -> mortgage-lender 50 USD #interest of house
2025-01-03 me -> auto-lender 20 USD #interest
2025-01-04 checking -> auto-lender 10 USD #interest
2025-01-10 ann owes me 15 USD due 2025-02-01 #interest ^i1
2025-02-05 ann -> checking 15 USD ^i1
"
        );
        let sources: Vec<_> = [
            ("std.ax", include_str!("../../systems/src/std.ax"), true),
            ("us.ax", include_str!("../../systems/src/us.ax"), true),
            ("axiom.ax", project.as_str(), false),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (path, text, embedded))| {
            let (file, diagnostics) = axiom_syntax::parse(FileId(index as u16), text, Folder::of(path));
            assert!(diagnostics.is_empty(), "{path}: {diagnostics:?}");
            Source { path, file, embedded }
        })
        .collect();
        let (book, diagnostics) = axiom_model::build(&sources);
        assert!(diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{diagnostics:?}");
        let run = crate::run(&book, crate::Options { today: Day::from_ymd(2025, 2, 6).unwrap(), relaxed: false });
        assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
        let tally = |name| {
            run.effects
                .iter()
                .filter(|effect| book.name(effect.name) == name)
                .map(|effect| effect.amount.qty.0)
                .sum::<i64>()
        };
        let interest_days: Vec<_> = run
            .effects
            .iter()
            .filter(|effect| book.name(effect.name) == "interest")
            .map(|effect| effect.day.to_string())
            .collect();
        assert_eq!(interest_days, ["2025-01-01", "2025-01-10"], "{books} books");
        assert_eq!(tally("interest"), 11_500, "{books} books");
        assert_eq!(tally("investment-income"), 11_500, "{books} books");
        assert_eq!(tally("total-income"), 11_500, "{books} books");
    }
}
