//! What kind of move an answer is beside the one the bot gave, in words that group many cards: "attacks a planeswalker or
//! battle", "holds an instant", "blocks with two on one".

use std::collections::BTreeSet;

use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsChoice, ModeChoice, NumberChoice, Target, TargetChoice, YesNoChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::wide::attack_of;
use crate::brain::rules;
use crate::brain::seen::Seen;
use crate::brain::threat;

/// The kind of move `better` is, as the answer to `decision` in place of `chosen`.
pub fn kind(engine: &Engine, decision: &Decision, chosen: &Answer, better: &Answer) -> String {
    let seen = Seen::new(engine.state(), decision.player);
    match (&decision.kind, chosen, better) {
        (DecisionKind::Priority(_), Answer::Priority(bot), Answer::Priority(other)) => {
            priority(&seen, bot, other)
        }
        (DecisionKind::DeclareAttackers(_), ..) => attack(&seen, chosen, better),
        (
            DecisionKind::DeclareBlockers(_),
            Answer::DeclareBlockers(bot),
            Answer::DeclareBlockers(other),
        ) => block(bot, other),
        (
            DecisionKind::ChooseTargets(_),
            Answer::ChooseTargets(TargetChoice::Targets(bot)),
            Answer::ChooseTargets(TargetChoice::Targets(other)),
        ) => target(&seen, bot, other),
        (
            DecisionKind::ChooseCards(options),
            Answer::ChooseCards(CardsChoice(bot)),
            Answer::ChooseCards(CardsChoice(other)),
        ) => {
            let from = options.from.first().and_then(|id| seen.zone(*id));
            format!(
                "{} {}",
                amount("chooses", bot.len(), other.len()),
                place(from)
            )
        }
        (DecisionKind::ChooseMode(_), Answer::ChooseMode(ModeChoice::Modes(bot)), better) => {
            let more = match better {
                Answer::ChooseMode(ModeChoice::Modes(other)) => other.len().cmp(&bot.len()),
                _ => std::cmp::Ordering::Equal,
            };
            match more {
                std::cmp::Ordering::Greater => "chooses more modes",
                std::cmp::Ordering::Less => "chooses fewer modes",
                std::cmp::Ordering::Equal => "chooses another mode",
            }
            .to_owned()
        }
        (
            DecisionKind::ChooseNumber(_),
            Answer::ChooseNumber(NumberChoice::Number(bot)),
            Answer::ChooseNumber(NumberChoice::Number(other)),
        ) => if other > bot {
            "chooses a higher number"
        } else {
            "chooses a lower number"
        }
        .to_owned(),
        (DecisionKind::YesNo(_), _, Answer::YesNo(YesNoChoice(yes))) => {
            if *yes { "says yes" } else { "says no" }.to_owned()
        }
        (DecisionKind::PayMana(_), _, Answer::PayMana(PayChoice::Cancel)) => {
            "takes back the play it is paying for".to_owned()
        }
        (DecisionKind::PayMana(_), ..) => "pays with other sources".to_owned(),
        (DecisionKind::ChooseOption(_), ..) => "chooses another option".to_owned(),
        (DecisionKind::ChooseCosts(_), ..) => "pays other optional costs".to_owned(),
        (DecisionKind::Scry(_), ..) => "keeps other cards on top".to_owned(),
        (DecisionKind::Discard(_), ..) => "discards another card".to_owned(),
        (DecisionKind::BottomCards(_), ..) => "puts other cards on the bottom".to_owned(),
        (DecisionKind::Mulligan(_), ..) => "keeps or gives back another hand".to_owned(),
        (DecisionKind::AssignDamage(_), ..) => "deals combat damage otherwise".to_owned(),
        (DecisionKind::DivideAmount(_), ..) => "divides otherwise".to_owned(),
        (DecisionKind::RemoveCounters(_), ..) => "removes other counters".to_owned(),
        (kind, ..) => format!("answers {} otherwise", kind.name()),
    }
}

/// "chooses more", "fewer" or "other".
fn amount(verb: &str, bot: usize, other: usize) -> String {
    let word = match other.cmp(&bot) {
        std::cmp::Ordering::Greater => "more",
        std::cmp::Ordering::Less => "fewer",
        std::cmp::Ordering::Equal => "other",
    };
    format!("{verb} {word} cards")
}

/// Where cards to choose from lie.
fn place(zone: Option<Zone>) -> &'static str {
    match zone {
        Some(Zone::Battlefield) => "on the battlefield",
        Some(Zone::Hand(_)) => "of a hand",
        Some(Zone::Library(_)) => "of a library",
        Some(Zone::Graveyard(_)) => "of a graveyard",
        _ => "elsewhere",
    }
}

/// When a play is made, in words: the seat's own main phase before or after combat, in reply, in combat.
fn moment(seen: &Seen<'_>) -> &'static str {
    let own = seen.is_active(seen.seat());
    if !seen.stack().is_empty() {
        return "in reply";
    }
    match seen.turn().step() {
        Step::Main1 if own => "before combat",
        Step::Main2 if own => "after combat",
        Step::DeclareAttackers | Step::DeclareBlockers => "in combat",
        _ => "at another time",
    }
}

/// What kind of play `play` is; none for a pass.
fn play_kind(seen: &Seen<'_>, play: &PriorityAction) -> Option<String> {
    let word = match play {
        PriorityAction::Pass => return None,
        PriorityAction::PlayLand(_) => "a land",
        PriorityAction::PlayLandFace(..) => "the land face of a card",
        PriorityAction::CastSpell(id) => spell(seen, *id),
        PriorityAction::Activate(ability) => {
            let walker = seen
                .chars(ability.object)
                .is_some_and(|chars| chars.types.contains(CardType::Planeswalker));
            let rule = rules::printed(seen, *ability);
            let sacrifices = rule.is_some_and(|rule| {
                rules::costs(rule).iter().any(|item| {
                    matches!(item, CostItem::SacrificeSelf | CostItem::Sacrifice { .. })
                })
            });
            match () {
                () if walker => "a loyalty ability",
                () if crate::brain::priority::equipment(seen.state(), ability.object).is_some() => {
                    "an equip ability"
                }
                () if sacrifices => "an ability that sacrifices",
                () if matches!(seen.zone(ability.object), Some(Zone::Hand(_))) => {
                    "an ability of a card in hand"
                }
                () if rule.is_some_and(taps) => "a tap ability",
                () => "another ability",
            }
        }
        PriorityAction::Suspend(_) => "a suspend",
        PriorityAction::Foretell(_) => "a foretell",
        PriorityAction::Plot(_) => "a plot",
        PriorityAction::R120Discard(_) => "a discard at will",
        PriorityAction::TurnFaceUp(_) => "a turn face up",
        PriorityAction::CastPrepared(_) => "a prepared spell",
        PriorityAction::BringCompanion => "the companion",
        PriorityAction::UnlockDoor(..) => "a door",
        _ => "a special action",
    };
    Some(word.to_owned())
}

/// Whether `rule` taps its permanent as its cost.
fn taps(rule: &Ability) -> bool {
    rules::costs(rule).contains(&CostItem::Tap)
}

/// The kind of spell `id` is.
fn spell(seen: &Seen<'_>, id: ObjectId) -> &'static str {
    let Some(card) = seen.card(id) else {
        return "a spell";
    };
    let read = threat::traits(card);
    match () {
        () if seen.is_commander(id) => "its commander",
        () if read.counter => "a counterspell",
        () if read.wipe => "a wipe",
        () if read.permanent && read.fast => "a permanent with flash",
        () if card.is_type(CardType::Creature) => "a creature",
        () if card.is_type(CardType::Planeswalker) => "a planeswalker",
        () if read.permanent => "another permanent",
        () if read.removal || read.burn => "removal",
        () if read.trick || read.fog => "a trick",
        () if read.fast => "another instant",
        () => "another sorcery",
    }
}

/// A play in place of another, a play in place of a pass, or a pass in place of a play.
fn priority(seen: &Seen<'_>, bot: &PriorityAction, other: &PriorityAction) -> String {
    let when = moment(seen);
    match (play_kind(seen, bot), play_kind(seen, other)) {
        (Some(played), None) => format!("holds {played} {when}"),
        (None, Some(better)) => format!("makes {better} {when} instead of passing"),
        (Some(played), Some(better)) if played == better => {
            format!("makes another of its plays first: {better} {when}")
        }
        (Some(_), Some(better)) => format!("makes {better} ahead of another play {when}"),
        (None, None) => "passes".to_owned(),
    }
}

/// The attackers of an attack sent at permanents, and the players it goes at.
fn aims(attack: &[(ObjectId, AttackTarget)]) -> (BTreeSet<ObjectId>, BTreeSet<PlayerId>) {
    let (mut at_permanents, mut players) = (BTreeSet::new(), BTreeSet::new());
    for (id, target) in attack {
        match target {
            AttackTarget::Player(player) => {
                players.insert(*player);
            }
            AttackTarget::Planeswalker(_) => {
                at_permanents.insert(*id);
            }
        }
    }
    (at_permanents, players)
}

/// An attack in place of another.
fn attack(seen: &Seen<'_>, chosen: &Answer, better: &Answer) -> String {
    let (bot, other) = (attack_of(chosen), attack_of(better));
    let (walkers, whom) = aims(other);
    let (known, before) = aims(bot);
    let special = |answer: &Answer| match answer {
        Answer::DeclareExerting {
            exert, r114_enlist, ..
        } => (exert.len(), r114_enlist.len()),
        _ => (0, 0),
    };
    let word = if walkers.len() > known.len() {
        "attacks a planeswalker or battle"
    } else if walkers.len() < known.len() {
        "attacks no planeswalker or battle"
    } else if special(better).0 > special(chosen).0 {
        "exerts an attacker"
    } else if special(better).1 > special(chosen).1 {
        "enlists a creature"
    } else if other.is_empty() {
        "does not attack"
    } else if bot.is_empty() {
        "attacks instead of staying home"
    } else if whom != before && whom.len() > before.len() {
        "splits its attack among players"
    } else if whom != before {
        "attacks another player"
    } else if other.len() > bot.len() {
        "attacks with more creatures"
    } else if other.len() < bot.len() {
        "attacks with fewer creatures"
    } else {
        "attacks with other creatures"
    };
    let several = seen.opponents().len() > 1;
    format!(
        "{word}{}",
        if several { " (several opponents)" } else { "" }
    )
}

/// Blocks in place of others.
fn block(bot: &[(ObjectId, ObjectId)], other: &[(ObjectId, ObjectId)]) -> String {
    let gangs = |blocks: &[(ObjectId, ObjectId)]| {
        let blocked: BTreeSet<ObjectId> = blocks.iter().map(|(_, attacker)| *attacker).collect();
        blocks.len() - blocked.len()
    };
    if other.is_empty() {
        "does not block"
    } else if bot.is_empty() {
        "blocks instead of taking the damage"
    } else if gangs(other) > gangs(bot) {
        "blocks with several on one"
    } else if other.len() > bot.len() {
        "blocks with more creatures"
    } else if other.len() < bot.len() {
        "blocks with fewer creatures"
    } else {
        "blocks otherwise"
    }
    .to_owned()
}

/// What `target` is to the seat.
fn target_kind(seen: &Seen<'_>, target: &Target) -> &'static str {
    match target {
        Target::Player(player) if *player == seen.seat() => "itself",
        Target::Player(player) if seen.is_teammate(*player) => "a teammate",
        Target::Player(_) => "an opponent",
        Target::Object(object) => {
            let own = seen
                .controller(object.id)
                .is_some_and(|player| seen.is_teammate(player));
            let creature = seen.body(object.id).is_some_and(|body| body.is_creature());
            match (seen.zone(object.id), own, creature) {
                (Some(Zone::Battlefield), true, true) => "its own creature",
                (Some(Zone::Battlefield), false, true) => "an opposing creature",
                (Some(Zone::Battlefield), true, false) => "its own permanent",
                (Some(Zone::Battlefield), false, false) => "an opposing permanent",
                (Some(Zone::Stack), ..) => "an object on the stack",
                _ => "a card",
            }
        }
    }
}

/// Targets in place of others.
fn target(seen: &Seen<'_>, bot: &[Target], other: &[Target]) -> String {
    match other.len().cmp(&bot.len()) {
        std::cmp::Ordering::Greater => return "takes more targets".to_owned(),
        std::cmp::Ordering::Less => return "takes fewer targets".to_owned(),
        std::cmp::Ordering::Equal => {}
    }
    let new = other.iter().find(|target| !bot.contains(target));
    let old = bot.iter().find(|target| !other.contains(target));
    match (new, old) {
        (Some(new), Some(old)) => {
            let (new, old) = (target_kind(seen, new), target_kind(seen, old));
            if new == old {
                format!("targets another: {new}")
            } else {
                format!("targets {new}, not {old}")
            }
        }
        _ => "takes its targets in another order".to_owned(),
    }
}
