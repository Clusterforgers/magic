//! Goal: every static ability of the corpus whose reads are named keeps its layers only where nothing it reads was written: over a random run of the events a game goes through (turns, steps, taps, attacks, blocks, damage, life, draws, casts, arrivals, departures, counters, effects) each reading is what a new pass makes; and no more abilities than counted here read everything.
use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::Ref;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use rstest::rstest;

use super::{Reads, of_rules};
use crate::characteristics::characteristics;
use crate::choose::{Choices, Target};
use crate::combat::{AttackTarget, DamageForm, DamageTarget};
use crate::counters::CountersChanged;
use crate::effects::{ContinuousEffect, Duration, Modification, Selector};
use crate::events::{DeathCause, Event, ResolutionOutcome, ZoneCause};
use crate::fixtures::setup;
use crate::fold::apply_event;
use crate::object::GameObject;
use crate::state::GameState;
use crate::tokens::TokenCreated;
use crate::turn::Step;
use crate::zones::Zone;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

/// The most static abilities of the corpus that may read everything because what they read has no name.
const UNNAMED: usize = 21;

/// The events each ability is walked over.
const EVENTS: u64 = 48;

/// The static abilities of the corpus that change what permanents are, each with its card.
fn statics() -> &'static [(String, Ability)] {
    static ALL: OnceLock<Vec<(String, Ability)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let library = mtg_cards::builtin::library().unwrap_or_else(|errors| panic!("{errors}"));
        let changes =
            |rules: &Ability| matches!(rules, Ability::Static { mods, .. } if !mods.is_empty());
        let of = |card: &mtg_cards::card::Card| -> Vec<(String, Ability)> {
            let rules = card.abilities().map(|(_, rules)| rules);
            rules
                .filter(|rules| changes(rules))
                .map(|rules| (card.name.clone(), rules.clone()))
                .collect()
        };
        library.cards().flat_map(of).collect()
    })
}

/// A small generator, so an ability always meets the same events.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap() % sides.max(1)
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> Option<T> {
        of.get(self.roll(of.len())).copied()
    }
}

/// Seat 0 with a creature that has `rules` beside an Elf and an Ox, seat 1 with two creatures and an artifact, cards of
/// both in hand and in the library; an ability of an attachment hangs on the Elf.
fn table(rules: &Ability) -> GameState {
    let made = |name: &str, kind: &str, power: i32| {
        CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_subtype(kind)
            .with_color_indicator([Color::Green].into_iter().collect())
            .with_power_toughness(power, 3)
    };
    let source = made("Source", "Elf", 2).with_rules(rules.clone());
    let source = match rules {
        Ability::Static {
            affected: Ref::Attached,
            ..
        } => CardDefinition::new("Source")
            .with_type(CardType::Artifact)
            .with_subtype("Equipment")
            .with_rules(rules.clone()),
        _ => source,
    };
    let all = |cards: Vec<CardDefinition>| cards.into_iter().map(Arc::new).collect::<Vec<_>>();
    let gem = CardDefinition::new("Gem").with_type(CardType::Artifact);
    let game = setup(
        vec![
            all(vec![made("Held", "Elf", 1), made("Kept", "Ox", 1)]),
            all(vec![made("Hidden", "Elf", 1)]),
        ],
        vec![
            all(vec![source, made("Elf", "Elf", 1), made("Ox", "Ox", 4)]),
            all(vec![made("Elk", "Elk", 3), made("Owl", "Elf", 1), gem]),
        ],
    );
    let game = GameState::from_setup(&game).unwrap();
    let here = game.zone(Zone::Battlefield);
    let hangs = Event::Attached {
        object: here[0],
        to: here[1],
    };
    after(&game, &hangs).unwrap_or(game)
}

/// The state after `event`, when it can happen in `game`.
fn after(game: &GameState, event: &Event) -> Option<GameState> {
    let mut next = game.twin();
    apply_event(&mut next, event).ok().map(|()| next)
}

/// One of the events a game goes through, on objects of `game`.
#[allow(clippy::too_many_lines)]
fn event(game: &GameState, dice: &mut Dice, nth: u64) -> Option<Event> {
    let here = game.zone(Zone::Battlefield).to_vec();
    // The source comes first; it is what most abilities ask about.
    let object = match dice.roll(2) {
        0 => *here.first()?,
        _ => dice.one(&here)?,
    };
    let player = dice.one(&[ME, FOE])?;
    let of = |id: ObjectId| game.object(id).map(GameObject::controller);
    let theirs: Vec<ObjectId> = here
        .iter()
        .copied()
        .filter(|id| of(*id) == Some(FOE))
        .collect();
    let mine: Vec<ObjectId> = here
        .iter()
        .copied()
        .filter(|id| of(*id) == Some(ME))
        .collect();
    Some(match dice.roll(26) {
        0 => Event::TurnBegan {
            number: game.turn().number() + 1,
            active: player,
            extra: dice.roll(3) == 0,
        },
        1 => Event::StepBegan {
            step: dice.one(&[
                Step::Upkeep,
                Step::Main1,
                Step::BeginCombat,
                Step::DeclareAttackers,
                Step::Main2,
                Step::End,
            ])?,
        },
        2 => Event::PermanentTapped { object },
        3 => Event::PermanentUntapped { object },
        4 | 5 => Event::AttackersDeclared {
            player: ME,
            attackers: vec![(dice.one(&mine)?, AttackTarget::Player(FOE))],
        },
        6 => Event::BlockersDeclared {
            player: FOE,
            blocks: vec![(dice.one(&theirs)?, dice.one(&mine)?)],
        },
        7 => Event::CombatEnded,
        8 | 9 => Event::DamageDealt {
            source: object,
            target: if dice.roll(2) == 0 {
                DamageTarget::Player(player)
            } else {
                DamageTarget::Object(dice.one(&here)?)
            },
            amount: 1,
            deathtouch: false,
            form: DamageForm::Normal,
            toxic: 0,
            unpreventable: false,
        },
        10 => Event::LifeLost { player, amount: 7 },
        11 => Event::LifeGained { player, amount: 5 },
        12 | 13 => Event::CardDrawn {
            player,
            object: *game.zone(Zone::Library(player)).last()?,
        },
        14 => Event::SpellCast {
            player,
            object: *game.zone(Zone::Hand(player)).first()?,
            choices: Choices::default(),
        },
        15 => Event::ResolutionEnded {
            object: *game.zone(Zone::Stack).last()?,
            outcome: ResolutionOutcome::Countered,
        },
        16 => {
            let definition = CardDefinition::new("Elf")
                .with_type(CardType::Creature)
                .with_subtype("Elf")
                .with_power_toughness(1, 1);
            Event::TokenCreated(TokenCreated {
                object: game.next_object(),
                copy_of: None,
                back_up: false,
                controller: player,
                name: definition.name.clone(),
                tapped: false,
                attacking: None,
                blocking: None,
                definition: Arc::new(definition),
            })
        }
        17 => Event::CreatureDied {
            object,
            cause: DeathCause::LethalDamage,
        },
        18 => Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            to: dice.one(&[Zone::Exile, Zone::Hand(game.object(object)?.owner())])?,
            cause: ZoneCause::Moved,
        },
        19 => Event::ZoneChanged {
            object: *game.zone(Zone::Hand(player)).first()?,
            from: Zone::Hand(player),
            to: Zone::Battlefield,
            cause: ZoneCause::Moved,
        },
        20 => Event::CountersChanged(CountersChanged {
            on: Target::Object(game.object(object)?.reference()),
            counter: CounterKind::PlusOnePlusOne,
            delta: 1,
        }),
        21 => Event::MonarchChanged {
            player,
            object: None,
        },
        22 => Event::CitysBlessingGained { player },
        23 => Event::SpeedChanged {
            player,
            speed: 4,
            object: None,
        },
        24 => Event::Suspected { object },
        _ => Event::EffectCreated {
            effect: Box::new(ContinuousEffect::new(
                EffectId(nth),
                Selector::Objects(vec![game.object(object)?.reference()]),
                Modification::ModifyPowerToughness {
                    power: 2,
                    toughness: 0,
                },
                Duration::UntilEndOfTurn,
                1_000 + nth,
            )),
        },
    })
}

/// What the layers make of everything.
fn everything(game: &GameState) -> Vec<Option<crate::characteristics::Characteristics>> {
    let read = |object: &GameObject| characteristics(game, object.id());
    game.objects().map(read).collect()
}

#[rstest]
fn what_is_kept_over_a_run_of_events_is_what_a_new_pass_makes(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] shard: usize,
) {
    // Those that read nothing too: an ability whose read is forgotten is one of them.
    let named =
        (statics().iter().enumerate()).filter(|(_, (_, rules))| of_rules(rules) != Reads::ALL);
    let mut walked = 0;
    for (at, (card, rules)) in named.skip(shard).step_by(8) {
        let mut dice = Dice(at as u64 + 1);
        let mut game = table(rules);
        everything(&game);
        for nth in 0..EVENTS {
            let Some((event, next)) = event(&game, &mut dice, nth)
                .and_then(|event| after(&game, &event).map(|next| (event, next)))
            else {
                continue;
            };
            game = next;
            walked += 1;
            // Two events may come between two readings.
            if dice.roll(4) == 0 {
                continue;
            }
            // A plain clone works out its own.
            assert_eq!(
                everything(&game),
                everything(&game.clone()),
                "{card}, {nth}: {event:?}"
            );
        }
    }
    assert!(walked > 500, "{walked} events happened");
}

#[test]
fn few_abilities_read_everything() {
    let open: Vec<&str> = (statics().iter())
        .filter(|(_, rules)| of_rules(rules) == Reads::ALL)
        .map(|(card, _)| card.as_str())
        .collect();
    let all = statics().len();
    println!("{} of {all} read everything", open.len());
    assert!(open.len() <= UNNAMED, "{} of {all}: {open:?}", open.len());
}
