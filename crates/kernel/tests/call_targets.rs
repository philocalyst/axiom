use axiom_kernel::{
    Sym,
    expr::{Environment, Error, NameRole, Program, Value},
};
use std::cell::RefCell;

#[derive(Default)]
struct Calls(RefCell<Vec<String>>);
impl Environment for Calls {
    fn lookup(&self, name: &str, role: NameRole) -> Result<Option<Value>, Error> {
        self.0.borrow_mut().push(format!("lookup {name} {role:?}"));
        Ok(None)
    }
    fn call(&self, callee: axiom_kernel::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
        let name = callee.name;
        if callee.target == axiom_kernel::expr::CallTarget::Indexed {
            self.0
                .borrow_mut()
                .push(format!("index {name} {}", args.len()));
            return Ok(Value::scalar(333));
        }
        self.0
            .borrow_mut()
            .push(format!("call {name} {}", args.len()));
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
        (name == "label").then_some(Value::Name(Sym(1)))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
#[test]
fn builtin_and_custom_named_calls_retain_external_callback_overrides() {
    for name in ["abs", "custom-function", "account.field"] {
        let env = Calls::default();
        assert_eq!(
            Program::compile(&format!("{name}(3)"))
                .unwrap()
                .evaluate(&env)
                .unwrap()
                .integer()
                .unwrap(),
            777
        );
        assert_eq!(*env.0.borrow(), [format!("call {name} 1")]);
    }
}
#[test]
fn builtin_spelled_indexes_keep_original_callback_and_label_fallback() {
    for name in ["abs", "total", "tally", "peak", "open", "custom-function"] {
        let env = Calls::default();
        assert_eq!(
            Program::compile(&format!("{name}[2026,label]"))
                .unwrap()
                .evaluate(&env)
                .unwrap()
                .integer()
                .unwrap(),
            333
        );
        assert_eq!(
            *env.0.borrow(),
            [
                "lookup label Expression".to_owned(),
                format!("literal {name} true 1 label"),
                format!("index {name} 2")
            ]
        );
    }
}
#[test]
fn arity_validation_keeps_runtime_boundary_for_ordinary_builtins() {
    let env = Calls::default();
    let parsed = Program::compile("abs(1,2)").unwrap();
    assert!(matches!(
        parsed.evaluate(&env),
        Err(Error::Syntax("wrong number of builtin arguments"))
    ));
    assert!(env.0.borrow().is_empty());
    assert!(Program::compile("open()").is_err());
    assert!(Program::compile("peak(1)").is_err());
    assert!(Program::compile("open[2026]").is_ok());
    assert!(Program::compile("peak[2026]").is_ok());
}
