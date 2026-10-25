use axiom_kernel::*;
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    )
}
fn tally(snapshot: &Snapshot, owner: &str, line: &str) -> Money {
    snapshot
        .run()
        .tally(
            snapshot.book().names().get(owner).unwrap(),
            snapshot.book().names().get(line).unwrap(),
            2026,
        )
        .unwrap()
}
#[test]
fn open_allocates_each_canonical_claim_to_exact_terminal_owners() {
    for (source, me, jordan) in [
        (
            include_str!("fixtures/open-claims/claim-open.ax"),
            Money::from(60),
            Money::from(40),
        ),
        (
            include_str!("fixtures/open-claims/claim-open-cents.ax"),
            Money::new(2, 2),
            Money::ZERO,
        ),
        (
            include_str!("fixtures/open-claims/claim-open-partial.ax"),
            Money::from(36),
            Money::from(24),
        ),
        (
            include_str!("fixtures/open-claims/claim-open-payable.ax"),
            Money::from(60),
            Money::from(40),
        ),
        (
            include_str!("fixtures/open-claims/claim-open-both.ax"),
            Money::from(120),
            Money::from(80),
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(tally(&s, "me", "me-open-count"), me);
        assert_eq!(tally(&s, "jordan", "jordan-open-count"), jordan);
        assert_eq!(tally(&s, "studio", "studio-open-count"), Money::ZERO);
    }
}
#[test]
fn open_reads_a_legal_claim_holder_without_an_unrelated_bank_account() {
    let source = include_str!("fixtures/open-claims/claim-open.ax")
        .replace("account checking\n  owner studio\n", "");
    let s = snapshot(&source);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(tally(&s, "me", "me-open-count"), Money::from(60));
    assert_eq!(tally(&s, "jordan", "jordan-open-count"), Money::from(40));
}
#[test]
fn open_requires_an_authored_exact_code_even_when_a_law_never_fires() {
    for argument in ["^bill*", "\"bill\"", "1", "", "^bill, ^other"] {
        let s = snapshot(&format!(
            "base USD\nentity me\n  law inspect\n    each year\n    count open({argument}) as observed\n"
        ));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::Syntax),
            "{argument}: {:?}",
            s.book().diagnostics()
        );
    }
}
#[test]
fn open_converts_and_rounds_each_matching_parcel_before_summing() {
    for (source, expected) in [
        (include_str!("fixtures/open-claims/fx.ax"), Money::from(200)),
        (
            include_str!("fixtures/open-claims/fx-per-parcel.ax"),
            Money::ZERO,
        ),
        (
            include_str!("fixtures/open-claims/unknown-code.ax"),
            Money::ZERO,
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(tally(&s, "me", "observed"), expected);
    }
}

#[test]
fn open_follows_carried_codes_without_assigning_codes_to_plain_cash() {
    for (source, expected) in [
        (include_str!("fixtures/open-claims/plain-cash-funded.ax"), 0),
        (include_str!("fixtures/open-claims/carried-claim.ax"), 100),
        (include_str!("fixtures/open-claims/relieved-claim.ax"), 60),
        (
            include_str!("fixtures/open-claims/returned-settlement.ax"),
            60,
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(tally(&s, "me", "invoice-open"), Money::from(expected));
        assert_eq!(tally(&s, "me", "fund-open"), Money::ZERO);
        assert_eq!(tally(&s, "me", "move-open"), Money::ZERO);
    }
}

#[test]
fn open_returns_the_exact_legal_owners_currency() {
    let s = snapshot(include_str!("fixtures/open-claims/owner-currency.ax"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(tally(&s, "me", "observed"), Money::from(100));
}
