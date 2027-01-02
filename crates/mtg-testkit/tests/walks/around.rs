//! Goal: every card is played in the kinds of situation in which proven cards went wrong, beside the same game without
//! the situation: a permanent another player owns, an opponent with hexproof, a cost that changed, a combat that came
//! before, a player who has left. What the text says nothing about must not change.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::{AbilityRef, AbilitySource};
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, PresetPermanent};
use mtg_testkit::{Driver, ready};
use rstest::rstest;

use crate::boards::is_permanent;
use crate::pool::text_of;
use crate::same::{Relation, Table, lands, made, own, walk};
use crate::twins::{Held, Twins};

/// Whether the text of `card` has one of `words`, each whole.
fn says(card: &CardDefinition, words: &[&str]) -> bool {
    let letter = |one: Option<char>| one.is_some_and(char::is_alphanumeric);
    let whole = |text: &str, word: &str| {
        text.match_indices(word).any(|(at, _)| {
            let after = text[at + word.len()..].chars().next();
            !letter(text[..at].chars().next_back()) && !letter(after)
        })
    };
    let text = text_of(&card.name);
    words.iter().any(|word| whole(text, word))
}

/// An enchantment that does `rules`.
fn leave(rules: &str) -> PresetPermanent {
    ready(made("Plain Leave", &[CardType::Enchantment], rules))
}

/// What every relation here lets differ: numbers the engine gives for itself.
fn held() -> Held {
    Held {
        effects_apart: true,
        rules_apart: true,
        counts_apart: true,
        ..Held::default()
    }
}

/// A permanent of its controller's own, and the same one owned by an opponent: only a text that speaks of owners tells
/// them apart, until the card leaves the battlefield (CR 108.3, 108.4).
fn stolen(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    if cast || !is_permanent(card) || says(card, &["own", "owns", "owner", "owner's", "owners"]) {
        return None;
    }
    let theft = r#"[{"Activated":{"cost":[],"targets":[{"what":{"Object":[]}}],"effects":[
        {"Continuous":{"affected":{"Target":0},"mods":[{"SetController":"You"}],"duration":"Forever"}}]}}]"#;
    let table = |owner: usize| {
        let mut table = Table::new(2);
        let theft = ready(made("Plain Theft", &[CardType::Artifact], theft));
        table.seats[0].field.push(theft);
        table.seats[owner].field.push(own(card));
        table.deal(0)
    };
    let (a, b) = (table(0)?, table(1)?);
    // Beside another of its name the two are no longer alike: who owns a card tells them apart.
    let state = a.state();
    let named_so = |id: &&ObjectId| {
        let object = state.object(**id);
        object.is_some_and(|one| one.own_card().name == card.name)
    };
    if state
        .zone(Zone::Battlefield)
        .iter()
        .filter(named_so)
        .count()
        > 1
    {
        return None;
    }
    let there = named(&b, &card.name)?;
    let mut twins = Twins::new(a, b, 0, held());
    let here = named(&twins.a, &card.name)?;
    twins.names.call(here, there);
    twins.own = Some((here, there));
    twins.quiet = true;
    if !twins.settle() {
        return None;
    }
    let theft = named(&twins.a, "Plain Theft")?;
    // A permanent taken over is summoning sick until the next turn of its controller (CR 302.6).
    if !twins.at(here, theft, 0) {
        return None;
    }
    if card.is_type(CardType::Creature) {
        twins.quiet = true;
        if !twins.until(8, Step::Main1) {
            return None;
        }
    }
    twins.quiet = false;
    let ours = |engine: &Engine, id| {
        let object = engine.state().object(id);
        object.is_some_and(|one| one.zone() == Zone::Battlefield && one.controller() == PlayerId(0))
    };
    if !ours(&twins.a, here) || !ours(&twins.b, there) {
        return None;
    }
    twins.busy(&card.name);
    Some(twins)
}

/// The first permanent called `name`.
fn named(engine: &Engine, name: &str) -> Option<ObjectId> {
    let state = engine.state();
    let mut field = state.zone(Zone::Battlefield).iter().copied();
    field.find(|id| {
        state
            .object(*id)
            .is_some_and(|one| one.own_card().name == name)
    })
}

/// An opponent with hexproof, and one without: only what targets that player tells them apart (CR 702.11c).
fn hexproof(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    let aims = [
        "target", "targets", "hexproof", "enchant", "keyword", "keywords",
    ];
    if says(card, &aims) || says(card, AIMING) {
        return None;
    }
    let table = |rules: &str| {
        let mut table = Table::with(2, card, cast);
        table.seats[1].field.push(leave(rules));
        table.deal(0)
    };
    let a = table(r#"[{"Static":{"affected":"You","mods":[{"AddKeyword":"Hexproof"}]}}]"#)?;
    let mut twins = Twins::new(a, table("[]")?, 0, held());
    twins.busy(&card.name);
    Some(twins)
}

/// Keywords that target a player though the text may not say so without its reminder.
const AIMING: &[&str] = &[
    "afflict",
    "extort",
    "haunt",
    "partner with",
    "tribute",
    "provoke",
];

/// A spell that costs one more, and one that costs what is printed: only the mana spent tells them apart (CR 118.8a, 202.3).
fn costlier(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    let counts = [
        "mana spent",
        "spent to cast",
        "spend",
        "was spent",
        "{x}",
        "x",
        "cost",
        "costs",
        "converge",
        "sunburst",
        "adamant",
        "convoke",
        "improvise",
        "delve",
        "multikicker",
        "expend",
        // One more land is tapped for it.
        "taps",
        "tapped",
        "untapped",
        "untap",
        "untaps",
        // What is at hand afterwards is what was not spent on it.
        "chooses five lands",
        // The second time it is free but for what it costs more.
        "rebound",
    ];
    if !cast && is_permanent(card) || says(card, &counts) || card.is_type(CardType::Land) {
        return None;
    }
    let table = |rules: &str| {
        let mut table = Table::with(2, card, true);
        table.seats[0].field.extend(lands(4));
        table.seats[0].field.push(leave(rules));
        table.deal(0)
    };
    let more = format!(
        r#"[{{"CostModifier":{{"applies_to":["Spell",{{"Named":{:?}}}],"change":"Increase","mana":"{{1}}"}}}}]"#,
        card.name
    );
    let held = Held {
        but: &[
            "ManaAdded",
            "ManaSpent",
            "PermanentTapped",
            "ManaAbilityActivated",
            "SpellPaid",
            "PermanentUntapped",
            "ManaPoolEmptied",
        ],
        kinds_only: true,
        mana_apart: true,
        ..held()
    };
    let mut twins = Twins::new(table(&more)?, table("[]")?, 0, held);
    twins.busy(&card.name);
    Some(twins)
}

/// A combat without attackers came before in the same turn, and none did: only a text that counts combats or waits for
/// their steps tells the two apart (CR 505.1a, 506.1).
fn after_combat(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    let counts = [
        "first",
        "beginning of",
        "combat phase",
        "end of combat",
        "phase",
        "each combat",
        "phases",
        "blockers",
        "after combat",
        "before attackers",
        // Two words for the same player where a player is the target.
        "planeswalker's controller",
        // The march is an ability one player activated.
        "activate",
    ];
    if says(card, &counts) {
        return None;
    }
    let march = r#"[{"Activated":{"cost":[],"effects":[{"AddPhase":{"phases":["Combat","Main"],"ce7_after_main":true}}]}}]"#;
    let mut table = Table::with(2, card, cast);
    let kinds = [CardType::Artifact];
    table.seats[0]
        .field
        .push(ready(made("Plain March", &kinds, march)));
    let held = Held {
        // A main phase after a combat has another name for the same things.
        kinds_only: true,
        ..held()
    };
    let mut twins = Twins::new(table.deal(0)?, table.deal(0)?, 0, held);
    twins.quiet = true;
    if !twins.settle() {
        return None;
    }
    let order = PriorityAction::Activate(AbilityRef {
        object: named(&twins.a, "Plain March")?,
        ability: 0,
        source: AbilitySource::Printed,
    });
    twins.a.apply(Answer::Priority(order)).ok()?;
    if !passed_by(&mut twins.a) {
        return None;
    }
    twins.names.count_from_here(&twins.a, &twins.b);
    twins.quiet = false;
    twins.busy(&card.name);
    Some(twins)
}

/// Passes through the next combat, in which nobody attacks, to the main phase after it; `false` if anything happens.
fn passed_by(engine: &mut Engine) -> bool {
    for _ in 0..24 {
        let Some(asked) = engine.decision().cloned() else {
            return false;
        };
        let step = engine.state().turn().step();
        let given = match &asked.kind {
            // Only the combat itself is waited for, in the main phase before it.
            DecisionKind::Priority(_)
                if step != Step::Main1 && !engine.state().stack().is_empty() =>
            {
                return false;
            }
            DecisionKind::Priority(_) if step == Step::Main2 && asked.player == PlayerId(0) => {
                return true;
            }
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            DecisionKind::DeclareAttackers(_) => Driver::passive_answer(&asked),
            _ => return false,
        };
        if engine.apply(given).is_err() {
            return false;
        }
    }
    false
}

/// A third player who left before anything was done, and a table of two: who left is no player any more (CR 800.4a).
fn departed(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    // The sixth turn of three players is an earlier one of each than that of two.
    let of_the_game = [
        "loses the game",
        "lost the game",
        "left the game",
        "turn of the game",
        "turns of the game",
        // The third seat has an empty hand before it leaves.
        "no cards in hand",
        // Two words for the same player where a player is the target.
        "planeswalker's controller",
    ];
    if says(card, &of_the_game) {
        return None;
    }
    let table = |seats: usize| {
        let mut table = Table::with(2, card, cast);
        table.seats.resize_with(seats, Default::default);
        table.deal(0)
    };
    let (mut a, b) = (table(3)?, table(2)?);
    a.concede(PlayerId(2)).ok()?;
    let mut twins = Twins::new(a, b, 0, held());
    twins.names.seats = 2;
    twins.busy(&card.name);
    Some(twins)
}

#[rstest]
fn a_situation_changes_nothing_else(
    #[values("stolen", "hexproof", "costlier", "after_combat", "departed")] name: &str,
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let relation: Relation = match name {
        "stolen" => stolen,
        "hexproof" => hexproof,
        "costlier" => costlier,
        "after_combat" => after_combat,
        _ => departed,
    };
    walk(name, tens * 6 + ones, relation);
}
