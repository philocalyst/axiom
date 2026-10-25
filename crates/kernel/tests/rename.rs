use axiom_kernel::*;
const PRELUDE: &str =
    "use std\nentity me : person\nentity acme : org\nkind pension : asset\n  has employer org\n";
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{PRELUDE}{text}"))],
        "2026-03-01".parse().unwrap(),
    )
}
fn at(snapshot: &Snapshot, text: &str) -> Location {
    let start = snapshot.book().sources()[0].text().find(text).unwrap() as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
fn changed(snapshot: &Snapshot, at: Location, name: &str) -> Snapshot {
    let edits = snapshot.rename(at, name).unwrap();
    let sources = snapshot
        .book()
        .sources()
        .iter()
        .enumerate()
        .map(|(file, s)| {
            let edits: Vec<_> = edits
                .iter()
                .filter(|edit| edit.file as usize == file)
                .map(|edit| edit.edit.clone())
                .collect();
            s.with_text(axiom_syntax::apply(s.text(), &edits).unwrap())
        })
        .collect();
    Snapshot::new(sources, snapshot.at())
}
#[test]
fn account_leaf_rename_preserves_prefix_kind_roles_and_field_roots() {
    let s = snapshot(
        "account me/acme/pension\n  law inspect\n    on in\n    require me/pension.balance != empty\nopening 2026-01-01\n  me/pension 10 USD\n",
    );
    let p = at(&s, "pension\n  law");
    assert_eq!(s.prepare_rename(p).unwrap().placeholder, "pension");
    let n = changed(&s, p, "retirement");
    let b = n.book();
    let name = b.resolve_name("me/retirement", None).unwrap().unwrap();
    assert_eq!(b.text(name), "me/acme/retirement");
    assert!(b.is_a(name, "pension"));
    assert_eq!(b.property(name, "employer"), Some("acme"));
    assert!(
        b.sources()[0]
            .text()
            .contains("account me/acme/retirement : pension")
    );
    assert!(b.sources()[0].text().contains("me/retirement.balance"));
    assert_eq!(n.run().balance(name, b.base(), n.at()), Money::from(10));
}
#[test]
fn kind_rename_materializes_implicit_dependencies_without_renaming_account_leaves() {
    let s = snapshot(
        "account me/acme/pension\naccount other : pension\nopening 2026-01-01\n  me/pension 10 USD\n",
    );
    let n = changed(&s, at(&s, "pension : asset"), "retirement");
    let b = n.book();
    assert!(
        b.sources()[0]
            .text()
            .contains("account me/acme/pension : retirement")
    );
    assert!(b.sources()[0].text().contains("account other : retirement"));
    let p = b.resolve_name("me/pension", None).unwrap().unwrap();
    assert!(b.is_a(p, "retirement"));
}
#[test]
fn entity_rename_updates_bound_address_components_and_lexical_roles() {
    let s = snapshot(
        "account me/acme/pension\naccount explicit : pension\n  employer acme\nopening 2026-01-01\n  acme/pension 10 USD\n2026-02-01 explicit now employer acme\n",
    );
    let n = changed(&s, at(&s, "acme : org"), "company");
    let b = n.book();
    assert!(b.sources()[0].text().contains("account me/company/pension"));
    assert!(b.sources()[0].text().contains("company/pension 10 USD"));
    let p = b.resolve_name("me/pension", None).unwrap().unwrap();
    assert_eq!(b.property(p, "employer"), Some("company"));
    let explicit = b.names().get("explicit").unwrap();
    assert!(
        matches!(b.property_at(explicit,"employer",n.at()),Some(PropertyRef::Value(expr::Value::Name(name))) if b.text(name)=="company")
    );
}
#[test]
fn entity_named_family_does_not_rename_schema_words_or_ordered_locals() {
    let s = snapshot(
        "entity family : household\nkind plan : asset\n  has coverage one of family | self-only\naccount family/savings : plan\n  coverage family\n  law inspect\n    on in\n    let family = 1 USD\n    count family as observed\nopening 2026-01-01\n  savings 10 USD\n",
    );
    let n = changed(&s, at(&s, "family : household"), "house");
    let text = n.book().sources()[0].text();
    assert!(text.contains("account house/savings"));
    assert!(text.contains("coverage family"));
    assert!(text.contains("one of family | self-only"));
    assert!(text.contains("let family = 1 USD\n    count family"));
}
#[test]
fn unsafe_captures_collisions_and_reserved_owner_are_rejected() {
    let s = snapshot(
        "account checking : bank\naccount savings : bank\n  law inspect\n    on in\n    let wallet = 1 USD\n    require checking.balance != empty\n",
    );
    assert!(s.rename(at(&s, "checking : bank"), "wallet").is_err());
    assert!(s.rename(at(&s, "checking : bank"), "savings").is_err());
    assert!(s.rename(at(&s, "checking : bank"), "some/other").is_err());
    assert!(s.prepare_rename(at(&s, "me : person")).is_err());
    let s = snapshot(
        "account checking : bank\naccount savings : bank\n  law inspect\n    on in\n    require checking.balance != empty\n    require wallet.balance != empty\n",
    );
    assert!(s.rename(at(&s, "checking : bank"), "wallet").is_err());
}
#[test]
fn caller_dependent_computed_property_is_not_silently_rebound() {
    let s = snapshot(
        "account me/acme/pension\n  dynamic acme\n  law inspect\n    on in\n    let acme = 1 USD\n    count self.dynamic as observed\n",
    );
    assert!(s.prepare_rename(at(&s, "acme : org")).is_err());
}
#[test]
fn entity_word_collisions_cannot_change_dynamic_enumeration_comparisons() {
    let s = snapshot(
        "entity family : household\nkind plan : asset\n  has coverage one of family | self-only\naccount family/savings : plan\n  coverage family\n  law inspect\n    on in\n    require self.coverage == owner\n2026-01-02 savings <- donor 10 USD\n",
    );
    assert!(s.prepare_rename(at(&s, "family : household")).is_err());
}
#[test]
fn contract_endpoints_and_supplied_formula_reads_share_the_component_binding() {
    let s = snapshot(
        "account cash : bank\naccount me/acme/pension\ncontract paycheck with acme\n  100 USD monthly on 1 into cash\n  -> me/pension 10 USD\n  -> cash ...\n  from 2026-01-01\n  also acme -> me/pension 40% of ([me/pension] up to 10% of amount) #contribution\n",
    );
    let n = changed(&s, at(&s, "pension\ncontract"), "retirement");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("-> me/retirement 40% of ([me/retirement]")
    );
    assert!(
        n.book()
            .diagnostics()
            .iter()
            .all(|d| d.severity != Severity::Error),
        "{:?}",
        n.book().diagnostics()
    );
    let a = s.book().resolve_name("me/pension", None).unwrap().unwrap();
    let b = n
        .book()
        .resolve_name("me/retirement", None)
        .unwrap()
        .unwrap();
    assert_eq!(
        s.run().balance(a, s.book().base(), s.at()),
        n.run().balance(b, n.book().base(), n.at())
    );
}
#[test]
fn parameter_keys_and_function_names_are_not_entity_uses() {
    let s = snapshot(
        "entity family : household\nentity min : org\nparam allowance\n  2026 family 10 USD\nkind plan : asset\n  has coverage one of family | self-only\naccount family/cash : plan\n  coverage family\n  law inspect\n    on in\n    require self.coverage == family\n    require min(1, 2) == 1\n",
    );
    // This written comparison selects Entity family, while coverage is a Word.
    assert!(s.rename(at(&s, "family : household"), "house").is_err());
    let n = changed(&s, at(&s, "min : org"), "minimum");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("require min(1, 2) == 1")
    );
}
#[test]
fn one_account_rename_keeps_other_owners_and_bare_kind_names_bound() {
    let s = snapshot(
        "entity jordan : person\nentity bluefin : org\naccount me/acme/pension\n  law inspect\n    on in\n    require self is pension\naccount jordan/bluefin/pension\nopening 2026-01-01\n  me/pension 10 USD\n  jordan/pension 20 USD\n",
    );
    let n = changed(&s, at(&s, "pension\n  law"), "retirement");
    let b = n.book();
    assert!(b.sources()[0].text().contains("require self is pension"));
    assert!(
        b.sources()[0]
            .text()
            .contains("account jordan/bluefin/pension")
    );
    let p = b.resolve_name("jordan/pension", None).unwrap().unwrap();
    assert_eq!(n.run().balance(p, b.base(), n.at()), Money::from(20));
}
#[test]
fn named_period_arguments_keep_their_literal_meaning() {
    let s = snapshot(
        "entity month : org\naccount cash : bank\n  law inspect\n    on in\n    count straight-line(100 USD, 1y, 2026-01-01, month) as observed\n2026-01-02 cash <- donor 1 USD\n",
    );
    let n = changed(&s, at(&s, "month : org"), "calendar");
    assert!(n.book().sources()[0].text().contains("2026-01-01, month)"));
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        n.run()
            .counted(n.book().names().get("observed").unwrap(), 2026)
    );
}
#[test]
fn lexical_names_cannot_turn_prices_into_statements_or_statements_into_prices() {
    let s = snapshot(
        "commodity HOME : commodity\n2026-01-01 HOME = 100 USD\naccount cash : bank\n2026-01-01 cash = 0 USD\n",
    );
    assert!(s.rename(at(&s, "HOME : commodity"), "home").is_err());
    assert!(s.rename(at(&s, "cash : bank"), "CASH").is_err());
    let n = changed(&s, at(&s, "HOME : commodity"), "HOUSE");
    assert_eq!(n.book().events()[0].action, Action::Price);
}
#[test]
fn ordered_alias_initializers_bind_the_value_before_the_new_local() {
    let s = snapshot(
        "account me/acme/pension\n  law inspect\n    on in\n    let acme = acme\n    require acme is org\n2026-01-02 me/pension <- donor 10 USD\n",
    );
    let n = changed(&s, at(&s, "acme : org"), "company");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("let acme = company\n    require acme is org")
    );
    assert!(!n.run().has_errors(), "{:?}", n.run().diagnostics);
}
#[test]
fn trigger_words_are_not_global_entity_references() {
    let s = snapshot(
        "entity in : org\naccount cash : bank\n  law inspect\n    on in\n    count amount as observed\n2026-01-02 cash <- donor 10 USD\n",
    );
    let n = changed(&s, at(&s, "in : org"), "inside");
    assert!(n.book().sources()[0].text().contains("on in\n"));
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        n.run()
            .counted(n.book().names().get("observed").unwrap(), 2026)
    );
}
#[test]
fn reparation_endpoints_and_formula_names_keep_their_distinct_source_spans() {
    let s = snapshot(
        "entity charity : org\naccount cash : bank\n  law inspect\n    on in\n    require amount > 100 USD else owe amount to charity by 2026-12-31 as penalty\n2026-01-02 cash <- donor 10 USD\n",
    );
    let n = changed(&s, at(&s, "charity : org"), "foundation");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("owe amount to foundation")
    );
    assert_eq!(s.run().claims.len(), n.run().claims.len());
    assert!(
        n.run()
            .claims
            .iter()
            .all(|claim| n.book().text(claim.source.creditor) == "foundation")
    );
}
#[test]
fn conditional_bare_balance_and_literal_authored_owner_endpoints_stay_distinct() {
    let s = snapshot(
        "entity balance : org\nentity owner : owner\naccount cash : bank\n  law inspect\n    always\n    require balance != empty\n2026-01-02 cash <- owner 10 USD\n",
    );
    let n = changed(&s, at(&s, "balance : org"), "remainder");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("require balance != empty")
    );
    let n = changed(&s, at(&s, "owner : owner"), "donor");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("cash <- donor 10 USD")
    );
}
#[test]
fn required_role_names_in_kind_laws_are_fields_before_global_entities() {
    let s = snapshot(
        "entity employer : employer\nkind plan : asset\n  has employer org\n  law match\n    on flow\n    derive employer -> owner 1 USD\naccount cash : plan\n  employer acme\n",
    );
    let n = changed(&s, at(&s, "employer : employer"), "sponsor");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("derive employer -> owner 1 USD")
    );
}
#[test]
fn future_schedule_endpoints_are_preserved_even_without_any_historical_position() {
    let s = snapshot(
        "account checking : bank\ncontract tax with irs\n  10 USD yearly on 04-01 from checking #tax\n  from 2026-04-01\n",
    );
    assert!(s.run().positions.is_empty());
    let n = changed(&s, at(&s, "checking : bank"), "wallet");
    assert!(n.book().sources()[0].text().contains("from wallet #tax"));
    assert_eq!(s.book().promises().len(), n.book().promises().len());
    assert!(n.book().promises().iter().all(|promise| {
        n.book()
            .promises()
            .streams(promise)
            .all(|(_, stream)| n.book().text(stream.header.holding) == "wallet")
    }));
}
#[test]
fn bare_budget_purposes_and_opaque_code_patterns_use_their_own_namespaces() {
    let s = snapshot(
        "entity client : client\naccount checking : bank\npurpose journeys : spending\nbudget journeys 10 USD monthly\ncode client\n  on bank\n",
    );
    let n = changed(&s, at(&s, "journeys : spending"), "vacation");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("budget vacation 10 USD")
    );
    let n = changed(&s, at(&s, "client : client"), "customer");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("code client\n  on bank")
    );
}
#[test]
fn same_spelled_implicit_memberships_require_a_separate_semantic_change() {
    let s = snapshot("account cash : bank\nentity gifts : org\n");
    assert!(s.rename(at(&s, "cash : bank"), "wallet").is_err());
    assert!(s.rename(at(&s, "gifts : org"), "presents").is_err());
}
#[test]
fn cardinality_words_remain_literal_when_a_kind_shares_their_spelling() {
    let s = snapshot(
        "kind optional : asset\nkind plan : asset\n  has employer org optional\naccount checking : optional\n",
    );
    let n = changed(&s, at(&s, "optional : asset"), "reserve");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("has employer org optional")
    );
    assert!(
        n.book().sources()[0]
            .text()
            .contains("account checking : reserve")
    );
}

#[test]
fn structural_relations_that_still_evaluate_in_callers_are_guarded() {
    let s = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "use std\nentity family : household\nentity me : person\n  member family\n  law inspect\n    on in\n    let family = 1 USD\n    count self.member as observed\naccount checking : bank\n2026-01-02 checking <- donor 10 USD\n",
        )],
        "2026-03-01".parse().unwrap(),
    );
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(1))
    );
    assert!(s.rename(at(&s, "family : household"), "house").is_err());
}

#[test]
fn owner_rename_preserves_ordered_financial_cent_boundaries() {
    let s = snapshot(
        "entity alex : person\nentity jordan : person\naccount shared\n  owner alex 60%, jordan 40%\nopening 2026-01-01\n  shared 0.01 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let old = at(&s, "jordan : person");
    let n = changed(&s, old, "jules");
    assert_eq!(
        n.book().text(
            n.book()
                .ownership()
                .owners_of(n.book().names().get("shared").unwrap())[1]
                .owner
        ),
        "jules"
    );
    let error = s.rename(old, "aaron").unwrap_err();
    assert_eq!(
        error.to_string(),
        "rename changes financial ownership allocation order"
    );
}

#[test]
fn started_rename_recompilation_is_cancellable_without_changing_safety_rejections() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let text = format!(
        "account checking : bank\n{}",
        "2026-01-01 checking <- acme 1 USD\n".repeat(2_000)
    );
    let s = snapshot(&text);
    let target = at(&s, "checking : bank");
    let calls = AtomicUsize::new(0);
    let error = s
        .try_rename(target, "wallet", &|| {
            calls.fetch_add(1, Ordering::Relaxed) >= 10_000
        })
        .unwrap_err();
    assert_eq!(error.to_string(), "analysis cancelled");
    assert!(calls.load(Ordering::Relaxed) > 10_000);
    assert!(
        s.book().sources()[0]
            .text()
            .contains("account checking : bank")
    );
    assert_eq!(
        s.try_rename(target, "bad name", &|| false)
            .unwrap_err()
            .to_string(),
        s.rename(target, "bad name").unwrap_err().to_string()
    );
    let expected = s.rename(target, "wallet").unwrap();
    let actual = s.try_rename(target, "wallet", &|| false).unwrap();
    assert_eq!(format!("{expected:?}"), format!("{actual:?}"));
}
