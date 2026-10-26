use axiom_kernel::*;

fn snapshot(step: &str, active: bool) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!(
                "base USD\nentity vendor\naccount checking\n  law inspect\n    on out\n    {step}\nopening 2026-01-01\n  checking 10 USD\n{}",
                if active {
                    "2026-01-02 checking -> vendor 1 USD\n"
                } else {
                    ""
                },
            ),
        )],
        "2026-01-31".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
#[test]
fn inactive_and_dead_operands_receive_the_same_semantic_checks() {
    for step in [
        "count 1 USD + 1 EUR as observed",
        "count (if 1 == 1 then 1 USD else 1 EUR) as observed",
        "require 1 == 1 or (1 USD + 1 EUR > 0 USD)",
        "when 1 USD",
        "require 1 USD",
        "unless 1 USD",
        "count abs(1 USD, 2 USD) as observed",
        "let wrong = 1 USD + (1 == 1)",
    ] {
        for active in [false, true] {
            let s = snapshot(step, active);
            assert!(
                s.book()
                    .diagnostics()
                    .iter()
                    .any(|d| d.severity == Severity::Error),
                "{step}"
            );
            assert!(s.book().rules().is_empty(), "invalid law survived: {step}");
            assert!(s.run().effects.is_empty());
        }
    }
}
#[test]
fn independent_static_errors_follow_source_construction_order() {
    let s = snapshot("let broken = (true + 1) + (not 1)", false);
    let errors: Vec<_> = s
        .book()
        .diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].code, Code::WrongKind);
    assert_eq!(errors[1].code, Code::WrongKind);
    assert_eq!(errors[0].location, errors[1].location);
    assert_eq!(
        errors[0].message,
        "operator does not accept these operand types"
    );
    assert_eq!(errors[1].message, "expected a condition");
    assert!(s.book().rules().is_empty());
}
#[test]
fn checking_shapes_preserves_lazy_runtime_and_contextual_output_policies() {
    for step in [
        "count (if 1 == 1 then 1 USD else 1 USD / 0) as observed",
        "require 1 == 1 or (1 / 0 > 1)",
        "count (if amount.unit is USD then amount else 2 USD) as observed",
        "count amount as observed",
        "count 10 as observed",
        "require checking != 1 USD",
        "require min(1) == 1",
        "require max(1, 2, 3, 4, 5) == 5",
        "require min(empty, 1 USD) == empty",
        "require max(empty, 1 USD) == 1 USD",
        "require min(0, 1 USD) == 0 USD",
        "count (if 1 == 1 then min(1 USD, 0) else 1 EUR) as observed",
        "count (if 1 == 1 then min(1 USD, 0, 2 EUR) else 1 EUR) as observed",
        "require max(empty, 1 USD) == 1 USD",
        "require max(2026-01-01, 2026-01-02) == 2026-01-02",
        "require min(2m, 3m) == 2m",
    ] {
        clean(&snapshot(step, true));
    }
    assert!(
        snapshot("let wrong = min(\"text\")", true)
            .run()
            .has_errors()
    );
}
#[test]
fn runtime_arity_uses_the_same_contract_without_a_compiled_book_use() {
    use axiom_kernel::expr::{Environment, Error, NameRole, Program, Value};
    struct Env(std::sync::atomic::AtomicUsize);
    impl Environment for Env {
        fn lookup(&self, text: &str, _: NameRole) -> Result<Option<Value>, Error> {
            Ok((text == "USD").then_some(Value::unit_value(Sym(1), 2)))
        }
        fn call(&self, _: axiom_kernel::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(args[0])
        }
        fn symbol(&self, _: &str) -> Option<Sym> {
            None
        }
        fn is_a(&self, _: Sym, _: Sym) -> bool {
            false
        }
    }
    let env = Env(std::sync::atomic::AtomicUsize::new(0));
    for text in [
        "abs(1 USD, 2 USD)",
        "value(1 USD, USD, USD)",
        "date(2026, 1)",
        "min()",
    ] {
        assert!(
            matches!(
                Program::compile(text).unwrap().evaluate(&env),
                Err(Error::Syntax(_))
            ),
            "{text}"
        );
    }
    assert_eq!(env.0.load(std::sync::atomic::Ordering::Relaxed), 0);
    Program::compile("abs(1 USD)")
        .unwrap()
        .evaluate(&env)
        .unwrap();
    assert_eq!(env.0.load(std::sync::atomic::Ordering::Relaxed), 1);
}
#[test]
fn repeated_text_keeps_actual_local_scopes_and_parameter_overloads() {
    let source = "base USD\nparam abs USD\n  2026 4 USD\naccount checking\n  law inspect\n    on out\n    let selected = 1 == 1\n    require selected\n    let selected = 1 USD\n    count selected as chosen\n    count abs[year] as indexed\nentity vendor\n2026-01-02 checking -> vendor 1 USD\n";
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("chosen").unwrap(), 2026),
        Some(Money::ONE)
    );
    assert_eq!(
        s.run()
            .counted(s.book().names().get("indexed").unwrap(), 2026),
        Some(Money::from(4))
    );
}
#[test]
fn implicit_total_and_ordered_age_span_keep_their_actual_context() {
    let source = "base USD\nentity vendor\npurpose meals : spending\n  law inspect\n    each month\n    require total() == 1 USD\naccount checking\n2026-01-02 checking -> vendor 1 USD #meals\n";
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    clean(&s);
    let source = "use std\nentity alice : person\n  born 2000-01-01\naccount checking\n  law inspect\n    on out\n    require min(alice.age, 18y) == 18y\nentity vendor\n2026-01-02 checking -> vendor 1 USD\n";
    clean(&Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    ));
}
#[test]
fn a_long_flat_dormant_branch_is_checked_without_evaluator_stack_depth() {
    let branch = std::iter::repeat_n("1 USD", 20_000)
        .collect::<Vec<_>>()
        .join(" + ");
    let step = format!("count (if 1 == 1 then 1 USD else {branch}) as observed");
    let s = snapshot(&step, true);
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::ONE)
    );
}

#[test]
fn known_dynamic_amount_and_concrete_branch_do_not_invent_a_currency() {
    let source = "use std\nkind receiving : bank\n  law inspect\n    on in\n    count (if 1 == 1 then amount else 2 USD) as observed\naccount checking : receiving\n2026-01-02 checking <- vendor 5 USD\n";
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(5))
    );
}

#[test]
fn stored_parse_errors_have_one_canonical_authored_diagnostic() {
    for (step, expression) in [
        ("count open() as observed", "open()"),
        ("when open()", "open()"),
        ("let local = peak(1 USD)", "peak(1 USD)"),
        (
            "count days(1 == 1, month, year) as observed",
            "days(1 == 1, month, year)",
        ),
    ] {
        let s = snapshot(step, false);
        let errors: Vec<_> = s
            .book()
            .diagnostics()
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .collect();
        assert_eq!(errors.len(), 1, "{step}: {errors:?}");
        assert_eq!(errors[0].code, Code::Syntax);
        let start = s.book().sources()[0].text().find(expression).unwrap();
        assert_eq!(
            errors[0].location.span,
            Span::new(start, start + expression.len())
        );
        assert!(s.book().rules().is_empty());
    }
    for deadline in ["by open()", "by"] {
        let source = format!(
            "account checking\n  law inspect\n    {deadline}\n    count 1 USD as observed\n"
        );
        let s = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert_eq!(
            s.book()
                .diagnostics()
                .iter()
                .filter(|d| d.severity == Severity::Error)
                .count(),
            1
        );
    }
    // Prefix grammar errors are already reported before an authored use exists.
    let s = snapshot("require peak(1 USD)", false);
    assert_eq!(
        s.book()
            .diagnostics()
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count(),
        1
    );
}
#[test]
fn opaque_properties_keep_raw_source_and_existing_parse_policy() {
    let s = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking\n  memo opaque memo words\n  label a custom bare label\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    clean(&s);
    let checking = s.book().names().get("checking").unwrap();
    assert_eq!(
        s.book().property(checking, "memo"),
        Some("opaque memo words")
    );
    assert_eq!(
        s.book().property(checking, "label"),
        Some("a custom bare label")
    );
    let dated = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking\n  memo opaque memo words\n2026-01-02 checking now memo more opaque words\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert_eq!(
        dated
            .book()
            .diagnostics()
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count(),
        1
    );
}

#[test]
fn parameter_currency_headers_do_not_turn_schedules_or_expressions_into_amounts() {
    let typed = include_str!("fixtures/semantic-contracts/typed-schedule.ax");
    let untyped = typed
        .replace("param first USD", "param first")
        .replace("param second EUR", "param second");
    let expression = include_str!("fixtures/semantic-contracts/expression-schedule.ax");
    for source in [typed, &untyped, expression] {
        let s = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        clean(&s);
        assert_eq!(
            s.run()
                .counted(s.book().names().get("observed").unwrap(), 2026),
            Some(Money::from(10))
        );
    }
}
#[test]
fn literal_scalar_parameter_rows_keep_their_declared_dimension_checks() {
    let source = include_str!("fixtures/semantic-contracts/scalar-units.ax");
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::WrongKind && d.severity == Severity::Error)
    );
    assert!(s.book().rules().is_empty());
}

#[test]
fn authored_total_selectors_defer_until_their_actual_value_is_known() {
    let source = include_str!("fixtures/semantic-contracts/field-total.ax");
    for source in [
        source.to_owned(),
        source.replace(
            "    count total(self.direction",
            "    let selection = self.direction\n    count total(selection",
        ),
        source.replace(
            "total(self.direction,",
            "total((if 1 == 1 then self.direction else self.direction),",
        ),
    ] {
        let s = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        clean(&s);
        assert_eq!(
            s.run()
                .counted(s.book().names().get("observed").unwrap(), 2026),
            Some(Money::ONE)
        );
    }
    for source in [
        source.replace("year, bank, cash", "year, USD, cash"),
        source
            .replace("one of in | out", "one of in | out | gain")
            .replace("direction in\n", "direction gain\n"),
    ] {
        let s = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(
            !s.book()
                .diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
        assert!(s.run().has_errors());
    }
    let s = Snapshot::new(
        vec![Source::new(
            "book.ax",
            source.replace("bank, cash)", "bank, cash, cash)"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error)
    );
}
