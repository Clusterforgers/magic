//! Goal: every static ability of the corpus whose reads are named keeps its layers only where nothing it reads was written: over a random run of the events a game goes through (turns, steps, taps, attacks, blocks, damage, life, draws, casts, arrivals, departures, counters, effects) each reading is what a new pass makes, beside cards in every zone whose own numbers are measured too; and no more abilities than counted here read everything.
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::Ref;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{EffectId, ObjectId, PlayerId};
use mtg_core::mana::ManaType;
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

/// The static abilities of the drafts and the corpus that change what permanents are and read the cards of another zone,
/// and the characteristic-defining ones whose result can change (CR 604.3), each once with a card that has it.
struct Measures {
    readers: Vec<(String, Ability)>,
    defining: Vec<(String, Ability)>,
}

fn measures() -> &'static Measures {
    static ALL: OnceLock<Measures> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all = statics().to_vec();
        for file in std::fs::read_dir("../mtg-cli/drafts").unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "json") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            if !text.contains("\"Static\"") {
                continue;
            }
            let card: serde_json::Value = serde_json::from_str(&text).unwrap();
            let name = card["name"].as_str().unwrap_or_default();
            let faces = card["faces"].as_array().into_iter().flatten();
            for rules in faces.flat_map(|face| face["abilities"].as_array().into_iter().flatten()) {
                let rules: Ability = serde_json::from_value(rules.clone()).unwrap();
                if matches!(&rules, Ability::Static { mods, .. } if !mods.is_empty()) {
                    all.push((name.to_owned(), rules));
                }
            }
        }
        let mut seen: Vec<Ability> = Vec::new();
        all.retain(|(_, rules)| {
            let new = of_rules(rules) != Reads::NONE && !seen.contains(rules);
            seen.extend(new.then(|| rules.clone()));
            new
        });
        let defines = |rules: &Ability| matches!(rules, Ability::Static { defining: true, .. });
        Measures {
            defining: all.iter().filter(|(_, r)| defines(r)).cloned().collect(),
            readers: all
                .into_iter()
                .filter(|(_, r)| of_rules(r).meets(Reads::ELSEWHERE))
                .collect(),
        }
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
    table_beside(rules, &[])
}

/// [`table`] with creature cards that have the abilities `defining` in the graveyards, the hands and the libraries.
fn table_beside(rules: &Ability, defining: &[Ability]) -> GameState {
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
    let mut game = setup(
        vec![
            all(vec![made("Held", "Elf", 1), made("Kept", "Ox", 1)]),
            all(vec![made("Hidden", "Elf", 1)]),
        ],
        vec![
            all(vec![source, made("Elf", "Elf", 1), made("Ox", "Ox", 4)]),
            all(vec![made("Elk", "Elk", 3), made("Owl", "Elf", 1), gem]),
        ],
    );
    for (nth, rules) in defining.iter().enumerate() {
        let card = made("Measured", "Elf", 1).with_rules(rules.clone());
        let card = Arc::new(card.with_type(CardType::Artifact));
        let player = &mut game.players[usize::from(nth % 3 == 2)];
        player.graveyard.push(Arc::clone(&card));
        match nth % 2 {
            0 => player.library.push(card),
            _ => player.hand.push(card),
        }
    }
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

/// One of the events that move the cards outside the battlefield or change what a player has, on objects of `game`.
fn event_elsewhere(game: &GameState, dice: &mut Dice) -> Option<Event> {
    let player = dice.one(&[ME, FOE])?;
    let grave = Zone::Graveyard(player);
    let moved = |object, from, to| Event::ZoneChanged {
        object,
        from,
        to,
        cause: ZoneCause::Moved,
    };
    let own = |game: &GameState, zone: Zone, dice: &mut Dice| dice.one(game.zone(zone));
    Some(match dice.roll(16) {
        0 => moved(
            *game.zone(Zone::Library(player)).last()?,
            Zone::Library(player),
            grave,
        ),
        1 => Event::CardDiscarded {
            player,
            object: own(game, Zone::Hand(player), dice)?,
        },
        2 => moved(own(game, grave, dice)?, grave, Zone::Exile),
        3 => moved(own(game, grave, dice)?, grave, Zone::Hand(player)),
        4 => moved(own(game, grave, dice)?, grave, Zone::Battlefield),
        5 => moved(own(game, Zone::Exile, dice)?, Zone::Exile, grave),
        6 => Event::SpellCast {
            player,
            object: own(game, grave, dice)?,
            choices: Choices::default(),
        },
        7 => Event::SpellResolved {
            object: *game.zone(Zone::Stack).last()?,
        },
        8 => Event::ManaAdded {
            player,
            mana: ManaType::Green,
            source: None,
            only: Vec::new(),
            lasts: mtg_cards::spend::ManaLasts::default(),
        },
        9 => Event::ManaPoolEmptied {
            player,
            through: mtg_cards::spend::ManaLasts::default(),
            kept: Vec::new(),
            becomes: None,
        },
        10 => Event::ManaAbilityActivated {
            player,
            source: game
                .object(own(game, Zone::Battlefield, dice)?)?
                .reference(),
            tapped: true,
            r113_spent_from: Vec::new(),
            r114_made: 1,
        },
        11 => Event::AbilityActivated {
            player,
            source: game
                .object(own(game, Zone::Battlefield, dice)?)?
                .reference(),
            ability: 0,
            origin: crate::abilities::AbilitySource::default(),
        },
        12 => Event::CountersChanged(CountersChanged {
            on: Target::Player(player),
            counter: CounterKind::Poison,
            delta: 1,
        }),
        13 => Event::CardDrawn {
            player,
            object: *game.zone(Zone::Library(player)).last()?,
        },
        14 => Event::LifePaid {
            player,
            amount: 3,
            beyond: 0,
        },
        _ => Event::LifeGained { player, amount: 2 },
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

/// What an ability measures of a card in another zone may itself be measured (CR 604.3): the power of a creature card in a
/// graveyard is the cards in a hand, a life total or the creatures in play.
#[rstest]
fn what_measures_cards_that_measure_follows_every_event(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] shard: usize,
) {
    let Measures { readers, defining } = measures();
    println!("{} readers, {} defining", readers.len(), defining.len());
    let mut walked = 0;
    let mut stale = Vec::new();
    for (at, (card, rules)) in readers.iter().enumerate().skip(shard).step_by(8) {
        for from in (0..defining.len()).step_by(4) {
            let beside: Vec<Ability> = (defining.iter().skip(from).take(4))
                .map(|(_, rules)| rules.clone())
                .collect();
            let mut dice = Dice((at * 1_000 + from) as u64 + 1);
            let mut game = table_beside(rules, &beside);
            everything(&game);
            for nth in 0..EVENTS {
                let event = match dice.roll(2) {
                    0 => event(&game, &mut dice, nth),
                    _ => event_elsewhere(&game, &mut dice),
                };
                let Some(event) = event else { continue };
                // A debug build stops at a result that was kept wrongly, before the comparison here can.
                let followed = catch_unwind(AssertUnwindSafe(|| {
                    after(&game, &event).map(|next| {
                        let right = everything(&next) == everything(&next.clone());
                        (next, right)
                    })
                }));
                match followed {
                    Ok(None) => {}
                    Ok(Some((next, true))) => {
                        game = next;
                        walked += 1;
                    }
                    _ => {
                        stale.push(format!("{card}, {from}, {nth}: {event:?}"));
                        break;
                    }
                }
            }
        }
    }
    assert!(walked > 500, "{walked} events happened");
    assert!(stale.is_empty(), "{}: {stale:#?}", stale.len());
}

/// Seat 0 and seat 1 with cards that have `rules` in hand and on top of the library and none where they work, beside two
/// permanents whose abilities are `others`.
fn table_holding(rules: &Ability, others: [&Ability; 2]) -> GameState {
    let made = |name: &str, rules: &Ability| {
        let card = CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_subtype("Elf")
            .with_power_toughness(1, 3);
        Arc::new(card.with_rules(rules.clone()))
    };
    let held = made("Reaches", rules);
    let plain = Arc::new(CardDefinition::new("Island").with_type(CardType::Land));
    let seat = |other: &Ability| {
        let card = |name: &str| {
            Arc::new(
                CardDefinition::new(name)
                    .with_type(CardType::Creature)
                    .with_subtype("Elf")
                    .with_power_toughness(2, 2),
            )
        };
        vec![made("Beside", other), card("Elf"), Arc::clone(&plain)]
    };
    let mut game = setup(
        vec![vec![Arc::clone(&held)], vec![Arc::clone(&held)]],
        others.map(seat).to_vec(),
    );
    for player in &mut game.players {
        player.library = vec![Arc::clone(&plain), Arc::clone(&held), Arc::clone(&held)];
    }
    GameState::from_setup(&game).unwrap()
}

/// A card whose ability works from a graveyard, a hand or the stack (Wonder) changes the table from there alone: it is read
/// as soon as it comes to lie there, by whatever way, and no longer once it left.
#[rstest]
fn a_card_that_works_from_another_zone_is_followed_into_it_and_out_of_it(
    #[values(0, 1, 2, 3)] shard: usize,
) {
    let reaches: Vec<&(String, Ability)> = (statics().iter())
        .filter(|(_, rules)| {
            matches!(rules, Ability::Static { from, .. } if *from != mtg_cards::refs::ZoneKind::Battlefield)
                && !super::to_itself(rules)
        })
        .collect();
    assert!(reaches.len() > 5, "{} reach others", reaches.len());
    let mut walked = 0;
    for (at, (card, rules)) in reaches.iter().enumerate() {
        for run in 0..12 {
            let mut dice = Dice((at * 100 + run * 4 + shard) as u64 + 1);
            let beside = [(); 2].map(|()| &statics()[dice.roll(statics().len())]);
            let mut game = table_holding(rules, beside.map(|(_, rules)| rules));
            everything(&game);
            for nth in 0..EVENTS {
                let event = match dice.roll(3) {
                    0 => event(&game, &mut dice, nth),
                    _ => event_elsewhere(&game, &mut dice),
                };
                let Some((event, next)) =
                    event.and_then(|event| after(&game, &event).map(|next| (event, next)))
                else {
                    continue;
                };
                game = next;
                walked += 1;
                if dice.roll(4) == 0 {
                    continue;
                }
                assert!(
                    everything(&game) == everything(&game.clone()),
                    "{card} beside {} and {}, {nth}: {event:?}",
                    beside[0].0,
                    beside[1].0
                );
            }
        }
    }
    assert!(walked > 500, "{walked} events happened");
}

/// Boards of eight static abilities of the corpus at once, Auras among them, through the events of a game. A debug build
/// also works out every effect the search for dependencies leaves aside (CR 613.8) and stops where one had changed.
#[rstest]
fn a_crowd_of_abilities_keeps_what_a_new_pass_makes(#[values(0, 1, 2, 3)] shard: usize) {
    let all = statics();
    let takes: Vec<usize> = (0..all.len())
        .filter(|at| format!("{:?}", all[*at].1).contains("LoseAbilities"))
        .collect();
    assert!(takes.len() > 5, "{} take abilities away", takes.len());
    let mut walked = 0;
    for run in 0..40 {
        let mut dice = Dice(run * 4 + shard as u64 + 1);
        let mut picked: Vec<usize> = (0..6).map(|_| dice.roll(all.len())).collect();
        picked.extend([dice.one(&takes), dice.one(&takes)].into_iter().flatten());
        let card = |at: &usize| {
            let rules = &all[*at].1;
            let card = CardDefinition::new(&all[*at].0);
            let hangs = matches!(
                rules,
                Ability::Static {
                    affected: Ref::Attached,
                    ..
                }
            );
            let card = if hangs {
                card.with_type(CardType::Enchantment).with_subtype("Aura")
            } else {
                card.with_type(CardType::Creature)
                    .with_subtype("Elf")
                    .with_power_toughness(2, 2)
            };
            Arc::new(card.with_rules(rules.clone()))
        };
        let (mine, theirs) = picked.split_at(4);
        let seat = |of: &[usize]| {
            let mut cards: Vec<_> = of.iter().map(card).collect();
            let bear = CardDefinition::new("Bear").with_type(CardType::Creature);
            cards.push(Arc::new(bear.with_power_toughness(2, 2)));
            cards
        };
        let game = setup(vec![vec![], vec![]], vec![seat(mine), seat(theirs)]);
        let mut game = GameState::from_setup(&game).unwrap();
        let here = game.zone(Zone::Battlefield).to_vec();
        let (auras, hosts): (Vec<ObjectId>, Vec<ObjectId>) = here.iter().partition(|id| {
            let card = game.object(**id).unwrap().card();
            card.types.contains(&CardType::Enchantment)
        });
        for object in auras {
            let to = dice.one(&hosts).unwrap();
            game = after(&game, &Event::Attached { object, to }).unwrap_or(game);
        }
        let names: Vec<&str> = picked.iter().map(|at| all[*at].0.as_str()).collect();
        assert!(everything(&game) == everything(&game.clone()), "{names:?}");
        for nth in 0..EVENTS {
            let Some((event, next)) = event(&game, &mut dice, nth)
                .and_then(|event| after(&game, &event).map(|next| (event, next)))
            else {
                continue;
            };
            game = next;
            walked += 1;
            assert!(
                everything(&game) == everything(&game.clone()),
                "{names:?}, {nth}: {event:?}"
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
