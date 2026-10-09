//! An owner-junction paystub records its gross receipt before its split legs.

use axiom_core::{Day, FileId};
use axiom_model::{Book, Source};
use axiom_syntax::Folder;

use crate::{Options, Run};

fn with_paystub<R>(text: &str, then: impl FnOnce(&Book, &Run) -> R) -> R {
    let (file, parsed) = axiom_syntax::parse(FileId(0), text, Folder::default());
    assert!(parsed.is_empty(), "{parsed:?}");
    let (book, built) = axiom_model::build(&[Source { path: "journal/2026/01.ax", file, embedded: false }]);
    assert!(built.iter().all(|diagnostic| !diagnostic.is_error()), "{built:?}");
    let run = crate::run(&book, Options { today: Day::from_ymd(2026, 1, 31).unwrap(), relaxed: false });
    then(&book, &run)
}

fn tally(book: &Book, run: &Run, name: &str) -> i64 {
    run.effects.iter().filter(|effect| book.name(effect.name) == name).map(|effect| effect.amount.qty.0).sum()
}

#[test]
fn an_owner_junction_paystub_counts_gross_wages_and_leaves_no_cash_in_hand() {
    let text = "\
base USD
commodity USD
  precision 2
purpose wages
purpose withholding
entity me
  checking : asset
entity employer
entity irs
law wage-count
  on in
  when purpose is #wages
  count amount as gross-wages
2026-01-02 me <- employer 8_000 USD #wages
  -> irs 880 USD #withholding
  -> checking 7_120 USD
";

    with_paystub(text, |book, run| {
        assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
        assert_eq!(tally(book, run, "gross-wages"), 800_000);
        let me = book.entity("me").unwrap();
        let hand = book.entities[me].place.unwrap();
        let hand_balance: i64 =
            run.holdings.iter().filter(|holding| holding.place == hand).map(|holding| holding.qty().0).sum();
        assert_eq!(hand_balance, 0);
        let checking = book.place("checking").unwrap();
        let checking_balance: i64 =
            run.holdings.iter().filter(|holding| holding.place == checking).map(|holding| holding.qty().0).sum();
        assert_eq!(checking_balance, 712_000);
    });
}

#[test]
fn an_into_me_contract_counts_its_custom_purpose_at_gross_in_actual_and_forecast() {
    let text = "\
base USD
commodity USD
  precision 2
purpose services
purpose withholding
entity me
  checking : asset
entity employer
entity irs
contract consulting with employer
  8_000 USD monthly on 1 into me #services
  -> irs 880 USD #withholding
  -> checking 7_120 USD
  from 2026-01-01
law service-count
  on in
  when purpose is #services
  count amount as gross-services
2026-01-01 consulting
";

    with_paystub(text, |book, run| {
        assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
        assert_eq!(tally(book, run, "gross-services"), 800_000);
        let me = book.entity("me").unwrap();
        let hand = book.entities[me].place.unwrap();
        let hand_balance: i64 = run.holdings.iter().filter(|holding| holding.place == hand).map(|h| h.qty().0).sum();
        assert_eq!(hand_balance, 0);
        let checking = book.place("checking").unwrap();
        let checking_balance: i64 =
            run.holdings.iter().filter(|holding| holding.place == checking).map(|holding| holding.qty().0).sum();
        assert_eq!(checking_balance, 712_000);

        let plan = crate::Plan::new(book);
        let mut forecast = plan.start(Options { today: Day::from_ymd(2026, 1, 31).unwrap(), relaxed: false });
        let contract = book.contract("consulting").unwrap();
        let (mut promised, mut details, mut missing) =
            (Vec::new(), axiom_core::Arena::<axiom_model::RuntimeDetail>::new(), Vec::new());
        let made = forecast
            .instantiate_occurrence(
                contract,
                axiom_model::ScheduleKind::Regular,
                Day::from_ymd(2026, 2, 1).unwrap(),
                1,
                None,
                &mut promised,
                &mut details,
                &mut missing,
            )
            .expect("forecast occurrence materializes");
        let flows = made.flows(&promised).unwrap();
        let gross = flows.iter().find(|flow| flow.flow.to == hand).expect("forecast gross enters the owner's holding");
        assert_eq!(gross.flow.out.qty, axiom_core::Qty(800_000));
        assert_eq!(gross.flow.purpose.map(|purpose| book.name(book.purposes[purpose.purpose].name)), Some("services"));
        let forecast_checking =
            flows.iter().find(|flow| flow.flow.to == checking).expect("forecast residual reaches checking");
        assert_eq!(forecast_checking.flow.out.qty, axiom_core::Qty(712_000));
    });
}

#[test]
fn a_kept_into_me_contract_occurrence_replaces_split_legs_and_resolves_the_residual() {
    let text = "\
base USD
commodity USD
  precision 2
purpose wages
purpose withholding
entity me
  checking : asset
entity employer
entity irs
contract paycheck with employer
  8_000 USD monthly on 1 into me #wages
  -> irs 880 USD #withholding
  -> checking ...
  from 2026-01-01
law wage-count
  on in
  when purpose is #wages
  count amount as gross-wages
2026-01-01 paycheck
  -> irs 880 USD #withholding
  -> checking ...
";

    with_paystub(text, |book, run| {
        assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{:?}", run.diagnostics);
        assert_eq!(tally(book, run, "gross-wages"), 800_000);
        let checking = book.place("checking").unwrap();
        let checking_balance: i64 =
            run.holdings.iter().filter(|holding| holding.place == checking).map(|holding| holding.qty().0).sum();
        assert_eq!(checking_balance, 712_000);
        let me = book.entity("me").unwrap();
        let hand = book.entities[me].place.unwrap();
        assert_eq!(
            run.holdings.iter().filter(|holding| holding.place == hand).map(|holding| holding.qty().0).sum::<i64>(),
            0
        );
    });
}

#[test]
fn a_through_invoice_counts_the_settled_claim_once_and_keeps_the_fee_separate() {
    for books in ["cash", "accrual"] {
        let text = format!(
            "base USD\ncommodity USD\n  precision 2\npurpose services\n  law service-total\n    on flow\n    count amount as service-total\npurpose fees\n  law fee-total\n    on flow\n    count amount as fee-total\nentity me\n  books {books}\n  checking : asset\nentity client\nentity processor\n2026-01-01 client owes me 100 USD due 2026-01-10 #services ^invoice\n2026-01-02 me <- client 125 USD #services ^pay\n  -> checking 110 USD\n  -> processor 15 USD #fees\n"
        );
        with_paystub(&text, |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{books}: {:?}", run.diagnostics);
            let service = crate::recognition_tests::counted(book, run, "service-total");
            assert_eq!(service.iter().map(|(_, amount)| amount).sum::<i64>(), 12_500, "{books}: {service:?}");
            let fee = crate::recognition_tests::counted(book, run, "fee-total");
            assert_eq!(fee.iter().map(|(_, amount)| amount).sum::<i64>(), 1_500, "{books}: {fee:?}");
            let me = book.entity("me").unwrap();
            let hand = book.entities[me].place.unwrap();
            let hand_balance: i64 =
                run.holdings.iter().filter(|holding| holding.place == hand).map(|h| h.qty().0).sum();
            assert_eq!(hand_balance, 0, "{books}");
            assert!(run.open_claims.is_empty(), "{books}: {:?}", run.open_claims);
            assert_eq!(run.holdings.iter().map(|holding| holding.qty().0).sum::<i64>(), 0, "{books}");
        });
        let returned = format!("{text}2026-01-03 ^pay returned\n");
        with_paystub(&returned, |book, run| {
            assert!(run.diagnostics.iter().all(|diagnostic| !diagnostic.is_error()), "{books}: {:?}", run.diagnostics);
            let me = book.entity("me").unwrap();
            let hand = book.entities[me].place.unwrap();
            assert_eq!(run.holdings.iter().filter(|holding| holding.place == hand).map(|h| h.qty().0).sum::<i64>(), 0);
            assert_eq!(run.open_claims.iter().map(|claim| claim.amount.0).sum::<i64>(), 10_000, "{books}");
            assert_eq!(run.holdings.iter().map(|holding| holding.qty().0).sum::<i64>(), 0, "{books}");
        });
    }
}
