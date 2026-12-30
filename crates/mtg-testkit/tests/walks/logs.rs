//! Goal: the log of a game keeps the order of the rules without a judge: what happens while nothing resolves is a turn-based action, a state-based action, a cost or a player's own play, and nothing the rules call a triggered ability.

use mtg_core::ids::PlayerId;
use mtg_engine::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use rstest::rstest;

use crate::pool::{PARTS, part, report};
use crate::walk::{Played, played};

/// The name of an event, with its cause where it has one.
fn kind(event: &Event) -> String {
    let text = format!("{event:?}");
    let name = text
        .split(|letter: char| !letter.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_owned();
    match event {
        Event::ZoneChanged {
            from, to, cause, ..
        } => {
            let word = |value: String| {
                value
                    .split(|letter: char| !letter.is_alphanumeric())
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            };
            format!(
                "{name} {} {} {}",
                word(format!("{from:?}")),
                word(format!("{to:?}")),
                word(format!("{cause:?}"))
            )
        }
        Event::CountersChanged(change) => format!("{name} {:?}", change.counter),
        _ => name,
    }
}

/// What the game itself does at any time it is no one's turn to act: state-based actions, triggers on their way to the
/// stack, effects that end and what the engine notes for later.
const ALWAYS: [&str; 30] = [
    "AbilityPutOnStack",
    "AbilityTriggered",
    "ByHandDue",
    "CitysBlessingGained",
    "Ce8GraveTogether",
    "CombatEnded",
    "CopyCeased",
    "CopyEnded",
    "CreatureDied",
    "DelayedTriggerExpired",
    "EffectExpired",
    "GameEnded",
    "ManaPoolEmptied",
    "NothingToDo",
    "PlayerLost",
    "R111GraveyardOrdered",
    "R115CountersPutBy",
    "RadiationBegan",
    "Remembered",
    "Revealed",
    "RuleExpired",
    "SpeedChanged",
    "StepBegan",
    "StepDone",
    "TriggerRemoved",
    "TriggersOrdered",
    "Unattached",
    "ZoneChanged Battlefield Graveyard StateBased",
    "ZoneChanged Battlefield Exile StateBased",
    "PriorityPassed",
];

/// What a step does by itself before a player gets priority (CR 703.4): its actions, the costs to attack or block, the
/// results of damage (CR 120.3) and what a card has happen instead of a draw, a discard, damage or a death.
fn turn_based(step: Step) -> &'static [&'static str] {
    match step {
        Step::Untap => &[
            "CountersChanged",
            "DayNightChanged",
            "PermanentPhasedIn",
            "PermanentPhasedOut",
            "PermanentUntapped",
            "R112UntapTypeChosen",
            "Transformed",
        ],
        Step::Upkeep | Step::BeginCombat | Step::EndCombat | Step::Main2 | Step::End => &[],
        Step::Draw => &[
            "CardDiscarded",
            "CardDrawn",
            "DrewFromEmptyLibrary",
            "EffectCreated",
            "FailedDrawsChecked",
            "FirstDrawRevealed",
            "LibraryBottomed",
            "LibraryLooked",
            "LifeLost",
            "LifePaid",
            "RuleCreated",
            "ZoneChanged Graveyard Hand",
            "ZoneChanged Library",
        ],
        Step::Main1 => &[
            "CountersChanged Other(\"lore\")",
            "DieRolled",
            "RolledToVisit",
        ],
        Step::DeclareAttackers => &[
            "AttackersDeclared",
            "LifePaid",
            "ManaAbilityActivated",
            "ManaAdded",
            "PermanentTapped",
            "ZoneChanged Battlefield Graveyard Sacrificed",
            "ZoneChanged Battlefield Hand",
        ],
        Step::DeclareBlockers => &[
            "BlockersDeclared",
            "LifePaid",
            "ManaAbilityActivated",
            "ManaAdded",
            "PermanentTapped",
        ],
        Step::FirstStrikeDamage | Step::CombatDamage => &[
            "BecameCopy",
            "CountersChanged",
            "DamageAssigned",
            "DamageDealt",
            "DamagePrevented",
            "DamageRemoved",
            "DelayedTriggerCreated",
            "LibraryShuffled",
            "LifeGained",
            "LifeLost",
            "P170aSectorsLost",
            "RemovedFromCombat",
            "TokenCreated",
            "ZoneChanged Battlefield",
            "ZoneChanged Graveyard Exile",
            "ZoneChanged Library",
        ],
        Step::Cleanup => &[
            "CardDiscarded",
            "DamageCleared",
            "DayNightChanged",
            "DelayedTriggerCreated",
            "TurnBegan",
            "ZoneChanged Hand Exile Discarded",
        ],
    }
}

/// What ends a resolution or follows from it as a state-based action: the spell goes where it goes, counters of two
/// kinds cancel each other, a Saga is over, or the turn has ended.
const AFTER: [&str; 9] = [
    "CountersChanged",
    "DelayedTriggerCreated",
    "LibraryShuffled",
    "SpellResolved",
    "TurnBegan",
    "ZoneChanged Battlefield Graveyard Sacrificed",
    "ZoneChanged Stack Exile",
    "ZoneChanged Stack Graveyard",
    "ZoneChanged Stack Library",
];

/// Where a log stands between two decisions of a player.
#[derive(Clone, Copy, PartialEq)]
enum At {
    /// A player acts, or an object resolves: what happens is their play, its cost or the object's effect.
    Acting,
    /// A resolution ended and no player has priority yet.
    Resolved,
    /// A step began; whether an ability has gone on the stack in it.
    Began(Step, bool),
}

/// What `log` holds that the rules do not have the game do there: an event of no turn-based or state-based action while
/// no one acts, and a turn-based action after the abilities of its step went on the stack (CR 117.5, 703.4).
fn out_of_order(log: &[Event]) -> Vec<String> {
    let mut found = Vec::new();
    let mut at = At::Acting;
    let mut resolving = None;
    for event in log {
        let name = kind(event);
        match event {
            Event::StepBegan { step, .. } => {
                at = At::Began(*step, false);
                continue;
            }
            // A spell countered by the object that resolves ends within that resolution.
            Event::ResolutionEnded { object, .. } => {
                if resolving.is_none_or(|resolving| resolving == *object) {
                    // An object that ends the turn begins the cleanup step within its resolution (CR 723.1d).
                    if at == At::Acting {
                        at = At::Resolved;
                    }
                    resolving = None;
                }
                continue;
            }
            Event::ResolutionBegan { object, .. } => {
                resolving = Some(*object);
                at = At::Acting;
            }
            // A replaced draw does what its replacement says, and a payment to attack or block what its cost says.
            Event::PriorityGranted { .. }
            | Event::PriorityPassed { .. }
            | Event::ManualAction { .. }
            | Event::R109DrawReplaced { .. }
            | Event::ManaAbilityActivated { .. }
            | Event::SpellCast { .. }
            | Event::LandPlayed { .. } => at = At::Acting,
            Event::AbilityPutOnStack { .. } => {
                if let At::Began(step, _) = at {
                    at = At::Began(step, true);
                }
            }
            _ => {}
        }
        let (own, late) = match at {
            At::Acting => continue,
            At::Resolved => (&AFTER[..], false),
            At::Began(step, late) => (turn_based(step), late),
        };
        let place = match at {
            At::Began(step, _) => format!("{step:?}"),
            _ => "after a resolution".to_owned(),
        };
        if own.iter().any(|begins| name.starts_with(begins)) {
            if late {
                found.push(format!(
                    "{place}: {name} after an ability went on the stack"
                ));
            }
        } else if !ALWAYS.contains(&name.as_str()) {
            found.push(format!("{place}: {name}"));
        }
    }
    found.sort();
    found.dedup();
    found
}

#[rstest]
fn the_game_itself_does_only_what_the_rules_have_each_step_do(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let mut order = Vec::new();
    let mut rounds = Vec::new();
    let mut asked = Vec::new();
    for card in &cards {
        for Played { engine, least } in played(card) {
            let said = |line: String| format!("{}\t{line}", card.name);
            for (step, texts) in least {
                let more = texts
                    .iter()
                    .filter(|text| !NONE_WILL_DO.contains(&text.as_str()));
                asked.extend(more.map(|text| said(format!("{step:?}: {text}"))));
            }
            order.extend(out_of_order(engine.events()).into_iter().map(said));
            if !IN_TURN.contains(&card.name.as_str()) {
                rounds.extend(one_after_another(engine.events()).into_iter().map(said));
            }
        }
    }
    report("logs", at, cards.len(), &order);
    report("rounds", at, cards.len(), &rounds);
    report("least", at, cards.len(), &asked);
}

/// The questions of a step's own that no card answers by the rules: a player may keep nothing tapped or reveal nothing,
/// and where a limit holds, what may untap and is not named untaps as far as the limit lets it (CR 502.3).
const NONE_WILL_DO: [&str; 3] = [
    "Choose the permanents to keep tapped.",
    "Choose the permanents to untap; the untap limits keep the first ones they allow.",
    "Choose the card to reveal as you draw it, or none.",
];

/// Whose the event is and what they do, for what each of several players can do in one resolution.
fn deed(event: &Event) -> Option<(PlayerId, &'static str)> {
    Some(match event {
        Event::CardDiscarded { player, .. } => (*player, "discards"),
        Event::CardDrawn { player, .. } => (*player, "draws"),
        Event::LifeLost { player, .. } => (*player, "loses life"),
        Event::LifeGained { player, .. } => (*player, "gains life"),
        Event::TokenCreated(token) => (token.controller, "creates a token"),
        Event::ZoneChanged {
            from: Zone::Library(player),
            to,
            ..
        } => match to {
            Zone::Graveyard(_) => (*player, "mills"),
            Zone::Exile => (*player, "exiles from the library"),
            Zone::Battlefield => (*player, "puts from the library into play"),
            _ => (*player, "takes from the library"),
        },
        // Cards shuffled away in one step go one player after the other in the log, which nobody sees.
        Event::ZoneChanged {
            to: Zone::Library(_),
            ..
        } => return None,
        Event::ZoneChanged {
            from: Zone::Graveyard(player),
            ..
        } => (*player, "takes from the graveyard"),
        Event::ZoneChanged {
            from: Zone::Hand(player),
            ..
        } => (*player, "puts from the hand"),
        _ => return None,
    })
}

/// Cards whose text has one player do it all before the next: an offer to each opponent, and "for each card ... its
/// owner ... and it becomes plotted".
const IN_TURN: [&str; 2] = ["Mohiam, Imperial Truthsayer", "Tempt with Bunnies"];

/// What two players of one resolution do one player after the other: the first does both things before the second begins.
fn one_after_another(log: &[Event]) -> Vec<String> {
    let mut found = Vec::new();
    for resolution in log.split(|event| matches!(event, Event::ResolutionBegan { .. })) {
        let deeds: Vec<(PlayerId, &str)> = resolution
            .iter()
            .take_while(|event| !matches!(event, Event::ResolutionEnded { .. }))
            .filter_map(deed)
            .collect();
        for (at, (player, first)) in deeds.iter().enumerate() {
            let rest = &deeds[at + 1..];
            for (then, second) in rest.iter().enumerate().filter_map(|(then, (who, what))| {
                (who == player && what != first).then_some((then, what))
            }) {
                let late = &rest[then + 1..];
                let other = late
                    .iter()
                    .enumerate()
                    .find(|(_, (who, what))| who != player && what == first);
                let Some((begins, (other, _))) = other else {
                    continue;
                };
                let before = deeds[..at + then + 2].iter().any(|(who, _)| who == other);
                let follows = late[begins..]
                    .iter()
                    .any(|(who, what)| who == other && what == second);
                let line = format!("{first}, {second}");
                if !before && follows && !found.contains(&line) {
                    found.push(line);
                }
            }
        }
    }
    found
}
