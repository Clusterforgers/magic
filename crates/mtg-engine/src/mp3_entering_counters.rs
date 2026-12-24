//! Counters that can't be put on a permanent as it enters: "counters can't be put on creatures" and "creatures you
//! control can't have -1/-1 counters put on them" (CR 614.17) cover the counters a permanent enters with too. The
//! permanent is judged as it will be on the battlefield, by the prohibitions in force before it is there.

use mtg_cards::modify::Prohibited;

use crate::choose::Target;
use crate::events::Event;
use crate::prohibit::{Doing, forbidden_by};
use crate::state::GameState;
use crate::zones::Zone;

/// The events of a batch without the counters its arriving permanents can't have put on them.
pub(crate) fn kept(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    let bans = &state.rules().cants;
    if !bans.iter().any(|ban| {
        matches!(
            ban.action,
            Prohibited::PutCounter | Prohibited::PutCounterOf(_)
        )
    }) || !events.iter().any(|event| arrives_with(state, event))
    {
        return events;
    }
    let mut view = state.clone();
    for event in &events {
        if !matches!(event, Event::CountersChanged(_)) {
            // An event the view cannot take leaves the permanents it already holds as they are.
            let _ = crate::fold::apply_event(&mut view, event);
        }
    }
    // A prohibition that arrives in the same batch does not reach what arrives with it.
    let before: Vec<_> = bans.iter().map(|ban| ban.source).collect();
    events
        .into_iter()
        .filter(|event| {
            let Event::CountersChanged(changed) = event else {
                return true;
            };
            !arrives_with(state, event)
                || !forbidden_by(
                    &view,
                    &Doing::PutCounter {
                        on: changed.on,
                        counter: changed.counter.clone(),
                    },
                    |ban| before.contains(&ban.source),
                )
        })
        .collect()
}

/// Whether `event` puts counters on an object that is not on the battlefield yet.
fn arrives_with(state: &GameState, event: &Event) -> bool {
    matches!(event, Event::CountersChanged(changed) if changed.delta > 0
        && matches!(changed.on, Target::Object(named)
            if state.object(named.id).is_none_or(|object| object.zone() != Zone::Battlefield)))
}

#[cfg(test)]
mod tests {
    //! Goal: a prohibition of counters covers those a permanent would enter with, judged as the permanent it becomes and
    //! under whom, and leaves every other counter, card and permanent alone.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::value::CounterKind;
    use mtg_core::card::CardType;
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::counters::CountersChanged;
    use crate::events::ZoneCause;
    use crate::fixtures::{creature, state};
    use crate::object::ObjectRef;

    const NONE_ON_CREATURES: &str = r#"{"Rule":{"rule":{"Cant":{"who":{"Each":[{"Type":"Creature"}]},"action":"PutCounter"}}}}"#;
    const NO_MINUS_ON_MINE: &str = r#"{"Rule":{"rule":{"Cant":{"who":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"action":{"PutCounterOf":"-1/-1"}}}}}"#;

    /// The counters left when the only card in `seat`'s hand enters with one of `kind`.
    #[rstest]
    #[case::a_creature(NONE_ON_CREATURES, 0, CounterKind::PlusOnePlusOne, 0)]
    #[case::an_opponents(NONE_ON_CREATURES, 1, CounterKind::PlusOnePlusOne, 0)]
    #[case::the_kind_forbidden(NO_MINUS_ON_MINE, 0, CounterKind::MinusOneMinusOne, 0)]
    #[case::another_kind(NO_MINUS_ON_MINE, 0, CounterKind::PlusOnePlusOne, 1)]
    #[case::not_mine(NO_MINUS_ON_MINE, 1, CounterKind::MinusOneMinusOne, 1)]
    fn counters_a_creature_enters_with(
        #[case] rule: &str,
        #[case] seat: u64,
        #[case] kind: CounterKind,
        #[case] left: usize,
    ) {
        let rule: Ability = serde_json::from_str(rule).unwrap();
        let source = CardDefinition::new("Source")
            .with_type(CardType::Artifact)
            .with_rules(rule);
        let game = state(
            vec![vec![creature("Mine", 2, 2)], vec![creature("Theirs", 2, 2)]],
            vec![vec![Arc::new(source)], vec![]],
        );
        let owner = PlayerId(seat);
        let card = game.zone(Zone::Hand(owner))[0];
        let counters = |id, counter| {
            Event::CountersChanged(CountersChanged {
                on: Target::Object(ObjectRef { id, counter }),
                counter: kind.clone(),
                delta: 1,
            })
        };
        let arrival = Event::ZoneChanged {
            object: card,
            from: Zone::Hand(owner),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        let now = game.object(card).unwrap().counter();
        let events = kept(&game, vec![arrival.clone(), counters(card, now + 1)]);
        assert_eq!(events[0], arrival);
        assert_eq!(events.len() - 1, left);
        // A counter on the card where it lies is no counter on a creature.
        let still = vec![counters(card, now)];
        assert_eq!(kept(&game, still.clone()), still);
    }
}
