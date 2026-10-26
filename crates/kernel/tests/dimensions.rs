use axiom_kernel::dimension::{Dim, Period};
use axiom_kernel::expr::{Environment, Error, Program, Scalar, Value};
use axiom_kernel::*;
struct Env;
impl Environment for Env {
    fn lookup(
        &self,
        name: &str,
        _role: axiom_kernel::expr::NameRole,
    ) -> Result<Option<Value>, Error> {
        Ok(Some(match name {
            "USD" => Value::unit_value(Sym(1), 2),
            "MI" => Value::unit_value(Sym(2), 0),
            "JPY" => Value::unit_value(Sym(3), 0),
            "price" => Value::per(Scalar::new(7, 10).unwrap(), (Sym(1), 2), (Sym(2), 0)),
            "monthly" => Value::rate(Scalar::new(1, 3).unwrap(), Sym(1), Period::Month, 2),
            "any" => Value::dynamic(Quantity::new(Money::from(10), Sym(1)), 2),
            _ => return Ok(None),
        }))
    }
    fn call(&self, _: axiom_kernel::expr::Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        Err(Error::Type("no calls"))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
fn eval(text: &str) -> Result<Value, Error> {
    Program::compile(text)?.evaluate(&Env)
}
#[test]
fn cancellation_retains_exact_prices_and_quantizes_the_result_unit_once() {
    assert_eq!(
        eval("price * 44 MI").unwrap(),
        Value::amount(Quantity::new(Money::new(3080, 2), Sym(1)), 2)
    );
    assert_eq!(
        eval("44 MI * price").unwrap(),
        eval("price * 44 MI").unwrap()
    );
    assert_eq!(eval("30.80 USD / price").unwrap(), eval("44 MI").unwrap());
    assert_eq!(
        eval("30.80 USD / 44 MI").unwrap(),
        Env.lookup("price", axiom_kernel::expr::NameRole::Expression)
            .unwrap()
            .unwrap()
    );
    assert_eq!(
        eval("(1 USD / 3 MI) * 3 MI").unwrap(),
        eval("1 USD").unwrap()
    );
    assert_eq!(
        eval("(0.03 USD / 2 MI) * 1 MI").unwrap(),
        eval("0.02 USD").unwrap()
    );
    assert_eq!(
        eval("(-0.03 USD / 2 MI) * 1 MI").unwrap(),
        eval("-0.02 USD").unwrap()
    );
    assert_eq!(
        eval("(3 JPY / 2 MI) * 1 MI").unwrap(),
        eval("2 JPY").unwrap()
    );
    assert_eq!(eval("price / price").unwrap(), Value::scalar(1));
    assert!(eval("price + 1").is_err());
    assert!(eval("price * 1 USD").is_err());
    assert!(eval("1 USD * 1 MI").is_err());
    assert!(eval("price / 1 MI").is_err());
}
#[test]
fn rate_and_any_follow_the_same_closed_algebra() {
    assert_eq!(eval("monthly * 3 / monthly").unwrap(), Value::scalar(3));
    assert_eq!(
        eval("monthly + monthly").unwrap(),
        Value::rate(Scalar::new(2, 3).unwrap(), Sym(1), Period::Month, 2)
    );
    assert!(eval("monthly * 1 MI").is_err());
    assert!(eval("monthly + 1 USD").is_err());
    assert_eq!(
        eval("any * 2").unwrap(),
        Value::dynamic(Quantity::new(Money::from(20), Sym(1)), 2)
    );
    assert_eq!(eval("any == any").unwrap(), Value::Bool(true));
    assert!(eval("any / any").is_err());
    assert!(eval("any + 1 USD").is_err());
    assert!(
        Env.lookup("price", axiom_kernel::expr::NameRole::Expression)
            .unwrap()
            .unwrap()
            .quantity(Sym(1), 2)
            .is_err()
    );
    assert!(
        Env.lookup("monthly", axiom_kernel::expr::NameRole::Expression)
            .unwrap()
            .unwrap()
            .quantity(Sym(1), 2)
            .is_err()
    );
    assert_eq!(size_of::<Value>(), 32);
    assert_eq!(size_of::<Dim<Sym>>(), 12);
}
#[test]
fn typed_parameter_source_matches_original_reference_effects() {
    let source = Source::new("book.ax", include_str!("fixtures/dimensions/compound.ax"));
    let book = compile(vec![source]);
    assert!(
        !book
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        book.diagnostics()
    );
    let run = evaluate(&book, Day::ymd(2026, 6, 30).unwrap());
    assert!(
        !run.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        run.diagnostics
    );
    let rows: Vec<_> = run
        .effects
        .iter()
        .map(|effect| (book.text(effect.purpose), effect.quantity.value))
        .collect();
    assert_eq!(
        rows,
        [
            ("forward", Money::new(3080, 2)),
            ("reverse", Money::new(3080, 2)),
            ("natural", Money::new(3080, 2))
        ]
    );
}
fn source(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", text)],
        Day::ymd(2026, 6, 30).unwrap(),
    )
}
#[test]
fn source_quantum_empty_and_static_input_cases_match_reference() {
    for (text, expected) in [
        (
            include_str!("fixtures/dimensions/07-quantum.ax"),
            vec![
                ("tie", "0.02"),
                ("exact", "0.03"),
                ("negative", "-0.02"),
                ("cancellation", "1"),
                ("yen", "2"),
            ],
        ),
        (
            include_str!("fixtures/dimensions/08-any-valid.ax"),
            vec![("received", "100"), ("capped", "100")],
        ),
        (
            include_str!("fixtures/dimensions/09-known-unit.ax"),
            vec![("received", "100")],
        ),
    ] {
        let snapshot = source(text);
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        for (line, amount) in expected {
            assert_eq!(
                snapshot
                    .run()
                    .counted(snapshot.book().names().get(line).unwrap(), 2026),
                Some(scalar::decimal(amount).unwrap())
            );
        }
        assert!(snapshot.book().names().get("USD/MI").is_none());
        assert!(snapshot.book().names().get("USD/TOK").is_none());
    }
    assert_eq!(
        eval("any + empty").unwrap(),
        Env.lookup("any", axiom_kernel::expr::NameRole::Expression)
            .unwrap()
            .unwrap()
    );
    assert_eq!(
        eval("empty + any").unwrap(),
        Env.lookup("any", axiom_kernel::expr::NameRole::Expression)
            .unwrap()
            .unwrap()
    );
    assert!(eval("any + absent").is_err());
    assert!(eval("1 + empty").is_err());
    assert!(Value::Empty.quantity(Sym(1), 2).is_err());
}
#[test]
fn rejected_parameter_rows_preserve_previous_dimensions_and_values() {
    let snapshot = source(include_str!("fixtures/dimensions/10-mismatched-row.ax"));
    assert_eq!(
        snapshot
            .book()
            .diagnostics()
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .count(),
        1
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("preserved").unwrap(), 2026),
        Some(Money::new(3080, 2))
    );
    assert!(snapshot.book().names().get("USD/MI").is_none());
    assert!(snapshot.book().names().get("USD/KWH").is_none());
}
#[test]
fn property_dimensions_survive_the_datum_boundary_including_temporal_values() {
    // Original reference compiles these two forms but reports unset-property at
    // runtime. The declared dimension supplies a natural exact ratio here.
    for text in [
        include_str!("fixtures/dimensions/11-property.ax"),
        include_str!("fixtures/dimensions/12-property-own.ax"),
    ] {
        let snapshot = source(text);
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get("property").unwrap(), 2026),
            Some(Money::new(3080, 2))
        );
        let amended = format!("{text}\n2026-01-01 checking now price 0.80\n");
        let amended = source(&amended);
        assert!(
            !amended.run().has_errors(),
            "{:?}",
            amended.run().diagnostics
        );
        assert_eq!(
            amended
                .run()
                .counted(amended.book().names().get("property").unwrap(), 2026),
            Some(Money::new(3520, 2))
        );
        assert!(snapshot.book().names().get("USD/MI").is_none());
    }
}
#[test]
fn unit_tokens_cannot_bind_locals_and_compound_prices_cannot_be_posted() {
    let snapshot = source(include_str!("fixtures/dimensions/04-shadow.ax"));
    assert!(
        snapshot
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Syntax && d.message.contains("commodity symbol"))
    );
    let snapshot =
        source("use std\naccount checking : bank\n2026-01-02 checking <- customer 1 USD/MI\n");
    assert!(snapshot.run().has_errors());
    assert!(snapshot.book().names().get("USD/MI").is_none());
}
#[test]
fn explicit_conversions_preserve_the_original_guard_reparation_and_directional_intents() {
    let snapshot = source(include_str!("fixtures/dimensions/13-kind-converted.ax"));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let warnings: Vec<_> = snapshot
        .run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Law)
        .collect();
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0].message, "account limit reached");
    let template = include_str!("fixtures/dimensions/14-reparation-converted.ax");
    for (flow, waiver, penalty) in [("100", "", "10"), ("100", " !", "0"), ("40", "", "0")] {
        let snapshot =
            source(&template.replace("donor 100 USD", &format!("donor {flow} USD{waiver}")));
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let owed: Money = snapshot
            .run()
            .effects
            .iter()
            .map(|effect| effect.quantity.value)
            .sum();
        assert_eq!(owed, scalar::decimal(penalty).unwrap());
        if !owed.is_zero() {
            assert_eq!(
                snapshot.run().effects[0].due,
                Some(Day::ymd(2027, 4, 15).unwrap())
            );
        }
    }
    let snapshot = source(include_str!(
        "fixtures/dimensions/15-direction-converted.ax"
    ));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    for name in ["paid", "shares"] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(name).unwrap(), 2026),
            Some(Money::from(100))
        );
    }
}
#[test]
fn declared_dimension_components_resolve_after_forward_declarations() {
    let text = "use std\nkind priced : bank\n  has price USD/TOK\n  price 1/3\n  law count\n    on in\n    let account = self\n    require account == self\n    require checking.balance == 100 USD\n    count account.price * 3 TOK as exact\ncommodity TOK : measure\naccount checking : priced\n2026-01-02 checking <- customer 100 USD\n";
    let snapshot = source(text);
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("exact").unwrap(), 2026),
        Some(Money::ONE)
    );
    let invalid = source(&text.replace("commodity TOK : measure\n", ""));
    assert!(
        invalid
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::UnitMismatch)
    );
}
#[test]
fn dynamic_comparisons_use_the_right_quantum_and_sums_use_the_left_quantum() {
    let snapshot = source(include_str!("fixtures/dimensions/17-any-conversion.ax"));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    for (name, amount) in [("sum", "1.51"), ("capped", "0.51"), ("maximal", "0.51")] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(name).unwrap(), 2026),
            Some(scalar::decimal(amount).unwrap())
        );
    }
}
