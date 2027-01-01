//! Goal: a card whose effect ends after it left the battlefield keeps what a static ability gives the cards of the zone it lies in; an event that changes one permanent (it dies, leaves, arrives, takes a counter or an effect) leaves the layers of the others while no effect reads one permanent for another and none of those changed reaches others, a permanent that reads something for itself alone counting as changed with it and one put face down reading nothing, and nothing patched where the order of two effects hangs on what one does to a permanent; it has the whole pass made again otherwise, however many events come between two readings, and either way every reading, that of a twin taken before included, is what a new pass makes.
use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use rstest::rstest;

use super::tests::rules;
use super::*;
use crate::characteristics::characteristics;
use crate::choose::Target;
use crate::counters::CountersChanged;
use crate::effects::Duration;
use crate::events::{DeathCause, Event, ZoneCause};
use crate::fixtures::{creature, setup};
use crate::fold::apply_event;
use crate::tokens::TokenCreated;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

const ANTHEM: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const OF_ITSELF: &str = r#"{"Static":{"affected":"This","mods":[{"AddType":"Artifact"}]}}"#;
const OWN_GRAVES: &str = r#"{"Static":{"affected":"This","mods":[{"AddType":"Creature"},{"SetPT":{"power":{"Count":[{"In":"Graveyard"}]},"toughness":1}}]}}"#;
const OWN_LIFE: &str = r#"{"Static":{"affected":"This","mods":[{"AddType":"Creature"},{"SetPT":{"power":{"Life":"You"},"toughness":1}}]}}"#;
const OWN_COUNT: &str = r#"{"Static":{"affected":"This","mods":[{"AddType":"Creature"},{"SetPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":1}}]}}"#;
const COUNTS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Creature"}]},"toughness":0}}]}}"#;
/// The size of one creature is how many enchantments there are, as an Aura on it may say.
const WORN: &str = r#"{"Static":{"affected":{"Each":[{"Named":"Fox"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"Type":"Enchantment"},{"ControlledBy":"You"}]},"toughness":{"Times":{"of":{"Count":[{"Type":"Enchantment"}]},"by":2}}}}]}}"#;
/// A permanent that is larger while there are enough creatures, and one whose bearer is while it is black.
const ENOUGH: &str = r#"{"Static":{"affected":"This","condition":{"Compare":{"left":{"Count":[{"Type":"Creature"},"Other"]},"op":"Ge","right":5}},"mods":[{"AddKeyword":"Flying"}]}}"#;
const BEARER: &str = r#"{"Static":{"affected":"Attached","condition":{"Matches":{"subject":"Attached","selector":[{"Color":"Black"}]}},"mods":[{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const GRAVES: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Count":[{"In":"Graveyard"}]},"toughness":0}}]}}"#;
const LIFE: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"ModifyPT":{"power":{"Life":"You"},"toughness":0}}]}}"#;

/// The kinds of event a game goes through most.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Happens {
    Dies,
    Bounced,
    Token,
    TokenThatReachesOthers,
    Enchants,
    Counter,
    KeywordCounter,
    Effect,
    EffectEnds,
    LifeLost,
    LifeGained,
    SourceLeaves,
}

use Happens::{
    Bounced, Counter, Dies, Effect, EffectEnds, Enchants, KeywordCounter, LifeGained, LifeLost,
    SourceLeaves, Token, TokenThatReachesOthers,
};

const ALL: [Happens; 12] = [
    Dies,
    Bounced,
    Token,
    TokenThatReachesOthers,
    Enchants,
    Counter,
    KeywordCounter,
    Effect,
    EffectEnds,
    LifeLost,
    LifeGained,
    SourceLeaves,
];

/// Seat 0 with a permanent that has `ability` and creatures with a counter and an effect, seat 1 with two more; a counter
/// has been on a permanent, so the layers look for them.
fn table(ability: &str) -> GameState {
    let source = CardDefinition::new("Source")
        .with_type(CardType::Enchantment)
        .with_rules(rules(ability));
    let mine = vec![
        Arc::new(source),
        creature("Bear", 2, 2),
        creature("Ox", 1, 3),
        creature("Fox", 1, 1),
    ];
    let theirs = vec![creature("Elk", 3, 3), creature("Owl", 1, 1)];
    let mut game = GameState::from_setup(&setup(vec![vec![], vec![]], vec![mine, theirs])).unwrap();
    for event in [counter(&game, "Elk", "+1/+1"), effect(&game, 0)] {
        apply_event(&mut game, &event).unwrap();
    }
    game
}

fn named(game: &GameState, name: &str) -> ObjectRef {
    let named = |object: &&GameObject| object.card().name == name;
    game.objects().find(named).unwrap().reference()
}

fn counter(game: &GameState, on: &str, kind: &str) -> Event {
    let kind: CounterKind = serde_json::from_value(serde_json::json!(kind))
        .unwrap_or_else(|_| CounterKind::Other(kind.to_owned()));
    Event::CountersChanged(CountersChanged {
        on: Target::Object(named(game, on)),
        counter: kind,
        delta: 1,
    })
}

fn effect(game: &GameState, id: u64) -> Event {
    effect_on(game, "Fox", id)
}

fn effect_on(game: &GameState, on: &str, id: u64) -> Event {
    Event::EffectCreated {
        effect: Box::new(ContinuousEffect::new(
            EffectId(id),
            Selector::Objects(vec![named(game, on)]),
            Modification::ModifyPowerToughness {
                power: 3,
                toughness: 0,
            },
            Duration::UntilEndOfTurn,
            5,
        )),
    }
}

fn token(game: &GameState, definition: CardDefinition) -> Event {
    Event::TokenCreated(TokenCreated {
        object: game.next_object(),
        copy_of: None,
        back_up: false,
        controller: ME,
        name: definition.name.clone(),
        tapped: false,
        attacking: None,
        blocking: None,
        definition: Arc::new(definition),
    })
}

fn event(game: &GameState, happens: Happens) -> Event {
    match happens {
        Dies => Event::CreatureDied {
            object: named(game, "Ox").id,
            cause: DeathCause::LethalDamage,
        },
        Bounced => Event::ZoneChanged {
            object: named(game, "Owl").id,
            from: Zone::Battlefield,
            to: Zone::Hand(FOE),
            cause: ZoneCause::Moved,
        },
        Token => token(game, (*creature("Goblin", 1, 1)).clone()),
        TokenThatReachesOthers => token(
            game,
            (*creature("Lord", 1, 1)).clone().with_rules(rules(ANTHEM)),
        ),
        Enchants => token(
            game,
            CardDefinition::new("Shrine").with_type(CardType::Enchantment),
        ),
        Counter => counter(game, "Bear", "+1/+1"),
        KeywordCounter => counter(game, "Bear", "flying"),
        Effect => effect(game, 1),
        EffectEnds => Event::EffectExpired { id: EffectId(0) },
        LifeLost => Event::LifeLost {
            player: ME,
            amount: 2,
        },
        LifeGained => Event::LifeGained {
            player: ME,
            amount: 3,
        },
        SourceLeaves => Event::ZoneChanged {
            object: named(game, "Source").id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Destroyed,
        },
    }
}

/// What the layers make of everything, read through the state.
fn everything(game: &GameState) -> Vec<Option<crate::characteristics::Characteristics>> {
    game.objects()
        .map(|object| characteristics(game, object.id()))
        .collect()
}

/// Whether reading `game` made a whole pass; what it read is what a new pass makes.
fn made_anew(game: &GameState, after: &dyn fmt::Debug) -> bool {
    COMPUTED.with(|count| count.set(0));
    let read = everything(game);
    let made = COMPUTED.with(Cell::get);
    // A plain clone works out its own.
    assert_eq!(read, everything(&game.clone()), "{after:?}");
    made > 0
}

#[rstest]
#[case::an_anthem(ANTHEM, &[TokenThatReachesOthers, SourceLeaves])]
#[case::of_itself(OF_ITSELF, &[TokenThatReachesOthers])]
#[case::graveyards_for_itself(OWN_GRAVES, &[TokenThatReachesOthers])]
#[case::a_life_total_for_itself(OWN_LIFE, &[TokenThatReachesOthers])]
#[case::a_count_of_creatures_for_itself(OWN_COUNT, &[Dies, Bounced, Token, TokenThatReachesOthers])]
#[case::a_count_of_enchantments_for_one(WORN, &[TokenThatReachesOthers, Enchants, Effect, EffectEnds, SourceLeaves])]
#[case::enough_creatures_for_itself(ENOUGH, &[Dies, Bounced, Token, TokenThatReachesOthers])]
#[case::what_its_bearer_is(BEARER, &[TokenThatReachesOthers, SourceLeaves])]
#[case::a_count_of_creatures(COUNTS, &[Dies, Bounced, Token, TokenThatReachesOthers, Counter, KeywordCounter, Effect, EffectEnds, SourceLeaves])]
#[case::a_count_of_graveyards(GRAVES, &[Dies, Bounced, Token, TokenThatReachesOthers, Enchants, SourceLeaves])]
#[case::a_life_total(LIFE, &[TokenThatReachesOthers, LifeLost, LifeGained, SourceLeaves])]
#[case::no_static(r#"{"Keyword":"Vigilance"}"#, &[TokenThatReachesOthers])]
fn only_what_an_effect_reads_across_permanents_is_worked_out_again(
    #[case] ability: &str,
    #[case] anew: &[Happens],
) {
    for happens in ALL {
        let mut game = table(ability);
        everything(&game);
        let before = game.twin();
        let was = everything(&before);
        let event = event(&game, happens);
        apply_event(&mut game, &event).unwrap();
        let made = made_anew(&game, &happens);
        assert_eq!(made, anew.contains(&happens), "{happens:?}");
        assert_eq!(everything(&before), was, "the twin after {happens:?}");
    }
}

/// An effect for as long as one permanent has a counter reads that permanent alone: no event works out the others again, and
/// it ends with the last counter.
#[rstest]
#[case::a_size(Modification::ModifyPowerToughness { power: 2, toughness: 2 })]
#[case::no_attack(Modification::CantAttackYou { you: ME, attacked: mtg_cards::modify::Attacked::Both })]
fn an_effect_that_lasts_with_a_counter_follows_its_permanent(#[case] modification: Modification) {
    let mut game = table(ANTHEM);
    let owl = named(&game, "Owl");
    let vow = CounterKind::Other("vow".to_owned());
    let lasting = Event::EffectCreated {
        effect: Box::new(ContinuousEffect::new(
            EffectId(8),
            Selector::Objects(vec![owl]),
            modification,
            Duration::WhileHasCounter(Box::new(vow.clone())),
            9,
        )),
    };
    let vows = |delta| {
        Event::CountersChanged(CountersChanged {
            on: Target::Object(owl),
            counter: vow.clone(),
            delta,
        })
    };
    everything(&game);
    let others = [Counter, Dies, LifeLost, Token].map(|happens| event(&game, happens));
    let held = |game: &GameState| {
        let changed = game.layers().get(owl.id).map(|held| held.applied.len());
        changed.unwrap_or_default()
    };
    let before = held(&game);
    apply_event(&mut game, &vows(1)).unwrap();
    apply_event(&mut game, &lasting).unwrap();
    assert!(!made_anew(&game, &"the effect begins"));
    assert_eq!(held(&game), before + 1);
    for happens in others {
        apply_event(&mut game, &happens).unwrap();
        assert!(!made_anew(&game, &happens));
    }
    assert_eq!(held(&game), before + 1);
    apply_event(&mut game, &vows(-1)).unwrap();
    assert!(!made_anew(&game, &"the counter goes"));
    assert_eq!(held(&game), before);
}

/// Every pair of events with no reading between them, then a third after a reading.
#[rstest]
fn events_between_two_readings_add_up(
    #[values(
        ANTHEM, OF_ITSELF, OWN_GRAVES, OWN_LIFE, OWN_COUNT, WORN, ENOUGH, BEARER, COUNTS, GRAVES,
        LIFE
    )]
    ability: &str,
    #[values(Dies, Token, Enchants, Counter, Effect, EffectEnds, LifeLost)] first: Happens,
    #[values(Bounced, KeywordCounter, TokenThatReachesOthers, SourceLeaves)] second: Happens,
) {
    let mut game = table(ability);
    everything(&game);
    for happens in [first, second] {
        let event = event(&game, happens);
        apply_event(&mut game, &event).unwrap();
    }
    made_anew(&game, &(first, second));
    let event = event(&game, LifeGained);
    apply_event(&mut game, &event).unwrap();
    let event = token(&game, (*creature("Late", 2, 2)).clone());
    apply_event(&mut game, &event).unwrap();
    made_anew(&game, &(first, second, "then more"));
}

/// A card arrives as printed and is turned face down in the same event, so what is read in between is not what it reads.
#[rstest]
fn a_permanent_put_face_down_reads_nothing_afterwards(
    #[values(
        ANTHEM, OF_ITSELF, OWN_GRAVES, OWN_LIFE, OWN_COUNT, WORN, ENOUGH, BEARER, COUNTS, GRAVES,
        LIFE
    )]
    ability: &str,
    #[values(true, false)] face_down: bool,
) {
    let secret = CardDefinition::new("Secret")
        .with_type(CardType::Creature)
        .with_rules(rules(ability));
    let others = vec![creature("Bear", 2, 2), creature("Ox", 1, 3)];
    let mut game = GameState::from_setup(&setup(
        vec![vec![Arc::new(secret)], vec![]],
        vec![others, vec![]],
    ))
    .unwrap();
    everything(&game);
    let arrives = Event::ZoneChanged {
        object: named(&game, "Secret").id,
        from: Zone::Hand(ME),
        to: Zone::Battlefield,
        cause: if face_down {
            ZoneCause::Manifested { by: ME }
        } else {
            ZoneCause::Moved
        },
    };
    apply_event(&mut game, &arrives).unwrap();
    made_anew(&game, &arrives);
    for event in [counter(&game, "Bear", "+1/+1"), effect_on(&game, "Ox", 7)] {
        apply_event(&mut game, &event).unwrap();
        let anew = made_anew(&game, &event);
        assert!(!face_down || !anew, "{event:?}");
    }
}

/// Seat 0 with an enchantment for each of `abilities`, oldest first, and a red artifact creature.
fn under(abilities: &[&str]) -> GameState {
    let sources = abilities.iter().enumerate().map(|(nth, ability)| {
        let source = CardDefinition::new(format!("Source {nth}"));
        Arc::new(
            source
                .with_type(CardType::Enchantment)
                .with_rules(rules(ability)),
        )
    });
    let machine = CardDefinition::new("Machine")
        .with_type(CardType::Artifact)
        .with_type(CardType::Creature)
        .with_power_toughness(1, 1)
        .with_rules(rules(
            r#"{"Static":{"affected":"This","mods":[{"SetColors":["Red"]}],"defining":true}}"#,
        ));
    let mine = sources.chain([Arc::new(machine)]).collect();
    GameState::from_setup(&setup(vec![vec![], vec![]], vec![mine, vec![]])).unwrap()
}

const LOSES: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Enchantment"},{"Not":{"Named":"Source 1"}}]},"mods":["LoseAbilities"]}}"#;
const TYPES_AND_COLORS: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddSubtype":"Elf"},{"SetColors":["Green"]}]}}"#;
const ABILITY_AND_SIZE: &str = r#"{"Static":{"affected":{"Each":[{"Type":"Creature"}]},"mods":[{"AddKeyword":"Flying"},{"ModifyPT":{"power":1,"toughness":1}}]}}"#;
const BLACK_IS_GREEN: &str =
    r#"{"Static":{"affected":{"Each":[{"Color":"Black"}]},"mods":[{"SetColors":["Green"]}]}}"#;
const ARTIFACTS_ARE_BLACK: &str =
    r#"{"Static":{"affected":{"Each":[{"Type":"Artifact"}]},"mods":[{"SetColors":["Black"]}]}}"#;

/// A creature that arrives, takes a counter or an effect is what a new pass makes of it: under a source whose ability is
/// taken away once it began to apply (CR 613.6), and under two effects of which one depends on the other for a permanent
/// that is not the one that arrives (CR 613.8).
#[rstest]
#[case::types_before_the_loss(&[TYPES_AND_COLORS, LOSES])]
#[case::types_before_an_older_loss(&[ANTHEM, LOSES, TYPES_AND_COLORS])]
#[case::size_after_the_loss(&[ABILITY_AND_SIZE, LOSES])]
#[case::one_color_effect_depends_on_another(&[BLACK_IS_GREEN, ARTIFACTS_ARE_BLACK])]
#[case::the_same_the_other_way_round(&[ARTIFACTS_ARE_BLACK, BLACK_IS_GREEN])]
fn an_arrival_is_what_every_effect_of_the_table_makes_of_it(#[case] abilities: &[&str]) {
    let mut game = under(abilities);
    everything(&game);
    let black = (*creature("Raven", 1, 1))
        .clone()
        .with_type(CardType::Artifact)
        .with_rules(rules(
            r#"{"Static":{"affected":"This","mods":[{"SetColors":["Black"]}],"defining":true}}"#,
        ));
    let arrives = token(&game, black);
    apply_event(&mut game, &arrives).unwrap();
    made_anew(&game, &arrives);
    for event in [
        counter(&game, "Raven", "+1/+1"),
        effect_on(&game, "Raven", 1),
        counter(&game, "Machine", "+1/+1"),
    ] {
        apply_event(&mut game, &event).unwrap();
        made_anew(&game, &event);
    }
}

/// A card the static ability holds in another zone is still held there once an effect that named it on the battlefield
/// ends (The Necrobloom, with a creature sacrificed after "gets +2/+2 until end of turn").
#[rstest]
#[case::a_graveyard(r#"[{"In":"Graveyard"}]"#, Zone::Graveyard(ME), true)]
#[case::a_hand(r#"[{"In":"Hand"}]"#, Zone::Hand(ME), true)]
#[case::exile(r#"[{"In":"Exile"}]"#, Zone::Exile, true)]
#[case::everywhere_else(r#"[{"Not":{"In":"Battlefield"}}]"#, Zone::Graveyard(ME), true)]
#[case::another_zone(r#"[{"In":"Hand"}]"#, Zone::Graveyard(ME), false)]
fn a_card_held_in_another_zone_outlives_its_effect(
    #[case] cards: &str,
    #[case] to: Zone,
    #[case] given: bool,
) {
    let ability = format!(
        r#"{{"Static":{{"affected":{{"Each":{cards}}},"mods":[{{"AddKeyword":"Flying"}}]}}}}"#
    );
    let mut game = table(&ability);
    everything(&game);
    let fox = named(&game, "Fox").id;
    let leaves = Event::ZoneChanged {
        object: fox,
        from: Zone::Battlefield,
        to,
        cause: ZoneCause::Moved,
    };
    for event in [leaves, Event::EffectExpired { id: EffectId(0) }] {
        apply_event(&mut game, &event).unwrap();
        made_anew(&game, &event);
        let flies = crate::keywords::has_keyword(&game, fox, &mtg_cards::keyword::Keyword::Flying);
        assert_eq!(flies, given, "{event:?}");
    }
}

/// A crowd that dies one by one, the layers read after each death: a patch moves what was kept and copies none of it, as long
/// as no other state holds it; one that a twin holds is copied once.
#[rstest]
fn a_death_copies_nothing_of_the_crowd(
    #[values(40, 160)] crowd: usize,
    #[values(false, true)] twin: bool,
) {
    let mut game = table(ANTHEM);
    for event in tokens(&game, &vec![(0, false, false); crowd]) {
        apply_event(&mut game, &event).unwrap();
    }
    everything(&game);
    let goblins: Vec<ObjectId> = (game.objects())
        .filter(|object| object.card().name == "Goblin")
        .map(crate::object::GameObject::id)
        .collect();
    COPIED.with(|count| count.set(0));
    let held = twin.then(|| game.twin());
    for goblin in goblins.iter().skip(1) {
        let dies = Event::ZoneChanged {
            object: *goblin,
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &dies).unwrap();
        let power = characteristics(&game, goblins[0]).unwrap().power;
        assert_eq!(power, Some(2));
    }
    let copied = COPIED.with(Cell::get);
    assert!(
        copied <= usize::from(twin) * (crowd + 20),
        "{copied} copied"
    );
    drop(held);
    made_anew(&game, &"a crowd that died");
}

/// Tokens as one effect makes them, each of one of three kinds, some tapped, some attacking.
fn tokens(game: &GameState, made: &[(u8, bool, bool)]) -> Vec<Event> {
    let first = game.next_object().get();
    let events = (first..).zip(made).map(|(id, (kind, tapped, attacks))| {
        let (name, rules) = match kind {
            0 => ("Goblin", None),
            1 => ("Construct", Some(OF_ITSELF)),
            _ => ("Ghoul", Some(OWN_GRAVES)),
        };
        let mut definition = (*creature(name, 1, 1)).clone();
        if let Some(ability) = rules {
            definition = definition.with_rules(self::rules(ability));
        }
        Event::TokenCreated(TokenCreated {
            object: ObjectId(id),
            tapped: *tapped,
            attacking: attacks.then_some(crate::combat::AttackTarget::Player(FOE)),
            ..match token(game, definition) {
                Event::TokenCreated(token) => token,
                other => panic!("{other:?}"),
            }
        })
    });
    events.collect()
}

proptest::proptest! {
    /// The tokens one effect makes wait for one patch, which makes of them and of the rest what a new pass does, and the
    /// turn's log holds each as it is printed.
    #[test]
    fn tokens_that_come_together_are_one_patch(
        which in 0usize..8,
        made in proptest::collection::vec((0u8..3, proptest::bool::ANY, proptest::bool::ANY), 1..12),
    ) {
        let rules = [ANTHEM, OF_ITSELF, OWN_GRAVES, OWN_LIFE, OWN_COUNT, WORN, ENOUGH, BEARER, COUNTS, GRAVES, LIFE];
        let mut game = table(rules[which]);
        let attack = Event::AttackersDeclared {
            player: ME,
            attackers: vec![(named(&game, "Bear").id, crate::combat::AttackTarget::Player(FOE))],
        };
        apply_event(&mut game, &attack).unwrap();
        everything(&game);
        PATCHED.with(|count| count.set(0));
        let events = tokens(&game, &made);
        for event in &events {
            apply_event(&mut game, event).unwrap();
        }
        proptest::prop_assert_eq!(PATCHED.with(Cell::get), 0, "a token was read as it came");
        made_anew(&game, &made);
        proptest::prop_assert!(PATCHED.with(Cell::get) <= 1);
        for event in &events {
            let Event::TokenCreated(token) = event else { continue };
            let logged = game.tallies.logged.iter().filter(|(_, _, shot)| shot.id == token.object);
            let shots: Vec<_> = logged.map(|(_, _, shot)| shot).collect();
            proptest::prop_assert_eq!(shots.len(), 2);
            proptest::prop_assert_eq!(shots[0].attacking, None);
            proptest::prop_assert_eq!(shots[1].attacking, token.attacking);
            for shot in shots {
                proptest::prop_assert_eq!(shot.characteristics.power, Some(1));
                proptest::prop_assert_eq!(shot.tapped, token.tapped);
            }
        }
    }
}
