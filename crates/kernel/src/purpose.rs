//! One classifier records why a source has its purpose before that intent is
//! erased by normalization. Gain/context projections borrow the compiled fact.
use crate::{Definition, ExprId, Names, Namespace, Sym, model::PropertyRow};
use axiom_syntax::{Cancelled, Control};
use std::collections::BTreeMap;

/// Origin identity participates in equality: two entities or contracts which
/// happen to name the same purpose are still different classification sources.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum PurposeFrom {
    #[default]
    Written,
    Contract(Sym),
    Entity(Sym),
    PartyKind(Sym),
    /// Native account/asset properties may classify a flow directly too.
    Definition(Sym),
    Derived,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Purposed {
    pub purpose: Sym,
    pub object: Sym,
    pub provenance: PurposeFrom,
}

/// Dependencies are borrowed separately so compilation can normalize Events
/// and Parts in place. The expression callback borrows their canonical source;
/// no second parser, interner or property table participates in classification.
pub(crate) fn classify<'a>(
    names: &Names,
    definitions: &BTreeMap<Sym, Definition>,
    properties: &[PropertyRow],
    expression: impl Fn(ExprId) -> &'a str,
    (from, to): (Sym, Sym),
    (purpose, object, provenance): (Sym, Sym, PurposeFrom),
    control: &impl Control,
) -> Result<Option<Purposed>, Cancelled> {
    if purpose != Sym(0) {
        return Ok(Some(Purposed {
            purpose,
            object,
            provenance,
        }));
    }
    let party = if definitions
        .get(&to)
        .is_some_and(|d| d.sort == crate::Sort::Entity)
    {
        to
    } else {
        from
    };
    let property = names.get("purpose");
    let declared_kind = definitions.get(&party).map_or(Sym(0), |d| d.kind);
    let mut current = party;
    for _ in 0..=definitions.len() {
        control.checkpoint()?;
        let Some(definition) = definitions.get(&current) else {
            break;
        };
        if let Some(row) = property.and_then(|key| definition.own_property(properties, key)) {
            let purpose = names
                .get_in(
                    Namespace::Purpose,
                    expression(row.value).trim_start_matches('#'),
                )
                .unwrap_or(Sym(0));
            let provenance = if current == party {
                if definition.sort == crate::Sort::Entity {
                    PurposeFrom::Entity(party)
                } else {
                    PurposeFrom::Definition(party)
                }
            } else {
                // Original Party(kind) names the party's declared kind, even
                // when an ancestor supplied the inherited property.
                PurposeFrom::PartyKind(declared_kind)
            };
            return Ok((purpose != Sym(0)).then_some(Purposed {
                purpose,
                object,
                provenance,
            }));
        }
        if definition.kind == current || definition.kind == Sym(0) {
            break;
        }
        current = definition.kind;
    }
    Ok(None)
}
