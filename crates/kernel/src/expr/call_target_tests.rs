use super::*;
#[test]
fn targets_keep_original_name_spans_and_compact_node_layout() {
    for (source, name, expected) in [
        ("1 + abs(3)", "abs", CallTarget::Builtin(Builtin::Abs)),
        ("abs[year]", "abs", CallTarget::Indexed),
        (
            "total(in,year)",
            "total",
            CallTarget::Builtin(Builtin::Total),
        ),
        ("total[year]", "total", CallTarget::Indexed),
        ("peak[year]", "peak", CallTarget::Indexed),
        ("vendor(2)", "vendor", CallTarget::Named),
    ] {
        let program = Program::compile(source).unwrap();
        let Node::Call {
            name: span, target, ..
        } = program
            .nodes
            .iter()
            .find(|node| matches!(node, Node::Call { .. }))
            .unwrap()
        else {
            unreachable!()
        };
        assert_eq!(&program.source[span.range()], name);
        assert_eq!(span.start as usize, source.find(name).unwrap());
        assert_eq!(*target, expected);
    }
    assert!(size_of::<CallTarget>() <= 2);
    assert_eq!(
        size_of::<Node>(),
        if cfg!(target_pointer_width = "64") {
            40
        } else {
            32
        }
    );
}
