//! The delayed trigger a way of casting sets up as its permanent spell resolves: the return of a dashed creature
//! (CR 702.109a), the sacrifice of a blitzed one (CR 702.152a) and the exile of a warped permanent (CR 702.185a) at the
//! beginning of the next end step.
//!
//! The rules files and the keywords write it as an enters trigger that binds the permanent and sets the delayed trigger
//! up. No trigger does that in the rules, so nothing that stops, doubles or answers enters triggers touches it: that
//! ability never triggers ([`set_up`]) and the delayed trigger comes with the event that moves the spell ([`entering`]).

use mtg_cards::ability::Ability;
use mtg_cards::effect::Effect;
use mtg_cards::refs::{Ref, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{CastWay, Condition};
use mtg_core::ids::ObjectId;

use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::triggers::{DelayedCreated, DelayedId};
use crate::zones::Zone;

/// The way of casting, the name the permanent is bound to and the effect that sets the delayed trigger up, when `ability`
/// is the set-up of a delayed trigger of dash, blitz or warp.
pub(crate) fn set_up(ability: &Ability) -> Option<(CastWay, &str, &Effect)> {
    let Ability::Triggered {
        when:
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to: Some(ZoneKind::Battlefield),
            },
        intervening_if: Some(Condition::CastWith(way)),
        limit: None,
        targets,
        effects,
        ..
    } = ability
    else {
        return None;
    };
    let named = matches!(way, CastWay::Dash | CastWay::Blitz | CastWay::Warp);
    match effects.as_slice() {
        [
            Effect::Choose {
                from: Ref::This,
                bind,
                ..
            },
            delayed @ Effect::DelayedTrigger { .. },
        ] if named && targets.is_empty() && *what == mtg_cards::refs::Selector::this() => {
            Some((*way, bind, delayed))
        }
        _ => None,
    }
}

/// The delayed trigger the resolving permanent spell `id` sets up for the way it was cast, about the permanent it
/// becomes: one that leaves and comes back is not touched (CR 400.7).
pub(crate) fn entering(state: &GameState, id: ObjectId) -> Vec<Event> {
    let Some(spell) = state.object(id) else {
        return Vec::new();
    };
    let Some(cast) = spell.cast_way() else {
        return Vec::new();
    };
    let permanent = ObjectRef {
        id,
        counter: spell.counter() + 1,
    };
    let abilities = crate::ability_reader::abilities_of(state, id);
    // One way was paid for, however many instances of its keyword the spell has.
    let waiting = abilities.iter().find_map(|(address, ability)| {
        let (way, name, delayed) = set_up(ability)?;
        let Effect::DelayedTrigger {
            when,
            once,
            this_turn,
            until,
            targets,
            effects,
            intervening_if,
        } = delayed
        else {
            return None;
        };
        if way != cast {
            return None;
        }
        let mut snapshot = crate::snapshot::snapshot(state, id)?;
        snapshot.counter = permanent.counter;
        snapshot.zone = Zone::Battlefield;
        Some(DelayedCreated {
            id: DelayedId(state.next_delayed),
            source: permanent,
            snapshot,
            controller: spell.controller(),
            ability: address.ability,
            when: when.clone(),
            once: *once,
            this_turn: *this_turn,
            until: until.clone(),
            targets: targets.clone(),
            effects: effects.clone(),
            intervening_if: intervening_if.clone(),
            bindings: vec![(name.to_owned(), vec![Target::Object(permanent)])],
            kept: None,
            origin: address.source,
        })
    });
    waiting
        .map(|created| Event::DelayedTriggerCreated(Box::new(created)))
        .into_iter()
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: only the enters trigger that dash, blitz and warp are written with counts as the set-up of a delayed trigger: every keyword or rider of those ways has one, and an enters trigger of another way or with another effect has none.
    use mtg_cards::cost::Cost;
    use mtg_cards::keyword::Keyword;
    use rstest::rstest;

    use super::*;

    fn ways(abilities: &[Ability]) -> Vec<CastWay> {
        abilities
            .iter()
            .filter_map(|ability| set_up(ability).map(|(way, ..)| way))
            .collect()
    }

    #[rstest]
    #[case::dash(Keyword::Dash(Cost::default()), &[CastWay::Dash])]
    #[case::blitz(Keyword::Blitz(Cost::default()), &[CastWay::Blitz])]
    #[case::evoke(Keyword::Evoke(Cost::default()), &[])]
    #[case::haste(Keyword::Haste, &[])]
    fn a_keyword_sets_up(#[case] keyword: Keyword, #[case] expected: &[CastWay]) {
        let added = crate::keywords::rules(&keyword).adds_abilities(&keyword);
        assert_eq!(ways(&added), expected);
    }

    #[test]
    fn the_riders_of_warp_set_up_and_those_of_sneak_do_not() {
        assert_eq!(
            ways(&mtg_cards::alt_riders::warp_riders()),
            [CastWay::Warp]
        );
        assert_eq!(ways(&mtg_cards::alt_riders::sneak_riders()), []);
    }
}
