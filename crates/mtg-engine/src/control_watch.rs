//! Whether anything in play can set who controls a permanent: a creature in combat that changes sides leaves it at once
//! (CR 506.4), and working out who controls each after every event is a pass over the layers, so it is asked only while
//! an ability or effect that can change it works, or did before the event.
//!
//! What is not named here counts as one that can: an ability that borrows others, a copy, a text box taken.

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::modify::Modification as Mod;

use crate::ability_reader::{added_by, rules_of_every_face};
use crate::effects::Modification;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether a card with this definition may set, on any face, who controls a permanent by a static ability of its own.
pub(crate) fn may_set(definition: &CardDefinition) -> bool {
    rules_of_every_face(definition).any(|rules| sets(rules))
}

/// Whether `rules`, printed or given, may set who controls a permanent.
fn sets(rules: &Ability) -> bool {
    match rules {
        Ability::Static { mods, .. } => mods.iter().any(changes),
        Ability::Keyword(keyword) => added_by(keyword).iter().any(|added| sets(added)),
        _ => false,
    }
}

/// Whether a static ability with this change may set who controls a permanent, by itself or by what it gives.
fn changes(change: &Mod) -> bool {
    match change {
        Mod::GrantAbility(rules) => sets(rules),
        Mod::ModifyPT { .. }
        | Mod::SetPT { .. }
        | Mod::SetPower(_)
        | Mod::SetToughness(_)
        | Mod::SwitchPT
        | Mod::AddType(_)
        | Mod::RemoveType(_)
        | Mod::SetTypes(_)
        | Mod::AddSupertype(_)
        | Mod::RemoveSupertype(_)
        | Mod::AddSubtype(_)
        | Mod::SetCreatureTypes(_)
        | Mod::SetLandTypes(_)
        | Mod::AddAllCreatureTypes
        | Mod::SetColors(_)
        | Mod::AddColors(_)
        | Mod::AddKeyword(_)
        | Mod::RemoveKeyword(_)
        | Mod::LoseAbilities
        | Mod::CantAttack
        | Mod::CantBlock
        | Mod::CantBeBlocked
        | Mod::CantBeBlockedBy(_)
        | Mod::DoesntUntap
        | Mod::MinBlockers(_)
        | Mod::MaxBlockers(_)
        | Mod::Goaded => false,
        _ => true,
    }
}

/// Whether an effect with this change may set who controls a permanent, by itself or by what it gives.
fn effect_changes(change: &Modification) -> bool {
    match change {
        Modification::GrantAbility(rules) => sets(rules),
        Modification::AddType(_)
        | Modification::RemoveType(_)
        | Modification::SetTypes(_)
        | Modification::AddSupertype(_)
        | Modification::RemoveSupertype(_)
        | Modification::AddSubtype(_)
        | Modification::SetCreatureTypes(_)
        | Modification::SetLandTypes(_)
        | Modification::AddAllCreatureTypes
        | Modification::SetColors(_)
        | Modification::AddColors(_)
        | Modification::AddKeyword(_)
        | Modification::AddKeywords(_)
        | Modification::RemoveKeyword(_)
        | Modification::LoseAbilities
        | Modification::SetPowerToughness { .. }
        | Modification::SetPower(_)
        | Modification::SetToughness(_)
        | Modification::ModifyPowerToughness { .. }
        | Modification::SwitchPowerToughness
        | Modification::CantAttack
        | Modification::CantBlock
        | Modification::CantBeBlocked
        | Modification::DoesntUntap
        | Modification::MinBlockers(_)
        | Modification::MaxBlockers(_)
        | Modification::Goaded { .. } => false,
        _ => true,
    }
}

/// Whether a permanent, a card elsewhere whose abilities work there, a sticker or an effect may set who controls a
/// permanent now.
pub(crate) fn may_change(state: &GameState) -> bool {
    !state.un34.on.is_empty()
        || state
            .effects
            .iter()
            .any(|effect| effect_changes(&effect.modification))
        || state.objects().any(works)
}

/// Whether `object` may set who controls a permanent where it is.
fn works(object: &GameObject) -> bool {
    if object.kind() == ObjectKind::Ability {
        return false;
    }
    if object.zone() == Zone::Battlefield {
        // What a copy or a merged permanent shows is not what its own card prints.
        return object.facts.sets_controller()
            || ((object.copy_effect().is_some() || object.merged().is_some())
                && may_set(object.card()));
    }
    object.facts.sets_controller() && crate::card_facts::may_apply_elsewhere(object)
}

#[cfg(test)]
mod tests {
    //! Goal: an ability that sets a controller is told from one that does not at any depth of what it gives, an effect or a
    //! permanent with one is noticed while it is there, and what borrows abilities counts as one that may.
    #![allow(clippy::unwrap_used)]
    use std::sync::Arc;

    use mtg_core::ids::{EffectId, ObjectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::effects::{ContinuousEffect, Duration, Selector};
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    fn card(ability: &str) -> Arc<CardDefinition> {
        let rules: Ability = serde_json::from_str(ability).unwrap();
        Arc::new(CardDefinition {
            rules: vec![Arc::new(rules)],
            ..Arc::unwrap_or_clone(creature("Card", 2, 2))
        })
    }

    const THIEF: &str = r#"{"Static":{"affected":"Attached","mods":[{"SetController":"You"}]}}"#;

    #[rstest]
    #[case::sets_it(THIEF, true)]
    #[case::gives_one(
        r#"{"Static":{"affected":"Attached","mods":[{"GrantAbility":{"Static":{"affected":"Attached","mods":[{"SetController":"You"}]}}}]}}"#,
        true
    )]
    #[case::borrows(
        r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":"Attached"}]}}"#,
        true
    )]
    #[case::an_anthem(
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}},{"AddKeyword":"Haste"}]}}"#,
        false
    )]
    #[case::a_keyword(r#"{"Keyword":"Exalted"}"#, false)]
    fn a_permanent_that_may_set_a_controller_is_noticed_while_it_is_there(
        #[case] ability: &str,
        #[case] wanted: bool,
    ) {
        assert_eq!(may_set(&card(ability)), wanted);
        let mut game = state(
            vec![vec![], vec![]],
            vec![vec![card(ability)], vec![creature("Bear", 2, 2)]],
        );
        assert_eq!(may_change(&game), wanted);
        let id = game.zone(Zone::Battlefield)[0];
        let gone = Event::ZoneChanged {
            object: id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(PlayerId(0)),
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &gone).unwrap();
        assert!(!may_change(&game));
    }

    #[rstest]
    #[case::takes(Modification::SetController(PlayerId(0)), true)]
    #[case::gives(Modification::GrantAbility(Arc::new(serde_json::from_str(THIEF).unwrap())), true)]
    #[case::pumps(Modification::ModifyPowerToughness { power: 1, toughness: 1 }, false)]
    fn an_effect_that_may_set_a_controller_is_noticed(
        #[case] change: Modification,
        #[case] wanted: bool,
    ) {
        let mut game = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let bear: ObjectId = game.zone(Zone::Battlefield)[0];
        let named = game.object(bear).unwrap().reference();
        game.effects.push(ContinuousEffect::new(
            EffectId(1),
            Selector::Objects(vec![named]),
            change,
            Duration::UntilEndOfTurn,
            1,
        ));
        assert_eq!(may_change(&game), wanted);
    }
}
