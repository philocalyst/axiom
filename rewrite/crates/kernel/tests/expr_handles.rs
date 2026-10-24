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
    fn call(&self, _: &str, _: &[Value]) -> Result<Value, Error> {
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
fn invalid_handles_preserve_source_and_fail_before_entering_an_environment() {
    let mut book = compile(Vec::new());
    let env = CountEntries {
        entered: Cell::new(0),
        left: Cell::new(0),
    };
    let invalid = book.compile_expression("(1 +)");
    assert_eq!(book.expression_text(invalid), "(1 +)");
    assert_eq!(
        book.expression(invalid).evaluate(&env),
        expr::evaluate("(1 +)", &env)
    );
    assert_eq!((env.entered.get(), env.left.get()), (0, 0));
    for text in [
        "false and missing > 0",
        "true or missing > 0",
        "if true then 7 else 1 / 0",
    ] {
        let id = book.compile_expression(text);
        assert_eq!(
            book.expression(id).evaluate(&env),
            expr::evaluate(text, &env)
        );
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
                .counted(snapshot.book().names.get(name).unwrap(), 2026),
            Some(Money::from(expected))
        );
    }
}
