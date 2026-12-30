//! Goal: an ability on the stack does the same when its source has left in response (CR 113.7a, 608.2h): every activated and triggered ability of every card resolves once undisturbed and once with its source destroyed, exiled or returned to the hand, and what it did to everything else is compared.

use std::collections::BTreeMap;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::choose::Target;
use mtg_engine::decision::DecisionKind;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::zones::Zone;
use mtg_testkit::RandomBot;
use rstest::rstest;

use crate::accepted::{ALONE, reason_to_differ, speaks_of_others};
use crate::pool::{PARTS, every_card, part, report};
use crate::shot::{changes, shot};
use crate::walk::{Check, answer, walked};

/// Ways each ability is answered in either order; the source is a choice in one of them and not in the other, so the two
/// differ only when no answer of one leads where an answer of the other does.
const WAYS: u64 = 4;
/// Ways looked at before a difference counts.
const MORE_WAYS: u64 = 24;
/// Answers one resolution may take.
const MOST_ANSWERS: usize = 200;
/// Where the source goes; what depends on the place alone (a creature died, a card more in the hand) is no difference.
const GONE: [ManualZone; 3] = [ManualZone::Exile, ManualZone::Hand, ManualZone::Graveyard];

/// The ability of the card called `name` on top of the stack: its object, its source when that is still in play, and a
/// name for it.
fn waiting(engine: &Engine, name: &str) -> Option<(ObjectId, ObjectId, String)> {
    let state = engine.state();
    let top = *state.stack().last()?;
    let ability = state.object(top)?.ability()?;
    let source = state.object(ability.source().id)?;
    let here = source.counter() == ability.source().counter && source.zone() == Zone::Battlefield;
    (here && source.own_card().name == name).then(|| {
        (
            top,
            source.id(),
            format!("{:?}#{}", ability.origin(), ability.index()),
        )
    })
}

/// Answers `game` until a player has priority and `there` holds; `None` when that takes too long.
fn until(game: &mut Engine, bot: &mut RandomBot, there: impl Fn(&Engine) -> bool) -> Option<()> {
    for _ in 0..MOST_ANSWERS {
        let asked = game.decision()?;
        if matches!(asked.kind, DecisionKind::Priority(_)) && there(game) {
            return Some(());
        }
        answer(game, bot)?;
    }
    None
}

/// What the ability `top` changes when `gone`, its source or what is beside it, goes to `to`, `first` before it resolves or right after; `None` when it
/// never came to that. What the source did by being there (a lord's bonus, what it is attached to) is gone from both, and
/// what else triggers waits on the stack, or has resolved before the count begins.
fn outcome(
    engine: &Engine,
    (top, gone, name): (ObjectId, &[ObjectId], &str),
    (to, first): (ManualZone, bool),
    seed: u64,
) -> Option<Vec<String>> {
    let there = |game: &Engine, id: &ObjectId| game.state().zone(Zone::Battlefield).contains(id);
    let leave = |game: &mut Engine| {
        for object in gone {
            // An Aura may have left with what it was on.
            if there(game, object) {
                let object = *object;
                game.manual(PlayerId(0), &ManualAction::Move { object, to })
                    .ok()?;
            }
        }
        Some(())
    };
    let mut game = engine.clone();
    leave(&mut game)?;
    let mut before = shot(&game, name);
    if first {
        until(&mut game, &mut RandomBot::new(seed, 5), |game| {
            game.state().stack().last() == Some(&top)
        })?;
        if gone.iter().any(|id| there(&game, id)) {
            return None;
        }
        before = shot(&game, name);
    } else {
        game = engine.clone();
    }
    until(&mut game, &mut RandomBot::new(seed, 9), |game| {
        !game.state().stack().contains(&top) && game.state().resolving().is_none()
    })?;
    if !first {
        leave(&mut game)?;
    }
    Some(changes(&before, &shot(&game, name)))
}

/// Compares what the ability on top of the stack does before and after its source has gone.
fn compare(engine: &Engine, name: &str) -> Option<String> {
    let (top, source, _) = waiting(engine, name)?;
    held_against(engine, (top, &[source], name), &GONE)
}

/// Compares what the ability on top of the stack does before and after all else its controller has in play but the lands has gone: the
/// source, what it is attached to, the targets and what the event was about stay.
fn compare_alone(engine: &Engine, name: &str) -> Option<String> {
    let (top, source, _) = waiting(engine, name)?;
    let state = engine.state();
    let object = state.object(top)?;
    let ability = object.ability()?;
    let known = ALONE.iter().any(|(_, cards)| cards.contains(&name));
    if known || speaks_of_others(ability.rules()) {
        return None;
    }
    let about = ability.cause().map_or(&[][..], |cause| &cause.subjects);
    let named = |id: ObjectId| {
        let mut targets = object.choices().targets.iter().flatten().chain(about);
        targets.any(|target| matches!(target, Target::Object(object) if object.id == id))
    };
    let others: Vec<ObjectId> = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| *id != source && !named(*id) && state.host_of(source) != Some(*id))
        .filter(|id| state.host_of(*id) != Some(source))
        .filter(|id| {
            state
                .object(*id)
                .filter(|other| !other.card().is_type(CardType::Land))
                .is_some_and(|other| other.controller() == object.controller())
        })
        .collect();
    held_against(engine, (top, &others, name), &GONE[..1])
}

/// Compares what the ability `top` does when `gone` leaves before it resolves and when it leaves after.
fn held_against(
    engine: &Engine,
    (top, gone, name): (ObjectId, &[ObjectId], &str),
    places: &[ManualZone],
) -> Option<String> {
    let rules = engine.state().object(top)?.ability()?.rules();
    if std::env::var_os("WALK_ACCEPTED").is_none() && reason_to_differ(name, rules).is_some() {
        return None;
    }
    let mut said = None;
    for &to in places {
        let every = |first: bool, ways: std::ops::Range<u64>| -> Vec<Vec<String>> {
            ways.filter_map(|seed| outcome(engine, (top, gone, name), (to, first), seed))
                .collect()
        };
        let (mut stays, mut leaves) = (every(false, 0..WAYS), every(true, 0..WAYS));
        let meet = |stays: &[Vec<String>], leaves: &[Vec<String>]| {
            stays.iter().any(|stay| leaves.contains(stay))
        };
        if meet(&stays, &leaves) {
            return None;
        }
        stays.extend(every(false, WAYS..MORE_WAYS));
        leaves.extend(every(true, WAYS..MORE_WAYS));
        if meet(&stays, &leaves) {
            return None;
        }
        let (some, other) = (stays.first()?, leaves.first()?);
        let only = |some: &[String], other: &[String]| -> String {
            let lines: Vec<&str> = some
                .iter()
                .filter(|line| !other.contains(line))
                .map(String::as_str)
                .collect();
            lines.join(" | ")
        };
        said.get_or_insert_with(|| {
            format!(
                "{to:?}\tleaves after: {}\tleaves before: {}",
                only(some, other),
                only(other, some)
            )
        });
    }
    said
}

/// Whether `card` has an ability that uses the stack.
fn has_ability(card: &CardDefinition) -> bool {
    card.each_face().any(|face| {
        face.rules.iter().any(|rule| {
            !matches!(
                rule.as_ref(),
                Ability::Spell { .. } | Ability::Static { .. }
            ) && !rule.is_mana_ability()
        })
    })
}

/// What `wrong` finds in the abilities of the cards of one part.
fn differences(walk: &str, at: usize, wrong: fn(&Engine, &str) -> Option<String>) {
    assert!(at < PARTS);
    let cards = part(at);
    let abled: Vec<_> = cards.iter().filter(|card| has_ability(card)).collect();
    let check = Check {
        on: |engine, name| waiting(engine, name).map(|(_, _, ability)| ability),
        wrong,
    };
    let found: Vec<String> = abled
        .iter()
        .flat_map(|card| {
            walked(card, check)
                .into_iter()
                .map(|(ability, said)| format!("{}\t{ability}\t{said}", card.name))
        })
        .collect();
    report(walk, at, abled.len(), &found);
}

#[rstest]
fn an_ability_does_the_same_once_all_beside_its_source_is_gone(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    differences("alone", tens * 6 + ones, compare_alone);
}

#[rstest]
fn an_ability_does_the_same_once_its_source_is_gone(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    differences("leaves", tens * 6 + ones, compare);
}

/// Abilities that read their source after it has gone: what it devoured, the player or creature it was attached to, how it
/// was cast, and nothing of it at all.
#[rstest]
#[case::devoured("Marrow Chomper")]
#[case::devoured_and_drawn("Skullmulcher")]
#[case::devoured_and_discarded("Tar Fiend")]
#[case::enchanted_player("Overencumbered")]
#[case::enchanted_creature("Honest Work")]
#[case::as_it_was_cast("Orator of Ojutai")]
#[case::twin_from_the_command_zone("Oloro, Ageless Ascetic")]
#[case::hurts_from_two_zones("Sahir, Visitor in Darkness")]
fn an_ability_knows_its_source_after_it_has_gone(#[case] name: &str) {
    let card = every_card().iter().find(|card| card.name == name).unwrap();
    let seen = Check {
        on: |engine, name| waiting(engine, name).map(|(_, _, ability)| ability),
        wrong: |_, _| Some(String::new()),
    };
    assert!(!walked(card, seen).is_empty(), "{name} was never looked at");
    let check = Check {
        wrong: compare,
        ..seen
    };
    assert_eq!(walked(card, check), BTreeMap::new());
}
