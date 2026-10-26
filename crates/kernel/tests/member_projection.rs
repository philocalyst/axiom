use axiom_kernel::{
    ledger::{Place, PostingCause},
    provenance::SourceTemplate,
    *,
};
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn snapshot(name: &str, text: &str, at: &str) -> Snapshot {
    let s = Snapshot::new(vec![Source::new(format!("{name}.ax"), text)], day(at));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    s
}
fn balance(s: &Snapshot, name: &str) -> Money {
    s.run()
        .balance(s.book().names().get(name).unwrap(), s.book().base(), s.at())
}
const MEMBER: &str = include_str!("fixtures/member-projection/member.ax");
#[test]
fn a_member_role_stands_at_the_occurrence_holding_and_keeps_its_source() {
    let s = snapshot("member", MEMBER, "2026-01-31");
    assert_eq!(balance(&s, "joint"), Money::from(4950));
    let (book, run) = (s.book(), s.run());
    let irs = book.names().get("irs").unwrap();
    let joint = book.names().get("joint").unwrap();
    let leg = run
        .postings
        .iter()
        .find(|p| p.to == Place::Account(irs))
        .unwrap();
    assert_eq!(leg.from, Place::Account(joint));
    assert_eq!(leg.outgoing(run).known().unwrap().value, Money::from(50));
    assert!(matches!(leg.cause, PostingCause::Derived(_)));
    assert_eq!(leg.day, day("2026-01-15"));
    // Authored rule templates are date-independent; the posting owns runtime time.
    assert_eq!(run.source_day(book, leg.provenance), Some(leg.day));
    let Some(SourceTemplate::RuleStep { step, .. }) = run.source_template(book, leg.provenance)
    else {
        panic!("derived role keeps its authored rule step")
    };
    let Instruction::Derive(flow) = &step.kind else {
        panic!("original derive instruction")
    };
    assert_eq!(book.expression_text(flow.amount), "1% of amount");
    let headers: Vec<_> = run
        .postings
        .iter()
        .filter(|p| p.to == Place::Account(joint))
        .collect();
    assert_eq!(headers.len(), 1);
    assert_eq!(
        headers[0].outgoing(run).known().unwrap().value,
        Money::from(5000)
    );
    assert!(run.claims.is_empty());
}
#[test]
fn explicit_parties_and_accounts_keep_their_identity() {
    for (name, text, want) in [
        (
            "direct-account",
            include_str!("fixtures/member-projection/direct-account.ax"),
            4950,
        ),
        (
            "literal-party",
            include_str!("fixtures/member-projection/literal-party.ax"),
            5000,
        ),
        (
            "explicit-holding",
            include_str!("fixtures/member-projection/explicit-holding.ax"),
            5000,
        ),
    ] {
        let s = snapshot(name, text, "2026-01-31");
        assert_eq!(balance(&s, "joint"), Money::from(want));
        if name == "explicit-holding" {
            assert_eq!(balance(&s, "reserve"), Money::from(50));
        }
        assert!(s.run().claims.is_empty());
    }
}
#[test]
fn transitive_members_project_but_outsiders_and_sibling_groups_do_not() {
    for (name, text, want) in [
        (
            "transitive",
            include_str!("fixtures/member-projection/transitive.ax"),
            4950,
        ),
        (
            "outsider",
            include_str!("fixtures/member-projection/outsider.ax"),
            5000,
        ),
        (
            "sibling",
            include_str!("fixtures/member-projection/sibling.ax"),
            5000,
        ),
    ] {
        let s = snapshot(name, text, "2026-01-31");
        assert_eq!(balance(&s, "joint"), Money::from(want));
        assert!(s.run().claims.is_empty());
    }
}
#[test]
fn departure_changes_only_the_later_role_projection() {
    let s = snapshot(
        "dated",
        include_str!("fixtures/member-projection/dated.ax"),
        "2026-02-28",
    );
    assert_eq!(balance(&s, "joint"), Money::from(9950));
    let book = s.book();
    let irs = Place::Account(book.names().get("irs").unwrap());
    let joint = Place::Account(book.names().get("joint").unwrap());
    let acme = Place::Account(book.names().get("acme").unwrap());
    let postings: Vec<_> = s
        .run()
        .postings
        .iter()
        .map(|p| {
            (
                p.day,
                p.from,
                p.to,
                p.outgoing(s.run()).known().unwrap().value,
            )
        })
        .collect();
    assert_eq!(
        postings,
        [
            (day("2026-01-15"), acme, joint, Money::from(5000)),
            (day("2026-01-15"), joint, irs, Money::from(50)),
            (day("2026-02-15"), acme, joint, Money::from(5000))
        ]
    );
    assert!(s.run().claims.is_empty());
    assert!(s.run().diagnostics.is_empty());
    println!("DATED_RUN {:?}", s.run());
}
#[test]
fn membership_closure_and_legal_containment_share_dated_ancestry() {
    let text = include_str!("fixtures/member-projection/closure.ax");
    let s = snapshot("closure", text, "2026-02-01");
    let book = s.book();
    let index = book.governance();
    let family = book.names().get("family").unwrap();
    let other = book.names().get("other").unwrap();
    let branch = book.names().get("branch").unwrap();
    let jo = book.names().get("jo").unwrap();
    let checking = book.names().get("checking").unwrap();
    let early = day("2026-01-19");
    let late = day("2026-01-20");
    assert!(index.is_member_of(jo, jo, late));
    assert!(index.is_member_of(jo, family, early));
    assert!(!index.is_member_of(jo, family, late));
    assert!(index.is_member_of(jo, other, late));
    assert!(!index.is_member_of(branch, other, late));
    assert!(!index.is_member_of(other, family, late));
    assert!(book.contains(family, checking, early));
    assert!(!book.contains(family, checking, late));
    assert!(book.contains(other, checking, late));
    assert!(book.contains(checking, checking, late));
}
#[test]
fn rejected_cycles_are_reflexive_reachable_and_bounded_for_unrelated_targets() {
    let s = Snapshot::new(
        vec![Source::new(
            "cycle.ax",
            "use std\nentity a : household\n  member b\nentity b : household\n  member a\nentity outside : household\naccount checking\n  owner a\n",
        )],
        day("2026-01-31"),
    );
    assert!(s.run().diagnostics.iter().any(|d| d.code == Code::Cycle));
    let book = s.book();
    let index = book.governance();
    let a = book.names().get("a").unwrap();
    let b = book.names().get("b").unwrap();
    let outside = book.names().get("outside").unwrap();
    let checking = book.names().get("checking").unwrap();
    assert!(index.is_member_of(a, a, s.at()));
    assert!(index.is_member_of(a, b, s.at()));
    assert!(index.is_member_of(b, a, s.at()));
    assert!(!index.is_member_of(a, outside, s.at()));
    assert!(!index.is_member_of(outside, a, s.at()));
    assert!(!book.contains(outside, checking, s.at()));
}
