use super::*;

fn original_accepts(signature: Signature, count: usize) -> bool {
    count
        >= signature
            .parameters
            .iter()
            .filter(|p| p.cardinality == Cardinality::Required)
            .count()
        && (count <= signature.parameters.len()
            || signature
                .parameters
                .last()
                .is_some_and(|p| p.cardinality == Cardinality::Rest))
}

#[test]
fn arbitrary_descriptor_order_and_rest_position_keep_exact_public_semantics() {
    let kinds = [
        Cardinality::Required,
        Cardinality::Optional,
        Cardinality::Rest,
    ];
    for length in 0..=6 {
        for mut encoding in 0..3usize.pow(length) {
            let mut parameters = Vec::new();
            for _ in 0..length {
                parameters.push(SignatureParameter::new(
                    "operand",
                    Expectation::Any,
                    kinds[encoding % 3],
                ));
                encoding /= 3;
            }
            let signature = Signature {
                name: "custom",
                label: "custom",
                parameters: Box::leak(parameters.into_boxed_slice()),
                documentation: "",
            };
            for count in (0..=9).chain([usize::MAX]) {
                assert_eq!(
                    signature.accepts(count),
                    original_accepts(signature, count),
                    "{signature:?}/{count}"
                );
            }
        }
    }
}

#[test]
fn every_overload_and_deferred_union_matches_the_descriptor_interpreter() {
    for &builtin in Builtin::ALL {
        for overload in [
            Selector::Ordinary,
            Selector::In,
            Selector::Out,
            Selector::Gain,
            Selector::Window,
            Selector::Deferred,
        ] {
            let plan = CallPlan { builtin, overload };
            for count in (0..=9).chain([usize::MAX]) {
                let expected = if overload == Selector::Deferred {
                    builtin.signatures().any(|s| original_accepts(s, count))
                } else {
                    original_accepts(plan.signature(), count)
                };
                assert_eq!(
                    plan.check_arity(count).is_ok(),
                    expected,
                    "{builtin:?}/{count}"
                );
            }
        }
    }
}

#[test]
fn public_signature_acceptance_is_available_in_const_evaluation() {
    const SIGNATURE: Signature = Signature {
        name: "const-custom",
        label: "const-custom",
        documentation: "",
        parameters: &[
            SignatureParameter::new("optional", Expectation::Any, Cardinality::Optional),
            SignatureParameter::new("required", Expectation::Any, Cardinality::Required),
            SignatureParameter::new("rest", Expectation::Any, Cardinality::Rest),
        ],
    };
    const ACCEPTED: [bool; 3] = [
        SIGNATURE.accepts(0),
        SIGNATURE.accepts(1),
        SIGNATURE.accepts(usize::MAX),
    ];
    assert_eq!(ACCEPTED, [false, true, true]);
}
