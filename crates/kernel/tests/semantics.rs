use axiom_kernel::{
    forecast::{Spec, forecast},
    query::{Cell, Query, View},
    recognition::{Measure, Recognition, Support},
    temporal::{Layer, Temporal},
    *,
};
use std::sync::atomic::AtomicBool;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(text: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", text)], day(at))
}
fn balance(book: &Snapshot, account: &str) -> Money {
    book.run().balance(
        book.book().names.get(account).unwrap(),
        book.book().base,
        book.at(),
    )
}
fn clean(book: &Snapshot) {
    assert!(!book.run().has_errors(), "{:#?}", book.run().diagnostics);
}

#[test]
fn a_leading_date_range_is_one_cash_fact_with_a_recognition_support() {
    for source in [
        "2026-01-01..2026-01-31 checking -> shop 31 USD",
        "2026-01\n01..31 checking -> shop 31 USD",
    ] {
        let book = snapshot(
            &format!("account checking : bank\nopening 2026-01-01\n  checking 100 USD\n{source}\n"),
            "2026-01-31",
        );
        clean(&book);
        assert_eq!(balance(&book, "checking"), money("69"));
        assert_eq!(book.run().postings.len(), 1);
        let measure = book.run().postings[0].measure();
        let middle = day("2026-01-16");
        assert_eq!(
            measure.recognize(
                middle,
                middle,
                Recognition::AccrualRounded,
                2,
                |quantity, _| Some(quantity.value)
            ),
            Ok(Money::ONE)
        );
        assert_eq!(
            measure.recognize(middle, middle, Recognition::Cash, 2, |quantity, _| Some(
                quantity.value
            )),
            Ok(Money::ZERO)
        );
    }
    let invalid = snapshot(
        "account checking : bank\n2026-01-31..2026-01-01 checking -> shop 31 USD\n",
        "2026-01-31",
    );
    assert!(
        invalid
            .run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::InvalidDate)
    );
    assert!(invalid.run().postings.is_empty());
}

#[test]
fn nested_term_expiry_restores_values_and_forecast_agrees_with_history() {
    let terms = "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n2026-01-15 rent now 200 USD monthly until 2026-04-15\n2026-02-10 rent now 50 USD until 2026-03-05\n";
    let history = snapshot(
        &format!(
            "{terms}2026-01-01 rent\n2026-02-01 rent\n2026-03-01 rent\n2026-04-01 rent\n2026-05-01 rent\n"
        ),
        "2026-05-31",
    );
    clean(&history);
    assert_eq!(balance(&history, "checking"), -money("650"));
    assert_eq!(
        history
            .run()
            .postings
            .iter()
            .map(|p| p.quantity.value)
            .collect::<Vec<_>>(),
        [
            money("100"),
            money("200"),
            money("50"),
            money("200"),
            money("100")
        ]
    );
    let observed = snapshot(terms, "2025-12-31");
    let projected = forecast(
        &observed,
        &Spec {
            until: history.at(),
            paths: 1,
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert_eq!(
        projected.bands.last().unwrap().median,
        balance(&history, "checking")
    );
    assert!(
        !projected
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    );
}
#[test]
fn waiver_and_end_have_one_meaning_for_forecast_monitor_and_agenda() {
    let source = "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\nopening 2026-01-01\n  checking 0 USD\n2026-02-01 rent waived\n2026-04-01 rent ends\n";
    let before = snapshot(source, "2025-12-31");
    let projected = forecast(
        &before,
        &Spec {
            until: day("2026-05-31"),
            paths: 1,
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert_eq!(projected.bands.last().unwrap().median, -money("200"));
    let missed = snapshot(source, "2026-04-30");
    clean(&missed);
    assert!(
        missed.run().claims.is_empty(),
        "an owner's missed payment is not a receivable"
    );
    assert!(missed.run().diagnostics.iter().any(|diagnostic| {
        diagnostic.code == Code::Missed
            && diagnostic
                .message
                .contains("2 missed occurrences since 2026-01-01")
    }));
    let earlier = snapshot(source, "2026-01-31");
    let agenda = earlier.query(&Query {
        view: View::Agenda,
        until: Some(day("2026-05-31")),
        ..Query::default()
    });
    let expected: Vec<_> = agenda
        .rows
        .iter()
        .enumerate()
        .filter_map(|(i, _)| {
            let row = agenda.row(i)?;
            matches!(&row[3], Cell::Text(s) if s == "expected").then(|| match &row[0] {
                Cell::Date(d) => d.to_string(),
                _ => panic!("date"),
            })
        })
        .collect();
    assert_eq!(expected, ["2026-03-01"]);
}
#[test]
fn temporary_loan_rate_reverts_to_the_declared_rate() {
    let book = snapshot(
        "account checking : bank\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n2026-01-01 loan\n2026-01-31 loan now at 12% until 2026-02-15\n2026-02-01 loan\n2026-03-01 loan\n2026-04-01 loan\n",
        "2026-04-30",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), -money("3"));
    let loan = book
        .book()
        .names
        .get_in(Namespace::Contract, "loan")
        .unwrap();
    assert_eq!(book.run().loans[&loan].rate, Money::ZERO);
    assert_eq!(
        book.run().balance(loan, book.book().base, book.at()),
        Money::ZERO
    );
}
#[test]
fn law_property_reads_observe_temporal_values_and_their_expiry() {
    let book = snapshot(
        "account checking : bank\n  limit 100 USD\nlaw observe\n  on in\n  count checking.limit as observed\n2026-01-05 checking <- client 1 USD\n2026-02-01 checking now limit 200 USD until 2026-02-28\n2026-02-05 checking <- client 1 USD\n2026-03-05 checking <- client 1 USD\n",
        "2026-03-31",
    );
    clean(&book);
    assert_eq!(
        book.run().tallies.values().copied().sum::<Money>(),
        money("400")
    );
}
#[test]
fn quantum_allocation_is_explicit_and_refunds_mirror_payments() {
    let from = day("2026-01-01");
    let until = day("2026-01-03");
    let measure = Measure::covered(
        from,
        Quantity::new(money("0.01"), Sym(1)),
        Some((from, until)),
    );
    let values: Vec<_> = (0..3)
        .map(|offset| {
            let at = from.add_days(offset).unwrap();
            measure
                .recognize(at, at, Recognition::AccrualRounded, 2, |q, _| Some(q.value))
                .unwrap()
        })
        .collect();
    assert_eq!(values, [Money::ZERO, money("0.01"), Money::ZERO]);
    let ordinary = measure
        .recognize(from, from, Recognition::Accrual, 2, |q, _| Some(q.value))
        .unwrap();
    assert!(ordinary > Money::ZERO && ordinary < money("0.01"));
    let refund = Measure {
        quantity: Quantity::new(-money("0.01"), Sym(1)),
        ..measure
    };
    for offset in 0..3 {
        let at = from.add_days(offset).unwrap();
        assert_eq!(
            refund
                .recognize(at, at, Recognition::AccrualRounded, 2, |q, _| Some(q.value))
                .unwrap(),
            -values[offset as usize]
        );
    }
    let huge = Measure::covered(from, Quantity::new(Money::MAX, Sym(1)), Some((from, until)));
    assert_eq!(
        huge.recognize(from, until, Recognition::AccrualRounded, 28, |q, _| Some(
            q.value
        ))
        .unwrap(),
        Money::MAX
    );
}
#[test]
fn out_of_window_facts_are_not_valued_and_gains_are_impulses() {
    let measure = Measure::impulse(day("2025-01-01"), Quantity::new(money("1"), Sym(1)));
    assert_eq!(
        measure.recognize(
            day("2026-01-01"),
            Day::MAX,
            Recognition::Accrual,
            2,
            |_, _| panic!("out-of-window conversion")
        ),
        Ok(Money::ZERO)
    );
    let covered = Measure {
        support: Support::Over {
            from: day("2026-02-01"),
            until: day("2026-01-01"),
        },
        ..measure
    };
    assert_eq!(
        covered.recognize(Day::MIN, Day::MAX, Recognition::Accrual, 2, |q, _| Some(
            q.value
        )),
        Err(Code::InvalidDate)
    );
}
proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(64))]
    #[test]
    fn compiled_schedule_agrees_with_individual_rounded_slices(
        widths in proptest::collection::vec(1_i64..10000, 1..30),
        rates in proptest::collection::vec(0_i64..100, 30),
        income in -10000_i64..300000,
    ) {
        let unit = Sym(1);
        let mut floor = Money::ZERO;
        let points: Vec<_> = widths.iter().zip(rates).map(|(&width, rate)| {
            let point = (floor, Money::new(rate, 2));
            floor += Money::new(width, 2);
            point
        }).collect();
        let schedule = axiom_kernel::schedule::Schedule::new(unit, 2, points.iter().copied()).unwrap();
        let income = Money::new(income, 2);
        let expected: Money = points.iter().enumerate().map(|(index, &(floor, rate))| {
            let top = points.get(index + 1).map_or(income, |point| point.0.min(income));
            Quantity::new((top - floor).max(Money::ZERO) * rate, unit).rounded(2).value
        }).sum();
        proptest::prop_assert_eq!(schedule.tax(income), Some(Quantity::new(expected, unit)));
    }
    #[test]
    fn temporal_sweep_matches_a_pointwise_priority_oracle(raw in proptest::collection::vec((0_i64..100, 0_i64..100, 0_u32..1000), 0..40)) {
        let layers: Vec<_> = raw.iter().map(|&(a,b,value)| Layer {
            from: Day::EPOCH.add_days(a.min(b)).unwrap(), until: Day::EPOCH.add_days(a.max(b)).unwrap(),
            value, anchor: Anchor::default(), location: Location::default(),
        }).collect();
        let field = Temporal::compile(layers.clone()).unwrap();
        for offset in 0..110 {
            let at = Day::EPOCH.add_days(offset).unwrap();
            let expected = layers.iter().enumerate().filter(|(_, layer)| layer.from <= at && at <= layer.until)
                .max_by_key(|(index, layer)| (layer.from, *index)).map(|(_, layer)| layer.value);
            proptest::prop_assert_eq!(field.at(at).map(|layer| layer.value), expected);
        }
        let runs: Vec<_> = field.segments(Day::EPOCH, Day::EPOCH.add_days(109).unwrap()).collect();
        let covered: i32 = runs.iter().map(|(a,b,_)| b.epoch_days()-a.epoch_days()+1).sum();
        proptest::prop_assert_eq!(covered, 110);
    }
    #[test]
    fn arbitrary_partitions_conserve_quantized_value(cents in -10_000_000_i64..10_000_000, days in 1_i64..4000, cuts in proptest::collection::vec(0_i64..4000, 0..30)) {
        let from = day("2026-01-01");
        let until = from.add_days(days - 1).unwrap();
        let measure = Measure::covered(from, Quantity::new(Money::new(cents, 2), Sym(1)), Some((from, until)));
        let mut boundaries: Vec<_> = cuts.into_iter().map(|cut| cut % days).chain([0, days]).collect();
        boundaries.sort_unstable(); boundaries.dedup();
        let sum: Money = boundaries.windows(2).map(|ends| {
            measure.recognize(from.add_days(ends[0]).unwrap(), from.add_days(ends[1]-1).unwrap(), Recognition::AccrualRounded, 2, |q, _| Some(q.value)).unwrap()
        }).sum();
        proptest::prop_assert_eq!(sum, Money::new(cents, 2));
    }
}

#[test]
fn identical_paths_are_one_weighted_outcome_even_with_inferred_streams() {
    for source in [
        "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n",
        "account checking : bank\n2026-01-01 checking <- client 10 USD\n2026-01-08 checking <- client 10 USD\n2026-01-15 checking <- client 10 USD\n",
    ] {
        let book = snapshot(source, "2026-01-15");
        let spec = Spec {
            until: day("2026-12-31"),
            paths: 1,
            ..Spec::default()
        };
        let one = forecast(&book, &spec, &AtomicBool::new(false));
        let many = forecast(
            &book,
            &Spec {
                paths: 4096,
                ..spec
            },
            &AtomicBool::new(false),
        );
        assert_eq!(many.paths, 4096);
        assert_eq!(
            serde_json::to_value(one.bands).unwrap(),
            serde_json::to_value(many.bands).unwrap()
        );
        assert_eq!(
            serde_json::to_value(one.diagnostics).unwrap(),
            serde_json::to_value(many.diagnostics).unwrap()
        );
    }
}
#[test]
fn temporal_compilation_does_not_depend_on_file_order() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "a-journal.ax",
                "2026-01-02 rent now 200 USD monthly until 2026-02-15\n2026-02-01 rent\n2026-03-01 rent\n",
            ),
            Source::new(
                "z-declarations.ax",
                "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n",
            ),
        ],
        day("2026-03-31"),
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), -money("300"));
}
#[test]
fn gain_recognition_uses_disposal_date_not_expense_coverage() {
    let book = snapshot(
        "account broker : brokerage\ncommodity ABC\nopening 2025-01-01\n  broker 1 ABC basis 10 USD\nlaw gains\n  each year\n  count total(gain, year) as realized\n2025-12-31 broker -> 1 ABC @ 20 USD for 2026-01\n",
        "2026-12-31",
    );
    clean(&book);
    let line = book.book().names.get("realized").unwrap();
    assert_eq!(book.run().counted(line, 2025).unwrap(), money("10"));
    assert_eq!(book.run().counted(line, 2026).unwrap(), Money::ZERO);
}
#[test]
fn law_and_report_choose_the_same_explicit_recognition_policy() {
    let book = snapshot(
        "account checking : bank\npurpose rent : spending\nbudget rent 1 USD monthly\nlaw rent\n  each month\n  count total(#rent, month, accrual-rounded) as allocated\n2026-01-30 checking -> landlord 0.01 USD #rent for 2026-01-30..2026-02-01\n",
        "2026-02-28",
    );
    clean(&book);
    let accrued = book.query(&Query {
        view: View::Flow,
        from: Some(day("2026-01-01")),
        until: Some(day("2026-01-31")),
        recognition: Recognition::AccrualRounded,
        ..Query::default()
    });
    let Cell::Amount { value, .. } = accrued.row(0).unwrap()[1] else {
        panic!("amount")
    };
    assert_eq!(value, -money("0.01"));
    let line = book.book().names.get("allocated").unwrap();
    assert_eq!(book.run().counted(line, 2026).unwrap(), money("0.01"));
    let cash = book.query(&Query {
        view: View::Flow,
        from: Some(day("2026-02-01")),
        until: Some(day("2026-02-28")),
        recognition: Recognition::Cash,
        ..Query::default()
    });
    assert!(
        cash.cells
            .iter()
            .all(|cell| !matches!(cell, Cell::Amount { value, .. } if *value != Money::ZERO))
    );
}
#[test]
fn calendar_edge_segments_include_the_last_supported_day() {
    let field = Temporal::compile(vec![Layer {
        from: Day::MIN,
        until: Day::MAX,
        value: 7,
        anchor: Anchor::default(),
        location: Location::default(),
    }])
    .unwrap();
    assert_eq!(field.at(Day::MAX).unwrap().value, 7);
    let segments: Vec<_> = field.segments(Day::MAX, Day::MAX).collect();
    assert_eq!((segments[0].0, segments[0].1), (Day::MAX, Day::MAX));
}

#[test]
fn named_weekdays_and_annual_dates_anchor_the_calendar_instead_of_the_start_day() {
    for (schedule, from, until, expected) in [
        (
            "weekly on monday",
            "2026-02-01",
            "2026-02-28",
            vec!["2026-02-02", "2026-02-09", "2026-02-16", "2026-02-23"],
        ),
        (
            "yearly on 03-14",
            "2025-10-01",
            "2027-04-01",
            vec!["2026-03-14", "2027-03-14"],
        ),
        (
            "yearly on 03-14, 09-01",
            "2025-10-01",
            "2027-04-01",
            vec!["2026-03-14", "2026-09-01", "2027-03-14"],
        ),
    ] {
        let source = format!(
            "account checking : bank\ncontract bill with provider\n  10 USD {schedule} from checking\n  from {from}\n  until {until}\n"
        );
        let snapshot = snapshot(&source, until);
        clean(&snapshot);
        let promise = &snapshot.book().promises[0];
        let actual: Vec<_> = snapshot
            .book()
            .scheduled_days(
                snapshot.book().promises.regular(promise).unwrap().1,
                day(from),
                day(until),
            )
            .map(|day| day.to_string())
            .collect();
        assert_eq!(actual, expected, "{schedule}");
    }
}

#[test]
fn an_authored_future_occurrence_excludes_its_due_date_from_the_forecast() {
    let snapshot = snapshot(
        "account checking : bank
contract bill with provider
  100 USD monthly on 1 from checking
  from 2026-02-01
  until 2026-02-28
opening 2026-01-01
  checking 1000 USD
2026-02-02 bill
",
        "2026-01-31",
    );
    clean(&snapshot);
    let result = forecast(
        &snapshot,
        &Spec {
            until: day("2026-02-28"),
            infer: false,
            paths: 4,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert_eq!(result.bands.last().unwrap().median, money("900"));
}
proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(128))]
    #[test]
    fn integer_allocation_agrees_with_an_exact_rational_oracle(cents in -100_000_000_i64..100_000_000, days in 1_i64..10000, point in 0_i64..10000) {
        use num_bigint::BigInt;
        use num_traits::{Signed, ToPrimitive, Zero};
        let elapsed = point % (days + 1);
        let magnitude = BigInt::from(cents).abs() * elapsed;
        let denominator = BigInt::from(days);
        let mut expected = &magnitude / &denominator;
        let residual = &magnitude % &denominator;
        let twice = residual * 2_u32;
        if twice > denominator || twice == denominator && (&expected % 2_u32) != BigInt::zero() { expected += 1; }
        let expected = expected.to_i64().unwrap() * cents.signum();
        let first = day("2026-01-01");
        let measure = Measure::covered(first, Quantity::new(Money::new(cents, 2), Sym(1)), Some((first, first.add_days(days - 1).unwrap())));
        let result = if elapsed == 0 { Money::ZERO } else {
            measure.recognize(first, first.add_days(elapsed - 1).unwrap(), Recognition::AccrualRounded, 2, |q, _| Some(q.value)).unwrap()
        };
        proptest::prop_assert_eq!(result, Money::new(expected, 2));
    }
}

#[test]
fn changed_roles_obey_the_same_declared_ranges_as_initial_roles() {
    let book = snapshot(
        "kind pension : bank\n  has beneficiary person\nentity alex : person\nentity acme : employer\naccount retirement : pension\n  beneficiary alex\n2026-01-01 retirement now beneficiary acme\n",
        "2026-01-31",
    );
    assert!(
        book.book()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::WrongKind)
    );
    let account = book.book().names.get("retirement").unwrap();
    assert_eq!(
        book.book()
            .property_at(account, "beneficiary", book.at())
            .unwrap()
            .text(book.book()),
        Some("alex")
    );
}
#[test]
fn invalid_calendar_or_unit_changes_do_not_install_partial_terms() {
    for change in ["50 USD weekly", "amount 50%"] {
        let book = snapshot(
            &format!(
                "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n2026-01-02 rent now {change}\n2026-02-01 rent\n"
            ),
            "2026-02-28",
        );
        assert!(book.run().has_errors());
        assert_eq!(balance(&book, "checking"), -money("100"));
    }
}
#[test]
fn ended_accounts_refuse_later_flows_without_mutating_balances() {
    let book = snapshot(
        "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking ends\n2026-01-03 checking -> shop 10 USD\n",
        "2026-01-31",
    );
    assert!(book.run().has_errors());
    assert_eq!(balance(&book, "checking"), money("100"));
    assert!(book.run().postings.is_empty());
}

#[test]
fn inherited_temporal_terms_and_local_precedence_share_schedule_boundaries() {
    let mut book = snapshot(
        "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n",
        "2026-03-31",
    ).book().clone();
    let name = book.promises[0].name;
    let parent = book.definitions[&name].kind;
    let key = book.names.get("active").unwrap();
    let layer = |from, until, value| Layer {
        from: day(from),
        until: day(until),
        value: Term::Value(expr::Value::Bool(value)),
        location: Location::default(),
        anchor: Anchor::default(),
    };
    book.terms.insert(
        (parent, key),
        Temporal::compile(vec![layer("2026-02-01", "2026-02-28", false)]).unwrap(),
    );
    let schedule = |book: &Book| {
        book.scheduled_days(
            book.promises.regular(&book.promises[0]).unwrap().1,
            day("2026-01-01"),
            day("2026-03-31"),
        )
        .collect::<Vec<_>>()
    };
    assert_eq!(schedule(&book), [day("2026-01-01"), day("2026-03-01")]);
    book.terms.insert(
        (name, key),
        Temporal::compile(vec![layer("2026-02-01", "2026-02-01", true)]).unwrap(),
    );
    assert_eq!(
        schedule(&book),
        [day("2026-01-01"), day("2026-02-01"), day("2026-03-01")]
    );
    assert!(!book.active_at(name, day("2026-02-02")));
    let active = book.compile_expression("true");
    book.definitions.get_mut(&name).unwrap().properties.insert(
        key,
        Property {
            value: active,
            location: Location::default(),
        },
    );
    assert!(book.active_at(name, day("2026-02-02")));
    // The child's static value hides the parent's February boundaries entirely.
    let segments: Vec<_> = book
        .property_segments(name, "active", day("2026-02-02"), Day::MAX)
        .collect();
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].1, Day::MAX);
}

#[test]
fn loan_reconstruction_and_authored_installments_have_identical_economics() {
    let terms = "account checking : bank\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n2026-01-15 loan now at 12% until 2026-04-01\n";
    let complete = snapshot(
        &format!("{terms}2026-01-01 loan\n2026-02-01 loan\n2026-03-01 loan\n"),
        "2026-03-31",
    );
    let backfilled = snapshot(&format!("{terms}2026-03-01 loan\n"), "2026-03-31");
    clean(&complete);
    clean(&backfilled);
    let debt = complete
        .book()
        .names
        .get_in(Namespace::Contract, "loan")
        .unwrap();
    let other_debt = backfilled
        .book()
        .names
        .get_in(Namespace::Contract, "loan")
        .unwrap();
    assert_eq!(
        complete
            .run()
            .balance(debt, complete.book().base, complete.at()),
        backfilled
            .run()
            .balance(other_debt, backfilled.book().base, backfilled.at())
    );
    assert_eq!(
        complete.run().loans[&debt].payments,
        backfilled.run().loans[&other_debt].payments
    );
    let march = |snapshot: &Snapshot| {
        snapshot
            .run()
            .postings
            .iter()
            .filter(|p| p.day == day("2026-03-01"))
            .map(|p| {
                (
                    snapshot.book().text(p.attribution.purpose).to_owned(),
                    p.quantity.value,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(march(&complete), march(&backfilled));
    assert!(backfilled.run().claims.is_empty());
}

#[test]
fn forecasting_a_loan_only_opening_does_not_invent_a_cash_advance() {
    let book = snapshot(
        "account checking : bank\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n",
        "2025-12-31",
    );
    clean(&book);
    let projected = forecast(
        &book,
        &Spec {
            until: day("2026-04-30"),
            paths: 1,
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert!(
        !projected
            .diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        projected.diagnostics
    );
    assert_eq!(projected.bands.last().unwrap().median, money("-300"));
}

#[test]
fn invalid_expression_changes_leave_the_previous_property_visible() {
    let book = snapshot(
        "account checking : bank\n  limit 100 USD\n2026-02-01 checking now limit (1 USD +)\n",
        "2026-02-28",
    );
    assert!(
        book.book()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Syntax)
    );
    let checking = book.book().names.get("checking").unwrap();
    assert_eq!(
        book.book()
            .property_at(checking, "limit", book.at())
            .and_then(|p| p.text(book.book())),
        Some("100 USD")
    );
}
