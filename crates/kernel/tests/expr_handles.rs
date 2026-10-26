use axiom_kernel::{
    expr::{self, Environment, Error, Value},
    *,
};
use std::cell::Cell;

struct CountEntries {
    entered: Cell<u32>,
    left: Cell<u32>,
}
impl Environment for CountEntries {
    fn lookup(
        &self,
        _name: &str,
        _role: axiom_kernel::expr::NameRole,
    ) -> Result<Option<Value>, Error> {
        Ok(None)
    }
    fn call(&self, _: axiom_kernel::expr::Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        Err(Error::Type("unexpected call"))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
    fn enter(&self) -> Result<(), Error> {
        self.entered.set(self.entered.get() + 1);
        Ok(())
    }
    fn leave(&self) {
        self.left.set(self.left.get() + 1);
    }
}

#[test]
fn standalone_expressions_preserve_source_and_fail_before_entering_an_environment() {
    let env = CountEntries {
        entered: Cell::new(0),
        left: Cell::new(0),
    };
    let invalid = expr::Expression::compile("(1 +)");
    assert_eq!(invalid.source(), "(1 +)");
    assert_eq!(invalid.evaluate(&env), expr::evaluate("(1 +)", &env));
    assert_eq!((env.entered.get(), env.left.get()), (0, 0));
    for text in [
        "false and missing > 0",
        "true or missing > 0",
        "if true then 7 else 1 / 0",
    ] {
        let expression = expr::Expression::compile(text);
        assert_eq!(expression.evaluate(&env), expr::evaluate(text, &env));
    }
    assert_eq!((env.entered.get(), env.left.get()), (6, 6));
}

#[test]
fn shared_property_and_parameter_programs_keep_the_callers_locals_and_scope() {
    let snapshot = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use alpha\nuse beta\nuse std\nentity me : person\n  filing single\n  lives alpha, beta\n  computed limit[year] + x\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking <- client 1 USD\n",
            ),
            Source::new(
                "systems/alpha.ax",
                "system alpha\nparam base\n  2026 10 USD\nparam limit\n  2026 0 USD + base[year] + x\nlaw alpha\n  each month\n  let x = 1 USD\n  count self.computed as alpha-line\n",
            ),
            Source::new(
                "systems/beta.ax",
                "system beta\nparam base\n  2026 20 USD\nparam limit\n  2026 0 USD + base[year] + x\nlaw beta\n  each month\n  let x = 2 USD\n  count self.computed as beta-line\n",
            ),
        ],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    for (name, expected) in [("alpha-line", 12), ("beta-line", 24)] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(name).unwrap(), 2026),
            Some(Money::from(expected))
        );
    }
}

#[test]
fn bound_literal_headers_normalize_without_changing_pending_validation() {
    for (prior, amount) in [
        ("", "1"),
        ("entity novel\n", "1"),
        ("", "-1"),
        ("entity novel\n", "-1"),
    ] {
        let source = format!(
            "base USD\naccount checking\nentity vendor\n{prior}opening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> vendor (if \"novel\" == \"novel\" then {amount} USD else 0 USD)\n"
        );
        let book = compile(vec![Source::new("book.ax", source)]);
        assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
        let event = book.events().last().unwrap();
        assert_eq!(event.mode, Mode::Pending);
        assert_eq!(
            event.quantity.map(|quantity| quantity.value),
            (amount == "1").then_some(Money::ONE),
            "normalization must depend on the expression, not prior text interning"
        );
        let run = evaluate(&book, "2026-01-31".parse().unwrap());
        if amount == "-1" {
            assert_eq!(run.diagnostics.len(), 1);
            let diagnostic = &run.diagnostics[0];
            assert_eq!(diagnostic.code, Code::InvalidAmount);
            assert_eq!(
                diagnostic.message,
                "deferred amount must be positive and fit its commodity precision"
            );
            assert_eq!(diagnostic.location, event.location);
        } else {
            assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
        }
    }
}

#[test]
fn immutable_unknown_errors_keep_property_paths_and_parameter_dates() {
    for (source, expected) in [
        (
            "base USD\naccount checking\n  law inspect\n    on in\n    warn self.not-there > 0 USD\n2026-01-05 checking <- client 1 USD\n",
            "unknown value `checking.not-there`",
        ),
        (
            "base USD\nparam cap\n  2027 1 USD\naccount checking\n  law inspect\n    on in\n    warn cap[year] > 0 USD\n2026-01-05 checking <- client 1 USD\n",
            "unknown value `cap[2026-01-01]`",
        ),
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("errors.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(
            snapshot.book().diagnostics().is_empty(),
            "{:?}",
            snapshot.book().diagnostics()
        );
        assert_eq!(snapshot.run().diagnostics.len(), 1);
        assert_eq!(snapshot.run().diagnostics[0].code, Code::Law);
        assert_eq!(
            snapshot.run().diagnostics[0].message,
            format!("inspect: {expected}")
        );
        assert_eq!(
            snapshot.run().diagnostics[0].location,
            snapshot.book().rules()[0].location
        );
    }
}
