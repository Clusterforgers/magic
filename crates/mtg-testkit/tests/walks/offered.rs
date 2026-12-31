//! Goal: the offer of plays and the announcement agree over every card: a spell or an ability left out for its mana, its targets or its costs cannot be announced whichever way it is answered, and an offered one can be taken to the stack.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::ids::ObjectId;
use mtg_engine::decision::{DecisionKind, PriorityAction, Unplayable};
use mtg_testkit::offers::{announced_anyway, unanswered_among};
use rstest::rstest;

use crate::boards::{Board, deal};
use crate::pool::{PARTS, every_card, part, report};

/// Announcements a play left out of the offer gets.
const TRIES: u64 = 4;

/// The object `action` is about.
pub fn about(action: &PriorityAction) -> Option<ObjectId> {
    match action {
        PriorityAction::CastSpell(id)
        | PriorityAction::Suspend(id)
        | PriorityAction::Foretell(id)
        | PriorityAction::Plot(id)
        | PriorityAction::TurnFaceUp(id)
        | PriorityAction::CastPrepared(id) => Some(*id),
        PriorityAction::Activate(ability) => Some(ability.object),
        _ => None,
    }
}

/// Ways an offered play is answered before it counts as one that cannot be made.
const PATIENCE: u64 = 60;

/// The reasons the announcement judges as well: times, conditions and prohibitions are the offer's alone.
const fn is_judged_twice(reason: Unplayable) -> bool {
    matches!(
        reason,
        Unplayable::Mana | Unplayable::Targets | Unplayable::Cost
    )
}

/// What the offer and the announcement of `card` differ in on `board`.
fn differences(board: Board, card: &Arc<CardDefinition>, tried: &mut usize) -> Vec<String> {
    let name = &card.name;
    let driver = match deal(board, card, 7) {
        Ok(driver) => driver,
        // Transcendence and Immortal Coil lose their controller the game before the board is dealt.
        Err(error) if error.to_string().contains("the game is over") => return Vec::new(),
        Err(error) => return vec![format!("{name}\t{board:?}\tnot dealt\t{error}")],
    };
    let engine = driver.engine();
    let Some(DecisionKind::Priority(options)) = engine.decision().map(|asked| &asked.kind) else {
        return Vec::new();
    };
    let ours = |id: ObjectId| {
        engine
            .state()
            .object(id)
            .is_some_and(|object| object.card().name == *name)
    };
    let mut found = Vec::new();
    let casts = options
        .unplayable
        .iter()
        .filter(|entry| ours(entry.card) && is_judged_twice(entry.reason))
        .map(|entry| (PriorityAction::CastSpell(entry.card), Some(entry.reason)));
    let elsewhere = options
        .inactive
        .iter()
        .map(|entry| (entry.ability, Some(entry.reason)));
    let mut abilities: Vec<_> = engine.left_out().into_iter().chain(elsewhere).collect();
    abilities.sort_by_key(|(ability, _)| *ability);
    abilities.dedup_by_key(|(ability, _)| *ability);
    let activations = abilities
        .into_iter()
        .filter(|(ability, reason)| ours(ability.object) && reason.is_none_or(is_judged_twice))
        .map(|(ability, reason)| (PriorityAction::Activate(ability), reason));
    for (action, reason) in casts.chain(activations) {
        *tried += 1;
        if announced_anyway(engine, &action, 11, TRIES) {
            found.push(format!(
                "{name}\t{board:?}\tleft out, yet announced\t{reason:?} {action:?}"
            ));
        }
    }
    let wanted = |action: &PriorityAction| about(action).is_some_and(ours);
    // Few tries find a way for most cards; a spell whose targets set its price may need many.
    let mut never = unanswered_among(engine, 11, 2, wanted);
    if !never.is_empty() {
        never = unanswered_among(engine, 13, PATIENCE, wanted);
    }
    for wrong in never {
        found.push(format!(
            "{name}\t{board:?}\toffered, never announced\t{:?}: {}",
            wrong.action,
            wrong.why.chars().take(400).collect::<String>()
        ));
    }
    found
}

#[rstest]
fn the_offer_and_the_announcement_agree(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let mut tried = 0;
    let mut found = Vec::new();
    for card in &cards {
        for board in Board::ALL {
            found.extend(differences(board, card, &mut tried));
        }
    }
    eprintln!("{tried} plays left out of an offer were announced");
    report("offered", at, cards.len(), &found);
}

/// The walk sees what it looks for: an offered ability or spell passes the announcement by hand as well, and one whose
/// target or mana is missing does not.
#[rstest]
#[case::spell("Lightning Bolt", Board::Creatures, true)]
#[case::creature("Llanowar Elves", Board::Empty, true)]
#[case::no_target("Doom Blade", Board::Empty, false)]
#[case::ability("Goblin Bombardment", Board::Creatures, true)]
#[case::sacrifice("Viscera Seer", Board::Creatures, true)]
fn the_announcement_by_hand_tells_a_play_that_can_be_made(
    #[case] name: &str,
    #[case] board: Board,
    #[case] made: bool,
) {
    let card = mtg_testkit::corpus::card(name).unwrap();
    let driver = deal(board, &card, 7).unwrap();
    let engine = driver.engine();
    let state = engine.state();
    let named = |id: &ObjectId| {
        state
            .object(*id)
            .is_some_and(|object| object.card().name == name)
    };
    let ability =
        card.types.contains(&mtg_core::card::CardType::Creature) && name != "Llanowar Elves";
    let action = if ability {
        let index = card.rules.iter().position(|rule| {
            matches!(rule.as_ref(), mtg_cards::ability::Ability::Activated { .. })
        });
        let object = state
            .zone(mtg_engine::zones::Zone::Battlefield)
            .iter()
            .copied()
            .find(named)
            .unwrap();
        PriorityAction::Activate(mtg_engine::abilities::AbilityRef::printed(
            object,
            index.unwrap(),
        ))
    } else {
        let hand = state.zone(mtg_engine::zones::Zone::Hand(mtg_core::ids::PlayerId(0)));
        PriorityAction::CastSpell(hand.iter().copied().find(named).unwrap())
    };
    assert_eq!(announced_anyway(engine, &action, 11, TRIES), made);
}

/// A spell whose cheapest mode asks for a color the purse lacks is offered for the sake of a dearer one, and a card with
/// two emerge costs is cast for the one that can be paid.
#[rstest]
#[case::spree("Great Train Heist")]
#[case::emerge_twice("Herigast, Erupting Nullkite")]
fn the_offer_tries_every_way_to_pay(#[case] name: &str) {
    let card = every_card().iter().find(|card| card.name == name).unwrap();
    let found: Vec<String> = Board::ALL
        .into_iter()
        .flat_map(|board| differences(board, card, &mut 0))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}
