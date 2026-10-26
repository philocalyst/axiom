use axiom_kernel::{
    Money, Sym,
    expr::{Builtin, CallTarget, Callee, Environment, Error, Expression, NameRole, Value},
};
use std::cell::RefCell;

struct Echo<'a> {
    original: &'a str,
    calls: RefCell<Vec<CallTarget>>,
    trace: RefCell<Vec<String>>,
}
impl Environment for Echo<'_> {
    fn lookup(&self, text: &str, _: NameRole) -> Result<Option<Value>, Error> {
        self.trace.borrow_mut().push(format!("lookup {text}"));
        Ok(match text {
            "foreign" => Some(Value::Any(Money::ONE, Sym(2), 2)),
            "limit" => Some(Value::Any(Money::ONE, Sym(1), 2)),
            _ => None,
        })
    }
    fn call(&self, callee: Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        self.calls.borrow_mut().push(callee.target);
        self.trace
            .borrow_mut()
            .push(format!("call {}", callee.name));
        if callee.target == CallTarget::Builtin(Builtin::Value) {
            assert_eq!(callee.name, "value");
            return Ok(Value::Number(Money::from(2), Sym(1), 2));
        }
        assert!(std::ptr::eq(callee.name.as_ptr(), self.original.as_ptr()));
        assert_eq!(callee.name, self.original);
        // This is the former default index -> call policy: one body may
        // deliberately ignore the namespace, while still receiving its tag.
        Ok(Value::scalar(7))
    }
    fn enter(&self) -> Result<(), Error> {
        self.trace.borrow_mut().push("enter".into());
        Ok(())
    }
    fn leave(&self) {
        self.trace.borrow_mut().push("leave".into());
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}

#[test]
fn parser_target_and_original_source_slice_reach_one_call_channel() {
    for (source, name, target) in [
        ("   abs(3)", "abs", CallTarget::Builtin(Builtin::Abs)),
        ("   custom(3)", "custom", CallTarget::Named),
        ("   abs[2026]", "abs", CallTarget::Indexed),
    ] {
        let expression = Expression::compile(source);
        let start = expression.source().find(name).unwrap();
        let env = Echo {
            original: &expression.source()[start..start + name.len()],
            calls: RefCell::new(Vec::new()),
            trace: RefCell::new(Vec::new()),
        };
        assert_eq!(expression.evaluate(&env).unwrap(), Value::scalar(7));
        assert_eq!(*env.calls.borrow(), [target]);
        assert_eq!(
            *env.trace.borrow(),
            ["enter", &format!("call {name}"), "leave"]
        );
    }
}

#[test]
fn arity_and_earlier_argument_errors_keep_their_original_entry_trace() {
    for (source, trace) in [
        ("abs(missing, late)", vec!["enter", "leave"]),
        ("abs(missing)", vec!["enter", "lookup missing", "leave"]),
    ] {
        let env = Echo {
            original: "abs",
            calls: RefCell::new(Vec::new()),
            trace: RefCell::new(Vec::new()),
        };
        assert!(Expression::compile(source).evaluate(&env).is_err());
        assert!(env.calls.borrow().is_empty());
        assert_eq!(*env.trace.borrow(), trace);
    }
}

#[test]
fn implicit_currency_conversion_carries_its_known_builtin_target() {
    let env = Echo {
        original: "",
        calls: RefCell::new(Vec::new()),
        trace: RefCell::new(Vec::new()),
    };
    assert_eq!(
        Expression::compile("foreign <= limit")
            .evaluate(&env)
            .unwrap(),
        Value::Bool(false)
    );
    assert_eq!(*env.calls.borrow(), [CallTarget::Builtin(Builtin::Value)]);
    assert_eq!(
        *env.trace.borrow(),
        [
            "enter",
            "lookup foreign",
            "lookup limit",
            "call value",
            "leave"
        ]
    );
}
