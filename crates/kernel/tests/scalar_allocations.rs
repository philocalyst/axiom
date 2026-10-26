use axiom_kernel::*;
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;
struct Environment;
impl expr::Environment for Environment {
    fn lookup(
        &self,
        name: &str,
        _role: axiom_kernel::expr::NameRole,
    ) -> Result<Option<expr::Value>, expr::Error> {
        if name == "USD" {
            Ok(Some(expr::Value::unit_value(Sym(1), 2)))
        } else {
            Ok(None)
        }
    }
    fn call(
        &self,
        _: axiom_kernel::expr::Callee<'_>,
        _: &[expr::Value],
    ) -> Result<expr::Value, expr::Error> {
        Err(expr::Error::Type("no function"))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        Some(Sym(1))
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
#[test]
fn exact_scalar_and_ordinary_amount_evaluation_allocate_nothing() {
    let scalar = expr::Program::compile("1/3 + 1/3 + 1/3").unwrap();
    let amount = expr::Program::compile("1 USD * 1/3 * 3").unwrap();
    let region = stats_alloc::Region::new(GLOBAL);
    for _ in 0..1000 {
        assert_eq!(
            std::hint::black_box(scalar.evaluate(&Environment).unwrap()),
            expr::Value::scalar(1)
        );
        assert_eq!(
            std::hint::black_box(amount.evaluate(&Environment).unwrap())
                .money()
                .unwrap(),
            scalar::decimal("0.99").unwrap()
        );
    }
    assert_eq!(region.change().allocations, 0);
}
