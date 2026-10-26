use axiom_kernel::{
    Sym,
    expr::{Environment, Error, NameRole, Program, Value},
};
use std::cell::RefCell;

// Existing external implementors need not provide symbol_name: None preserves
// their authored roles and callback trace. Forward symbol(text) can resolve
// dated aliases and is not a canonical inverse for an already evaluated Sym.
#[derive(Default)]
struct Legacy(RefCell<Vec<String>>);
impl Environment for Legacy {
    fn lookup(&self, name: &str, role: NameRole) -> Result<Option<Value>, Error> {
        self.0.borrow_mut().push(format!("lookup {name} {role:?}"));
        Ok(match (name, role) {
            ("selector" | "#purpose", _) => Some(Value::Name(Sym(1))),
            ("subject", _) => Some(Value::Subject(Sym(1))),
            ("typed-purpose", _) => Some(Value::Name(Sym((2 << 29) | 1))),
            ("cash", NameRole::Kind) => Some(Value::Name(Sym(0x2000_0003))),
            ("bank", NameRole::Kind) => Some(Value::Name(Sym(0x2000_0004))),
            ("cash" | "bank", _) => Some(Value::Name(Sym(3))),
            _ => None,
        })
    }
    fn call(&self, callee: axiom_kernel::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
        let name = callee.name;
        if callee.target == axiom_kernel::expr::CallTarget::Indexed {
            self.0.borrow_mut().push(format!("index {name} {args:?}"));
            return Ok(Value::scalar(333));
        }
        self.0.borrow_mut().push(format!("call {name} {args:?}"));
        Ok(Value::scalar(777))
    }
    fn literal_argument(
        &self,
        callee: axiom_kernel::expr::Callee<'_>,
        index: usize,
        name: &str,
    ) -> Option<Value> {
        let function = callee.name;
        let indexed = callee.target == axiom_kernel::expr::CallTarget::Indexed;
        self.0
            .borrow_mut()
            .push(format!("literal {function} {indexed} {index} {name}"));
        match name {
            "in" | "out" => Some(Value::Name(Sym(1))),
            "year" => Some(Value::Name(Sym(2))),
            "cash" => Some(Value::Name(Sym(3))),
            "label" => Some(Value::Name(Sym(5))),
            "gain" => Some(Value::Name(Sym(4))),
            _ => None,
        }
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        panic!("unexpected forward-symbol probe")
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
struct Canonical<'a> {
    inner: &'a Legacy,
    first: &'static str,
}
impl Environment for Canonical<'_> {
    fn lookup(&self, name: &str, role: NameRole) -> Result<Option<Value>, Error> {
        self.inner.lookup(name, role)
    }
    fn call(&self, callee: axiom_kernel::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
        self.inner.call(callee, args)
    }
    fn literal_argument(
        &self,
        callee: axiom_kernel::expr::Callee<'_>,
        index: usize,
        name: &str,
    ) -> Option<Value> {
        self.inner.literal_argument(callee, index, name)
    }
    fn symbol_name(&self, symbol: Sym) -> Option<&str> {
        self.inner
            .0
            .borrow_mut()
            .push(format!("symbol-name {}", symbol.0));
        (symbol == Sym(1)
            || symbol == Sym(4)
            || symbol.namespace() == axiom_kernel::Namespace::Purpose)
            .then_some(self.first)
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.inner.symbol(text)
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool {
        self.inner.is_a(name, kind)
    }
}
fn evaluate(source: &str, env: &impl Environment) -> i64 {
    Program::compile(source)
        .unwrap()
        .evaluate(env)
        .unwrap()
        .integer()
        .unwrap()
}

#[test]
fn the_default_optional_capability_keeps_legacy_callback_observations() {
    let env = Legacy::default();
    assert_eq!(evaluate("total(selector, year, cash)", &env), 777);
    assert_eq!(
        *env.0.borrow(),
        [
            "lookup selector Expression",
            "literal total false 1 year",
            "literal total false 2 cash",
            "call total [Name(Sym(1)), Name(Sym(2)), Name(Sym(3))]",
        ]
    );
}
#[test]
fn canonical_names_refine_only_later_roles_and_evaluate_the_selector_once() {
    let env = Legacy::default();
    assert_eq!(
        evaluate(
            "total(selector, year, cash)",
            &Canonical {
                inner: &env,
                first: "in"
            }
        ),
        777
    );
    assert_eq!(
        *env.0.borrow(),
        [
            "lookup selector Expression",
            "symbol-name 1",
            "literal total false 1 year",
            "lookup cash Kind",
            "call total [Name(Sym(1)), Name(Sym(2)), Name(Sym(536870915))]",
        ]
    );
    env.0.borrow_mut().clear();
    assert_eq!(
        evaluate(
            "total(selector, cash)",
            &Canonical {
                inner: &env,
                first: "year"
            }
        ),
        777
    );
    assert_eq!(
        *env.0.borrow(),
        [
            "lookup selector Expression",
            "symbol-name 1",
            "literal total false 1 cash",
            "call total [Name(Sym(1)), Name(Sym(3))]",
        ]
    );
}
#[test]
fn custom_indexed_and_fixed_builtin_paths_do_not_consult_reverse_names() {
    for source in [
        "custom(selector,cash)",
        "total[2026,label]",
        "abs(3)",
        "total(in,year,cash)",
        "total(subject,year,cash)",
    ] {
        let plain = Legacy::default();
        let wrapped = Legacy::default();
        let before = evaluate(source, &plain);
        let after = evaluate(
            source,
            &Canonical {
                inner: &wrapped,
                first: "in",
            },
        );
        assert_eq!(before, after);
        assert_eq!(*plain.0.borrow(), *wrapped.0.borrow(), "{source}");
    }
}
#[test]
fn selected_kind_branches_stay_lazy_and_callbacks_keep_final_arity_authority() {
    let env = Legacy::default();
    let wrapped = Canonical {
        inner: &env,
        first: "in",
    };
    assert_eq!(
        evaluate(
            "total(selector,year,if 1==1 then cash else custom(3))",
            &wrapped
        ),
        777
    );
    assert!(
        !env.0
            .borrow()
            .iter()
            .any(|entry| entry.starts_with("call custom"))
    );
    env.0.borrow_mut().clear();
    // Generic callbacks may accept this provisional arity; only Context owns
    // the final financial arity decision, after all operands have succeeded.
    assert_eq!(
        evaluate(
            "total(selector,year,bank,1)",
            &Canonical {
                inner: &env,
                first: "gain"
            }
        ),
        777
    );
    env.0.borrow_mut().clear();
    let error = Program::compile("total(selector,year,bank,1 / 0)")
        .unwrap()
        .evaluate(&Canonical {
            inner: &env,
            first: "gain",
        });
    assert_eq!(error, Err(Error::Arithmetic));
    assert!(
        !env.0
            .borrow()
            .iter()
            .any(|entry| entry.starts_with("call total"))
    );
}

#[test]
fn an_external_environment_can_give_a_hash_spelling_a_physical_selector() {
    let legacy = Legacy::default();
    assert_eq!(evaluate("total(#purpose,year,cash)", &legacy), 777);
    assert!(
        legacy
            .0
            .borrow()
            .iter()
            .any(|entry| entry == "literal total false 2 cash")
    );
    let wrapped = Canonical {
        inner: &legacy,
        first: "in",
    };
    legacy.0.borrow_mut().clear();
    assert_eq!(evaluate("total(#purpose,year,cash)", &wrapped), 777);
    assert!(
        legacy
            .0
            .borrow()
            .iter()
            .any(|entry| entry == "lookup cash Kind")
    );
    assert!(matches!(
        Program::compile("total(#purpose,year,cash,1 / 0)")
            .unwrap()
            .evaluate(&wrapped),
        Err(Error::Arithmetic)
    ));
}

#[test]
fn tagged_purposes_win_canonical_keywords_only_inside_the_capability_gate() {
    for first in ["in", "out", "month", "year", "gain"] {
        let legacy = Legacy::default();
        assert_eq!(evaluate("total(typed-purpose,year,cash)", &legacy), 777);
        assert!(
            !legacy
                .0
                .borrow()
                .iter()
                .any(|entry| entry.starts_with("symbol-name"))
        );
        legacy.0.borrow_mut().clear();
        let wrapped = Canonical {
            inner: &legacy,
            first,
        };
        assert_eq!(evaluate("total(typed-purpose,year,cash)", &wrapped), 777);
        assert!(
            legacy
                .0
                .borrow()
                .iter()
                .any(|entry| entry == "literal total false 2 cash"),
            "{:?}",
            legacy.0.borrow()
        );
        assert!(
            !legacy
                .0
                .borrow()
                .iter()
                .any(|entry| entry == "lookup cash Kind")
        );
    }
}
#[test]
fn authored_gain_keeps_union_arity_and_later_errors_before_final_callbacks() {
    let legacy = Legacy::default();
    assert_eq!(evaluate("total(gain,year,cash,1)", &legacy), 777);
    let wrapped = Canonical {
        inner: &legacy,
        first: "gain",
    };
    assert!(matches!(
        Program::compile("total(gain,year,cash,1 / 0)")
            .unwrap()
            .evaluate(&wrapped),
        Err(Error::Arithmetic)
    ));
}
