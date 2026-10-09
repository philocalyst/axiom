use axiom_core::{Day, FileId, Id};
use axiom_model::{BinOp, Effect, Law, NodeId, Op, Owner, Shape, Source, Stand, StepKind, Trigger, Value, Var, build};
use axiom_syntax::{Folder, parse};

#[test]
fn journal_codes_are_interned_when_records_are_lowered() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\n2026-01-01 checking -> ? 1 USD ^wire-code\n2026-01-02 ^event-code settled\n2026-01-03 checking -> checking 1 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(book.codes.iter().any(|(_, code)| book.name(*code) == "wire-code"));
    assert_eq!(book.name(book.events[0].code), "event-code");
    let (flow_id, flow) = book.flows.iter().next().unwrap();
    assert!(book.touching[flow.from].contains(&flow_id));
    assert!(book.touching[flow.to].contains(&flow_id));
    assert_record_indices(&book);
}

#[test]
fn opening_records_a_whole_asset_with_basis_and_acquisition_day() {
    let path = "journal/2026/01.ax";
    let text = "\
base USD
commodity USD
kind property : thing
asset condo : property
opening 2026-01-01
  condo basis 402_000 USD since 2024-02-20
";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let asset = book.asset("condo").unwrap();
    let (_, flow) = book.flows.iter().next().unwrap();
    assert_eq!(flow.to, book.assets[asset].place);
    assert_eq!(flow.arrive, axiom_model::Amount::new(axiom_core::Qty(1), book.assets[asset].unit));
    assert_eq!(flow.mode, axiom_model::Mode::Opening);
    let detail = &book.details[flow.detail.unwrap()];
    assert_eq!(detail.basis, Some(axiom_core::Qty(402_000)));
    assert_eq!(detail.since, Some(Day::from_ymd(2024, 2, 20).unwrap()));
    assert_record_indices(&book);
}

#[test]
fn opening_claims_create_typed_tabs_with_due_dates() {
    let path = "journal/2026/01.ax";
    let text = "\
base USD
commodity USD
kind person : entity
entity jo : person
opening 2026-01-01
  jo owes me 600 USD due 2026-01-20 ^loan
";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.txns.len(), 2);
    let (_, flow) = book.flows.iter().next().unwrap();
    assert_eq!(flow.mode, axiom_model::Mode::Opening);
    let jo = book.entity("jo").unwrap();
    assert_eq!(book.places[flow.to].role, axiom_model::Role::Tab(jo));
    assert!(book.is_claim(flow.to), "claim tabs retain their built-in trait");
    assert_eq!(book.name(book.codes[flow.header_codes.start()]), "loan");
    let detail = &book.details[flow.detail.unwrap()];
    assert_eq!(detail.due, Some(Day::from_ymd(2026, 1, 20).unwrap()));
    assert_record_indices(&book);
}

#[test]
fn a_claim_writeoff_targets_all_items_of_its_unique_prior_transaction() {
    let path = "journal/2025/12.ax";
    let text = "\
base USD
commodity USD
kind person : entity
entity me : person
entity delta-rugs : person
2025-12-01 delta-rugs owes me due 2025-12-31 ^inv-2025-d1
  2_000 USD
  1_800 USD
2025-12-15 ^inv-2025-d1 waived \"not collected under the cash method\"
";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.txns.len(), 1);
    assert_eq!(book.claim_changes.len(), 1);
    let change = book.claim_changes[0];
    assert_eq!(change.day, Day::from_ymd(2025, 12, 15).unwrap());
    assert_eq!(change.target, Id::new(0));
    assert_eq!(change.action, axiom_model::journal::ClaimChangeAction::WriteOff);
    assert_eq!(book.text(change.description.unwrap()), "not collected under the cash method");
    let flows = &book.flows[book.txns[change.target].flows];
    assert_eq!(flows.len(), 2, "the event targets the whole itemized invoice transaction");
    assert!(flows.iter().all(|flow| {
        matches!(book.places[flow.from].role, axiom_model::Role::Tab(_))
            || matches!(book.places[flow.to].role, axiom_model::Role::Tab(_))
    }));
    assert_record_indices(&book);
}

#[test]
fn invalid_claim_writeoffs_do_not_append_events_or_money_flows() {
    let path = "journal/2025/12.ax";
    let cases = [
        ("base USD\ncommodity USD\n2025-12-15 ^missing waived\n", "unknown-claim-reference"),
        (
            "base USD\ncommodity USD\n2025-12-01 checking -> ? 5 USD ^cash\n2025-12-15 ^cash waived\nentity me\n  checking : asset\n",
            "claim-writeoff-target",
        ),
    ];
    for (text, expected) in cases {
        let (file, syntax) = parse(FileId(0), text, Folder::of(path));
        assert!(syntax.is_empty(), "{syntax:?}");
        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == expected),
            "expected {expected}, got {diagnostics:?}"
        );
        assert!(book.claim_changes.is_empty());
    }
}

#[test]
fn commodity_payers_get_distinct_issuer_places_and_nearest_pays_provenance() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose dividend\npurpose interest\nkind fund : commodity\n  pays dividend\nkind bond-fund : fund\n  pays interest\ncommodity VTI : fund\ncommodity BND : fund\ncommodity QQQ : bond-fund\nentity alice : entity\n  assets/fidelity : asset\n    owner alice\nentity employer : entity\n2026-01-01 fidelity <- VTI      10 USD\n2026-01-02 fidelity <- BND      20 USD\n2026-01-03 fidelity <- QQQ      30 USD\n2026-01-04 fidelity <- employer 40 USD\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let vti = book.commodity("VTI").unwrap();
    let bnd = book.commodity("BND").unwrap();
    let qqq = book.commodity("QQQ").unwrap();
    let vti_place = book.issuer_place(vti).unwrap();
    let bnd_place = book.issuer_place(bnd).unwrap();
    let qqq_place = book.issuer_place(qqq).unwrap();
    assert_ne!(vti_place, bnd_place);
    assert_eq!(book.places[vti_place].role, axiom_model::Role::Issuer(vti));
    assert_eq!(book.places[bnd_place].role, axiom_model::Role::Issuer(bnd));
    assert_eq!(book.places[qqq_place].role, axiom_model::Role::Issuer(qqq));

    let dividend = book.purpose("dividend").unwrap();
    let interest = book.purpose("interest").unwrap();
    let flows: Vec<_> = book.flows.iter().map(|(_, flow)| flow).collect();
    let dividend_source = book.kind("fund").unwrap();
    let interest_source = book.kind("bond-fund").unwrap();
    let alice = book.entity("alice").unwrap();
    assert_eq!(flows[0].from, vti_place);
    assert_eq!(flows[0].owner, alice);
    assert_eq!(flows[0].purpose.unwrap().purpose, dividend);
    assert_eq!(flows[0].purpose.unwrap().source, axiom_model::Provenance::Commodity(dividend_source));
    assert_eq!(flows[1].from, bnd_place);
    assert_eq!(flows[1].owner, alice);
    assert_eq!(flows[1].purpose.unwrap().purpose, dividend);
    assert_eq!(flows[1].purpose.unwrap().source, axiom_model::Provenance::Commodity(dividend_source));
    assert_eq!(flows[2].from, qqq_place);
    assert_eq!(flows[2].owner, alice);
    assert_eq!(flows[2].purpose.unwrap().purpose, interest);
    assert_eq!(flows[2].purpose.unwrap().source, axiom_model::Provenance::Commodity(interest_source));
    assert_eq!(flows[3].owner, alice, "an outside payer's owner does not override the receiving account owner");
    assert_record_indices(&book);
}

#[test]
fn an_explicit_purpose_outranks_a_commodity_issuer_rule() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose dividend\npurpose interest\nkind fund : commodity\n  pays dividend\ncommodity VTI : fund\n2026-01-01 fidelity <- VTI 10 USD #interest\nentity me\n  assets/fidelity : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "first match wins, so nothing disagrees: {diagnostics:?}");
    let purpose = book.flows.iter().next().unwrap().1.purpose.unwrap();
    assert_eq!(
        (purpose.purpose, purpose.source),
        (book.purpose("interest").unwrap(), axiom_model::Provenance::Written)
    );
}

#[test]
fn party_kinds_classify_incoming_and_outgoing_flows() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose groceries\nkind payroll-agency : entity\n  purpose wages\nkind grocer-kind : entity\n  purpose groceries\nentity acme : payroll-agency\nentity grocer : grocer-kind\nentity designer : entity\n  purpose groceries\n2026-01-01 checking <- acme     4_600 USD\n2026-01-02 checking -> grocer   85 USD\n2026-01-03 checking -> designer 90 USD\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let wages = book.purpose("wages").unwrap();
    let groceries = book.purpose("groceries").unwrap();
    let flows: Vec<_> = book.flows.iter().map(|(_, flow)| flow).collect();
    assert_eq!(flows[0].purpose.unwrap().purpose, wages);
    assert_eq!(flows[0].purpose.unwrap().source, axiom_model::Provenance::Party(book.kind("payroll-agency").unwrap()));
    assert_eq!(flows[1].purpose.unwrap().purpose, groceries);
    assert_eq!(flows[1].purpose.unwrap().source, axiom_model::Provenance::Party(book.kind("grocer-kind").unwrap()));
    assert_eq!(flows[2].purpose.unwrap().purpose, groceries);
    assert_eq!(flows[2].purpose.unwrap().source, axiom_model::Provenance::Entity(book.entity("designer").unwrap()));
}

#[test]
fn written_purchase_object_refines_unqualified_party_kind_purpose() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose purchase\nkind retailer : entity\n  purpose purchase\nentity store : retailer\nkind property : thing\nasset laptop : property\n2026-01-01 checking -> store 1_200 USD #purchase of laptop\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let purpose = book.flows.iter().next().unwrap().1.purpose.unwrap();
    assert_eq!(purpose.purpose, book.purpose("purchase").unwrap());
    assert_eq!(purpose.of, Some(axiom_model::Object::Asset(book.asset("laptop").unwrap())));
}

#[test]
fn written_ancestor_purpose_agrees_with_party_kind_refinement() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose tax-paid\npurpose german-income-tax : tax-paid\nkind tax-authority : entity\n  purpose german-income-tax\nentity wa-dor : tax-authority\n2026-01-01 checking -> wa-dor 180 USD #tax-paid\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let purpose = book.flows.iter().next().unwrap().1.purpose.unwrap();
    assert_eq!(purpose.purpose, book.purpose("tax-paid").unwrap());
    assert_eq!(purpose.source, axiom_model::Provenance::Written);
}

#[test]
fn sibling_purposes_of_one_rank_still_disagree_under_the_same_root() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose salary : wages\npurpose honoraria : wages\nentity employer : entity\n  purpose salary\nentity agency : entity\n  purpose honoraria\n2026-01-01 employer -> agency 1_000 USD\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    let problem = diagnostics.iter().find(|diagnostic| diagnostic.code == "purpose-disagreement").unwrap();
    assert_eq!(problem.labels.len(), 3, "both parties and the flow");
    assert!(book.flows.is_empty(), "two parties of one rank that name unrelated purposes classify nothing");
}

#[test]
fn a_party_outranks_its_kind_and_the_written_purpose_outranks_both() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose salary : wages\npurpose tax-paid\npurpose groceries\nkind payroll-agency : entity\n  pays wages\nentity acme : payroll-agency\nentity wa-dor : entity\n  purpose tax-paid\n2026-01-01 acme -> wa-dor 180 USD\n2026-01-02 acme -> wa-dor 20 USD #groceries\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let purposes: Vec<_> = book.flows.iter().map(|(_, flow)| flow.purpose.unwrap()).collect();
    let acme_kind = book.kind("payroll-agency").unwrap();
    assert_eq!(purposes[0].purpose, book.purpose("tax-paid").unwrap());
    assert_eq!(purposes[0].source, axiom_model::Provenance::Entity(book.entity("wa-dor").unwrap()));
    assert_ne!(purposes[0].source, axiom_model::Provenance::Party(acme_kind), "the party's own purpose wins");
    assert_eq!(purposes[1].purpose, book.purpose("groceries").unwrap());
    assert_eq!(purposes[1].source, axiom_model::Provenance::Written);
}

#[test]
fn account_takes_maps_the_source_purpose_on_incoming_flows() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose pretax-deferral\nkind payroll-agency : entity\n  purpose wages\nkind retirement-account : asset\n  takes pretax-deferral from wages\nentity acme : payroll-agency\n2026-01-01 retirement <- acme 400 USD\nentity me\n  retirement : retirement-account\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let flow = book.flows.iter().next().unwrap().1;
    assert_eq!(flow.purpose.unwrap().purpose, book.purpose("pretax-deferral").unwrap());
    assert_eq!(
        flow.purpose.unwrap().source,
        axiom_model::Provenance::Account(book.kind("retirement-account").unwrap())
    );
}

#[test]
fn contract_templates_use_the_same_party_and_account_purpose_rules() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose pretax-deferral\nkind payroll-agency : entity\n  purpose wages\nkind retirement-account : asset\n  takes pretax-deferral from wages\nentity acme : payroll-agency\ncontract deferral with acme\n  400 USD monthly on 1 into retirement\n  from 2026-01-01\nentity me\n  retirement : retirement-account\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[book.contract("deferral").unwrap()];
    let terms = contract.terms.as_ref().unwrap();
    let purpose = terms.template[0].header.flow.purpose.unwrap();
    assert_eq!(purpose.purpose, book.purpose("pretax-deferral").unwrap());
    assert_eq!(purpose.source, axiom_model::Provenance::Account(book.kind("retirement-account").unwrap()));
}

#[test]
fn a_written_purpose_outranks_a_party_kind() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose groceries\npurpose interest\nkind payroll-agency : entity\n  purpose wages\nentity acme : payroll-agency\n2026-01-01 checking <- acme 400 USD #interest\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let purpose = book.flows.iter().next().unwrap().1.purpose.unwrap();
    assert_eq!(
        (purpose.purpose, purpose.source),
        (book.purpose("interest").unwrap(), axiom_model::Provenance::Written)
    );
}

#[test]
fn a_promises_purpose_outranks_its_party_kind_and_a_written_leg_outranks_the_promise() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose bonus\npurpose tax-paid\nkind payroll-agency : entity\n  pays wages\nentity acme : payroll-agency\ncontract pay with acme\n  400 USD monthly on 1 into checking\n  #bonus\n  from 2026-01-01\n  -> checking 100 USD #tax-paid\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let template = &book.contracts[book.contract("pay").unwrap()].terms.as_ref().unwrap().template[0];
    let contract = book.contract("pay").unwrap();
    let header = template.header.flow.purpose.unwrap();
    assert_eq!(
        (header.purpose, header.source),
        (book.purpose("bonus").unwrap(), axiom_model::Provenance::Contract(contract))
    );
    let leg = template.legs[0].flow.purpose.unwrap();
    assert_eq!((leg.purpose, leg.source), (book.purpose("tax-paid").unwrap(), axiom_model::Provenance::Written));
}

#[test]
fn an_account_take_rewrites_what_the_ends_said_and_never_what_the_line_wrote() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\npurpose wages\npurpose pretax-deferral\nkind payroll-agency : entity\n  purpose wages\nkind retirement-account : asset\n  takes pretax-deferral from wages\nentity acme : payroll-agency\n2026-01-01 retirement <- acme 400 USD\n2026-01-02 retirement <- acme 400 USD #wages\nentity me\n  retirement : retirement-account\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let purposes: Vec<_> = book.flows.iter().map(|(_, flow)| flow.purpose.unwrap()).collect();
    let kind = book.kind("retirement-account").unwrap();
    assert_eq!(
        (purposes[0].purpose, purposes[0].source),
        (book.purpose("pretax-deferral").unwrap(), axiom_model::Provenance::Account(kind))
    );
    assert_eq!(
        (purposes[1].purpose, purposes[1].source),
        (book.purpose("wages").unwrap(), axiom_model::Provenance::Written)
    );
}

#[test]
fn quoted_unit_price_records_both_typed_flow_quantities() {
    let path = "journal/2026/01.ax";
    for text in [
        "base USD\ncommodity USD\n  precision 2\nkind fund : commodity\ncommodity VTI : fund\n2026-01-01 checking -> brokerage 7 VTI @ 285.70 USD\n2026-01-02 checking 1_999.90 USD -> brokerage 7 VTI @ 285.70 USD\nentity me\n  assets/checking : asset\n  assets/brokerage : asset\n",
        "base USD\ncommodity USD\n  precision 2\nkind fund : commodity\ncommodity VTI : fund\n2026-01-01 checking -> brokerage 7 VTI @ 285.70 USD\n2026-01-02 checking -> brokerage 7 VTI @ 285.70 USD\nentity me\n  assets/checking : asset\n  assets/brokerage : asset\n",
    ] {
        let (file, syntax) = parse(FileId(0), text, Folder::of(path));
        // The line with both amounts is the v4 spelling, and says so once.
        assert!(syntax.iter().all(|found| found.code == "v4-syntax"), "{syntax:?}");

        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(diagnostics.iter().all(|found| found.code == "v4-syntax"), "{diagnostics:?}");
        let flows: Vec<_> = book.flows.iter().map(|(_, flow)| flow).collect();
        let flow = flows[0];
        let vti = book.commodity("VTI").unwrap();
        let usd = book.commodity("USD").unwrap();
        assert_eq!(flow.out, axiom_model::Amount::new(axiom_core::Qty(199_990), usd));
        assert_eq!(flow.arrive, axiom_model::Amount::new(axiom_core::Qty(7), vti));
        assert_eq!(flows[1].out, flow.out);
        assert_eq!(flows[1].arrive, flow.arrive);
    }
}

#[test]
fn quoted_unit_price_rejects_disagreeing_explicit_amounts() {
    let path = "journal/2026/01.ax";
    for text in [
        "base USD\ncommodity USD\n  precision 2\nkind fund : commodity\ncommodity VTI : fund\n2026-01-01 checking 1_999.90 USD -> brokerage 7 VTI @ 285.70 USD\n2026-01-02 checking 2_000.00 USD -> brokerage 7 VTI @ 285.70 USD\nentity me\n  assets/checking : asset\n  assets/brokerage : asset\n",
        "base USD\ncommodity USD\n  precision 2\nkind fund : commodity\ncommodity VTI : fund\n2026-01-01 checking              -> brokerage 7 VTI @ 285.70 USD\n2026-01-02 checking 2_000.00 USD -> brokerage 7 VTI @ 285.70 USD\nentity me\n  assets/checking : asset\n  assets/brokerage : asset\n",
    ] {
        let (file, syntax) = parse(FileId(0), text, Folder::of(path));
        // Two amounts and a price are the one way to disagree, so both texts are the v4 spelling.
        assert!(syntax.iter().all(|found| found.code == "v4-syntax"), "{syntax:?}");

        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "price-disagrees"), "{diagnostics:?}");
        assert_eq!(book.flows.len(), 1, "the invalid priced transaction is rolled back atomically");
    }
}

#[test]
fn commodity_without_pays_cannot_be_used_as_a_party() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity VTI\n2026-01-01 fidelity <- VTI 10 USD\nentity me\n  assets/fidelity : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (_, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "commodity-endpoint"), "{diagnostics:?}");
}

#[test]
fn syntax_rejects_split_flow_legs_under_a_claim() {
    let path = "journal/2026/01.ax";
    let text = "\
base USD
commodity USD
2026-01-02 borrower owes lender 100 USD
  checking -> seller 20 USD
";
    let (_file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(
        syntax.iter().any(|diagnostic| diagnostic.code == "expected-amount"),
        "a claim body cannot silently parse as a transfer leg: {syntax:?}"
    );
}

#[test]
fn asset_basis_statement_records_one_new_parcel() {
    let path = "journal/2026/01.ax";
    let text = "\
base USD
commodity USD
kind property : thing
asset condo : property
2026-01-02 condo basis 402_000 USD since 2025-12-01
";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let asset = book.asset("condo").unwrap();
    let (_, flow) = book.flows.iter().next().unwrap();
    assert_eq!(flow.from, book.entities[book.roots.unknown].place.unwrap());
    assert_eq!(flow.to, book.assets[asset].place);
    assert_eq!(flow.arrive, axiom_model::Amount::new(axiom_core::Qty(1), book.assets[asset].unit));
    assert_eq!(flow.mode, axiom_model::Mode::Actual);
    let detail = &book.details[flow.detail.unwrap()];
    assert_eq!(detail.basis, Some(axiom_core::Qty(402_000)));
    assert_eq!(detail.since, Some(Day::from_ymd(2025, 12, 1).unwrap()));
    assert_record_indices(&book);
}

#[test]
fn against_resolves_a_unique_earlier_transaction_for_flows_and_measures() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\ncommodity HR\n2026-01-01 checking -> ? 10 USD ^invoice\n2026-01-02 checking -> ? 3 USD against ^invoice\n2026-01-03 me worked 5 HR against ^invoice\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let referenced = &book.details[book.flows[Id::new(1)].detail.unwrap()];
    assert_eq!(referenced.against, Some(Id::new(0)));
    assert_eq!(book.measures[Id::new(0)].against, Some(Id::new(0)));
}

#[test]
fn against_rejects_unknown_and_ambiguous_transaction_codes() {
    let cases = [
        ("2026-01-01 checking -> ? 3 USD against ^missing\n", "unknown-against"),
        (
            "2026-01-01 checking -> ? 1 USD ^invoice\n2026-01-02 checking -> ? 2 USD ^invoice\n2026-01-03 checking -> ? 3 USD against ^invoice\n",
            "ambiguous-against",
        ),
    ];
    for (records, expected) in cases {
        let path = "journal/2026/01.ax";
        let text = format!("base USD\ncommodity USD\n{records}entity me\n  assets/checking : asset");
        let (file, syntax) = parse(FileId(0), &text, Folder::of(path));
        assert!(syntax.is_empty(), "{syntax:?}");
        let (_, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == expected),
            "expected {expected}, got {diagnostics:?}"
        );
        if expected == "ambiguous-against" {
            let diagnostic = diagnostics.iter().find(|diagnostic| diagnostic.code == expected).unwrap();
            assert_eq!(diagnostic.labels.len(), 3, "{diagnostic:?}");
            assert!(diagnostic.labels[1].text.contains("matching transaction"));
            assert!(diagnostic.labels[2].text.contains("matching transaction"));
        }
    }
}

#[test]
fn malformed_journal_text_returns_diagnostics_without_panicking() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\n2026-01-01 checking -> ? 1 USD ^still-lowerable ^\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(!syntax.is_empty(), "the malformed trailing code needs a syntax diagnostic");
    let (book, _diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(book.txns.len() <= 1);
}

#[test]
fn computed_contract_terms_use_the_native_amount_grammar() {
    let text = "base USD\ncommodity USD\ncommodity VTI\nentity p\ncontract c with p\n  12% of 100 USD monthly from checking\n  buy VTI for 3/4 of 100 USD monthly from checking\n  + 5% of 100 USD\n  due 5d else + 2% of 100 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of("contracts.ax"));
    assert!(syntax.is_empty(), "{syntax:?}");
    assert_eq!(file.items.len(), 7, "the native amount grammar also keeps the explicit party and owner declarations");
    let (book, diagnostics) = build(&[Source { path: "contracts.ax", file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    assert!(!contract.terms.as_ref().unwrap().program.nodes.is_empty());
    assert!(!contract.standing.as_ref().unwrap().program.nodes.is_empty());
}

/// The laws a contract's own lines abbreviate: `also` and `share` are named for what they abbreviate.
fn laws_named<'b>(book: &'b axiom_model::Book<'_>, contract: Id<axiom_model::Contract>, name: &str) -> Vec<&'b Law> {
    let owner = Owner::Contract(contract);
    book.laws.iter().map(|(_, law)| law).filter(|law| law.owner == owner && book.name(law.name) == name).collect()
}

/// What the one `derive` step of a law makes, and the node that says how much.
fn derive_of(law: &Law) -> (Id<axiom_model::Derived>, NodeId) {
    let [step] = &law.steps[..] else { panic!("one step: {:?}", law.steps) };
    let StepKind::Effect(Effect::Derive { template, amount }) = step.kind else { panic!("a derive step") };
    (template, amount)
}

#[test]
fn a_contracts_also_is_the_law_that_derives_for_its_occurrences() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\ncommodity VTI\nentity p\ncontract c with p\n  5 USD monthly from checking\n  buy VTI for 10 USD monthly from checking\n  also -> savings 2 * amount / 2 ^match\nentity me\n  assets/checking : asset\n  assets/savings : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract_id = book.contract("c").unwrap();
    let contract = &book.contracts[contract_id];
    assert_eq!(contract.terms.as_ref().unwrap().grace, None);
    assert_eq!(contract.standing.as_ref().unwrap().grace, None);

    let laws = laws_named(&book, contract_id, "also");
    let [law] = laws[..] else { panic!("one law for the one line: {}", laws.len()) };
    assert_eq!(law.trigger, Trigger::Flow, "an `also` is `on flow`");
    assert_eq!(contract.laws.len(), 1, "the contract knows it");
    assert!(law.derives());
    let (template, amount) = derive_of(law);
    let derived = &book.derived[template];
    assert_eq!(derived.shape, Shape::Flow { from: Stand::Flow, to: Stand::At(book.place("assets/savings").unwrap()) });
    assert_eq!(book.name(book.codes[derived.codes.start()]), "match");
    assert!(law.nodes.len() > amount.index(), "the amount is a node of the law");
}

#[test]
fn an_also_with_a_when_is_a_law_that_derives_only_where_it_holds() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nentity p\ncontract c with p\n  500 USD monthly from checking\n  also + 5% of amount when value(amount, USD) > 100 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");
    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let laws = laws_named(&book, book.contract("c").unwrap(), "also");
    let [law] = laws[..] else { panic!("one law") };
    let [when, derive] = &law.steps[..] else { panic!("a `when`, then the derive: {:?}", law.steps) };
    assert!(matches!(when.kind, StepKind::When(_)) && matches!(derive.kind, StepKind::Effect(Effect::Derive { .. })));
}

#[test]
fn contract_area_is_the_typed_denominator_for_measured_shares() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\ncommodity SQFT : measure\nkind person : entity\nentity greystar : person\nentity studio : person\n  assets/studio-bank : asset\n    owner studio\ncontract flat with greystar\n  2_900 USD monthly from checking\n  area 1_000 SQFT\n  share 120 SQFT for studio\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    assert!(contract.area.is_some(), "contract retains its typed area");
    let laws = laws_named(&book, Id::new(0), "share");
    let [law] = laws[..] else { panic!("one law for the one share: {}", laws.len()) };
    let (template, amount) = derive_of(law);
    let derived = &book.derived[template];
    assert_eq!(derived.shape, Shape::Item(axiom_model::Sign::Carve), "a share is carved out of the header");
    assert_eq!(derived.owner, book.entity("studio").ok(), "and borne by the studio");
    assert!(derived.makes_flow(), "so it is a flow of its own, for what the header is");
    let Op::Bin(BinOp::Mul, rate, of) = law.nodes[amount].op else { panic!("a rate of the amount") };
    assert_eq!(law.nodes[rate].op, Op::Const(Value::Num(axiom_core::Ratio::new(3, 25).unwrap())), "120 of 1,000");
    assert_eq!(law.nodes[of].op, Op::Var(Var::Amount));
}

#[test]
fn a_share_for_a_party_is_made_as_a_flow_it_bears_and_the_book_is_told_it_owes_nothing_yet() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nkind person : entity\nentity greystar : person\nentity ben : person\ncontract flat with greystar\n  2_900 USD monthly from checking\n  share 1/3 for ben\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");
    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    let codes: Vec<_> = diagnostics.iter().map(|diagnostic| diagnostic.code.as_ref()).collect();
    assert_eq!(codes, ["contract-share-party"], "{diagnostics:?}");
    assert!(diagnostics[0].help.iter().any(|help| help.text.contains("ben owes me")), "{diagnostics:?}");
    assert_eq!(laws_named(&book, Id::new(0), "share").len(), 1, "and the share is made all the same");
}

#[test]
fn contract_area_rejects_zero_measure_before_lowering_the_contract() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\ncommodity SQFT : measure\nkind person : entity\nentity greystar : person\nentity studio : person\ncontract flat with greystar\n  2_900 USD monthly from checking\n  area 0 SQFT\n  share 120 SQFT for studio\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "contract-area-positive"), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    assert!(contract.terms.is_none(), "an invalid area must not produce an active schedule");
    assert!(contract.area.is_none(), "an invalid area must not be retained");
}

#[test]
fn contract_deposit_keeps_its_amount_and_named_holding() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nkind person : entity\nentity me : person\n  checking : asset\n    owner me\n  escrow : asset\n    owner me\nentity dana : person\ncontract lease with dana\n  1_200 USD monthly on 1 into checking\n  from 2025-07-01\n  deposit 2_350 USD into escrow\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    assert_eq!(contract.deposit, Some(axiom_model::Amount::new(axiom_core::Qty(2_350), book.base)));
    assert_eq!(contract.deposit_holding, Some(book.place("escrow").unwrap()));
}

#[test]
fn contract_deposit_defaults_to_its_first_schedule_holding() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nkind person : entity\nentity me : person\n  checking : asset\n    owner me\nentity dana : person\ncontract lease with dana\n  1_200 USD monthly on 1 into checking\n  from 2025-07-01\n  deposit 2_350 USD\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    assert_eq!(contract.deposit, Some(axiom_model::Amount::new(axiom_core::Qty(2_350), book.base)));
    assert_eq!(contract.deposit_holding, Some(book.place("checking").unwrap()));
}

#[test]
fn invalid_contract_deposits_do_not_leave_active_terms() {
    let path = "contracts.ax";
    let cases = [
        ("deposit 0 USD", "contract-deposit-positive"),
        ("deposit 5 USD into dana", "contract-deposit-holding"),
        ("deposit 5 USD\n  deposit 7 USD", "duplicate-deposit"),
    ];
    for (deposit, expected) in cases {
        let text = format!(
            "base USD\ncommodity USD\nkind person : entity\nentity me : person\n  checking : asset\nentity dana : person\ncontract lease with dana\n  1 USD monthly from checking\n  from 2025-07-01\n  {deposit}\n"
        );
        let (file, syntax) = parse(FileId(0), &text, Folder::of(path));
        assert!(syntax.is_empty(), "{syntax:?}");
        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == expected),
            "expected {expected}, got {diagnostics:?}"
        );
        let contract = &book.contracts[Id::new(0)];
        assert!(contract.terms.is_none(), "invalid deposit must not retain a schedule");
        assert!(contract.deposit.is_none());
        assert!(contract.deposit_holding.is_none());
    }
}

#[test]
fn measured_shares_reject_missing_and_mismatched_denominators() {
    for (extra_unit, area, share) in [
        ("", "", "share 120 SQFT for studio"),
        ("commodity SQM : measure\n", "  area 1_000 SQFT\n", "share 120 SQM for studio"),
    ] {
        let path = "contracts.ax";
        let text = format!(
            "base USD\ncommodity USD\ncommodity SQFT : measure\n{extra_unit}kind person : entity\nentity greystar : person\nentity studio : person\ncontract flat with greystar\n  2_900 USD monthly from checking\n{area}  {share}\nentity me\n  assets/checking : asset\n"
        );
        let (file, syntax) = parse(FileId(0), &text, Folder::of(path));
        assert!(syntax.is_empty(), "{syntax:?}");

        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "contract-share-measure"), "{diagnostics:?}");
        let contract = &book.contracts[Id::new(0)];
        assert!(laws_named(&book, Id::new(0), "share").is_empty(), "an invalid measured share must not be retained");
        assert!(contract.terms.is_some(), "and the contract is still lowered");
    }
}

#[test]
fn contract_occurrence_uses_nearest_schedule_after_grace_and_binds_inputs_in_order() {
    let path = "journal/2026/02.ax";
    let text = "base USD\ncommodity USD\nkind person : entity\nentity greystar : person\ncontract flat with greystar\n  2_900 USD monthly on 1 from checking\n  grace 3d\n  input water USD\n2026-02-04 flat\n  -> water = 155 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    let contract_id = book.contract("flat").unwrap();
    let contract = &book.contracts[contract_id];
    let due_window = axiom_core::Days::new(
        axiom_core::Day::from_ymd(2026, 1, 31).unwrap(),
        axiom_core::Day::from_ymd(2026, 2, 6).unwrap(),
    )
    .unwrap();
    assert_eq!(contract.terms.as_ref().unwrap().grace, Some(axiom_core::Span::days(3)));
    let terms = contract.terms.as_ref().unwrap();
    assert_eq!(contract.days.first(), axiom_core::Day::MIN, "a schedule counts from the contract's first day");
    assert_eq!(terms.every, axiom_model::Cadence::Every(axiom_core::Span::months(1)));
    assert_eq!(terms.on.as_ref(), &[axiom_model::On::MonthDay(1)]);
    assert_eq!(
        axiom_core::calendar::due(terms.every, &terms.on, contract.days.first(), due_window).collect::<Vec<_>>(),
        [axiom_core::Day::from_ymd(2026, 2, 1).unwrap()]
    );
    let schedule = book.promises.schedule(contract_id, axiom_model::ScheduleKind::Regular).unwrap();
    assert_eq!(schedule.days(due_window).collect::<Vec<_>>(), [axiom_core::Day::from_ymd(2026, 2, 1).unwrap()]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let txn = book.txns.iter().find(|(_, txn)| txn.contract.is_some()).unwrap();
    assert_eq!(txn.1.contract, Some(contract_id));
    assert_eq!(txn.1.contract_schedule, Some(axiom_model::ScheduleKind::Regular));
    assert_eq!(txn.1.day, axiom_core::Day::from_ymd(2026, 2, 4).unwrap());
    let occurrence = &book.written_occurrences[txn.1.occurrence.expect("sparse written occurrence identity")];
    assert_eq!(occurrence.due, axiom_core::Day::from_ymd(2026, 2, 1).unwrap());
    assert_eq!(occurrence.schedule, axiom_model::ScheduleKind::Regular);
    assert_eq!(txn.1.flows.len(), 0, "the occurrence marker does not invent actual flows");
    assert_eq!(
        book.txn_inputs(txn.0),
        &[Some(axiom_model::Amount::new(axiom_core::Qty(155), book.commodity("USD").unwrap(),))]
    );
}

#[test]
fn a_written_flow_can_fall_outside_its_recognition_period() {
    let path = "journal/2025/12.ax";
    let text = "base USD\ncommodity USD\nkind person : entity\nentity insurer : person\n2025-12-12 checking -> insurer 1_140 USD for 2026\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let flow = &book.flows[Id::new(0)];
    assert_eq!(flow.day, Day::from_ymd(2025, 12, 12).unwrap());
    assert_eq!(flow.recognized.first(), Day::from_ymd(2026, 1, 1).unwrap());
    assert_eq!(flow.recognized.last(), Day::from_ymd(2026, 12, 31).unwrap());
}

#[test]
fn equally_near_regular_and_standing_occurrences_are_ambiguous() {
    let path = "journal/2026/02.ax";
    let text = "base USD\ncommodity USD\ncommodity VTI\nkind person : entity\nentity broker : person\ncontract invest with broker\n  50 USD monthly on 1 from checking\n  buy VTI for 500 USD monthly on 1 from checking\n2026-02-01 invest\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (_book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "ambiguous-contract-occurrence"), "{diagnostics:?}");
}

#[test]
fn a_written_contract_amount_keeps_its_due_identity_and_tail() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\nentity landlord\ncontract rent with landlord\n  2_900 USD monthly on 1 from checking\n2026-01-01 rent 3_000 USD ^paid \"January rent\"\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let txn = &book.txns[Id::new(0)];
    let occurrence = &book.written_occurrences[txn.occurrence.unwrap()];
    assert_eq!(occurrence.due, Day::from_ymd(2026, 1, 1).unwrap());
    assert_eq!(occurrence.schedule, axiom_model::ScheduleKind::Regular);
    let usd = book.commodity("USD").unwrap();
    assert_eq!(
        occurrence.amount,
        Some(axiom_model::Expr::Literal(axiom_model::Amount::new(axiom_core::Qty(3_000), usd)))
    );
    assert!(occurrence.program.is_none());
    assert_eq!(book.name(book.codes[txn.codes.start()]), "paid");
    assert_eq!(book.text(occurrence.tail.description.unwrap()), "January rent");
}

#[test]
fn a_computed_buy_occurrence_keeps_a_typed_amount_root() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\n  precision 2\ncommodity VTI\nentity broker\ncontract invest with broker\n  buy VTI for 500 USD monthly on 1 from checking\n2026-01-01 invest 12% of 100 VTI\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let txn = &book.txns[Id::new(0)];
    let occurrence = &book.written_occurrences[txn.occurrence.unwrap()];
    assert!(matches!(occurrence.amount, Some(axiom_model::Expr::Computed(_))));
    let program = occurrence.program.unwrap();
    let root = match occurrence.amount.unwrap() {
        axiom_model::Expr::Computed(root) => root,
        _ => unreachable!(),
    };
    assert!((root.index() as usize) < book.journal_programs[program].nodes.len());
}

#[test]
fn computed_balance_assertions_keep_a_sparse_typed_program() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\n2026-01-31 checking = 50% of 100 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.assertion_programs.len(), 1);
    let assertion = &book.asserts[0];
    assert!(matches!(
        assertion.subject,
        axiom_model::law::Subject::Place(place) if place == assertion.place
    ));
    let Some((program, root)) = assertion.computed else {
        panic!("the computed amount should retain a program root");
    };
    assert_eq!(assertion.amount.unit, book.base);
    assert!(book.assertion_programs[program].nodes[root].typed_ty().is_some());
    assert_record_indices(&book);
}

#[test]
fn computed_asset_assertions_compile_with_asset_fields() {
    let path = "journal/2026/01.ax";
    let text = "\
base USD
commodity USD
kind property : thing
asset condo : property
2026-01-31 condo = 50% of self.cost
";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let assertion = &book.asserts[0];
    assert!(matches!(assertion.subject, axiom_model::law::Subject::Asset(_)));
    let Some((program, root)) = assertion.computed else {
        panic!("the computed amount should retain a program root");
    };
    assert!(matches!(book.assertion_programs[program].nodes[root].typed_ty(), Some(axiom_model::law::Ty::Amount(_))));
}

#[test]
fn filed_returns_keep_reported_tallies_and_events() {
    let (system_file, system_errors) = parse(FileId(1), "system us\ncurrency USD\n", Folder::of("systems/us.ax"));
    assert!(system_errors.is_empty(), "{system_errors:?}");
    let path = "journal/2026/04.ax";
    let (file, syntax) = parse(
        FileId(0),
        "base USD\ncommodity USD\n2026-04-15 us filed 2025\n  wages 124_200 USD\n  tax-withheld 11_952 USD\n2026-04-16 ^check-1041 settled\n",
        Folder::of(path),
    );
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[
        Source { path: "systems/us.ax", file: system_file, embedded: false },
        Source { path, file, embedded: false },
    ]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.filed.len(), 1);
    let filed = &book.filed[0];
    assert_eq!(filed.year, 2025);
    assert_eq!(filed.lines.len(), 2);
    assert_eq!(book.name(filed.lines[0].0), "wages");
    assert_eq!(filed.lines[0].1.qty.0, 124_200);
    assert_eq!(book.events.len(), 1);
    assert_eq!(book.name(book.events[0].code), "check-1041");
    assert_eq!(book.events[0].state, axiom_syntax::EventState::Settled);
}

#[test]
fn contract_waivers_and_endings_paint_timeline_and_bound_occurrences() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\nentity carrier\ncontract phone with carrier\n  100 USD monthly on 1 from checking\n2026-01-15 phone waived until 2026-02-15 ^pause \"pause\"\n2026-02-20 phone ends\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    let waived = Day::from_ymd(2026, 1, 20).unwrap();
    let restored = Day::from_ymd(2026, 2, 16).unwrap();
    assert!(contract.waiver_on(waived).is_some());
    assert!(contract.waiver_on(restored).is_none());
    assert_eq!(contract.days.last(), Day::from_ymd(2026, 2, 20).unwrap());
    assert!(contract.ended.is_some());
    assert_eq!(book.name(contract.waiver_on(waived).unwrap().code.unwrap()), "pause");
    assert_eq!(book.endings.len(), 1);
    assert_eq!(book.endings[0].day, Day::from_ymd(2026, 2, 20).unwrap());
    assert_eq!(book.endings[0].target, axiom_model::journal::EndTarget::Contract(Id::new(0)));
}

#[test]
fn end_events_retain_codes_and_descriptions() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\nkind property : thing\nasset condo : property\n2026-01-15 checking ends ^closed \"retired\"\n2026-01-20 condo ends ^disposed \"given away\"\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(book.endings.len(), 2);
    let ending = book.endings[0];
    assert_eq!(ending.target, axiom_model::journal::EndTarget::Place(book.place("checking").unwrap()));
    assert_eq!(book.name(book.codes[ending.codes.start()]), "closed");
    assert_eq!(book.text(ending.description.unwrap()), "retired");
    let disposal = book.endings[1];
    assert_eq!(disposal.target, axiom_model::journal::EndTarget::Asset(book.asset("condo").unwrap()));
    assert_eq!(book.name(book.codes[disposal.codes.start()]), "disposed");
    assert_eq!(book.text(disposal.description.unwrap()), "given away");
    assert!(book.flows.is_empty(), "an ending does not invent a monetary flow");
}

#[test]
fn rejected_waiver_and_early_end_do_not_change_contract_terms() {
    let path = "journal/2026/01.ax";
    let cases = [
        (
            "base USD\ncommodity USD\nentity carrier\ncontract phone with carrier\n  100 USD monthly from checking\n  from 2026-01-01\n2026-01-15 phone waived ^one ^two\nentity me\n  checking : asset\n",
            "duplicate-waiver-code",
        ),
        (
            "base USD\ncommodity USD\nentity carrier\ncontract phone with carrier\n  100 USD monthly from checking\n  from 2026-01-01\n2025-12-31 phone ends\nentity me\n  checking : asset\n",
            "end-before-contract",
        ),
    ];
    for (text, expected) in cases {
        let (file, syntax) = parse(FileId(0), text, Folder::of(path));
        assert!(syntax.is_empty(), "{syntax:?}");
        let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
        assert!(
            diagnostics.iter().any(|diagnostic| diagnostic.code == expected),
            "expected {expected}, got {diagnostics:?}"
        );
        let contract = &book.contracts[Id::new(0)];
        assert_eq!(contract.days.first(), Day::from_ymd(2026, 1, 1).unwrap(), "{expected}: {diagnostics:#?}");
        assert_eq!(contract.days.last(), Day::MAX);
        assert!(contract.waiver_on(Day::from_ymd(2026, 1, 15).unwrap()).is_none());
        assert!(contract.ended.is_none());
        assert!(book.endings.is_empty());
    }
}

#[test]
fn a_written_occurrence_replaces_matching_legs_and_adds_typed_items() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\nentity landlord\nentity water-company\ncontract flat with landlord\n  2_900 USD monthly on 1 from checking\n  -> water-company 100 USD\n  from 2026-01-01\n2026-01-01 flat 3_000 USD\n  -> water-company 200 USD\n  + 25 USD \"usage fee\" ^fee\nentity me\n  checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let txn = &book.txns[Id::new(0)];
    let occurrence = &book.written_occurrences[txn.occurrence.unwrap()];
    assert_eq!(occurrence.groups.len(), 1);
    let overlay = occurrence.groups[0].as_ref().expect("the occurrence replaces template group 0");
    assert_eq!(overlay.legs.len(), 1);
    assert_eq!(overlay.template_legs.as_ref(), [Some(0)], "the lowerer keeps the resolved template slot");
    let usd = book.commodity("USD").unwrap();
    assert_eq!(
        overlay.legs[0].part,
        axiom_model::Part::Of(axiom_model::Quantity::Amount(axiom_model::Expr::Literal(axiom_model::Amount::new(
            axiom_core::Qty(200),
            usd
        )))),
    );
    assert_eq!(overlay.items.len(), 1);
    assert_eq!(overlay.items[0].sign, axiom_model::Sign::Add);
    assert_eq!(
        overlay.items[0].amount,
        axiom_model::Cut::Of(axiom_model::Expr::Literal(axiom_model::Amount::new(axiom_core::Qty(25), usd)))
    );
    assert_eq!(txn.flows.len(), 2, "override offsets point into the occurrence transaction");
    assert_eq!(book.name(book.codes[txn.codes.start()]), "fee");
}

#[test]
fn contract_percentage_leg_is_a_relative_header_quantity() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\n  precision 2\nentity lumen\ncontract job with lumen\n  4_600 USD twice monthly on 15, last into checking\n  -> retirement 6%\nentity me\n  assets/checking : asset\n  assets/retirement : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    let terms = contract.terms.as_ref().unwrap();
    assert_eq!(terms.template[0].header.flow.payee, Some(contract.party));
    let leg = &terms.template[0].legs[0];
    let employer = book.entity("lumen").unwrap();
    let retirement = book.place("assets/retirement").unwrap();
    assert_eq!(leg.flow.from, book.entities[employer].place.unwrap());
    assert_eq!(leg.flow.to, retirement);
    assert_eq!(leg.flow.payee, Some(contract.party));
    assert_eq!(leg.part, axiom_model::Part::Share(axiom_core::Ratio::percent(6, 0).unwrap()));
    assert!(terms.program.nodes.is_empty(), "a literal percent needs no expression program");
}

#[test]
fn a_written_occurrence_can_add_a_new_recipient_leg_to_a_split_template() {
    let path = "journal/2026/01.ax";
    let text = "base USD\ncommodity USD\nkind employer : entity\nkind tax-authority : entity\nentity lumen : employer\nentity irs : tax-authority\ncontract job with lumen\n  4_600 USD monthly on 15 into checking\n  -> retirement 6%\n2026-01-15 job\n  -> retirement 276 USD\n  -> irs        498 USD\nentity me\n  assets/checking : asset\n  assets/retirement : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let employer = book.entity("lumen").unwrap();
    let retirement = book.place("assets/retirement").unwrap();
    let irs = book.entity("irs").unwrap();
    let irs_place = book.entities[irs].place.unwrap();
    let txn = &book.txns[Id::new(0)];
    let written = &book.written_occurrences[txn.occurrence.unwrap()];
    assert_eq!(written.groups.len(), 1);
    let group = written.groups[0].as_ref().expect("the occurrence replaces template group 0");
    assert_eq!(group.legs.len(), 2);
    assert_eq!(group.template_legs.as_ref(), [Some(0), None], "only the new recipient has no template slot");
    let flows: Vec<_> = txn.flows.ids().map(|id| &book.flows[id]).collect();
    assert_eq!(flows.len(), 2);
    assert_eq!((flows[0].from, flows[0].to), (book.entities[employer].place.unwrap(), retirement));
    assert_eq!((flows[1].from, flows[1].to), (book.entities[employer].place.unwrap(), irs_place));
    assert_eq!(flows[0].out.qty, axiom_core::Qty(276));
    assert_eq!(flows[1].out.qty, axiom_core::Qty(498));
}

#[test]
fn contract_loan_retains_principal_asset_debt_and_initial_rate() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nkind property : thing\nasset condo : property\nentity rocket\ncontract mortgage with rocket\n  loan 320_000 USD on 2024-02-20 at 5.875% over 30y for condo\n    prepay recasts\n  monthly on 1 from checking\n2024-02-20 mortgage\n2026-01-31 mortgage = 300_000 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let contract = &book.contracts[Id::new(0)];
    let loan = contract.loan.expect("the loan declaration is retained");
    assert_eq!(loan.principal, axiom_model::Amount::new(axiom_core::Qty(320_000), book.base));
    assert_eq!(loan.on, Day::from_ymd(2024, 2, 20).unwrap());
    assert_eq!(loan.term, axiom_core::Span::months(360));
    assert_eq!(loan.asset, book.asset("condo"));
    assert_eq!(book.places[loan.debt].class, axiom_model::Class::Debt);
    assert_eq!(loan.prepay, axiom_model::Prepay::Recasts);
    assert_eq!(book.asserts.len(), 1);
    assert_eq!(book.asserts[0].place, loan.debt);
    assert!(matches!(
        book.asserts[0].subject,
        axiom_model::law::Subject::Place(place) if place == loan.debt
    ));
    let txn = &book.txns[Id::new(0)];
    assert!(
        std::mem::size_of::<axiom_model::journal::Txn>() <= 96,
        "ordinary transaction records should remain compact"
    );
    assert_eq!(txn.loan_origin(), Some(Id::new(0)));
    assert!(!txn.is_end());
    assert_eq!(txn.contract, Some(Id::new(0)));
    assert_eq!(txn.contract_schedule, None);
    assert_eq!(txn.occurrence, None);
    let flow = &book.flows[txn.flows.start()];
    assert_eq!(flow.from, loan.debt);
    assert_eq!(flow.to, book.place("assets/checking").unwrap());
    assert_eq!(flow.out, loan.principal);
    assert_eq!(flow.arrive, loan.principal);
    assert_eq!(flow.owner, book.roots.me);
    assert_eq!(flow.payee, Some(book.entity("rocket").unwrap()));
    assert!(matches!(
        flow.origin,
        axiom_model::journal::Origin::Occurrence(contract) if contract == Id::new(0)
    ));
    let terms = contract.terms.as_ref().unwrap();
    assert_eq!(terms.rate, Some(axiom_core::Ratio::percent(5_875, 3).unwrap()));
    assert!(matches!(terms.template[0].header.out, axiom_model::Quantity::Derived));
}

#[test]
fn contract_loan_retains_typed_index_reset_limits() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nparam sofr\n  2026 5%\nentity rocket\ncontract mortgage with rocket\n  loan 320_000 USD on 2024-02-20 at 5.875% over 30y\n    resets 1y from 2029-03-01 to sofr + 2.5% cap 2% life 5%\n  monthly on 1 from checking\n2024-02-20 mortgage\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let reset = book.contracts[Id::new(0)].loan.unwrap().resets.unwrap();
    assert_eq!(reset.every, axiom_core::Span::months(12));
    assert_eq!(reset.from, Day::from_ymd(2029, 3, 1).unwrap());
    assert_eq!(book.name(book.params[reset.index].name), "sofr");
    assert_eq!(reset.margin, axiom_core::Ratio::percent(25, 1).unwrap());
    assert_eq!(reset.cap, Some(axiom_core::Ratio::percent(2, 0).unwrap()));
    assert_eq!(reset.life, Some(axiom_core::Ratio::percent(5, 0).unwrap()));
}

#[test]
fn invalid_loan_reset_does_not_create_a_partial_contract() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nparam sofr\n  2026 5%\nentity rocket\ncontract mortgage with rocket\n  loan 320_000 USD on 2024-02-20 at 5.875% over 30y\n    resets 1y from 2029-03-01 to sofr + 2.5% cap 2% cap 3%\n  monthly on 1 from checking\n2024-02-20 mortgage\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert!(diagnostics.iter().any(|diagnostic| diagnostic.code == "contract-loan-resets"), "{diagnostics:?}");
    assert!(book.contracts[Id::new(0)].loan.is_none());
    assert!(book.flows.is_empty(), "invalid loan terms cannot lower origination flows");
}

#[test]
fn loan_origination_rejects_a_second_amount_without_partial_flows() {
    let path = "contracts.ax";
    let text = "base USD\ncommodity USD\nkind property : thing\nasset condo : property\nentity rocket\ncontract mortgage with rocket\n  loan 320_000 USD on 2024-02-20 at 5.875% over 30y for condo\n  monthly on 1 from checking\n2024-02-20 mortgage 10 USD\nentity me\n  assets/checking : asset\n";
    let (file, syntax) = parse(FileId(0), text, Folder::of(path));
    assert!(syntax.is_empty(), "{syntax:?}");

    let (book, diagnostics) = build(&[Source { path, file, embedded: false }]);
    assert_eq!(
        diagnostics.iter().map(|diagnostic| diagnostic.code.clone()).collect::<Vec<_>>(),
        ["loan-origination-shape"]
    );
    assert!(book.txns.is_empty());
    assert!(book.flows.is_empty());
}

fn assert_record_indices(book: &axiom_model::book::Book<'_>) {
    for (txn_id, txn) in book.txns.iter() {
        let first = txn.flows.start().index();
        let end = first + txn.flows.len() as usize;
        assert!(end <= book.flows.len(), "transaction {txn_id:?} exceeds the flow arena");
        for flow_id in txn.flows.ids() {
            assert_eq!(book.flows[flow_id].txn, txn_id);
        }

        let Some(program_id) = txn.program else {
            continue;
        };
        let program = &book.journal_programs[program_id];
        let local_flow = |offset: u32| assert!(offset < txn.flows.len());
        for root in program.roots.iter() {
            local_flow(root.flow);
            for node in [root.out, root.arrive, root.basis].into_iter().flatten() {
                assert!(program.nodes[node].typed_ty().is_some());
            }
        }
        for group in program.group.iter() {
            if let axiom_model::Heading::Flow(header) = group.header {
                local_flow(header);
            }
            for leg in group.legs.iter() {
                local_flow(leg.flow);
            }
            for item in group.items.iter() {
                if let Some(flow) = item.flow {
                    local_flow(flow);
                }
                if let axiom_model::Cut::Of(axiom_model::Expr::Computed(root)) = item.amount {
                    assert!(program.nodes[root].typed_ty().is_some());
                }
            }
        }
    }

    for (place, ids) in book.touching.iter() {
        assert!(ids.windows(2).all(|pair| pair[0].index() <= pair[1].index()));
        for &flow_id in ids {
            let flow = &book.flows[flow_id];
            assert!(flow.from == place || flow.to == place);
        }
    }
    for (flow_id, flow) in book.flows.iter() {
        assert_eq!(book.touching[flow.from].iter().filter(|&&id| id == flow_id).count(), 1);
        if flow.from != flow.to {
            assert_eq!(book.touching[flow.to].iter().filter(|&&id| id == flow_id).count(), 1);
        }
    }
}

/// What `build` says about a ledger that has `tail` after a contract, an account, a unit of work and an entity.
fn rejections(tail: &str) -> (Vec<String>, Vec<String>) {
    let path = "journal/2026/01.ax";
    let head = "base USD\ncommodity USD\ncommodity HR\nentity carrier\nentity me\n  checking : asset\ncontract phone with carrier\n  100 USD monthly from checking\n  from 2026-01-01\n";
    let text = format!("{head}{tail}");
    let (file, syntax) = parse(FileId(0), &text, Folder::of(path));
    let (_, diagnostics) = build(&[Source { path, file, embedded: false }]);
    let codes = |diagnostics: &[axiom_core::Diagnostic]| diagnostics.iter().map(|d| d.code.to_string()).collect();
    (codes(&syntax), codes(&diagnostics))
}

#[test]
fn the_parser_keeps_out_of_the_model_what_the_model_does_not_check_again() {
    // The parser takes one description and one `until` per statement, and only the clauses a verb means something
    // to; a statement that breaks either is not passed on, so the model has nothing to say about it.
    let refused = [
        ("2026-01-15 phone waived \"a\" \"b\"\n", "duplicate-clause"),
        ("2026-01-15 phone waived until 2026-02-01 until 2026-03-01\n", "duplicate-clause"),
        ("2025-12-01 checking -> ? 5 USD ^cash\n2025-12-15 ^cash waived \"a\" \"b\"\n", "duplicate-clause"),
        ("2026-01-15 phone ends \"a\" \"b\"\n", "duplicate-clause"),
        ("2026-01-15 phone ends via checking\n", "clause-not-taken"),
        ("2026-01-15 phone waived for 2025\n", "clause-not-taken"),
        ("2026-01-15 checking = 5 USD for me\n", "clause-not-taken"),
        ("2026-01-15 checking = 5 USD #food\n", "clause-not-taken"),
    ];
    for (tail, expected) in refused {
        let (syntax, model) = rejections(tail);
        assert_eq!(syntax, [expected], "{tail}");
        assert!(model.is_empty(), "{tail}: {model:?}");
    }
}

#[test]
fn a_period_on_a_measure_and_an_until_on_a_line_of_an_occurrence_get_the_parsers_blessing_and_the_models_refusal() {
    // These two the parser lets through (a measure takes `for`, and a line under a statement is a statement's
    // scope), so the model is the one that says no.
    let (syntax, model) = rejections("2026-01-15 me worked 5 HR for 2025\n");
    assert!(syntax.is_empty(), "{syntax:?}");
    assert_eq!(model, ["measure-tail"]);

    let occurrence = "2026-01-01 phone 100 USD\n  -> checking 100 USD until 2026-03-01\n";
    let (syntax, model) = rejections(occurrence);
    assert!(syntax.is_empty(), "{syntax:?}");
    assert!(model.contains(&"until-position".to_string()), "{model:?}");
}
