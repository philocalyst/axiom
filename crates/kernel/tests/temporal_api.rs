use axiom_kernel::{Sym, expr::*};
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct Inner {
    calls: RefCell<Vec<(u32, TemporalFunction, i64)>>,
}
impl Environment for Inner {
    fn lookup(&self, _: &str, _: NameRole) -> Result<Option<Value>, Error> {
        Ok(None)
    }
    fn call(&self, _: axiom_kernel::expr::Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        Err(Error::Type("unexpected eager call"))
    }
    fn temporal(
        &self,
        read: TemporalRead<'_, '_>,
        current: Result<Value, Error>,
    ) -> Result<Value, Error> {
        let value = current?.integer()?;
        self.calls
            .borrow_mut()
            .push((read.call(), read.function(), value));
        Ok(Value::scalar(match read.function() {
            TemporalFunction::Low => value.min(3),
            TemporalFunction::Peak => value.max(5),
            TemporalFunction::Days => value,
        }))
    }
    fn symbol(&self, _: &str) -> Option<Sym> {
        None
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}
struct Bound<'a> {
    inner: &'a Inner,
    node: u32,
    value: Result<Value, Error>,
    reads: Cell<usize>,
}
impl Environment for Bound<'_> {
    fn lookup(&self, text: &str, role: NameRole) -> Result<Option<Value>, Error> {
        self.inner.lookup(text, role)
    }
    fn bound(&self, node: u32) -> Option<Result<Value, Error>> {
        (node == self.node).then(|| {
            self.reads.set(self.reads.get() + 1);
            self.value.clone()
        })
    }
    fn call(&self, callee: axiom_kernel::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
        self.inner.call(callee, args)
    }
    fn temporal(
        &self,
        read: TemporalRead<'_, '_>,
        current: Result<Value, Error>,
    ) -> Result<Value, Error> {
        self.inner.temporal(read, current)
    }
    fn symbol_name(&self, symbol: Sym) -> Option<&str> {
        self.inner.symbol_name(symbol)
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.inner.symbol(text)
    }
    fn is_a(&self, a: Sym, b: Sym) -> bool {
        self.inner.is_a(a, b)
    }
}
#[test]
fn current_root_uses_actual_wrapper_and_nested_call_identity() {
    let program = Program::compile("peak(low(water, month), year)").unwrap();
    let view = program.view();
    let reads: Vec<_> = view.temporal_reads().collect();
    assert_eq!(reads.len(), 2);
    assert_ne!(reads[0].call(), reads[1].call());
    assert_eq!(reads[0].window(), TemporalWindow::Month);
    assert_eq!(reads[1].window(), TemporalWindow::Year);
    let inner = Inner::default();
    let bound = Bound {
        inner: &inner,
        node: reads[0].root(),
        value: Ok(Value::scalar(7)),
        reads: Cell::new(0),
    };
    assert_eq!(program.evaluate(&bound).unwrap().integer().unwrap(), 5);
    assert_eq!(
        bound.reads.get(),
        1,
        "the current operand is evaluated exactly once through the wrapper"
    );
    assert_eq!(
        *inner.calls.borrow(),
        vec![
            (reads[0].call(), TemporalFunction::Low, 7),
            (reads[1].call(), TemporalFunction::Peak, 3)
        ]
    );
}
#[test]
fn unselected_branch_never_reads_or_dispatches_a_temporal_root() {
    let program = Program::compile("if 1 == 2 then peak(water, year) else 4").unwrap();
    let view = program.view();
    let read = view.temporal_reads().next().unwrap();
    let inner = Inner::default();
    let bound = Bound {
        inner: &inner,
        node: read.root(),
        value: Err(Error::Type("missing input")),
        reads: Cell::new(0),
    };
    assert_eq!(program.evaluate(&bound).unwrap().integer().unwrap(), 4);
    assert_eq!(bound.reads.get(), 0);
    assert!(inner.calls.borrow().is_empty());
}
#[test]
fn current_binding_error_is_preserved_by_history_delegation() {
    let program = Program::compile("peak(water, year)").unwrap();
    let view = program.view();
    let read = view.temporal_reads().next().unwrap();
    let inner = Inner::default();
    let bound = Bound {
        inner: &inner,
        node: read.root(),
        value: Err(Error::Type("missing input")),
        reads: Cell::new(0),
    };
    assert_eq!(program.evaluate(&bound), Err(Error::Type("missing input")));
    assert_eq!(bound.reads.get(), 1);
}
#[test]
fn temporal_shape_is_validated_without_executing_the_law() {
    for source in [
        "peak(1)",
        "low(1,week)",
        "days(1 == 1,\"year\")",
        "peak(1,year,month)",
    ] {
        assert!(Program::compile(source).is_err(), "{source}");
    }
    assert!(
        Program::compile("peak[1,year]").is_ok(),
        "an indexed parameter keeps its own grammar"
    );
}

#[test]
fn direct_residence_counts_borrow_the_actual_receiver_once_without_a_history() {
    struct Facts {
        receivers: Cell<usize>,
        predicates: Cell<usize>,
    }
    impl Environment for Facts {
        fn lookup(&self, text: &str, role: NameRole) -> Result<Option<Value>, Error> {
            if text == "resident" {
                self.receivers.set(self.receivers.get() + 1);
                return Ok(Some(Value::Name(Sym(1))));
            }
            assert_eq!(role, NameRole::System);
            assert_eq!(text, "loc");
            Ok(Some(Value::Name(Sym(2))))
        }
        fn residence(
            &self,
            entity: Value,
            systems: &[Sym],
            window: Option<TemporalWindow>,
        ) -> Result<Value, Error> {
            assert_eq!(entity, Value::Name(Sym(1)));
            assert_eq!(systems, &[Sym(2)]);
            self.predicates.set(self.predicates.get() + 1);
            Ok(if window.is_some() {
                Value::scalar(10)
            } else {
                Value::Bool(true)
            })
        }
        fn call(&self, _: axiom_kernel::expr::Callee<'_>, _: &[Value]) -> Result<Value, Error> {
            panic!("not an eager builtin call")
        }
        fn symbol(&self, _: &str) -> Option<Sym> {
            None
        }
        fn is_a(&self, _: Sym, _: Sym) -> bool {
            false
        }
    }
    let facts = Facts {
        receivers: Cell::new(0),
        predicates: Cell::new(0),
    };
    assert_eq!(
        Program::compile("days(resident.lives is loc, year)")
            .unwrap()
            .evaluate(&facts),
        Ok(Value::scalar(10))
    );
    assert_eq!(facts.receivers.get(), 1);
    assert_eq!(facts.predicates.get(), 1);
    assert_eq!(
        Program::compile("if 1 == 2 then days(resident.lives is loc, year) else 3")
            .unwrap()
            .evaluate(&facts),
        Ok(Value::scalar(3))
    );
    assert_eq!(facts.receivers.get(), 1);
    assert_eq!(facts.predicates.get(), 1);
    assert!(Program::compile("days(resident.lives is \"loc\", year)").is_err());
}
