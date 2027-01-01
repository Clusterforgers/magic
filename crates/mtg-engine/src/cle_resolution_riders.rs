//! What paying a warp, dash or blitz cost does at the next end step (CR 702.185a, 702.109a, 702.152a): "exile", "return"
//! or "sacrifice the permanent this spell becomes at the beginning of the next end step". The spell sets the delayed
//! trigger up as it resolves (CR 603.7), so it waits whatever abilities the permanent has or loses, uses no stack as
//! the permanent enters and is no enters trigger; its controller is the one the spell had (CR 603.7d).

use mtg_cards::ability::Ability;
use mtg_cards::alt_riders::{CLE_WARPED, cle_warp_exile};
use mtg_cards::effect::{Destination, Effect};
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{Step, TriggerPattern};
use mtg_cards::value::{Amount, CastWay, Condition};
use mtg_core::ids::ObjectId;

use crate::abilities::AbilitySource;
use crate::choose::Target;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::triggers::{DelayedCreated, DelayedId};

/// The name the permanent that was dashed in is bound to.
const DASHED: &str = "dashed";

/// The name the permanent cast for its blitz cost is bound to.
const BLITZED: &str = "blitzed";

/// The name `way` binds the permanent to and what happens to it at the next end step, as long as it is on the battlefield:
/// one that never arrived there stays where it went. Only the caster sacrifices, and only what they still control (CR 701.21a).
fn at_end_step(way: CastWay) -> Option<(&'static str, Vec<Effect>)> {
    let bound = |name: &str| Ref::Bound(name.to_owned());
    let there = |name: &str| Selector(vec![Pred::Is(bound(name))]);
    match way {
        CastWay::Warp => Some((
            CLE_WARPED,
            cle_warp_exile(
                Ref::Each(there(CLE_WARPED)),
                Ref::OwnerOf(Box::new(bound(CLE_WARPED))),
            ),
        )),
        CastWay::Dash => Some((
            DASHED,
            vec![Effect::Move {
                what: Ref::Each(there(DASHED)),
                to: Destination::Hand,
                bind: None,
            }],
        )),
        CastWay::Blitz => Some((
            BLITZED,
            vec![Effect::Sacrifice {
                who: Ref::You,
                filter: there(BLITZED),
                count: Amount::one(),
                bind: None,
            }],
        )),
        _ => None,
    }
}

/// Whether the ability is, or gives cards, a way of casting whose spell sets up a delayed trigger as it resolves.
pub(crate) fn cle_sets_up_by(ability: &Ability) -> bool {
    match ability {
        Ability::AltCast { way, .. } => at_end_step(*way).is_some(),
        Ability::Keyword(keyword) => matches!(keyword, Keyword::Dash(_) | Keyword::Blitz(_)),
        Ability::Static { mods, .. } => mods.iter().any(|modification| match modification {
            Modification::GrantAbility(granted) => cle_sets_up_by(granted),
            Modification::AddKeyword(Keyword::Dash(_) | Keyword::Blitz(_)) => true,
            _ => false,
        }),
        _ => false,
    }
}

/// The delayed trigger the resolving permanent spell `id` sets up for the cost it was cast for, proposed with the event
/// that moves it. A copy of the spell was cast for the same cost (CR 707.10).
pub(crate) fn cle_entering(state: &GameState, id: ObjectId) -> Option<Event> {
    let spell = state.object(id)?;
    let (name, effects) = at_end_step(spell.cast_way()?)?;
    let source = spell.reference();
    let becomes = ObjectRef {
        counter: source.counter + 1,
        ..source
    };
    Some(Event::DelayedTriggerCreated(Box::new(DelayedCreated {
        id: DelayedId(state.next_delayed),
        source,
        snapshot: crate::snapshot::snapshot(state, id)?,
        controller: spell.controller(),
        ability: 0,
        when: TriggerPattern::StepBegins {
            step: Step::End,
            whose: Ref::EachPlayer,
        },
        once: true,
        this_turn: false,
        later_turn: false,
        until: None,
        targets: Vec::new(),
        effects,
        intervening_if: None,
        bindings: vec![(name.to_owned(), vec![Target::Object(becomes)])],
        kept: None,
        origin: AbilitySource::R111WayRider,
        shield: None,
    })))
}

/// Whether the ability is the end step part of a warp, dash or blitz line as a card writes it, an enters trigger that sets
/// the delayed trigger up. The resolving spell does that itself (`cle_entering`), so the permanent triggers nothing for it
/// and what stops or doubles enters triggers has no part in it.
pub(crate) fn cle_done_by_the_spell(ability: &Ability) -> bool {
    let Ability::Triggered {
        when:
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to: Some(ZoneKind::Battlefield),
            },
        intervening_if: Some(Condition::CastWith(way)),
        effects,
        ..
    } = ability
    else {
        return false;
    };
    matches!(
        effects.as_slice(),
        [
            Effect::Choose {
                from: Ref::This,
                ..
            },
            Effect::DelayedTrigger { .. },
        ]
    ) && at_end_step(*way).is_some()
        && *what == Selector::this()
}

#[cfg(test)]
mod tests {
    //! Goal: warp, dash and blitz set up an end step trigger and no other way does, and only the enters trigger a warp line is written with counts as done by the spell: no ability a keyword adds and no rider of another way.
    use mtg_cards::alt_riders::{impending_riders, sneak_riders, warp_riders};
    use mtg_cards::cost::Cost;
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::warp(CastWay::Warp, true)]
    #[case::dash(CastWay::Dash, true)]
    #[case::blitz(CastWay::Blitz, true)]
    #[case::evoke(CastWay::Evoke, false)]
    #[case::sneak(CastWay::Sneak, false)]
    fn a_way_sets_up_an_end_step_trigger(#[case] way: CastWay, #[case] expected: bool) {
        assert_eq!(at_end_step(way).is_some(), expected);
    }

    #[rstest]
    #[case::warp(warp_riders(), 1)]
    #[case::sneak(sneak_riders(), 0)]
    #[case::impending(impending_riders(3), 0)]
    #[case::dash(added(&Keyword::Dash(Cost::default())), 0)]
    #[case::blitz(added(&Keyword::Blitz(Cost::default())), 0)]
    #[case::evoke(added(&Keyword::Evoke(Cost::default())), 0)]
    fn the_spell_does_the_end_step_part_of_a_line(
        #[case] abilities: Vec<Ability>,
        #[case] done: usize,
    ) {
        let found = abilities
            .iter()
            .filter(|a| cle_done_by_the_spell(a))
            .count();
        assert_eq!(found, done);
    }

    fn added(keyword: &Keyword) -> Vec<Ability> {
        crate::keywords::rules(keyword).adds_abilities(keyword)
    }
}
