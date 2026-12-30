//! Cards exiled until a permanent leaves the battlefield (CR 610.3): each returns to the battlefield under its owner's
//! control, as a new object, once that permanent has left; a card exiled from a hand returns to its owner's hand; an Aura that comes back takes the only object or player it may enchant, waits for its owner's word when there are several, and stays in exile with none.

use crate::attach::{self, Host};
use crate::battle;
use crate::events::{Event, ZoneCause};
use crate::loyalty;
use crate::object::{GameObject, ObjectRef};
use crate::saga;
use crate::state::GameState;
use crate::zones::Zone;

/// Whether `source` is still the permanent it names: on the battlefield and not a new object since (CR 400.7).
pub(crate) fn holds(state: &GameState, source: ObjectRef) -> bool {
    state.object(source.id).is_some_and(|object| {
        object.counter() == source.counter && object.zone().is_permanent_zone()
    })
}

/// The events that return every card in exile whose permanent has left the battlefield, all together. The duration is
/// not a triggered ability (CR 610.3a): the control loop runs this before anything else is checked, so nothing happens
/// between the permanent leaving and the card returning. An Aura with nothing to enchant stays in exile (CR 303.4g).
pub(crate) fn returns(state: &GameState) -> Vec<Event> {
    if !state.possible.linked_exile {
        return Vec::new();
    }
    state
        .zone(Zone::Exile)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter(|card| {
            card.monarch_released() || card.exiled_until().is_some_and(|by| !holds(state, by))
        })
        .flat_map(|card| back(state, card))
        .collect()
}

/// Whether the batch brings back an Aura that may enchant more than one thing, so its owner is asked which.
pub(crate) fn rul6_asks_host(state: &GameState, proposed: &[Event]) -> bool {
    let attached = |aura| {
        proposed.iter().any(|event| {
            matches!(event, Event::Attached { object, .. } | Event::AttachedToPlayer { object, .. } if *object == aura)
        })
    };
    state.possible.linked_exile && proposed.iter().any(|event| {
        matches!(event, Event::ZoneChanged { object, from: Zone::Exile, to: Zone::Battlefield, .. }
                if rul6_returning_aura(state, *object) && !attached(*object))
    })
}

/// Whether `object` is an Aura in exile that a duration returns.
pub(crate) fn rul6_returning_aura(state: &GameState, object: mtg_core::ids::ObjectId) -> bool {
    state.object(object).is_some_and(|card| {
        rul6_waits(card) && attach::hosts_when_entering(state, card, card.owner()).is_some()
    })
}

/// Whether `card` lies in exile for a duration that returns it: an Aura among them enchants what its owner chooses as it
/// comes back (CR 303.4f).
fn rul6_waits(card: &GameObject) -> bool {
    card.zone() == Zone::Exile && (card.monarch_released() || card.exiled_until().is_some())
}

/// The events of one card coming back: the move, what it enters with and, for an Aura, what it enchants when there is
/// only one thing it may.
fn back(state: &GameState, card: &GameObject) -> Vec<Event> {
    let id = card.id();
    // A card exiled from a hand goes back to its owner's hand (CR 610.3c).
    if card.exiled_from_hand.is_some() {
        return vec![Event::ZoneChanged {
            object: id,
            from: Zone::Exile,
            to: Zone::Hand(card.owner()),
            cause: ZoneCause::Moved,
        }];
    }
    let host = match attach::hosts_when_entering(state, card, card.owner()) {
        None => None,
        Some(objects) => {
            let players = attach::player_hosts_when_entering(state, card, card.owner());
            match (objects.as_slice(), players.as_slice()) {
                ([], []) => return Vec::new(),
                ([one], []) => Some(Host::Object(*one)),
                ([], [one]) => Some(Host::Player(*one)),
                // The replacement step asks its owner which (`Pass::cr1_after_all`).
                _ => None,
            }
        }
    };
    let mut events = vec![Event::ZoneChanged {
        object: id,
        from: Zone::Exile,
        to: Zone::Battlefield,
        cause: ZoneCause::Moved,
    }];
    events.extend(loyalty::entering(state, id));
    events.extend(battle::entering(state, id));
    events.extend(saga::entering(state, id));
    events.extend(host.map(|to| to.attach(id)));
    events
}

#[cfg(test)]
mod tests {
    //! Goal: a card in exile linked to a permanent returns once that permanent is gone (left the battlefield, or is a new object after a flicker), not while it stays, only the card of the permanent that left returns, a card with no link or whose link was cleared by another move stays, nothing is watched in a game where no card was exiled until, and a card exiled until an opponent becomes the monarch returns once any opponent of its exiler has become it (also by the monarch leaving the game), not when its exiler holds it or leaves the battlefield; a card exiled from a hand returns to its owner's hand.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    /// Seat 0 controls Source A and Source B; seat 1 controls Bear and Ogre. Source A holds Bear in exile when `held`.
    fn game(held: bool) -> (GameState, [ObjectRef; 4]) {
        let mut game = state(
            vec![vec![], vec![]],
            vec![
                vec![creature("A", 1, 1), creature("B", 1, 1)],
                vec![creature("Bear", 2, 2), creature("Ogre", 3, 3)],
            ],
        );
        let battlefield = game.zone(Zone::Battlefield).to_vec();
        let refs: Vec<ObjectRef> = battlefield
            .iter()
            .map(|id| game.object(*id).unwrap().reference())
            .collect();
        let [a, b, bear, ogre] = [refs[0], refs[1], refs[2], refs[3]];
        if held {
            for (card, by) in [(bear, a), (ogre, b)] {
                apply_event(
                    &mut game,
                    &Event::ZoneChanged {
                        object: card.id,
                        from: Zone::Battlefield,
                        to: Zone::Exile,
                        cause: ZoneCause::ExiledUntil { by },
                    },
                )
                .unwrap();
            }
        }
        (game, [a, b, bear, ogre])
    }

    fn leave(game: &mut GameState, object: ObjectRef) {
        apply_event(
            game,
            &Event::ZoneChanged {
                object: object.id,
                from: Zone::Battlefield,
                to: Zone::Graveyard(ME),
                cause: ZoneCause::Destroyed,
            },
        )
        .unwrap();
    }

    /// An Aura exiled until Source leaves, which it does with `bears` creatures of `seats` players in the game.
    #[rstest]
    #[case::one_creature("Creature", 1, 2, true, Some(true))]
    #[case::two_creatures("Creature", 2, 2, true, None)]
    #[case::no_creature("Creature", 0, 2, false, None)]
    #[case::two_players("Player", 2, 2, true, None)]
    #[case::a_creature_among_four_players("Creature", 1, 4, true, Some(true))]
    fn an_aura_takes_the_only_host_and_asks_among_several(
        #[case] enchants: &str,
        #[case] bears: usize,
        #[case] seats: usize,
        #[case] returns_at_all: bool,
        #[case] attached: Option<bool>,
    ) {
        let what = match enchants {
            "Creature" => r#"{"Keyword":{"Enchant":[{"Type":"Creature"}]}}"#,
            _ => r#"{"Keyword":{"EnchantPlayer":{}}}"#,
        };
        let aura = mtg_cards::CardDefinition::new("Aura")
            .with_type(mtg_core::card::CardType::Enchantment)
            .with_subtype("Aura")
            .with_rules(serde_json::from_str(what).unwrap());
        let mut fields = vec![Vec::new(); seats];
        fields[0] = vec![
            std::sync::Arc::new(
                mtg_cards::CardDefinition::new("Source")
                    .with_type(mtg_core::card::CardType::Enchantment),
            ),
            std::sync::Arc::new(aura),
        ];
        fields[1] = (0..bears).map(|_| creature("Bear", 2, 2)).collect();
        let mut game = state(vec![Vec::new(); seats], fields);
        let ids = game.zone(Zone::Battlefield).to_vec();
        let source = game.object(ids[0]).unwrap().reference();
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: ids[1],
                from: Zone::Battlefield,
                to: Zone::Exile,
                cause: ZoneCause::ExiledUntil { by: source },
            },
        )
        .unwrap();
        leave(&mut game, source);
        let events = returns(&game);
        assert_eq!(!events.is_empty(), returns_at_all, "{events:?}");
        let has_host = events.iter().any(|event| {
            matches!(
                event,
                Event::Attached { .. } | Event::AttachedToPlayer { .. }
            )
        });
        assert_eq!(has_host, attached.unwrap_or(false), "{events:?}");
        assert_eq!(
            rul6_asks_host(&game, &events),
            returns_at_all && attached.is_none()
        );
    }

    /// Seat 1's hand card Bolt is exiled until seat 0's Maggot leaves; the card back goes to the hand it came from.
    #[rstest]
    #[case::the_exiler_leaves(true)]
    #[case::the_exiler_stays(false)]
    fn ep31_a_card_exiled_from_a_hand_returns_to_its_owners_hand(#[case] leaves: bool) {
        let mut game = state(
            vec![vec![], vec![creature("Bolt", 1, 1)]],
            vec![vec![creature("Maggot", 1, 1)], vec![]],
        );
        let maggot = game
            .object(game.zone(Zone::Battlefield)[0])
            .unwrap()
            .reference();
        let bolt = game.zone(Zone::Hand(FOE))[0];
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: bolt,
                from: Zone::Hand(FOE),
                to: Zone::Exile,
                cause: ZoneCause::ExiledUntil { by: maggot },
            },
        )
        .unwrap();
        if leaves {
            leave(&mut game, maggot);
        }
        let events = returns(&game);
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        let card = game.object(bolt).unwrap();
        let (zone, waits) = if leaves {
            (Zone::Hand(FOE), false)
        } else {
            (Zone::Exile, true)
        };
        assert_eq!(card.zone(), zone, "{events:?}");
        assert_eq!(card.exiled_from_hand.is_some(), waits);
    }

    #[test]
    fn a_card_waits_while_its_permanent_stays() {
        let (game, [_, _, bear, ogre]) = game(true);
        assert_eq!(returns(&game).len(), 0);
        assert_eq!(game.object(bear.id).unwrap().zone(), Zone::Exile);
        assert!(game.object(ogre.id).unwrap().exiled_until().is_some());
    }

    #[rstest]
    #[case::source_a(0, 2, 3)]
    #[case::source_b(1, 3, 2)]
    fn only_the_card_of_the_permanent_that_left_returns(
        #[case] leaving: usize,
        #[case] returns_at: usize,
        #[case] stays_at: usize,
    ) {
        let (mut game, refs) = game(true);
        leave(&mut game, refs[leaving]);
        let events = returns(&game);
        assert!(
            matches!(
                events.as_slice(),
                [Event::ZoneChanged { object, from: Zone::Exile, to: Zone::Battlefield, cause: ZoneCause::Moved }]
                    if *object == refs[returns_at].id
            ),
            "{events:?}"
        );
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        let back = game.object(refs[returns_at].id).unwrap();
        assert_eq!(back.zone(), Zone::Battlefield);
        assert_eq!(back.owner(), FOE);
        assert_eq!(back.controller(), FOE);
        assert_eq!(back.exiled_until(), None);
        assert!(back.counter() > refs[returns_at].counter + 1);
        assert_eq!(game.object(refs[stays_at].id).unwrap().zone(), Zone::Exile);
        assert_eq!(returns(&game).len(), 0, "nothing returns twice");
    }

    #[test]
    fn a_permanent_that_came_back_as_a_new_object_is_not_the_one_the_card_waits_for() {
        let (mut game, [a, ..]) = game(true);
        leave(&mut game, a);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: a.id,
                from: Zone::Graveyard(ME),
                to: Zone::Battlefield,
                cause: ZoneCause::Moved,
            },
        )
        .unwrap();
        assert_eq!(returns(&game).len(), 1, "the new object is not the source");
    }

    #[test]
    fn a_card_moved_from_exile_by_another_effect_is_no_longer_watched() {
        let (mut game, [a, _, bear, _]) = game(true);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: bear.id,
                from: Zone::Exile,
                to: Zone::Graveyard(FOE),
                cause: ZoneCause::Moved,
            },
        )
        .unwrap();
        leave(&mut game, a);
        assert_eq!(returns(&game).len(), 0);
    }

    #[test]
    fn nothing_is_watched_in_a_game_that_exiled_nothing_until() {
        let (mut game, [a, ..]) = game(false);
        leave(&mut game, a);
        assert_eq!(returns(&game).len(), 0);
        assert!(!game.possible.linked_exile);
    }

    /// `seats` seats; seat 1's Bear was exiled until an opponent of seat 0 becomes the monarch, and seat 0 is the monarch.
    fn jailed(seats: usize) -> (GameState, ObjectRef) {
        let mut battlefields = vec![vec![creature("Jailer", 1, 1)], vec![creature("Bear", 2, 2)]];
        battlefields.resize(seats, Vec::new());
        let mut game = state(vec![Vec::new(); seats], battlefields);
        let bear = game
            .object(game.zone(Zone::Battlefield)[1])
            .unwrap()
            .reference();
        apply_event(
            &mut game,
            &Event::MonarchChanged {
                player: ME,
                object: None,
            },
        )
        .unwrap();
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: bear.id,
                from: Zone::Battlefield,
                to: Zone::Exile,
                cause: ZoneCause::ExiledUntilMonarch { by: ME },
            },
        )
        .unwrap();
        (game, bear)
    }

    #[rstest]
    #[case::the_exiler_takes_it_again(2, 0, false)]
    #[case::the_only_opponent(2, 1, true)]
    #[case::an_opponent_among_three(3, 2, true)]
    #[case::the_first_opponent_among_three(3, 1, true)]
    #[case::the_last_of_four(4, 3, true)]
    #[case::the_exiler_among_four(4, 0, false)]
    fn a_card_exiled_until_an_opponent_becomes_the_monarch_returns_when_one_does(
        #[case] seats: usize,
        #[case] becomes: usize,
        #[case] returns_now: bool,
    ) {
        let (mut game, bear) = jailed(seats);
        assert_eq!(
            returns(&game).len(),
            0,
            "it waits while the exiler holds it"
        );
        assert_eq!(game.object(bear.id).unwrap().zone(), Zone::Exile);
        apply_event(
            &mut game,
            &Event::MonarchChanged {
                player: PlayerId::from_index(becomes),
                object: None,
            },
        )
        .unwrap();
        let events = returns(&game);
        assert_eq!(events.len(), usize::from(returns_now), "{events:?}");
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        let back = game.object(bear.id).unwrap();
        assert_eq!(back.zone() == Zone::Battlefield, returns_now);
        assert_eq!(returns(&game).len(), 0, "nothing returns twice");
    }

    #[test]
    fn the_exiler_leaving_the_battlefield_does_not_return_the_card() {
        let (mut game, bear) = jailed(3);
        let jailer = game.zone(Zone::Battlefield)[0];
        let jailer = game.object(jailer).unwrap().reference();
        leave(&mut game, jailer);
        assert_eq!(returns(&game).len(), 0);
        assert_eq!(game.object(bear.id).unwrap().zone(), Zone::Exile);
    }

    #[test]
    fn a_released_card_still_returns_after_the_designation_moves_on() {
        let (mut game, bear) = jailed(2);
        apply_event(
            &mut game,
            &Event::MonarchChanged {
                player: FOE,
                object: None,
            },
        )
        .unwrap();
        assert_eq!(returns(&game).len(), 1);
        apply_event(
            &mut game,
            &Event::MonarchChanged {
                player: ME,
                object: None,
            },
        )
        .unwrap();
        // The designation back with its exiler does not take the release back.
        assert_eq!(returns(&game).len(), 1);
        assert_eq!(game.object(bear.id).unwrap().zone(), Zone::Exile);
    }

    #[test]
    fn a_monarch_who_leaves_the_game_passes_it_to_an_opponent_who_frees_the_card() {
        let (mut game, bear) = jailed(3);
        let lost = Event::PlayerLost {
            player: ME,
            reason: crate::player::LossReason::Conceded,
        };
        apply_event(&mut game, &lost).unwrap();
        // The state-based check gives the title on (CR 725.4).
        let passed = crate::monarch::sba(&game).unwrap();
        apply_event(&mut game, &passed).unwrap();
        assert_eq!(game.monarch(), Some(FOE));
        assert_eq!(returns(&game).len(), 1);
        assert_eq!(game.object(bear.id).unwrap().zone(), Zone::Exile);
    }

    #[test]
    fn a_card_moved_on_before_the_designation_moves_stays_where_it_is() {
        let (mut game, bear) = jailed(2);
        apply_event(
            &mut game,
            &Event::ZoneChanged {
                object: bear.id,
                from: Zone::Exile,
                to: Zone::Graveyard(FOE),
                cause: ZoneCause::Moved,
            },
        )
        .unwrap();
        apply_event(
            &mut game,
            &Event::MonarchChanged {
                player: FOE,
                object: None,
            },
        )
        .unwrap();
        assert_eq!(returns(&game).len(), 0);
    }

    #[test]
    fn the_wait_is_part_of_the_state_hash() {
        let (waiting, _) = jailed(2);
        let (mut released, _) = jailed(2);
        assert_eq!(waiting.state_hash(), released.state_hash());
        apply_event(
            &mut released,
            &Event::MonarchChanged {
                player: FOE,
                object: None,
            },
        )
        .unwrap();
        assert_ne!(waiting.state_hash(), released.state_hash());
    }
}
