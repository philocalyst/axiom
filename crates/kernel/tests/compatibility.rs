//! Numerical ports of reference behaviors, retaining the original source forms.
use axiom_kernel::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("axiom.ax", source)], day("2026-03-31"))
}
fn balance(book: &Snapshot, account: &str) -> Money {
    book.run().balance(
        book.book().names().get(account).unwrap(),
        book.book().base(),
        book.at(),
    )
}
fn clean(book: &Snapshot) {
    assert!(!book.run().has_errors(), "{:?}", book.run().diagnostics)
}

#[test]
fn an_unknown_party_is_distinct_from_an_unknown_amount() {
    let book = snapshot(
        "account checking : bank\naccount visa : credit-card\nopening 2026-03-01\n  checking 500 USD\n  visa 412.66 USD\n2026-03-02 checking <- ? 163.14 USD #wages\n2026-03-07 visa -> ? 85.05 USD #groceries\n2026-03-08 visa -> mint-mobile 45 USD\n2026-03-14 visa -> ? 74.73 USD #dining\n2026-03-17 visa -> farmers-market 79.53 USD\n2026-03-19 visa -> ? 34.15 USD #fun\n2026-03-21 visa -> ? 73.54 USD #groceries\n2026-03-22 checking -> visa 412.66 USD\n2026-03-26 visa -> ? 28.35 USD #clothing\n2026-03-31 visa = 420.35 USD\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "visa"), -money("420.35"));
    assert_eq!(balance(&book, "checking"), money("250.48"));
    assert_eq!(book.run().postings.len(), 9);
    let inferred = snapshot(
        "account checking : bank\nopening 2026-03-01\n  checking 100 USD\n2026-03-02 checking -> shop ? USD\n2026-03-31 checking = 75 USD\n",
    );
    clean(&inferred);
    assert_eq!(inferred.run().postings[0].known_amount().value, money("25"));
}

fn flow_case(lines: &str) -> Snapshot {
    snapshot(&format!(
        "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 1000 USD\n  savings 500 USD\n{lines}"
    ))
}
fn amounts(book: &Snapshot) -> Vec<Money> {
    book.run()
        .postings
        .iter()
        .map(|p| p.known_amount().value)
        .collect()
}

#[test]
fn items_carve_add_and_deduct_with_one_financial_interpretation() {
    for (source, checking, values) in [
        (
            "2026-03-14 checking -> shop 120 USD #household\n  32.10 USD #groceries\n  12 USD #gifts\n",
            "880",
            vec!["75.90", "32.10", "12"],
        ),
        (
            "2026-03-14 checking -> shop 100 USD #household\n  + 10 USD #fees\n",
            "890",
            vec!["100", "10"],
        ),
        (
            "2026-03-14 checking -> shop 100 USD #household\n  60 USD #fun\n  - 5 USD\n",
            "905",
            vec!["35", "60"],
        ),
        (
            "2026-03-14 checking -> shop 200 USD #household\n  25% of amount #fun\n",
            "800",
            vec!["150", "50"],
        ),
        (
            "2026-03-14 checking <- buyer 1000 USD #household\n  - 6% #fees\n",
            "1940",
            vec!["1000", "60"],
        ),
    ] {
        let book = flow_case(source);
        clean(&book);
        assert_eq!(balance(&book, "checking"), money(checking), "{source}");
        assert_eq!(
            amounts(&book),
            values.into_iter().map(money).collect::<Vec<_>>(),
            "{source}"
        );
    }
}

#[test]
fn legacy_and_current_split_forms_have_identical_conserved_results() {
    for source in [
        "2026-03-14 checking 300 USD ->\n  shop 100 USD\n  savings ...\n",
        "2026-03-14 checking -> 300 USD\n  -> shop 100 USD\n  -> savings ...\n",
        "2026-03-14 checking ->\n  -> shop 100 USD\n  -> savings 200 USD\n",
        "2026-03-14 checking -> 300 USD\n  -> shop 10% of 1000 USD\n  -> savings ...\n",
    ] {
        let book = flow_case(source);
        clean(&book);
        assert_eq!(balance(&book, "checking"), money("700"), "{source}");
        assert_eq!(balance(&book, "savings"), money("700"), "{source}");
    }
    let incoming = flow_case("2026-03-14 checking <- 300 USD\n  <- shop 100 USD\n  <- acme ...\n");
    clean(&incoming);
    assert_eq!(balance(&incoming, "checking"), money("1300"));
}

#[test]
fn balance_targets_constrain_the_complete_transaction() {
    for source in [
        "2026-03-14 checking 1000 USD ->\n  savings = 800 USD\n  shop ...\n",
        "2026-03-14 checking -> 1000 USD\n  -> savings = 800 USD\n  -> shop ...\n",
        "2026-03-14 checking -> 1000 USD\n  -> savings 100 USD\n  -> savings = 800 USD\n  -> shop ...\n",
        "2026-03-14 checking -> 1000 USD\n  -> shop ...\n  -> savings = 800 USD\n",
    ] {
        let book = flow_case(source);
        clean(&book);
        assert_eq!(balance(&book, "checking"), Money::ZERO, "{source}");
        assert_eq!(balance(&book, "savings"), money("800"), "{source}");
    }
    let ambiguous = flow_case(
        "2026-03-14 checking -> 1000 USD\n  -> savings = 800 USD\n  -> savings = 800 USD\n  -> shop ...\n",
    );
    assert!(ambiguous.run().has_errors());
    assert_eq!(balance(&ambiguous, "checking"), money("1000"));
    assert_eq!(balance(&ambiguous, "savings"), money("500"));
}

#[test]
fn items_under_a_split_share_the_remainder_end() {
    let book = flow_case(
        "2026-03-14 checking -> 100 USD\n  -> shop 60 USD\n  -> acme ...\n  10 USD #fees\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("900"));
    assert_eq!(amounts(&book), [money("60"), money("30"), money("10")]);
    assert_eq!(book.book().text(book.run().postings[2].to.label()), "acme");
}

#[test]
fn a_contract_binds_literal_withholding_and_percentages_to_each_occurrence() {
    let book = snapshot(
        "account checking : bank\ncontract pay with acme\n  1000 USD monthly on 1 into checking #wages\n  from 2026-01-01\n  until 2026-02-28\n  -> tax 100 USD #tax\n  -> pension 10% of amount\n  -> checking ...\n2026-01-01 pay\n2026-02-01 pay 2000 USD\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("2500"));
    assert_eq!(balance(&book, "me"), Money::ZERO);
    let receipts: Vec<_> = book
        .run()
        .postings
        .iter()
        .filter(|p| book.book().text(p.to.label()) == "checking")
        .map(|p| p.known_amount().value)
        .collect();
    assert_eq!(receipts, [money("800"), money("1700")]);
    let taxes: Vec<_> = book
        .run()
        .postings
        .iter()
        .filter(|p| book.book().text(p.to.label()) == "tax")
        .map(|p| p.known_amount().value)
        .collect();
    assert_eq!(taxes, [money("100"), money("100")]);
}

#[test]
fn inference_projects_contracts_compounds_and_exchanges_through_shared_primitives() {
    let book = snapshot(
        "account checking : bank\naccount savings : bank\naccount broker : brokerage\ncommodity ABC : security\n  precision 0\nopening 2026-01-01\n  checking 1000 USD\ncontract pay with acme\n  1000 USD monthly on 1 into checking #wages\n  from 2026-01-01\n  until 2026-02-28\n  -> tax 100 USD\n  -> checking ...\n2026-01-01 pay\n2026-02-01 pay 2000 USD\n2026-02-15 checking -> broker 2 ABC @ 100 USD\n2026-03-01 checking -> 300 USD\n  -> savings 100 USD\n  -> shop 200 USD\n2026-03-02 checking -> shop ? USD\n2026-03-31 checking = 3000 USD\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("3000"));
    let inferred = book
        .run()
        .postings
        .iter()
        .find(|p| p.day == day("2026-03-02"))
        .unwrap();
    assert_eq!(inferred.known_amount().value, money("300"));
    let shares = book.book().names().get("ABC").unwrap();
    assert_eq!(
        book.run().balance(
            book.book().names().get("broker").unwrap(),
            shares,
            book.at()
        ),
        money("2")
    );
}

#[test]
fn invalid_compound_components_never_install_a_partial_transaction() {
    let book =
        flow_case("2026-03-14 checking -> 100 USD\n  -> savings 50 USD\n  -> shop nonsense\n");
    assert!(book.run().has_errors());
    assert_eq!(balance(&book, "checking"), money("1000"));
    assert_eq!(balance(&book, "savings"), money("500"));
    assert!(book.run().postings.is_empty());
}

#[test]
fn all_captures_source_holdings_before_any_part_is_posted() {
    let book = flow_case("2026-03-14 checking -> 1000 USD\n  -> savings all USD\n");
    clean(&book);
    assert_eq!(balance(&book, "checking"), Money::ZERO);
    assert_eq!(balance(&book, "savings"), money("1500"));
    let remainder =
        flow_case("2026-03-14 checking -> 1000 USD\n  -> savings all USD\n  -> shop ...\n");
    clean(&remainder);
    assert_eq!(balance(&remainder, "checking"), Money::ZERO);
    assert_eq!(balance(&remainder, "savings"), money("1500"));
}

#[test]
fn all_headers_and_ordinary_percentage_flows_use_the_compound_binder() {
    for source in [
        "2026-03-14 savings all ->\n  checking 60 USD\n  shop ...\n",
        "2026-03-14 savings all ->\n  -> checking 60 USD\n  -> shop ...\n",
    ] {
        let book = flow_case(source);
        clean(&book);
        assert_eq!(balance(&book, "savings"), Money::ZERO);
        assert_eq!(balance(&book, "checking"), money("1060"));
        assert_eq!(amounts(&book), [money("60"), money("440")]);
    }
    let book = flow_case("2026-03-14 savings ->\n  -> shop all\n");
    clean(&book);
    assert_eq!(balance(&book, "savings"), Money::ZERO);
    let book = flow_case("2026-03-14 checking -> shop 25% of 200 USD\n");
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("950"));
}

#[test]
fn shipped_modules_are_cached_read_only_sources_with_real_declarations() {
    let first =
        snapshot("use std\naccount checking : bank\n2026-01-01 checking <- employer 100 USD\n");
    clean(&first);
    assert_eq!(first.book().sources().len(), 1);
    assert_eq!(first.book().libraries().len(), 1);
    assert!(
        first
            .book()
            .names()
            .get_in(Namespace::Kind, "deposit")
            .is_some()
    );
    assert!(
        first
            .book()
            .formats()
            .contains_key(&first.book().names().get("ofx").unwrap())
    );
    assert_eq!(first.book().source(1).unwrap().path(), "@systems/std.ax");
    let second = snapshot("use std\naccount checking : bank\n");
    assert!(std::ptr::eq(
        first.book().libraries()[0],
        second.book().libraries()[0]
    ));
}

#[test]
fn local_modules_override_shipped_sources_and_parameters_are_scoped() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use alpha\nuse beta\nuse std\nentity me : person\n  lives alpha, beta\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking <- client 1 USD\n",
            ),
            Source::new(
                "systems/alpha.ax",
                "system alpha\nuse beta\nparam limit\n  2026 10 USD\nlaw alpha\n  each month\n  count limit[year] as alpha-line\n",
            ),
            Source::new(
                "systems/beta.ax",
                "system beta\nparam limit\n  2026 20 USD\nlaw beta\n  each month\n  count limit[year] as beta-line\n",
            ),
            Source::new(
                "systems/std.ax",
                "system std\nkind deposit : asset\nkind bank : deposit\n",
            ),
            Source::new(
                "systems/unused.ax",
                "system unused\nlaw never\n  invalid clause\n",
            ),
        ],
        day("2026-03-31"),
    );
    clean(&book);
    assert!(book.book().libraries().is_empty());
    for (line, expected) in [("alpha-line", "30"), ("beta-line", "60")] {
        let name = book.book().names().get(line).unwrap();
        assert_eq!(book.run().counted(name, 2026).unwrap(), money(expected));
    }
    let plain = book.book().names().get("limit").unwrap();
    assert_eq!(book.book().parameter_scope()[&(Sym(0), plain)], None);
}

#[test]
fn a_generic_flow_amount_cannot_compare_with_a_concrete_commodity() {
    let source = "kind bounded : bank\n  law check\n    on in\n    when self.balance > 50 USD\n    when amount > 10 USD\n    warn self.balance <= 100 USD \"account limit reached\"\naccount one : bounded\naccount two : bounded\n2026-01-01 one <- client 40 USD\n2026-01-02 two <- client 120 USD\n2026-01-03 one <- client 5 USD\n";
    let book = snapshot(source);
    assert!(
        book.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::WrongKind
                && d.severity == Severity::Error
                && d.message.contains("units differ"))
    );
    assert!(book.book().rules().is_empty());
    assert_eq!(balance(&book, "two"), money("120"));
    let converted = snapshot(
        &source
            .replace("amount >", "value(amount, USD) >")
            .replace("self.balance", "value(self.balance, USD)"),
    );
    clean(&converted);
    assert_eq!(balance(&converted, "two"), money("120"));
    assert!(converted.run().diagnostics.iter().any(|d| {
        d.code == Code::Law
            && d.severity == Severity::Warning
            && d.message == "account limit reached"
    }));
}

#[test]
fn every_shipped_module_parses_through_the_actual_expression_compiler() {
    let source = modules::LIBRARIES
        .iter()
        .map(|module| format!("use {}\n", module.name))
        .collect::<String>();
    let book = snapshot(&source);
    let syntax: Vec<_> = book
        .book()
        .diagnostics()
        .iter()
        .filter(|d| matches!(d.code, Code::Syntax | Code::UnknownProperty))
        .collect();
    assert!(syntax.is_empty(), "{syntax:?}");
    assert_eq!(book.book().libraries().len(), modules::LIBRARIES.len());
}

#[test]
fn compiled_schedules_preserve_year_keys_and_round_each_bracket() {
    let book = snapshot(
        "account checking : bank\nparam brackets\n  2025 single 0 USD 10% | 100 USD 20%\n  2026 single 0 USD 20% | 100 USD 40%\n  2026 joint 0 USD 10% | 200 USD 20%\nparam cents\n  2026 0 USD 50% | 0.01 USD 50% | 0.02 USD 50%\nlaw calculate\n  on in\n  count progressive(brackets[2025, single], 300 USD) as prior\n  count progressive(brackets[2026, single], 300 USD) as single-tax\n  count progressive(brackets[2026, joint], 300 USD) as joint-tax\n  count progressive(cents[2026], 0.03 USD) as cents-tax\n2026-01-01 checking <- client 1 USD\n",
    );
    clean(&book);
    for (name, expected) in [
        ("prior", "50"),
        ("single-tax", "100"),
        ("joint-tax", "40"),
        ("cents-tax", "0"),
    ] {
        let name = book.book().names().get(name).unwrap();
        assert_eq!(book.run().counted(name, 2026).unwrap(), money(expected));
    }
}

#[test]
fn indexed_parameter_versions_preserve_later_restatements_and_exact_keys() {
    let book = snapshot(
        "account checking : bank\nparam rates\n  2026 joint 0 USD 10%\n  2025 single 0 USD 5%\n  2026 single 0 USD 20%\n  2026 joint 0 USD 15%\nlaw calculate\n  on in\n  count progressive(rates[2027, joint], 100 USD) as joint-tax\n  count progressive(rates[2025, single], 100 USD) as prior-tax\n2026-01-01 checking <- client 1 USD\n",
    );
    clean(&book);
    for (name, expected) in [("joint-tax", "15"), ("prior-tax", "5")] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(name).unwrap(), 2026)
                .unwrap(),
            money(expected)
        );
    }
}

#[test]
fn paired_exchange_quotes_price_the_asset_and_validate_both_sides() {
    let source = "account cash : bank\naccount broker : brokerage\ncommodity ABC : security\nopening 2026-01-01\n  cash 100 USD\n2026-01-02 cash 100 USD -> broker 10 ABC @ 10 USD\n";
    let book = snapshot(&format!(
        "{source}2026-01-03 broker 2 ABC -> cash 40 USD @ 20 USD\n"
    ));
    clean(&book);
    let unit = book.book().names().get("ABC").unwrap();
    let value = |at| {
        book.run()
            .convert(
                Quantity::new(Money::from(8), unit),
                book.book().base(),
                day(at),
            )
            .unwrap()
    };
    assert_eq!(value("2026-01-02"), money("80"));
    assert_eq!(value("2026-01-03"), money("160"));
    assert_eq!(
        book.run()
            .postings
            .last()
            .unwrap()
            .gain(book.run())
            .unwrap(),
        money("20")
    );
    let invalid = snapshot(&format!(
        "{source}2026-01-03 broker 2 ABC -> cash 15 USD @ 10 USD\n"
    ));
    assert!(invalid.run().has_errors());
    assert_eq!(invalid.run().postings.len(), 1);
    assert_eq!(balance(&invalid, "cash"), Money::ZERO);
    assert_eq!(
        invalid.run().balance(
            invalid.book().names().get("broker").unwrap(),
            invalid.book().names().get("ABC").unwrap(),
            invalid.at()
        ),
        money("10")
    );
}

#[test]
fn unary_negation_can_touch_a_name_property_or_call_without_breaking_hyphens() {
    let book = snapshot(
        "account checking : bank\nlaw compute\n  on in\n  let short = 10 USD\n  let tax-paid = 3 USD\n  count -short + tax-paid as negative\n  count -max(short, 1 USD) as negated-call\n  count --amount as positive\n2026-01-01 checking <- client 5 USD\n",
    );
    clean(&book);
    for (name, expected) in [
        ("negative", "-7"),
        ("negated-call", "-10"),
        ("positive", "5"),
    ] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(name).unwrap(), 2026)
                .unwrap(),
            money(expected)
        );
    }
}

#[test]
fn one_contract_kind_posts_employer_tax_only_for_the_book_that_owns_that_role() {
    let kind = "kind employment : contract\n  has employee person\n  has employer employer\n  also employer -> irs 7.65% of amount #payroll-tax\nentity acme : employer\nentity alex : person\n";
    for (source, holding, expected, posts) in [
        (
            "account payroll : bank\n  owner acme\nopening 2026-01-01\n  payroll 10000 USD\ncontract pay : employment with alex\n  employee alex\n  employer acme\n  1000 USD monthly on 15 from payroll #wages\n  from 2026-01-01\n2026-01-15 pay\n",
            "payroll",
            "8923.50",
            2,
        ),
        (
            "account checking : bank\n  owner alex\ncontract pay : employment with acme\n  employee alex\n  employer acme\n  1000 USD monthly on 15 into checking #wages\n  from 2026-01-01\n2026-01-15 pay\n",
            "checking",
            "1000",
            1,
        ),
    ] {
        let book = snapshot(&format!("{kind}{source}"));
        clean(&book);
        assert_eq!(balance(&book, holding), money(expected));
        assert_eq!(book.run().postings.len(), posts);
    }
}

#[test]
fn employer_match_uses_only_supplied_legs_and_caps_against_each_occurrence() {
    let book = snapshot(
        "entity acme : employer\naccount checking : bank\naccount retirement : bank\ncontract pay with acme\n  1000 USD monthly on 15 into checking #wages\n  from 2026-01-01\n  -> retirement 200 USD #contribution\n  also acme -> retirement 50% of ([retirement] up to 6% of amount) #match\n2026-01-15 pay\n2026-02-15 pay 2000 USD\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("2600"));
    assert_eq!(balance(&book, "retirement"), money("490"));
    let matches: Vec<_> = book
        .run()
        .postings
        .iter()
        .filter(|post| book.book().text(post.attribution.purpose) == "match")
        .map(|post| post.known_amount().value)
        .collect();
    assert_eq!(matches, [money("30"), money("60")]);
}

#[test]
fn loan_consequences_apply_to_payments_and_not_origination() {
    let book = snapshot(
        "account checking : bank\naccount escrow : bank\nopening 2026-01-01\n  checking 1000 USD\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n  also -> escrow 5 USD #contribution\n2026-01-01 loan\n2026-02-01 loan\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("1195"));
    assert_eq!(balance(&book, "escrow"), money("5"));
}

#[test]
fn a_deriving_law_ignores_its_own_immediate_offspring() {
    let book = snapshot(
        "kind recursive : bank\n  law extra\n    on flow\n    derive donor -> self 1 USD\nentity donor\naccount checking : recursive\n2026-01-01 checking <- donor 10 USD\n",
    );
    clean(&book);
    assert_eq!(book.run().postings.len(), 2);
    assert_eq!(balance(&book, "checking"), money("11"));
}

#[test]
fn every_law_for_the_cause_finishes_before_derived_money_moves() {
    // Independently checked with fed4762's CLI: observed = 10, balance = 8.
    // Declare the deriving law first so this exercises the flush barrier.
    let book = snapshot(
        "use std
kind observed : bank
  law consequence
    on flow
    when from is acme
    derive self -> tax 2 USD
  law observe
    on flow
    when from is acme
    count self.balance as observed
entity acme
entity tax
account checking : observed
2026-01-01 checking <- acme 10 USD
",
    );
    clean(&book);
    assert_eq!(
        book.run()
            .counted(book.book().names().get("observed").unwrap(), 2026),
        Some(money("10"))
    );
    assert_eq!(balance(&book, "checking"), money("8"));
}

#[test]
fn source_order_preserves_earlier_counts_and_lets_read_them() {
    let book = snapshot(
        "account checking : bank
law ordered
  on in
  count 1 USD as first
  let seen = tally(first)
  count seen as observed
  when false
  count 100 USD as unreachable
2026-01-01 checking <- donor 10 USD
",
    );
    clean(&book);
    for line in ["first", "observed"] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(line).unwrap(), 2026),
            Some(Money::ONE)
        );
    }
    assert_eq!(
        book.run()
            .counted(book.book().names().get("unreachable").unwrap(), 2026),
        Some(Money::ZERO)
    );
}

#[test]
fn an_unconverted_reparation_guard_keeps_its_type_error() {
    for (amount, waiver, _penalty) in [("100", "", "10"), ("100", " !", "0"), ("40", "", "0")] {
        let book = snapshot(&format!(
            "account checking : bank\nlaw charge\n  on in\n  require amount <= 50 USD else owe 10% * amount to authority by date(year + 1, 4, 15) as extra \"above the limit\"\n2026-01-01 checking <- donor {amount} USD{waiver}\n"
        ));
        assert!(
            book.run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::Law && d.severity == Severity::Error)
        );
        assert_eq!(balance(&book, "checking"), money(amount));
        assert!(book.run().effects.is_empty());
        assert!(book.run().claims.is_empty());
    }
}

#[test]
fn deriving_and_judging_are_distinct_programs() {
    let book = snapshot(
        "account checking : bank\nlaw invalid\n  on flow\n  derive donor -> checking 1 USD\n  count 1 USD as extra\n2026-01-01 checking <- donor 10 USD\n",
    );
    assert!(
        book.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::WrongKind)
    );
    assert_eq!(balance(&book, "checking"), money("10"));
}

#[test]
fn compound_parts_resolve_the_same_unique_account_aliases_as_the_header() {
    let book = snapshot(
        "account assets/checking : bank\naccount assets/savings : bank\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> 100 USD\n  -> savings 40 USD\n  -> shop ...\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "assets/checking"), money("900"));
    assert_eq!(balance(&book, "assets/savings"), money("40"));
}

#[test]
fn unchanged_reference_employer_book_matches_its_reference_balance() {
    let sources = [
        ("axiom.ax", include_str!("fixtures/employer/axiom.ax")),
        ("accounts.ax", include_str!("fixtures/employer/accounts.ax")),
        (
            "contracts.ax",
            include_str!("fixtures/employer/contracts.ax"),
        ),
        ("journal.ax", include_str!("fixtures/employer/journal.ax")),
        ("kinds.ax", include_str!("fixtures/employer/kinds.ax")),
    ]
    .map(|(path, text)| Source::new(path, text))
    .into();
    let book = Snapshot::new(sources, day("2026-03-31"));
    clean(&book);
    assert_eq!(balance(&book, "payroll"), money("149942.72"));
    let payroll_tax: Money = book
        .run()
        .postings
        .iter()
        .filter(|post| {
            book.book().text(post.attribution.purpose) == "payroll-tax"
                && book.book().text(post.to.label()) == "irs"
        })
        .map(|post| post.known_amount().value)
        .sum();
    assert_eq!(payroll_tax, money("3557.28"));
}

#[test]
fn overlapping_residences_are_additive_inclusive_and_do_not_duplicate_system_ancestors() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use nation/west\nuse nation/east\nentity me : person\n  lives nation/west until 2026-06-30\n  lives nation/east from 2026-06-30\naccount checking : bank\n2026-06-29 checking <- client 1 USD\n2026-06-30 checking <- client 2 USD\n2026-07-01 checking <- client 4 USD\n",
            ),
            Source::new(
                "nation.ax",
                "system nation\nlaw national\n  on in\n  count amount as national\n",
            ),
            Source::new(
                "west.ax",
                "system nation/west\nuse nation\nlaw west\n  on in\n  count amount as west\n",
            ),
            Source::new(
                "east.ax",
                "system nation/east\nuse nation\nlaw east\n  on in\n  count amount as east\n",
            ),
        ],
        day("2026-07-01"),
    );
    clean(&book);
    for (name, expected) in [("national", "7"), ("west", "3"), ("east", "6")] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(name).unwrap(), 2026)
                .unwrap(),
            money(expected)
        );
    }
}

#[test]
fn imports_alone_do_not_create_residence_and_internal_household_transfers_do_not_enter_it() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use nation\nentity family : household\n  lives nation\nentity me : person\n  member family\nentity jordan : person\n  member family\naccount one : bank\naccount two : bank\n  owner jordan\n2026-01-01 one <- client 100 USD\n2026-01-02 one -> two 40 USD\n",
            ),
            Source::new(
                "nation.ax",
                "system nation\nuse std\nlaw household\n  on in\n  require self is household\n  count amount as income\n",
            ),
        ],
        day("2026-03-31"),
    );
    clean(&book);
    assert_eq!(
        book.run()
            .counted(book.book().names().get("income").unwrap(), 2026)
            .unwrap(),
        money("100")
    );
    let inactive = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use nation\naccount checking : bank\n2026-01-01 checking <- client 100 USD\n",
            ),
            Source::new(
                "nation.ax",
                "system nation\nlaw inapplicable\n  on in\n  require false\n",
            ),
        ],
        day("2026-03-31"),
    );
    clean(&inactive);
}

#[test]
fn dynamic_directional_amounts_require_an_explicit_conversion() {
    let book = snapshot(
        "account cash : bank\n  law leaving\n    on out\n    require amount == 100 USD\n    count amount as paid\naccount broker : brokerage\n  law arriving\n    on in\n    require amount == 10 ABC\n    count value(amount, USD) as shares\ncommodity ABC : security\nopening 2026-01-01\n  cash 100 USD\n2026-01-02 cash -> broker 10 ABC @ 10 USD\n",
    );
    assert_eq!(
        book.run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Law && d.severity == Severity::Error)
            .count(),
        2
    );
    assert_eq!(balance(&book, "cash"), Money::ZERO);
    for name in ["paid", "shares"] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(name).unwrap(), 2026),
            Some(money("100"))
        );
    }
}

#[test]
fn a_closing_in_the_next_year_reads_recognition_and_same_day_payments_before_it_owes() {
    let sources = || {
        vec![
            Source::new(
                "axiom.ax",
                "use nation\nentity me : person\n  lives nation\naccount checking : bank\n2025-06-01 checking <- client 3000 USD\n2026-01-15 checking <- client 500 USD for 2025\n2026-04-15 checking <- client 50 USD for 2025\n",
            ),
            Source::new(
                "nation.ax",
                "system nation\nlaw income\n  on in\n  count amount as wages\nlaw tax\n  each year closing 04-15\n  count tally(wages) as assessed\n  owe tally(wages) * 10% to irs by date(year + 1, 4, 15) as federal-tax\n",
            ),
        ]
    };
    let before = Snapshot::new(sources(), day("2026-04-14"));
    clean(&before);
    assert!(before.run().claims.is_empty());
    let book = Snapshot::new(sources(), day("2026-04-15"));
    clean(&book);
    let owner = book.book().names().get("me").unwrap();
    for name in ["wages", "assessed"] {
        assert_eq!(
            book.run()
                .tally(owner, book.book().names().get(name).unwrap(), 2025),
            Some(money("3550"))
        );
    }
    assert!(book.run().claims.is_empty());
    let obligation = book
        .run()
        .effects
        .iter()
        .find(|effect| effect.kind == ledger::EffectKind::Owe)
        .unwrap();
    assert_eq!(obligation.quantity.value, money("355"));
    assert_eq!(obligation.due, Some(day("2026-04-15")));
    assert_eq!(obligation.occurred, day("2026-04-15"));
    assert!(
        book.run()
            .effects
            .iter()
            .any(|effect| effect.kind == ledger::EffectKind::Count
                && effect.year == 2025
                && effect.day == day("2025-01-01")
                && effect.occurred == day("2026-01-15"))
    );
}

#[test]
fn personal_limits_read_personal_tallies_and_households_read_each_member_once() {
    let book = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "use std\nkind retirement : bank\n  law contribute\n    on in\n    count amount as contributed\n  law limit\n    each year\n    require tally(contributed) <= 700 USD\nentity family : household\n  law report\n    each year\n    count tally(contributed) as reported\nentity alex : person\n  member family\nentity jordan : person\n  member family\naccount a : retirement\n  owner alex\naccount b : retirement\n  owner jordan\n2026-01-01 a <- client 500 USD\n2026-01-02 b <- client 500 USD\n",
        )],
        day("2026-12-31"),
    );
    clean(&book);
    let contributed = book.book().names().get("contributed").unwrap();
    for (name, expected) in [("alex", "500"), ("jordan", "500"), ("family", "1000")] {
        assert_eq!(
            book.run()
                .tally(book.book().names().get(name).unwrap(), contributed, 2026),
            Some(money(expected))
        );
    }
    assert_eq!(book.run().counted(contributed, 2026), Some(money("1000")));
    assert_eq!(
        book.run()
            .counted(book.book().names().get("reported").unwrap(), 2026),
        Some(money("1000"))
    );
    let tax = book.query(&query::Query {
        view: query::View::Tax,
        owner: Some("family".into()),
        ..query::Query::default()
    });
    assert!(tax.diagnostics.is_empty());
    assert_eq!(tax.rows.len(), 2);
}

#[test]
fn arbitrary_deadline_days_and_leap_closings_do_not_need_month_end_ticks() {
    let source = "account checking : bank\n  maturity 2026-02-12\n  law maturity\n    by self.maturity\n    warn self.balance == empty \"maturity reached\"\nopening 2026-01-01\n  checking 10 USD\n";
    let before = Snapshot::new(vec![Source::new("axiom.ax", source)], day("2026-02-11"));
    clean(&before);
    assert!(before.run().diagnostics.is_empty());
    let after = Snapshot::new(vec![Source::new("axiom.ax", source)], day("2026-02-12"));
    clean(&after);
    assert_eq!(
        after
            .run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.message == "maturity reached")
            .count(),
        1
    );
    let leap = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank\nlaw close\n  each year closing 02-29\n  count 1 USD as closed\n2024-01-01 checking <- client 1 USD\n",
        )],
        day("2025-02-28"),
    );
    clean(&leap);
    assert_eq!(
        leap.run()
            .counted(leap.book().names().get("closed").unwrap(), 2024),
        Some(Money::ONE)
    );
}

#[test]
fn opening_balances_do_not_start_period_laws() {
    let book = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank\nlaw close\n  each year\n  count 1 USD as closed\nopening 2025-01-01\n  checking 10 USD\n",
        )],
        day("2026-12-31"),
    );
    clean(&book);
    let line = book.book().names().get("closed").unwrap();
    assert_eq!(book.run().counted(line, 2025), Some(Money::ZERO));
    assert_eq!(book.run().counted(line, 2026), Some(Money::ZERO));
}

#[test]
fn same_day_statements_follow_money_even_when_the_source_lists_them_first() {
    let book = snapshot(
        "account checking : bank\n2026-01-01 checking = 15 USD\n2026-01-01 checking <- client 10 USD\n2026-01-01 checking <- client 5 USD\n",
    );
    clean(&book);
    assert_eq!(balance(&book, "checking"), money("15"));
}

#[test]
fn legal_dependencies_determine_count_order_across_source_files() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "account checking : bank\n2026-01-01 checking <- client 10 USD\n",
            ),
            Source::new(
                "a-read.ax",
                "law last\n  on in\n  count tally(b) + 1 USD as c\n",
            ),
            Source::new(
                "b-middle.ax",
                "law middle\n  on in\n  count tally(a) * 2 as b\n",
            ),
            Source::new("z-write.ax", "law first\n  on in\n  count amount as a\n"),
        ],
        day("2026-03-31"),
    );
    clean(&book);
    for (name, expected) in [("a", "10"), ("b", "20"), ("c", "21")] {
        assert_eq!(
            book.run()
                .counted(book.book().names().get(name).unwrap(), 2026),
            Some(money(expected))
        );
    }
    let empty = snapshot(
        "account checking : bank\nlaw empty\n  on in\n  require tally(never-counted) == empty\n2026-01-01 checking <- client 1 USD\n",
    );
    clean(&empty);
}

#[test]
fn dependency_diagnostics_identify_a_cycle_without_accusing_a_downstream_reader() {
    let book = snapshot(
        "account checking : bank\nlaw one\n  on in\n  count tally(b) + 1 USD as a\nlaw two\n  on in\n  count tally(a) + 1 USD as b\nlaw downstream\n  on in\n  count tally(a) as downstream\n2026-01-01 checking <- client 1 USD\n",
    );
    let cycles: Vec<_> = book
        .book()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.code == Code::Cycle)
        .collect();
    assert_eq!(cycles.len(), 1);
    assert!(cycles[0].message.contains("one"));
    assert!(cycles[0].message.contains("two"));
    assert!(!cycles[0].message.contains("downstream"));
}

#[test]
fn a_finite_residence_starts_a_period_without_an_economic_posting() {
    let book = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use nation\nentity me : person\n  lives nation from 2026-01-01 until 2026-01-10\n",
            ),
            Source::new(
                "nation.ax",
                "system nation\nlaw annual\n  each year\n  count 1 USD as checked\n",
            ),
        ],
        day("2026-12-31"),
    );
    clean(&book);
    assert_eq!(
        book.run()
            .counted(book.book().names().get("checked").unwrap(), 2026),
        Some(Money::ONE)
    );
}

#[test]
fn a_household_membership_cycle_is_diagnosed_before_legal_binding() {
    let book = snapshot(
        "use std\nentity one : household\n  member two\nentity two : household\n  member one\naccount checking : bank\n  owner one\n",
    );
    assert!(
        book.book()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Cycle
                && diagnostic.message.contains("membership"))
    );
}

#[test]
fn owner_calendar_age_and_zero_are_typed_rule_values() {
    let book = snapshot(
        "entity me : person\n  born 1966-07-02\n  filing joint\naccount checking : bank\nparam rates\n  2026 single 0 USD 20%\n  2026 joint 0 USD 10%\nlaw calculate\n  on in\n  when owner.age >= 59y6m\n  when owner.age < 60y\n  when day >= date(year, 1, 2)\n  count progressive(rates[year, owner.filing], max(amount, empty)) as tax\n  count value(tally(missing), USD) as missing\n2026-01-01 checking <- client 100 USD\n2026-01-02 checking <- client 100 USD\n",
    );
    clean(&book);
    let tax = book.book().names().get("tax").unwrap();
    assert_eq!(book.run().counted(tax, 2026).unwrap(), money("10"));
}
