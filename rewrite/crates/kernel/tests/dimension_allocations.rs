use axiom_kernel::*;
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;
struct Environment;
impl expr::Environment for Environment {
    fn name(&self, name: &str) -> Result<expr::Value, expr::Error> {
        match name {
            "USD" => Ok(expr::Value::unit_value(Sym(1), 2)),
            "MI" => Ok(expr::Value::unit_value(Sym(2), 0)),
            _ => Err(expr::Error::Unknown(name.into())),
        }
    }
    fn call(&self, _: &str, _: &[expr::Value]) -> Result<expr::Value, expr::Error> {
        Err(expr::Error::Type("no call"))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
#[test]
fn natural_prices_and_quantum_cancellation_allocate_nothing() {
    let program = expr::Program::compile("(1 USD / 3 MI) * 3 MI").unwrap();
    let region = stats_alloc::Region::new(GLOBAL);
    for _ in 0..1000 {
        assert_eq!(
            std::hint::black_box(program.evaluate(&Environment).unwrap()),
            expr::Value::amount(Quantity::new(Money::ONE, Sym(1)), 2)
        );
    }
    assert_eq!(region.change().allocations, 0);
}
