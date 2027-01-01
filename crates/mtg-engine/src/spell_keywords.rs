//! Keywords the static abilities of permanents give to the spells a player casts ("Nonartifact spells you cast have
//! improvise", "Artifact spells you cast have convoke"): the keywords a spell has for the help that pays for it
//! (`help::offered`).
//!
//! A spell is not a permanent, so the layers do not hold it; the static abilities that name a spell are read from the
//! permanents as the layers leave them, with the spell judged as the announcement judges it, on the stack under its
//! caster though it is still in a hand (CR 601.2a).

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::{Modification, SpellBenefit};
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_core::ids::{ObjectId, PlayerId};

use crate::ability_reader::definition_has_static;
use crate::characteristics::controller_of_object;
use crate::object::{GameObject, ObjectKind};
use crate::resolve::Scope;
use crate::rules::Rule;
use crate::state::GameState;

/// The keywords that static abilities of the permanents in play give to `spell`, which `caster` casts, in the order they
/// were found: each once, but for the instances of a keyword that each count on their own ([`counts_again`]).
pub(crate) fn given_to_spell(state: &GameState, caster: PlayerId, spell: ObjectId) -> Vec<Keyword> {
    let mut given: Vec<Keyword> = Vec::new();
    let Some(target) = state.object(spell).map(GameObject::reference) else {
        return given;
    };
    for modification in mods_naming_spell(state, caster, spell) {
        if let Modification::AddKeyword(keyword) = modification {
            let keyword = r5510_read_own_cost(state, spell, &keyword);
            if !given.contains(&keyword) || counts_again(&keyword) {
                given.push(keyword);
            }
        }
    }
    let next = |effect: &crate::rules::RuleEffect| matches!(effect.rule, Rule::NextSpell { .. });
    let as_spell = state
        .rule_effects
        .iter()
        .any(next)
        .then(|| crate::rf1a_on_stack::as_spell(state, caster, spell))
        .flatten();
    for effect in &state.rule_effects {
        let Rule::NextSpell {
            what,
            benefit: SpellBenefit::Keyword(keyword),
        } = &effect.rule
        else {
            continue;
        };
        let scope = Scope {
            casting: Some((spell, caster)),
            as_spell: as_spell.as_ref(),
            ..Scope::announcing(state, effect.controller, effect.source.unwrap_or(target))
        };
        if effect.controller == caster
            && (what.is_empty() || scope.selects(what, target).unwrap_or(false))
            && (!given.contains(keyword) || counts_again(keyword))
        {
            given.push(keyword.clone());
        }
    }
    given
}

/// Whether a second equal instance of the keyword does something more to the spell: a cost of its own ([`paid_apart`]), or
/// another reduction (affinity, CR 702.41b).
fn counts_again(keyword: &Keyword) -> bool {
    paid_apart(keyword) || matches!(keyword, Keyword::Affinity(_))
}

/// Whether two equal instances of the keyword on one spell are two costs to pay (conspire, CR 702.78b; casualty,
/// CR 702.153b; offspring, CR 702.175b). A cost paid any number of times (replicate, squad) is offered once.
pub(crate) fn paid_apart(keyword: &Keyword) -> bool {
    crate::mp1_given_costs::counted(keyword).is_some()
        && crate::keywords::rules(keyword)
            .additional_cost(keyword)
            .is_some_and(|extra| !extra.repeatable)
}

/// The permanents with a static ability that names spells, each with those abilities.
fn naming_statics(state: &GameState) -> std::borrow::Cow<'_, [(ObjectId, Vec<Arc<Ability>>)]> {
    crate::layers::picked(
        state,
        crate::layers::Reading::SpellStatics,
        |object| object.kind() != ObjectKind::Ability && definition_has_static(object.card()),
        |ability| naming_spells(ability).is_some(),
    )
}

/// Whether nothing in play gives a spell a keyword or a way to be cast ([`given_to_spell`], [`r6701_alt_casts_given`]).
pub(crate) fn gives_none(state: &GameState) -> bool {
    naming_statics(state).is_empty()
        && !state
            .rule_effects
            .iter()
            .any(|effect| matches!(effect.rule, Rule::NextSpell { .. }))
}

/// The changes the static abilities of the permanents in play make to `spell`, which `caster` casts, in the order they
/// were found: each static ability that names spells, whose selector and condition take the spell.
fn mods_naming_spell(state: &GameState, caster: PlayerId, spell: ObjectId) -> Vec<Modification> {
    let mut found: Vec<Modification> = Vec::new();
    let Some(target) = state.object(spell).map(GameObject::reference) else {
        return found;
    };
    let statics = naming_statics(state);
    let as_spell = (!statics.is_empty())
        .then(|| crate::rf1a_on_stack::as_spell(state, caster, spell))
        .flatten();
    for (id, abilities) in statics.iter() {
        let Some(object) = state.object(*id) else {
            continue;
        };
        let controller = controller_of_object(state, object);
        if !state.is_alive(controller) {
            continue;
        }
        for ability in abilities {
            let Some((selector, mods)) = naming_spells(ability) else {
                continue;
            };
            let Ability::Static { condition, .. } = &**ability else {
                continue;
            };
            let scope = Scope {
                casting: Some((spell, caster)),
                as_spell: as_spell.as_ref(),
                ..Scope::announcing(state, controller, object.reference())
            };
            let applies = scope.selects(selector, target).unwrap_or(false)
                && condition
                    .as_ref()
                    .is_none_or(|condition| scope.holds(condition).unwrap_or(false));
            if !applies {
                continue;
            }
            found.extend(mods.iter().cloned());
        }
    }
    found
}

/// The `AltCast` abilities static abilities give `spell` as `caster` casts it ("Each legendary spell you cast that's one
/// or more colors has web-slinging {G}{W}{U}"): ways to cast it the card does not print (CR 118.9).
pub(crate) fn r6701_alt_casts_given(
    state: &GameState,
    caster: PlayerId,
    spell: ObjectId,
) -> Vec<Arc<Ability>> {
    mods_naming_spell(state, caster, spell)
        .into_iter()
        .filter_map(|modification| match modification {
            Modification::GrantAbility(granted) if matches!(&*granted, Ability::AltCast { .. }) => {
                Some(granted)
            }
            _ => None,
        })
        .collect()
}

/// The selector and changes of a static ability of the battlefield that names spells.
fn naming_spells(ability: &Ability) -> Option<(&Selector, &[Modification])> {
    let Ability::Static {
        affected: Ref::Each(selector),
        mods,
        defining: false,
        from,
        ..
    } = ability
    else {
        return None;
    };
    (from.is_battlefield()
        && (selector.0.contains(&Pred::Spell) || selector.0.contains(&Pred::In(ZoneKind::Stack))))
    .then_some((selector, mods.as_slice()))
}

/// The keyword with a cost read off the spell's card ("The replicate cost is equal to its mana cost"), as the layers
/// read it once the spell is on the stack.
fn r5510_read_own_cost(state: &GameState, spell: ObjectId, keyword: &Keyword) -> Keyword {
    let Some(object) = state.object(spell) else {
        return keyword.clone();
    };
    keyword
        .clone()
        .with_own_mana_cost_x(object.mana_cost(), object.card().x_in_cost)
}

#[cfg(test)]
mod tests {
    //! Goal: two equal instances are two costs for a keyword paid once each and two reductions for affinity, and one of any other.
    use mtg_cards::cost::Cost;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::conspire(Keyword::Conspire, true)]
    #[case::offspring(Keyword::Offspring(Cost::default()), true)]
    #[case::replicate(Keyword::Replicate(Cost::default()), false)]
    #[case::haste(Keyword::Haste, false)]
    fn equal_instances_are_paid_apart(#[case] keyword: Keyword, #[case] apart: bool) {
        assert_eq!(paid_apart(&keyword), apart);
    }

    #[rstest]
    #[case::affinity(Keyword::Affinity(Selector::default()), true)]
    #[case::conspire(Keyword::Conspire, true)]
    #[case::convoke(Keyword::Convoke, false)]
    #[case::improvise(Keyword::Improvise, false)]
    fn a_second_equal_instance_counts_again(#[case] keyword: Keyword, #[case] again: bool) {
        assert_eq!(counts_again(&keyword), again);
    }
}
