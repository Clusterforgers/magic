//! Counters that can't be put on a permanent as it enters: "counters can't be put on creatures" and "creatures you
//! control can't have -1/-1 counters put on them" (CR 614.17) cover the counters a permanent enters with too. The
//! permanent is judged as it will be on the battlefield, by the prohibitions in force before it is there.

use mtg_cards::ability::Ability;
use mtg_cards::modify::{GameRule, Prohibited};
use mtg_cards::value::CounterKind;

use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::prohibit::{Doing, forbidden_by};
use crate::state::GameState;
use crate::zones::Zone;

/// The events of a batch without the counters its arriving permanents can't have put on them.
pub(crate) fn kept(state: &GameState, events: Vec<Event>) -> Vec<Event> {
    let bans = &state.rules().cants;
    let arriving = |event: &Event| arrives_with(state, event);
    if !events.iter().any(arriving)
        || !bans.iter().any(|ban| about_counters(&ban.action))
            && !events.iter().any(|event| bans_its_own(state, event))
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
    // A prohibition that arrives in the same batch does not reach what arrives with it, but one of the arriving
    // permanent about itself does (CR 614.12).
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
                    |ban| {
                        before.contains(&ban.source)
                            || matches!(changed.on, Target::Object(named) if ban.source.is_some_and(|by| by.id == named.id))
                    },
                )
        })
        .collect()
}

/// Whether the permanent the batch `events` brings in could not be given a counter of `kind` as it enters.
pub(crate) fn refused(
    state: &GameState,
    mut events: Vec<Event>,
    permanent: ObjectRef,
    kind: &CounterKind,
) -> bool {
    events.push(Event::CountersChanged(CountersChanged {
        on: Target::Object(permanent),
        counter: kind.clone(),
        delta: 1,
    }));
    let count = events.len();
    kept(state, events).len() < count
}

/// Whether the rule forbids putting counters.
fn about_counters(action: &Prohibited) -> bool {
    matches!(action, Prohibited::PutCounter | Prohibited::PutCounterOf(_))
}

/// Whether `event` puts counters on an arriving card that prints a prohibition of counters itself.
fn bans_its_own(state: &GameState, event: &Event) -> bool {
    let Event::CountersChanged(CountersChanged {
        on: Target::Object(named),
        ..
    }) = event
    else {
        return false;
    };
    arrives_with(state, event)
        && state.object(named.id).is_some_and(|object| {
            crate::ability_reader::printed_rules(object.card()).any(|rules| {
                matches!(&**rules, Ability::Rule { rule: GameRule::Cant { action, .. }, .. }
                    if about_counters(action))
            })
        })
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

    #[rstest]
    #[case::about_itself("\"This\"", CounterKind::PlusOnePlusOne, true)]
    #[case::about_itself_in_play(
        r#"{"Each":["This",{"In":"Battlefield"}]}"#,
        CounterKind::PlusOnePlusOne,
        true
    )]
    #[case::about_others(
        r#"{"Each":[{"Not":"This"},{"In":"Battlefield"}]}"#,
        CounterKind::PlusOnePlusOne,
        false
    )]
    fn a_permanent_that_forbids_its_own_counters_enters_without_them(
        #[case] who: &str,
        #[case] kind: CounterKind,
        #[case] none: bool,
    ) {
        let rule =
            format!(r#"{{"Rule":{{"rule":{{"Cant":{{"who":{who},"action":"PutCounter"}}}}}}}}"#);
        let keeper = CardDefinition::new("Keeper")
            .with_type(CardType::Creature)
            .with_power_toughness(4, 4)
            .with_rules(serde_json::from_str(&rule).unwrap());
        let game = state(vec![vec![Arc::new(keeper)], vec![]], vec![vec![], vec![]]);
        let id = game.zone(Zone::Hand(PlayerId(0)))[0];
        let arrival = Event::ZoneChanged {
            object: id,
            from: Zone::Hand(PlayerId(0)),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        };
        let counter = game.object(id).unwrap().counter() + 1;
        assert_eq!(
            refused(&game, vec![arrival], ObjectRef { id, counter }, &kind),
            none
        );
    }
}
