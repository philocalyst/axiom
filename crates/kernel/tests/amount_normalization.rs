use axiom_kernel::{
    Binding, Code, Mode, Money, Snapshot, Source,
    model::Payment,
    query::{Query, View},
};

const BASE: &str = "base USD\naccount checking\nentity vendor\n";

fn source(prior: &str, body: &str) -> String {
    format!("{BASE}{prior}opening 2026-01-01\n  checking 100 USD\n{body}")
}

fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-31".parse().unwrap(),
    )
}

fn cash(s: &Snapshot) -> Money {
    s.run().balance(
        s.book().names().get("checking").unwrap(),
        s.book().base(),
        s.at(),
    )
}

#[test]
fn closed_expression_intent_and_unit_bindings_ignore_prior_text_interning() {
    for prior in ["", "entity novel\n"] {
        for value in [-1, 0, 1] {
            let expression = format!("if \"novel\" == \"novel\" then {value} USD else 0 USD");
            let text = source(
                prior,
                &format!("2026-01-05 checking -> vendor {expression}\n"),
            );
            let s = snapshot(&text);
            assert!(
                s.book().diagnostics().is_empty(),
                "{:?}",
                s.book().diagnostics()
            );
            assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
            assert_eq!(cash(&s), Money::from(100 - value));
            let event = s.book().events().last().unwrap();
            assert_eq!(event.mode, Mode::Posted);
            assert_eq!(
                event.quantity.map(|q| q.value),
                (value >= 0).then(|| Money::from(value))
            );
            assert!(s.book().expressions().any(|e| e.source() == expression));
            for at in text
                .match_indices("USD")
                .filter(|(at, _)| *at > event.location.span.start as usize)
            {
                let reference = s.book().reference_at(0, at.0 as u32).unwrap();
                assert_eq!(reference.binding(), Some(Binding::Global(s.book().base())));
            }
        }
    }
}

#[test]
fn negative_literal_remains_rejected_while_live_adjustments_keep_their_direction() {
    let literal = snapshot(&source("", "2026-01-05 checking -> vendor -1 USD\n"));
    assert!(
        literal
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::InvalidAmount)
    );
    assert_eq!(cash(&literal), Money::from(100));
    assert!(literal.run().postings.is_empty());
    for body in [
        "2026-01-05 checking -> vendor if checking.balance > 0 USD then -1 USD else 0 USD\n",
        "param adjustment USD\n  2026 -1 USD\n2026-01-05 checking -> vendor adjustment[2026]\n",
    ] {
        let live = snapshot(&source("", body));
        assert!(!live.run().has_errors(), "{:?}", live.run().diagnostics);
        assert_eq!(cash(&live), Money::from(101));
    }
}

#[test]
fn pending_expression_controls_keep_their_mode_and_admission() {
    for prior in ["", "entity novel\n"] {
        for value in [-1, 0, 1] {
            let text = source(
                prior,
                &format!(
                    "2026-01-05 checking -> vendor (if \"novel\" == \"novel\" then {value} USD else 0 USD)\n"
                ),
            );
            let s = snapshot(&text);
            assert!(
                s.book().diagnostics().is_empty(),
                "{:?}",
                s.book().diagnostics()
            );
            assert_eq!(s.book().events().last().unwrap().mode, Mode::Pending);
            assert_eq!(s.run().has_errors(), value <= 0);
            assert_eq!(cash(&s), Money::from(100));
        }
    }
}

#[test]
fn scheduled_expressions_keep_the_original_program_and_signed_adjustments() {
    for prior in ["", "entity novel\n"] {
        for value in [-1, 0, 1] {
            let expression = format!("(if \"novel\" == \"novel\" then {value} USD else 0 USD)");
            let text = source(
                prior,
                &format!(
                    "contract auditplan with vendor\n  {expression} monthly on 5 from checking\n  from 2026-01-01\n2026-01-05 auditplan\n"
                ),
            );
            let s = snapshot(&text);
            assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
            assert_eq!(cash(&s), Money::from(100 - value));
            let contract = s.book().promises().iter().next().unwrap();
            let (_, stream) = s.book().promises().streams(contract).next().unwrap();
            let Payment::Computed(id) = stream.header.payment else {
                panic!("written expressions must stay programs")
            };
            assert_eq!(s.book().expression_text(id), expression);
            assert_eq!(s.run().kept.len(), 1);
        }
    }
}

#[test]
fn normalization_preserves_cold_and_prepared_reports_and_source_metadata() {
    for value in [-1, 0, 1] {
        let text = source(
            "",
            &format!(
                "2026-01-05 checking -> vendor if \"novel\" == \"novel\" then {value} USD else 0 USD ^adjustment\n"
            ),
        );
        let cold = snapshot(&text);
        let prepared = snapshot(&text);
        let _ = cold.run();
        let balance = Query {
            view: View::Balance,
            ..Query::default()
        };
        let a = serde_json::to_value(cold.query(&balance)).unwrap();
        let b = serde_json::to_value(prepared.query(&balance)).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            format!("{:?}", cold.book().events()),
            format!("{:?}", prepared.book().events())
        );
        assert_eq!(
            format!("{:?}", cold.book().references()),
            format!("{:?}", prepared.book().references())
        );
        assert_eq!(
            format!("{:?}", cold.run().source_instances),
            format!("{:?}", prepared.run().source_instances)
        );
    }
}
