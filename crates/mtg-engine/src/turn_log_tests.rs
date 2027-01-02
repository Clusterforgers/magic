//! Goal: the turn's log records damage, attacks, blocks, activations and counters in event order, `Pred::DidThisTurn` and `Amount::Tally` read it by player, target and combat, `Amount::SourcesDealtDamage` counts each source once and `Amount::MostDamageBySource` adds up the hits of one, a spell's counters count for its controller and an unattributed one for nobody, the damage dealt to an object by sources of a name adds up each source as it was when it dealt the damage, a new turn clears it, and an object that is not public leaves a record that counts but that no filter on its characteristics selects.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::value::{Amount, CounterKind, TallyEvent};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use rstest::rstest;

use crate::abilities::PutOnStack;
use crate::choose::{Choices, Target};
use crate::combat::{AttackTarget, DamageForm, DamageTarget};
use crate::counters::CountersChanged;
use crate::events::{Event, ZoneCause};
use crate::fixtures::{creature, state};
use crate::fold::apply_event;
use crate::object::ObjectRef;
use crate::resolve::{Resolving, Scope};
use crate::snapshot::snapshot;
use crate::state::GameState;
use crate::turn::Step;
use crate::zones::Zone;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

/// Seat 0 holds a Card in hand and controls a Bear; seat 1 controls an Ogre.
fn table() -> GameState {
    let mut game = state(
        vec![vec![creature("Card", 1, 1)], Vec::new()],
        vec![vec![creature("Bear", 2, 2)], vec![creature("Ogre", 3, 4)]],
    );
    game.possible.counter_log = true;
    game
}

/// The counters put are logged only in a game some card of which reads them: each entry keeps the permanent as it was.
#[rstest]
#[case::a_trigger_of_its_own(
    r#"{"Triggered":{"when":{"CountersPut":{"what":["This"]}},"effects":[{"Draw":{}}]}}"#,
    false
)]
#[case::a_count(
    r#"{"Triggered":{"when":{"StepBegins":{"step":"End","whose":"You"}},"effects":[{"Draw":{"count":{"Tally":{"event":"PlusOneCountersPut","who":"You","filter":[]}}}}]}}"#,
    true
)]
fn counters_are_logged_only_where_a_card_reads_them(#[case] rules: &str, #[case] logged: bool) {
    let reader = Arc::new(CardDefinition {
        rules: vec![Arc::new(serde_json::from_str(rules).unwrap())],
        ..CardDefinition::clone(&creature("Reader", 1, 1))
    });
    let mut game = state(
        vec![vec![], vec![reader]],
        vec![vec![creature("Bear", 2, 2)], vec![]],
    );
    let put = Event::CountersChanged(CountersChanged {
        on: Target::Object(named(&game, "Bear")),
        counter: CounterKind::PlusOnePlusOne,
        delta: 1,
    });
    fold(&mut game, &[put]);
    assert_eq!(game.tallies.records.len(), if logged { 2 } else { 0 });
}

fn id(state: &GameState, name: &str) -> ObjectId {
    state
        .objects()
        .find(|o| o.card().name == name)
        .map(crate::object::GameObject::id)
        .unwrap()
}

fn named(state: &GameState, name: &str) -> ObjectRef {
    state.object(id(state, name)).unwrap().reference()
}

fn fold(state: &mut GameState, events: &[Event]) {
    for event in events {
        apply_event(state, event).unwrap();
    }
}

fn hit(state: &GameState, source: &str, to: DamageTarget, amount: u32) -> Event {
    Event::DamageDealt {
        source: id(state, source),
        target: to,
        amount,
        deathtouch: false,
        form: DamageForm::Normal,
        toxic: 0,
        unpreventable: false,
    }
}

/// Whether `name` did what `pred` says, read by the Bear.
fn did(state: &GameState, name: &str, pred: Pred) -> bool {
    Scope::announcing(state, ME, named(state, "Bear"))
        .selects(&Selector(vec![pred]), named(state, name))
        .unwrap()
}

fn pred(event: TallyEvent, by: Option<Ref>, to: Option<Ref>, combat: bool) -> Pred {
    Pred::DidThisTurn {
        event,
        by,
        to,
        combat,
    }
}

fn total(state: &GameState, event: TallyEvent, who: Ref, filter: Vec<Pred>) -> i64 {
    Scope::announcing(state, ME, named(state, "Bear"))
        .amount(&Amount::Tally {
            event,
            who,
            filter: Selector(filter),
        })
        .unwrap()
}

#[rstest]
#[case::the_dealer(None, None, "Bear", true)]
#[case::not_the_victim(None, None, "Ogre", false)]
#[case::to_the_opponents(None, Some(Ref::Opponents), "Bear", true)]
#[case::not_to_me(None, Some(Ref::You), "Bear", false)]
#[case::for_my_creatures(Some(Ref::You), None, "Bear", true)]
#[case::not_for_theirs(Some(Ref::Opponents), None, "Bear", false)]
fn a_dealer_of_damage_is_found_by_whom_it_hit_and_whose_it_is(
    #[case] by: Option<Ref>,
    #[case] to: Option<Ref>,
    #[case] who: &str,
    #[case] expected: bool,
) {
    let mut game = table();
    let event = hit(&game, "Bear", DamageTarget::Player(FOE), 2);
    fold(&mut game, &[event]);
    let found = did(&game, who, pred(TallyEvent::Damaged, by, to, false));
    assert_eq!(found, expected);
}

#[test]
fn damage_adds_up_by_amount_for_the_controller_of_the_dealer() {
    let mut game = table();
    let (one, two) = (
        hit(&game, "Bear", DamageTarget::Player(FOE), 2),
        hit(&game, "Ogre", DamageTarget::Object(id(&game, "Bear")), 3),
    );
    fold(&mut game, &[one, two]);
    assert_eq!(total(&game, TallyEvent::Damaged, Ref::You, vec![]), 2);
    assert_eq!(total(&game, TallyEvent::Damaged, Ref::Opponents, vec![]), 3);
    let creatures = vec![Pred::Type(CardType::Creature)];
    assert_eq!(
        total(&game, TallyEvent::Damaged, Ref::EachPlayer, creatures),
        5
    );
}

#[test]
fn an_attack_a_block_and_the_combat_they_belong_to_are_told_apart() {
    let mut game = table();
    let begin = Event::StepBegan {
        step: Step::BeginCombat,
    };
    fold(&mut game, std::slice::from_ref(&begin));
    let attack = Event::AttackersDeclared {
        player: ME,
        attackers: vec![(id(&game, "Bear"), AttackTarget::Player(FOE))],
    };
    let block = Event::BlockersDeclared {
        player: FOE,
        blocks: vec![(id(&game, "Ogre"), id(&game, "Bear"))],
    };
    fold(&mut game, &[attack, block]);
    let attacked = pred(TallyEvent::Attacked, None, Some(Ref::Opponents), true);
    let blocked = pred(
        TallyEvent::Blocked,
        Some(Ref::Opponents),
        Some(Ref::This),
        false,
    );
    assert!(did(&game, "Bear", attacked.clone()));
    assert!(!did(&game, "Ogre", attacked));
    assert!(did(&game, "Ogre", blocked.clone()));
    assert!(!did(&game, "Bear", blocked));
    // The next combat phase starts "this combat" afresh; the turn still remembers.
    fold(&mut game, &[begin]);
    let this_combat = pred(TallyEvent::Attacked, None, None, true);
    let this_turn = pred(TallyEvent::Attacked, None, None, false);
    assert!(!did(&game, "Bear", this_combat));
    assert!(did(&game, "Bear", this_turn));
    assert_eq!(total(&game, TallyEvent::Blocked, Ref::Opponents, vec![]), 1);
}

/// "Each creature that attacked this turn": a creature that attacks in an extra combat counts once, two creatures twice.
#[rstest]
#[case::one_creature_one_combat(&["Bear"], 1, 1, 1)]
#[case::one_creature_two_combats(&["Bear"], 2, 1, 1)]
#[case::two_creatures_two_combats(&["Bear", "Ogre"], 2, 2, 2)]
fn a_creature_that_attacked_and_blocked_counts_once_however_many_combats(
    #[case] attackers: &[&str],
    #[case] combats: usize,
    #[case] attacked: i64,
    #[case] blocked: i64,
) {
    let mut game = table();
    for _ in 0..combats {
        let attack = Event::AttackersDeclared {
            player: ME,
            attackers: attackers
                .iter()
                .map(|name| (id(&game, name), AttackTarget::Player(FOE)))
                .collect(),
        };
        let block = Event::BlockersDeclared {
            player: FOE,
            blocks: attackers
                .iter()
                .map(|name| (id(&game, name), id(&game, "Bear")))
                .collect(),
        };
        let begin = Event::StepBegan {
            step: Step::BeginCombat,
        };
        fold(&mut game, &[begin, attack, block, Event::CombatEnded]);
    }
    let each = Ref::EachPlayer;
    assert_eq!(
        total(&game, TallyEvent::Attacked, each.clone(), vec![]),
        attacked
    );
    assert_eq!(total(&game, TallyEvent::Blocked, each, vec![]), blocked);
}

fn watcher() -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Watcher")
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1)
            .with_rules(Ability::Triggered {
                when: serde_json::from_str(r#"{"Attacks":{"what":[]}}"#).unwrap(),
                intervening_if: None,
                limit: None,
                from: ZoneKind::Battlefield,
                targets: Vec::new(),
                effects: Vec::new(),
            }),
    )
}

#[rstest]
#[case::an_ability_you_activated(ME, 1, 0)]
#[case::an_ability_they_activated(FOE, 0, 1)]
fn an_activation_counts_for_the_player_who_activated_it(
    #[case] who: PlayerId,
    #[case] mine: i64,
    #[case] theirs: i64,
) {
    let mut game = state(
        vec![Vec::new(), Vec::new()],
        vec![vec![watcher(), creature("Bear", 2, 2)], Vec::new()],
    );
    let source = named(&game, "Watcher");
    let put = Event::AbilityPutOnStack(Box::new(PutOnStack {
        origin: crate::abilities::AbilitySource::default(),
        object: game.next_object(),
        source,
        snapshot: snapshot(&game, source.id).unwrap(),
        ability: 0,
        controller: who,
        choices: Choices::default(),
        cause: None,
        delayed: None,
    }));
    fold(&mut game, &[put]);
    assert_eq!(total(&game, TallyEvent::Activated, Ref::You, vec![]), mine);
    assert_eq!(
        total(&game, TallyEvent::Activated, Ref::Opponents, vec![]),
        theirs
    );
}

#[test]
fn counters_count_for_the_controller_of_the_spell_that_put_them_or_else_of_the_permanent() {
    let mut game = table();
    let put = |game: &GameState, delta: i32| {
        Event::CountersChanged(CountersChanged {
            on: Target::Object(named(game, "Ogre")),
            counter: CounterKind::PlusOnePlusOne,
            delta,
        })
    };
    // No spell puts them, as when a permanent enters with them: its controller does (CR 122.6a).
    let unattributed = put(&game, 1);
    fold(&mut game, &[unattributed]);
    assert_eq!(
        total(&game, TallyEvent::CountersPut, Ref::Opponents, vec![]),
        1
    );
    let counted = pred(TallyEvent::CountersPut, None, None, false);
    assert!(did(&game, "Ogre", counted));
    // Put by my spell: three counters for me; a removal is not a put.
    game.resolving = Some(Resolving::begin(id(&game, "Card")));
    let (three, removed) = (put(&game, 3), put(&game, -1));
    fold(&mut game, &[three, removed]);
    assert_eq!(total(&game, TallyEvent::CountersPut, Ref::You, vec![]), 3);
    assert_eq!(
        total(&game, TallyEvent::CountersPut, Ref::Opponents, vec![]),
        1
    );
    let mine = pred(TallyEvent::CountersPut, Some(Ref::You), None, false);
    assert!(did(&game, "Ogre", mine));
}

#[test]
fn a_new_turn_clears_the_log() {
    let mut game = table();
    let event = hit(&game, "Bear", DamageTarget::Player(FOE), 2);
    fold(&mut game, &[event]);
    game.clear_turn_uses();
    assert_eq!(
        total(&game, TallyEvent::Damaged, Ref::EachPlayer, vec![]),
        0
    );
    assert!(!did(
        &game,
        "Bear",
        pred(TallyEvent::Damaged, None, None, false)
    ));
}

#[test]
fn a_hidden_object_counts_but_no_filter_on_it_selects_and_nothing_names_it() {
    let mut game = table();
    let card = id(&game, "Card");
    game.record(TallyEvent::CountersPut, Some(ME), (card, None), 1);
    assert_eq!(total(&game, TallyEvent::CountersPut, Ref::You, vec![]), 1);
    // A negative filter would select an absent subject: it must not.
    let not_token = vec![Pred::Not(Box::new(Pred::Token))];
    assert_eq!(
        total(&game, TallyEvent::CountersPut, Ref::You, not_token),
        0
    );
    assert_eq!(game.tallies.records[0].subject, None);
    assert!(!did(
        &game,
        "Card",
        pred(TallyEvent::CountersPut, None, None, false)
    ));
}

/// Seat 0's Bear and Wolf and seat 1's Ogre deal the damage `hits` names in order: the sources seat 0 controlled are
/// counted once each, however often they dealt damage.
#[rstest]
#[case::none(&[], 0, 0)]
#[case::one_source_twice(&[("Bear", 2), ("Bear", 1)], 1, 0)]
#[case::two_of_mine(&[("Bear", 2), ("Wolf", 1)], 2, 0)]
#[case::theirs_apart(&[("Bear", 2), ("Ogre", 3), ("Ogre", 1)], 1, 1)]
fn r5502_sources_that_dealt_damage_are_counted_once_each(
    #[case] hits: &[(&str, u32)],
    #[case] mine: i64,
    #[case] theirs: i64,
) {
    let mut game = state(
        vec![Vec::new(), Vec::new()],
        vec![
            vec![creature("Bear", 2, 2), creature("Wolf", 1, 1)],
            vec![creature("Ogre", 3, 4)],
        ],
    );
    for (source, amount) in hits {
        let to = if *source == "Ogre" { ME } else { FOE };
        let event = hit(&game, source, DamageTarget::Player(to), *amount);
        fold(&mut game, &[event]);
    }
    let count = |who: Ref| {
        Scope::announcing(&game, ME, named(&game, "Bear"))
            .amount(&Amount::SourcesDealtDamage(who))
            .unwrap()
    };
    assert_eq!(count(Ref::You), mine);
    assert_eq!(count(Ref::Opponents), theirs);
}

#[rstest]
#[case::none(&[], 0, 0)]
#[case::one_hit(&[("Bear", 5)], 5, 0)]
#[case::one_source_adds_up(&[("Bear", 2), ("Bear", 3)], 5, 0)]
#[case::two_sources_apart(&[("Bear", 3), ("Wolf", 4)], 4, 0)]
#[case::theirs_apart(&[("Bear", 2), ("Ogre", 3), ("Ogre", 3)], 2, 6)]
fn r6008_the_most_damage_one_source_dealt_adds_its_hits_up(
    #[case] hits: &[(&str, u32)],
    #[case] mine: i64,
    #[case] theirs: i64,
) {
    let mut game = state(
        vec![Vec::new(), Vec::new()],
        vec![
            vec![creature("Bear", 2, 2), creature("Wolf", 1, 1)],
            vec![creature("Ogre", 3, 4)],
        ],
    );
    for (source, amount) in hits {
        let to = if *source == "Ogre" { ME } else { FOE };
        let event = hit(&game, source, DamageTarget::Player(to), *amount);
        fold(&mut game, &[event]);
    }
    let most = |who: Ref| {
        Scope::announcing(&game, ME, named(&game, "Bear"))
            .amount(&Amount::MostDamageBySource(who))
            .unwrap()
    };
    assert_eq!(most(Ref::You), mine);
    assert_eq!(most(Ref::Opponents), theirs);
}

const EFFIGY: &str = "Blazing Effigy";

/// Seat 0 controls two Blazing Effigies and a Bear; seat 1 controls a third Effigy.
fn effigies() -> GameState {
    state(
        vec![vec![creature("Card", 1, 1)], Vec::new()],
        vec![
            vec![
                creature(EFFIGY, 0, 3),
                creature(EFFIGY, 0, 3),
                creature("Bear", 2, 2),
            ],
            vec![creature(EFFIGY, 0, 3)],
        ],
    )
}

/// The object a label names: `e1` and `e2` are seat 0's Effigies, `e3` is seat 1's, in order, and `bear` is the Bear.
fn labelled(state: &GameState, label: &str) -> ObjectId {
    let effigy = |nth: usize| {
        state
            .objects()
            .filter(|o| o.card().name == EFFIGY)
            .map(crate::object::GameObject::id)
            .nth(nth)
            .unwrap()
    };
    match label {
        "e1" => effigy(0),
        "e2" => effigy(1),
        "e3" => effigy(2),
        _ => id(state, "Bear"),
    }
}

fn hits_between(state: &mut GameState, hits: &[(&str, &str, u32)]) {
    for (source, to, amount) in hits {
        let event = Event::DamageDealt {
            source: labelled(state, source),
            target: DamageTarget::Object(labelled(state, to)),
            amount: *amount,
            deathtouch: false,
            form: DamageForm::Normal,
            toxic: 0,
            unpreventable: false,
        };
        fold(state, &[event]);
    }
}

/// "The amount of damage dealt to this creature this turn by other sources named Blazing Effigy", read by the first
/// Effigy.
fn from_other_effigies(state: &GameState) -> i64 {
    let first = state.object(labelled(state, "e1")).unwrap().reference();
    let by = Selector(vec![Pred::Other, Pred::Named(EFFIGY.to_owned())]);
    Scope::announcing(state, ME, first)
        .amount(&Amount::DamageToFromSources { to: Ref::This, by })
        .unwrap()
}

#[rstest]
#[case::nothing(&[], 0)]
#[case::another_effigy(&[("e2", "e1", 2)], 2)]
#[case::two_effigies_add_up(&[("e2", "e1", 2), ("e3", "e1", 1)], 3)]
#[case::one_effigy_hitting_twice(&[("e2", "e1", 1), ("e2", "e1", 2)], 3)]
#[case::a_bear_is_another_name(&[("bear", "e1", 2)], 0)]
#[case::a_bear_beside_an_effigy(&[("bear", "e1", 2), ("e2", "e1", 1)], 1)]
#[case::its_own_damage_is_no_other_source(&[("e1", "e1", 1)], 0)]
#[case::damage_to_a_bear_is_not_to_it(&[("e2", "bear", 2)], 0)]
#[case::damage_to_another_effigy_is_not_to_it(&[("e2", "e3", 2), ("e1", "e2", 1)], 0)]
fn r378d_damage_by_other_sources_of_the_name_is_added_up(
    #[case] hits: &[(&str, &str, u32)],
    #[case] expected: i64,
) {
    let mut game = effigies();
    hits_between(&mut game, hits);
    assert_eq!(from_other_effigies(&game), expected);
}

#[test]
fn r378d_damage_of_an_earlier_turn_is_not_counted_and_a_source_that_left_still_is() {
    let mut game = effigies();
    hits_between(&mut game, &[("e2", "e1", 2)]);
    game.clear_turn_uses();
    assert_eq!(from_other_effigies(&game), 0, "dealt before this turn");
    hits_between(&mut game, &[("e3", "e1", 1)]);
    let dying = labelled(&game, "e3");
    fold(
        &mut game,
        &[Event::ZoneChanged {
            object: dying,
            from: Zone::Battlefield,
            to: Zone::Graveyard(FOE),
            cause: ZoneCause::Destroyed,
        }],
    );
    assert_eq!(
        from_other_effigies(&game),
        1,
        "the Effigy that dealt it is in a graveyard now"
    );
}

#[test]
fn r378d_a_hidden_source_matches_only_an_empty_filter() {
    let mut game = effigies();
    let first = game.object(labelled(&game, "e1")).unwrap().reference();
    let card = id(&game, "Card");
    game.record(
        TallyEvent::Damaged,
        None,
        (card, Some(Target::Object(first))),
        2,
    );
    assert_eq!(from_other_effigies(&game), 0);
    let anything = Amount::DamageToFromSources {
        to: Ref::This,
        by: Selector(Vec::new()),
    };
    let read = Scope::announcing(&game, ME, first).amount(&anything);
    assert_eq!(read.unwrap(), 2);
}

/// The Ogre, hit by the Bear, before or after it died of it.
#[rstest]
#[case::a_creature(CardType::Creature, false, true)]
#[case::a_creature_the_damage_killed(CardType::Creature, true, true)]
#[case::no_battle(CardType::Battle, false, false)]
#[case::no_battle_once_dead(CardType::Battle, true, false)]
fn clread26_what_was_hit_is_judged_as_it_was(
    #[case] kind: CardType,
    #[case] dead: bool,
    #[case] expected: bool,
) {
    let mut game = table();
    let ogre = id(&game, "Ogre");
    let event = hit(&game, "Bear", DamageTarget::Object(ogre), 4);
    fold(&mut game, &[event]);
    if dead {
        let died = Event::ZoneChanged {
            object: ogre,
            from: Zone::Battlefield,
            to: Zone::Graveyard(FOE),
            cause: ZoneCause::Destroyed,
        };
        fold(&mut game, &[died]);
    }
    let to = Ref::Each(Selector(vec![Pred::Type(kind)]));
    let found = did(
        &game,
        "Bear",
        pred(TallyEvent::Damaged, None, Some(to), false),
    );
    assert_eq!(found, expected);
}

/// The events the snapshot log keeps are found by the object as it was then and by the player they count for.
#[rstest]
#[case::sacrificed(ZoneCause::Sacrificed, None, true)]
#[case::by_its_controller(ZoneCause::Sacrificed, Some(Ref::You), true)]
#[case::by_no_opponent(ZoneCause::Sacrificed, Some(Ref::Opponents), false)]
#[case::destroyed(ZoneCause::Destroyed, None, false)]
fn clread26_a_sacrifice_is_known_of_the_permanent(
    #[case] cause: ZoneCause,
    #[case] by: Option<Ref>,
    #[case] expected: bool,
) {
    let mut game = table();
    let bear = named(&game, "Bear");
    let gone = Event::ZoneChanged {
        object: bear.id,
        from: Zone::Battlefield,
        to: Zone::Graveyard(ME),
        cause,
    };
    fold(&mut game, &[gone]);
    let scope = Scope::announcing(&game, ME, named(&game, "Ogre"));
    let done =
        |object| scope.did_this_turn(TallyEvent::Sacrificed, (by.as_ref(), None), false, object);
    assert_eq!(done(bear), expected);
    assert!(!done(named(&game, "Ogre")));
}
