use axiom_kernel::{expr, *};

fn source(step: &str, active: bool) -> String {
    format!(
        "use std\nbase USD\nentity vendor\npurpose meals : spending\naccount checking : bank\n  law inspect\n    on out\n    {step}\nopening 2026-01-01\n  checking 10 USD\n{}",
        if active {
            "2026-01-02 checking -> vendor 1 USD #meals\n"
        } else {
            ""
        },
    )
}
fn errors(book: &Book) -> Vec<&Diagnostic> {
    book.diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}
#[test]
fn builtin_contracts_check_known_operand_shapes_before_any_law_fires() {
    for step in [
        "let wrong = abs(true)",
        "let wrong = floor(2026-01-01)",
        "let wrong = ceil(2m)",
        "let wrong = date(1 USD, 1, 1)",
        "let wrong = date(2026, true, 1)",
        "let wrong = date(total(in), 1, 1)",
        "let wrong = date(tally(observed), 1, 1)",
        "let wrong = date(value(1 USD, USD), 1, 1)",
        "let wrong = date(straight-line(1 USD, 12m, 2026-01-01, month), 1, 1)",
        "let wrong = date(2026, 1, empty)",
        "let wrong = value(true, USD)",
        "let wrong = stock(true, USD)",
        "let wrong = stock(checking, true)",
        "let wrong = value(1 USD, if true then 2 else 3)",
        "let wrong = total(in, if true then 1 else 2)",
        "let wrong = total(in, month, if true then 1 USD else 2 USD)",
        "let wrong = total(in, month, empty, if true then 1 USD else 2 USD)",
        "let wrong = tally(observed, 1 USD)",
        "let wrong = progressive(true, 1 USD)",
        "let wrong = progressive(1 USD, 1 USD)",
        "let wrong = progressive(unknown, true)",
        "let wrong = straight-line(true, 12m, 2026-01-01, month)",
        "let wrong = straight-line(1 USD, 12, 2026-01-01, month)",
        "let wrong = straight-line(1 USD, 12m, true, month)",
        "let wrong = straight-line(1 USD, 12m, 2026-01-01, true)",
        "let wrong = straight-line(1 USD, 12m, 2026-01-01, month, true)",
        "let wrong = peak(true, month)",
        "let wrong = low(USD, year)",
        "let wrong = if true then 1 USD else abs(false)",
        "require true or abs(false) > 0",
        "let flag = true\n    let wrong = abs(flag)",
        "let wrong = total(in, month, \"bank\")",
        "let wrong = total(in, month, empty, \"cash\")",
    ] {
        for active in [false, true] {
            let book = compile(vec![Source::new("book.ax", source(step, active))]);
            assert!(
                errors(&book).iter().any(|d| d.code == Code::WrongKind),
                "{step}: {:?}",
                book.diagnostics()
            );
            assert!(
                book.rules()
                    .iter()
                    .all(|rule| book.text(rule.name) != "inspect"),
                "invalid law survived: {step}"
            );
        }
    }
}
#[test]
fn nominal_operands_use_bound_symbols_and_keep_literal_precedence() {
    for step in [
        "let policy = vendor\n    let wrong = total(in, month, empty, policy)",
        "let selected = vendor\n    let wrong = total(in, month, selected)",
        "let selected = vendor\n    let wrong = total(in, selected)",
        "let period = vendor\n    let wrong = straight-line(1 USD, 12m, 2026-01-01, period)",
        "let policy = vendor\n    let wrong = straight-line(1 USD, 12m, 2026-01-01, month, policy)",
    ] {
        let book = compile(vec![Source::new("book.ax", source(step, false))]);
        assert!(
            errors(&book).iter().any(|d| d.code == Code::WrongKind),
            "{step}: {:?}",
            book.diagnostics()
        );
    }
    for step in [
        "let bank = 1 USD\n    let month = 1 USD\n    let cash = 1 USD\n    let observed = total(in, month, bank, cash)",
        "let selected = #meals\n    let observed = total(selected, month, cash)",
        "let selected = if true then vendor else checking\n    let observed = selected",
        "let selected = if true then empty else vendor\n    let observed = selected",
        "let unit = USD\n    let observed = value(0, unit)",
        "let period = 1 USD\n    let observed = straight-line(1 USD, 12m, 2026-01-01, month, mid-month)",
    ] {
        let book = compile(vec![Source::new("book.ax", source(step, false))]);
        assert!(errors(&book).is_empty(), "{step}: {:?}", book.diagnostics());
    }
}
#[test]
fn fact_checks_do_not_execute_calendar_amount_or_arithmetic_value_policies() {
    for step in [
        "let observed = date(2026, 13, 1)",
        "let observed = date(1 / 0, 1, 1)",
        "let observed = abs(1 USD / 0)",
        "let observed = value(1 / 0, USD)",
        "let observed = value(2, USD)",
        "let observed = total(in) + 1 EUR",
        "let observed = if true then total(in) else 1 USD",
        "let observed = straight-line(1 USD, 0m, 2026-01-01, month)",
    ] {
        let book = compile(vec![Source::new("book.ax", source(step, false))]);
        assert!(errors(&book).is_empty(), "{step}: {:?}", book.diagnostics());
    }
    for step in [
        "count (if true then 1 USD else abs(1 USD / 0)) as observed",
        "require true or date(2026, 13, 1) == 2026-01-01",
        "require floor(-1 / 3) == -1",
        "require ceil(-1 / 3) == 0",
        "require abs(-1 USD) == 1 USD",
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source(step, true))],
            "2026-01-31".parse().unwrap(),
        );
        assert!(
            !snapshot.run().has_errors(),
            "{step}: {:?}",
            snapshot.run().diagnostics
        );
    }
}
#[test]
fn runtime_numeric_guards_retain_unavailable_amount_priority() {
    let value = expr::Value::UnknownAmount(Sym(7));
    for result in [
        value.abs(),
        value.floor(),
        value.ceil(),
        value.integer().map(expr::Value::scalar),
    ] {
        assert_eq!(result, Err(expr::Error::UnknownAmount(Sym(7))));
    }
    for result in [
        expr::Value::Bool(true).abs(),
        expr::Value::Bool(false).floor(),
        expr::Value::Bool(true).ceil(),
    ] {
        assert_eq!(
            result,
            Err(expr::Error::Type("expected a number or amount"))
        );
    }
}
#[test]
fn editor_signature_expectations_come_from_the_checked_builtin_contract() {
    for (expression, expected) in [
        ("abs(", expr::Expectation::Numeric),
        ("date(2026, ", expr::Expectation::Scalar),
        ("value(", expr::Expectation::AmountOrZero),
        ("straight-line(1 USD, ", expr::Expectation::Span),
        ("straight-line(1 USD, 12m, ", expr::Expectation::Date),
        (
            "straight-line(1 USD, 12m, 2026-01-01, ",
            expr::Expectation::Period,
        ),
    ] {
        let text = format!("law inspect\n  on in\n  let value = {expression}");
        let book = compile(vec![Source::new("book.ax", text.as_str())]);
        assert_eq!(
            editor::argument_expectation(&book.source(0).unwrap().document(), text.len()),
            Some(expected)
        );
    }
}

#[test]
fn draft_preview_and_editor_buffer_share_source_type_diagnostics() {
    let at: Day = "2026-01-31".parse().unwrap();
    let initial = source("let observed = 1 USD", false);
    let invalid = source("let observed = abs(true)", false);
    let base = Snapshot::new(vec![Source::new("book.ax", initial.as_str())], at);
    let draft = base.preview("book.ax", &invalid);
    let mut session = Session::new(vec![Source::new("book.ax", initial.as_str())], at);
    session.replace_buffer("book.ax", invalid.as_str());
    let buffer = session.snapshot();
    let native = compile(vec![Source::new("book.ax", invalid.as_str())]);
    let diagnostics = |book: &Book| {
        errors(book)
            .into_iter()
            .map(|d| (d.code, d.location, d.message.clone()))
            .collect::<Vec<_>>()
    };
    assert!(!diagnostics(&native).is_empty());
    assert_eq!(diagnostics(&native), diagnostics(draft.book()));
    assert_eq!(diagnostics(&native), diagnostics(buffer.book()));
    assert!(errors(base.book()).is_empty());
    session.replace_buffer("book.ax", initial.as_str());
    assert!(errors(session.snapshot().book()).is_empty());
}

fn member_source(range: &str, value: &str, expression: &str) -> String {
    format!(
        "use std\nbase USD\nkind typed : bank\n  has flag {range}\n{value}  law inspect\n    on in\n    let observed = {expression}\naccount checking : typed\n"
    )
}
#[test]
fn required_singleton_member_shapes_feed_the_same_builtin_contracts() {
    for (range, value, expression) in [
        ("bool", "true", "abs(self.flag)"),
        ("date", "2026-01-01", "floor(self.flag)"),
        ("span", "12m", "date(2026, self.flag, 1)"),
        ("text", "\"USD\"", "value(1 USD, self.flag)"),
        ("unit", "USD", "abs(self.flag)"),
        ("kind", "bank", "abs(self.flag)"),
        ("purpose", "#income", "abs(self.flag)"),
        ("one of cash", "cash", "total(in, month, self.flag)"),
    ] {
        for receiver in ["self", "checking"] {
            let text = member_source(
                range,
                &format!("  flag {value}\n"),
                &expression.replace("self.", &format!("{receiver}.")),
            );
            let book = compile(vec![Source::new("book.ax", text)]);
            assert!(
                errors(&book)
                    .iter()
                    .any(|d| d.code == Code::WrongKind && d.message.starts_with("expected")),
                "{range} {expression}: {:?}",
                book.diagnostics()
            );
        }
    }
    for (range, value, expression) in [
        ("bool", "true", "if self.flag then 1 USD else 2 USD"),
        (
            "date",
            "2026-01-01",
            "straight-line(1 USD, 12m, self.flag, month)",
        ),
        (
            "span",
            "12m",
            "straight-line(1 USD, self.flag, 2026-01-01, month)",
        ),
        ("unit", "USD", "value(1 USD, self.flag)"),
        ("kind", "bank", "total(in, month, self.flag)"),
        (
            "one of cash | accrual",
            "cash",
            "total(in, month, empty, self.flag)",
        ),
    ] {
        let book = compile(vec![Source::new(
            "book.ax",
            member_source(range, &format!("  flag {value}\n"), expression),
        )]);
        assert!(
            errors(&book).is_empty(),
            "{range} {expression}: {:?}",
            book.diagnostics()
        );
    }
}
#[test]
fn dated_required_members_keep_shape_while_optional_many_and_intrinsics_defer() {
    let text = format!(
        "{}2026-01-15 checking now flag false until 2026-02-01\n",
        member_source("bool", "  flag true\n", "abs(checking.flag)")
    );
    for at in ["2026-01-01", "2026-01-31", "2026-03-01"] {
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", text.as_str())],
            at.parse().unwrap(),
        );
        assert!(
            errors(snapshot.book())
                .iter()
                .any(|d| d.code == Code::WrongKind && d.message == "expected a number or amount")
        );
    }
    for (range, value, expression) in [
        ("bool optional", "", "abs(self.flag)"),
        ("bool many", "  flag true, false\n", "abs(self.flag)"),
        ("bool some", "  flag true, false\n", "abs(self.flag)"),
    ] {
        let book = compile(vec![Source::new(
            "book.ax",
            member_source(range, value, expression),
        )]);
        assert!(
            errors(&book).is_empty(),
            "{range}: {:?}",
            book.diagnostics()
        );
    }
    for field in ["balance", "basis", "cost", "owner", "kind", "age", "parts"] {
        let text = member_source("bool", "  flag true\n", &format!("abs(self.{field})"))
            .replace("has flag", &format!("has {field}"))
            .replace("  flag true", &format!("  {field} true"));
        let book = compile(vec![Source::new("book.ax", text)]);
        // The existing shared field selector controls intrinsic precedence and
        // fallback on a Kind; a declared spelling must not prove its instances.
        assert!(
            !errors(&book)
                .iter()
                .any(|d| d.message == "expected a number or amount"),
            "{field}: {:?}",
            book.diagnostics()
        );
    }
}

#[test]
fn literal_numeric_parameter_rows_and_schedule_rows_keep_their_actual_shape() {
    for (declaration, expression) in [
        (
            "param selected USD\n  2026 0 USD 10% | 1000 USD 20%\n",
            "abs(selected[year])",
        ),
        (
            "param selected USD\n  2026 1 USD\n",
            "progressive(selected[year], 1 USD)",
        ),
    ] {
        let text = format!(
            "{declaration}{}",
            source(&format!("let observed = {expression}"), false)
        );
        let book = compile(vec![Source::new("book.ax", text)]);
        assert!(
            errors(&book).iter().any(|d| d.code == Code::WrongKind),
            "{declaration} {expression}: {:?}",
            book.diagnostics()
        );
    }
    let declaration = "param selected\n  2026 true\n  2027 1 USD\n";
    let book = compile(vec![Source::new(
        "book.ax",
        format!(
            "{declaration}{}",
            source("let observed = abs(selected[year])", false)
        ),
    )]);
    assert!(errors(&book).is_empty(), "{:?}", book.diagnostics());
}
