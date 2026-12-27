//! Goal: a doubled event is doubled in all that follows from it (CR 614.1, 608.2c, 701.7): each spell and ability that makes tokens makes twice as many of each under Anointed Procession, and what it says of "it" or "those tokens" reaches every one, as it resolves and by the end of the turn.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::DecisionKind;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::zones::Zone;
use mtg_testkit::RandomBot;
use rstest::rstest;

use crate::boards::DOUBLER;
use crate::pool::{PARTS, every_card, part, report};
use crate::shot::{Shot, changes, shot};
use crate::walk::{Check, answer, walked};

/// Ways each ability is answered with and without the doubler.
const WAYS: u64 = 4;
/// Ways looked at before a difference counts.
const MORE_WAYS: u64 = 16;
/// Answers the rest of a turn may take.
const MOST_ANSWERS: usize = 400;
/// Tokens of seat 0, whom the doubler serves.
const OURS: &str = "controller=Some(PlayerId(0))";
/// Words of the rules of a card that can make a token.
const MAKERS: [&str; 18] = [
    "Token",
    "Copy",
    "Amass",
    "Incubate",
    "Fabricate",
    "Investigate",
    "Afterlife",
    "Myriad",
    "Squad",
    "Offspring",
    "Embalm",
    "Eternalize",
    "Encore",
    "Mobilize",
    "Endure",
    "LivingWeapon",
    "ForMirrodin",
    "JobSelect",
];

/// The cards whose tokens are not twice as many or not alike, by the rule that says so.
const ACCEPTED: &[(&str, &[&str])] = &[
    (
        "it counts the doubler: devotion, or an enchantment you control (CR 608.2h, 700.5)",
        &[
            "Springjack Shepherd",
            "Evangel of Heliod",
            "Banishing Slash",
        ],
    ),
    (
        "it counts the tokens it has just made (CR 608.2c)",
        &["Ocelot Pride", "The Misty Mountains Cold"],
    ),
    (
        "a token too many has nobody to fight (CR 701.14b)",
        &["Ezuri's Predation"],
    ),
    (
        "it destroys the doubler before it makes the tokens (CR 608.2c)",
        &["Rampage of the Clans"],
    ),
    (
        "it transforms one Incubator, however many there are (CR 608.2c)",
        &["Sunder the Gateway"],
    ),
    (
        "a token devours the ones that entered before it (CR 702.82a)",
        &["Dragon Broodmother"],
    ),
];

/// The spell or ability of the card called `name` on top of the stack, under the control of seat 0, and a name for it.
fn waiting(engine: &Engine, name: &str) -> Option<(ObjectId, String)> {
    let state = engine.state();
    let top = *state.stack().last()?;
    let object = state.object(top)?;
    if object.controller() != PlayerId(0) {
        return None;
    }
    let Some(ability) = object.ability() else {
        return (object.own_card().name == name).then(|| (top, "spell".to_owned()));
    };
    let source = state.object(ability.source().id)?;
    (source.own_card().name == name)
        .then(|| (top, format!("{:?}#{}", ability.origin(), ability.index())))
}

/// Whether what `top` is or comes from is an Aura or an Equipment.
fn attaches(engine: &Engine, top: ObjectId) -> bool {
    let state = engine.state();
    let object = state.object(top);
    let source = object
        .and_then(|object| object.ability())
        .and_then(|ability| state.object(ability.source().id));
    source.or(object).is_some_and(|object| {
        let kinds = &object.own_card().subtypes;
        kinds
            .iter()
            .any(|kind| ["Aura", "Equipment"].contains(&kind.0.as_str()))
    })
}

/// The tokens of seat 0 of one kind: how many there are, and how many differ from the others in size or counters.
type Tokens = BTreeMap<String, (usize, usize)>;

/// Whether one of several tokens of a kind stays: a legendary one (CR 704.5j), a Role on a permanent (CR 704.5y), and the
/// Army or the Jace that got the counters of an amass (CR 701.47a) or an empower.
fn stays_alone(kind: &str) -> bool {
    ["Legendary", "Role", "Army", "Jace"]
        .iter()
        .any(|word| kind.contains(word))
}

/// The new tokens of seat 0 since `before`. A kind is all a token is and has but its size and counters, which may count
/// the tokens beside it; it is the name alone when an Equipment makes them, for it goes on one of them (CR 702.163a).
fn made(before: &Shot, game: &Engine, by_name: bool) -> Tokens {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in changes(before, &shot(game, "")) {
        if !line.starts_with("new ") || !line.contains("token=true") || !line.contains(OURS) {
            continue;
        }
        let of_size = |field: &&str| {
            ["power=", "toughness=", "counters="]
                .iter()
                .any(|name| field.starts_with(name))
        };
        let kind: Vec<&str> = line.split(',').filter(|field| !of_size(field)).collect();
        let size: Vec<&str> = line.split(',').filter(of_size).collect();
        let kind = if by_name {
            kind[0].to_owned()
        } else {
            kind.join(",")
        };
        found.entry(kind).or_default().push(size.join(","));
    }
    let counted = |(kind, mut sizes): (String, Vec<String>)| {
        let count = sizes.len();
        sizes.sort();
        sizes.dedup();
        // A Germ without its Equipment dies.
        let one = by_name || stays_alone(&kind);
        (kind, if one { (1, 1) } else { (count, sizes.len()) })
    };
    found.into_iter().map(counted).collect()
}

/// The tokens `top` leaves on a copy of `engine` with the doubler in `to`: those there as it has resolved, and the names
/// of those there as the next turn begins; `None` when it never came to that.
fn tokens(
    engine: &Engine,
    top: ObjectId,
    to: ManualZone,
    seed: u64,
) -> Option<(Tokens, BTreeSet<String>)> {
    let mut game = engine.clone();
    let named = |id: &&ObjectId| {
        let object = engine.state().object(**id);
        object.is_some_and(|object| object.own_card().name == DOUBLER)
    };
    let doubler = *engine
        .state()
        .zone(Zone::Graveyard(PlayerId(0)))
        .iter()
        .find(named)?;
    game.manual(
        PlayerId(0),
        &ManualAction::Move {
            object: doubler,
            to,
        },
    )
    .ok()?;
    if game.state().stack().last() != Some(&top) {
        return None;
    }
    let before = shot(&game, "");
    let by_name = attaches(engine, top);
    let turn = game.state().turn().number();
    let mut bot = RandomBot::new(seed, 9);
    let mut first = None;
    for _ in 0..MOST_ANSWERS {
        answer(&mut game, &mut bot)?;
        let state = game.state();
        let done = !state.stack().contains(&top) && state.resolving().is_none();
        let asked = game.decision()?;
        if done && first.is_none() && matches!(asked.kind, DecisionKind::Priority(_)) {
            let tokens = made(&before, &game, by_name);
            // Nothing was made, so nothing can be missing later.
            if tokens.is_empty() {
                return Some((tokens, BTreeSet::new()));
            }
            first = Some(tokens);
        }
        if first.is_some() && state.turn().number() > turn {
            return Some((first?, made(&before, &game, true).into_keys().collect()));
        }
    }
    None
}

/// Holds the tokens of what is on top of the stack against twice the tokens it makes without the doubler: wrong when no
/// way to answer the one leads where a way to answer the other does.
fn compare(engine: &Engine, name: &str) -> Option<String> {
    let (top, _) = waiting(engine, name)?;
    let by_name = attaches(engine, top);
    let ways = |to: ManualZone, seeds: Range<u64>| -> Vec<(Tokens, BTreeSet<String>)> {
        seeds
            .filter_map(|seed| tokens(engine, top, to, seed))
            .collect()
    };
    // One that goes to the graveyard for the legend rule may trigger what the tokens beside it do as it dies.
    let judged = |(tokens, later): (Tokens, BTreeSet<String>)| {
        let alone = tokens.keys().any(|kind| stays_alone(kind));
        (tokens, if alone { BTreeSet::new() } else { later })
    };
    let twice_of = |(once, later): (Tokens, BTreeSet<String>)| {
        let twice = |(kind, (count, sizes)): (String, (usize, usize))| {
            let one = by_name || stays_alone(&kind);
            (kind, (if one { 1 } else { count * 2 }, sizes))
        };
        (once.into_iter().map(twice).collect::<Tokens>(), later)
    };
    let mut wanted = Vec::new();
    let mut is = Vec::new();
    for seeds in [0..WAYS, WAYS..MORE_WAYS] {
        wanted.extend(
            ways(ManualZone::Exile, seeds.clone())
                .into_iter()
                .map(judged)
                .map(twice_of),
        );
        is.extend(ways(ManualZone::Battlefield, seeds).into_iter().map(judged));
        if wanted.iter().any(|one| is.contains(one)) {
            return None;
        }
    }
    let (wanted, is) = (wanted.first()?, is.first()?);
    Some(format!("wanted: {wanted:?}\tmade: {is:?}"))
}

/// Whether `card` can make a token.
fn makes_tokens(card: &CardDefinition) -> bool {
    card.each_face().any(|face| {
        let rules = format!("{:?}", face.rules);
        MAKERS.iter().any(|word| rules.contains(word))
    })
}

#[rstest]
fn twice_the_tokens_are_twice_all_that_follows(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let accepted = |name: &str| ACCEPTED.iter().any(|(_, cards)| cards.contains(&name));
    let makers: Vec<&Arc<CardDefinition>> = cards
        .iter()
        .filter(|card| makes_tokens(card) && !accepted(&card.name))
        .collect();
    let check = Check {
        on: |engine, name| waiting(engine, name).map(|(_, ability)| ability),
        wrong: compare,
    };
    let found: Vec<String> = makers
        .iter()
        .flat_map(|card| {
            walked(card, check)
                .into_iter()
                .map(|(ability, said)| format!("{}\t{ability}\t{said}", card.name))
        })
        .collect();
    report("doubled", at, makers.len(), &found);
}

/// Each player's own tokens are remembered, whoever else gets some in the same step.
#[rstest]
#[case::each_player_creates("Tombstone Stairwell")]
fn every_token_of_the_doubled_event_is_remembered(#[case] name: &str) {
    let card = every_card().iter().find(|card| card.name == name).unwrap();
    let seen = Check {
        on: |engine, name| waiting(engine, name).map(|(_, ability)| ability),
        wrong: |_, _| Some(String::new()),
    };
    assert!(!walked(card, seen).is_empty(), "{name} was never looked at");
    let check = Check {
        wrong: compare,
        ..seen
    };
    assert_eq!(walked(card, check), BTreeMap::new());
}
