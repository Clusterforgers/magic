//! Goal: a card is offered the same ways in from everywhere a permission reaches (CR 601.2, 305.1): what the hand offers of its spell, its faces and its land side is offered from the graveyard, the top of the library and exile under a permission to play cards there, and without its mana cost when nothing but the mana was missing.

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::zones::Zone;
use mtg_testkit::RandomBot;
use mtg_testkit::bot::apply_answer;
use rstest::rstest;

use crate::boards::permitted_table;
use crate::pool::{PARTS, part, report};

/// Answers the spell that gives the permission may take.
const MOST_ANSWERS: usize = 60;

/// Where the card is played from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
    /// The hand, the way every other one is held against.
    Hand,
    /// The graveyard under Yawgmoth's Agenda.
    Graveyard,
    /// The top of the library under Future Sight.
    Library,
    /// Exile, after Reckless Impulse.
    Exile,
    /// The hand under Omniscience, with no land to pay with.
    Free,
}

/// The walked card in `zone` of seat 0.
fn lies(engine: &Engine, name: &str, zone: Zone) -> Option<ObjectId> {
    let state = engine.state();
    let named = |id: &&ObjectId| {
        state
            .object(**id)
            .is_some_and(|object| object.own_card().name == name)
    };
    state.zone(zone).iter().find(named).copied()
}

/// The game with the card where `from` says, seat 0 at priority, and the card there.
fn table(card: &Arc<CardDefinition>, from: From) -> Option<(Engine, ObjectId)> {
    let me = PlayerId(0);
    let mut engine = permitted_table(
        card,
        from != From::Exile,
        from == From::Graveyard,
        from == From::Free,
    )
    .ok()?;
    if from == From::Graveyard {
        let object = lies(&engine, &card.name, Zone::Graveyard(me))?;
        return Some((engine, object));
    }
    let object = lies(&engine, &card.name, Zone::Hand(me))?;
    if matches!(from, From::Hand | From::Free) {
        return Some((engine, object));
    }
    let to = ManualZone::LibraryTop;
    engine.manual(me, &ManualAction::Move { object, to }).ok()?;
    if from == From::Exile {
        let impulse = lies(&engine, "Reckless Impulse", Zone::Hand(me))?;
        engine
            .apply(Answer::Priority(PriorityAction::CastSpell(impulse)))
            .ok()?;
        let mut bot = RandomBot::new(3, 1);
        for _ in 0..MOST_ANSWERS {
            let state = engine.state();
            if state.stack().is_empty()
                && state.resolving().is_none()
                && lies(&engine, &card.name, Zone::Exile).is_some()
            {
                break;
            }
            let decision = engine.decision()?.clone();
            let given = match &decision.kind {
                DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
                DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
                _ => bot.choose_in(&decision, engine.state()),
            };
            apply_answer(&mut engine, &decision, given).ok()?;
        }
    }
    let zone = if from == From::Exile {
        Zone::Exile
    } else {
        Zone::Library(me)
    };
    let moved = engine
        .state()
        .object(object)
        .is_some_and(|card| card.zone() == zone);
    moved.then_some((engine, object))
}

/// What the offer of `engine` says of `card`, in words that name no zone: that it can be cast or played, and its faces with
/// what each costs unless it is `free`.
fn offered(engine: &Engine, card: ObjectId, free: bool) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let Some(DecisionKind::Priority(options)) = engine.decision().map(|asked| &asked.kind) else {
        return found;
    };
    if options.castable.contains(&card) {
        found.insert("cast".to_owned());
    }
    if !free && options.playable_lands.contains(&card) {
        found.insert("land".to_owned());
    }
    for face in options
        .faces
        .iter()
        .filter(|face| face.card == card && !(free && face.land))
    {
        let cost = face
            .cost
            .as_ref()
            .filter(|_| !free)
            .map(ToString::to_string);
        found.insert(format!(
            "face {} {} {}",
            face.face,
            face.name,
            cost.unwrap_or_default()
        ));
    }
    found
}

/// Whether the rules let `card` be offered this way from the hand alone: a fused split spell is cast from there only
/// (CR 702.102a).
fn is_from_hand_only(card: &CardDefinition, way: &str) -> bool {
    let fuses = |face: &CardDefinition| {
        let fuse = Ability::Keyword(Keyword::Fuse);
        face.rules.iter().any(|rule| **rule == fuse)
    };
    way.starts_with("face 2 ") && card.each_face().any(fuses)
}

/// Whether `card` may have no target left when it is cast without paying its mana cost: X is 0 then (CR 107.3b), and
/// overload and cleave, which ask for no target or for another one, are costs of their own (CR 118.9a).
fn is_less_for_free(card: &CardDefinition) -> bool {
    card.each_face().any(|face| {
        face.x_in_cost > 0
            || face.rules.iter().any(|rule| {
                matches!(
                    rule.as_ref(),
                    Ability::Keyword(Keyword::Overload(_) | Keyword::Cleave { .. })
                )
            })
    })
}

/// What the hand offers of `card` and another place does not.
fn differences(card: &Arc<CardDefinition>) -> Vec<String> {
    let name = &card.name;
    let Some((hand, there)) = table(card, From::Hand) else {
        return vec![format!("{name}\tnot dealt")];
    };
    let mut found = Vec::new();
    for from in [From::Graveyard, From::Library, From::Exile, From::Free] {
        let free = from == From::Free;
        if free && is_less_for_free(card) {
            continue;
        }
        let mut usual = offered(&hand, there, free);
        if !free {
            usual.retain(|way| !is_from_hand_only(card, way));
        }
        let Some((engine, object)) = table(card, from) else {
            found.push(format!("{name}\t{from:?}\tnot dealt"));
            continue;
        };
        let here = offered(&engine, object, free);
        let list = |some: &BTreeSet<String>, other: &BTreeSet<String>| {
            some.difference(other)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ")
        };
        // A place may give ways of its own: flashback, a cast without a mana cost (CR 118.6a), a spell cast before this one.
        // Only what is missing there counts.
        if !usual.is_subset(&here) {
            found.push(format!(
                "{name}\t{from:?}\tthe hand alone: {}\there alone: {}",
                list(&usual, &here),
                list(&here, &usual)
            ));
        }
    }
    found
}

#[rstest]
fn a_card_is_offered_the_same_from_everywhere(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let found: Vec<String> = cards.iter().flat_map(differences).collect();
    report("zones", at, cards.len(), &found);
}
