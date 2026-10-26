use axiom_kernel::{
    expr::{Environment, Error, NameRole, Program, Value},
    *,
};
use std::cell::Cell;
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;
struct Env {
    fallbacks: Cell<usize>,
    bound: Cell<bool>,
}
impl Environment for Env {
    fn bound(&self, node: u32) -> Option<Result<Value, Error>> {
        (self.bound.get() && node == 1).then_some(Ok(Value::Name(Sym(1))))
    }
    fn lookup(&self, name: &str, _: NameRole) -> Result<Option<Value>, Error> {
        match name {
            "failed" => Err(Error::Type("a known binding failed")),
            "bound" => Ok(Some(Value::scalar(9))),
            _ => Ok(None),
        }
    }
    fn literal_argument(
        &self,
        callee: axiom_kernel::expr::Callee<'_>,
        argument: usize,
        name: &str,
    ) -> Option<Value> {
        let function = callee.name;
        let indexed = callee.target == axiom_kernel::expr::CallTarget::Indexed;
        self.fallbacks.set(self.fallbacks.get() + 1);
        (function == "rates"
            && indexed
            && argument == 1
            && matches!(name, "label" | "failed" | "bound"))
        .then_some(Value::Name(Sym(1)))
    }
    fn call(&self, _: axiom_kernel::expr::Callee<'_>, values: &[Value]) -> Result<Value, Error> {
        match values {
            [_, Value::Name(Sym(1))] => Ok(Value::scalar(1)),
            _ => Err(Error::Type("a parameter key must be a name")),
        }
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
#[test]
fn unbound_labels_allocate_nothing_and_known_bindings_never_fall_back() {
    let env = Env {
        fallbacks: Cell::new(0),
        bound: Cell::new(false),
    };
    let label = Program::compile("rates[2026, label]").unwrap();
    let failed = Program::compile("rates[2026, failed]").unwrap();
    let bound = Program::compile("rates[2026, bound]").unwrap();
    let region = stats_alloc::Region::new(GLOBAL);
    for _ in 0..1000 {
        assert_eq!(label.evaluate(&env), Ok(Value::scalar(1)));
    }
    assert_eq!(region.change().allocations, 0);
    assert_eq!(env.fallbacks.get(), 1000);
    assert_eq!(
        failed.evaluate(&env),
        Err(Error::Type("a known binding failed"))
    );
    assert_eq!(
        bound.evaluate(&env),
        Err(Error::Type("a parameter key must be a name"))
    );
    assert_eq!(
        env.fallbacks.get(),
        1000,
        "only unbound leaves try a literal"
    );
    env.bound.set(true);
    assert_eq!(bound.evaluate(&env), Ok(Value::scalar(1)));
    let boolean = Program::compile("rates[2026, false]").unwrap();
    assert_eq!(boolean.evaluate(&env), Ok(Value::scalar(1)));
    assert_eq!(
        env.fallbacks.get(),
        1000,
        "bound names and booleans precede lookup"
    );
}
