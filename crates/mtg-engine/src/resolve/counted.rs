//! The variable amounts a step works out ("X", "for each", "the number of"), noted with what they count so the log and
//! the stack say why an effect did as much as it did (`docs/engine.md`, Counted amounts).

use std::cell::RefCell;

use mtg_cards::refs::Ref;
use mtg_cards::value::{Amount, TurnTally};
use mtg_core::ids::ObjectId;

use super::{Cx, Resolving, Scope, prim, rules_of, scope_of, tree};
use crate::choose::Target;
use crate::events::Counted;
use crate::object::ObjectRef;
use crate::state::GameState;
use crate::zones::Zone;

/// The most amounts one step notes; a step that counts more says the first ones.
const MOST: usize = 4;

/// Notes that `amount` stood for `value` in `scope`, once, when it varies, reads nothing hidden and has words for the table.
pub(super) fn note(scope: &Scope<'_>, noted: &RefCell<Vec<Counted>>, amount: &Amount, value: i64) {
    if !varies(amount) || reads_hidden(amount) {
        return;
    }
    let words = mtg_cards::read::amount_words(amount);
    let Some(reason) = table_words(scope, &words).or_else(|| tallied_words(amount)) else {
        return;
    };
    let reason = match (amount, reason.strip_prefix("its ")) {
        // "Its" is the target here, not the source of the ability.
        (
            Amount::Stat {
                of: of @ Ref::Target(_),
                ..
            },
            Some(stat),
        ) => match pointed(scope, of) {
            name if name == "it" || name == "they" => reason,
            name => format!("{name}'s {stat}"),
        },
        _ => reason,
    };
    // "-1 times the number of Swamps" is how a card shrinks something: the table counts the Swamps.
    let (reason, value) = match reason.strip_prefix("-1 times ") {
        Some(counted) => (counted.to_owned(), value.saturating_neg()),
        None => (reason, value),
    };
    let counted = Counted { value, reason };
    let mut list = noted.borrow_mut();
    if list.len() < MOST && !list.contains(&counted) {
        list.push(counted);
    }
}

/// The words of the card reader as a player says them: what an ability points at goes by its name ("Regisaur Alpha's
/// toughness" for "toughness of the triggering object"). None where they show how the card is written down (a bound
/// name, a condition spelled out) or only that an event had an amount, which the line of that event has said.
fn table_words(scope: &Scope<'_>, words: &str) -> Option<String> {
    const INNER: [&str; 4] = ["\u{201c}", "bound ", "(", "the triggering event"];
    if INNER.iter().any(|inner| words.contains(inner)) {
        return None;
    }
    let mut said = words.replace("attacking player ", "attacking ");
    let mut point = |phrase: &str, reference: &Ref| {
        if !said.contains(phrase) {
            return;
        }
        let name = pointed(scope, reference);
        for stat in ["power", "toughness", "mana value"] {
            said = said.replace(&format!("{stat} of {phrase}"), &format!("{name}'s {stat}"));
        }
        said = said.replace(phrase, &name);
    };
    point("the first triggering object", &Ref::TriggeringFirst);
    point("the triggering object", &Ref::Triggering);
    point("the triggering player", &Ref::TriggeringPlayer);
    point("what was paid", &Ref::Paid);
    for index in (0..MOST_TARGETS).rev() {
        point(
            &format!("target {}", u16::from(index) + 1),
            &Ref::Target(index),
        );
    }
    Some(said.replace("it's ", "its ").replace("they's ", "their "))
}

/// What a count of the turn is called where the card reader has no words for it ("the damage dealt to your opponents
/// this turn"), of you, your opponents or everybody; none for the counts few cards read.
fn tallied_words(amount: &Amount) -> Option<String> {
    let Amount::Tallied { who, what } = amount else {
        return None;
    };
    let (seat, have) = match who {
        Ref::You => ("you", "you've"),
        Ref::Opponents => ("your opponents", "your opponents have"),
        Ref::EachPlayer => ("players", "players have"),
        _ => return None,
    };
    let said = match what {
        TurnTally::DamageTaken | TurnTally::DamageTakenTotal => {
            format!("the damage dealt to {seat}")
        }
        TurnTally::CombatDamageTaken => format!("the combat damage dealt to {seat}"),
        TurnTally::NoncombatDamageTaken => format!("the noncombat damage dealt to {seat}"),
        TurnTally::Attackers => format!("the number of creatures {have} attacked with"),
        TurnTally::LifeGained => format!("the number of times {have} gained life"),
        TurnTally::LifeGainedTotal => format!("the life {have} gained"),
        TurnTally::LifeLost | TurnTally::LifeLostMost => format!("the life {have} lost"),
        TurnTally::SpellsCast => format!("the number of spells {have} cast"),
        TurnTally::InstantsAndSorceriesCast => {
            format!("the number of instant and sorcery spells {have} cast")
        }
        TurnTally::NoncreatureSpellsCast => {
            format!("the number of noncreature spells {have} cast")
        }
        TurnTally::CreatureSpellsCast => format!("the number of creature spells {have} cast"),
        TurnTally::Discarded => format!("the number of cards {have} discarded"),
        TurnTally::Drawn => format!("the number of cards {have} drawn"),
        TurnTally::LandsPlayed => format!("the number of lands {have} played"),
        TurnTally::Sacrificed => format!("the number of permanents {have} sacrificed"),
        _ => return None,
    };
    Some(format!("{said} this turn"))
}

/// How many target specifications a card's words may number.
const MOST_TARGETS: u8 = 12;

/// What the table calls the one thing `reference` stands for: the name of a card everybody sees, "that player" for a
/// player, else "it", and "they" for several.
fn pointed(scope: &Scope<'_>, reference: &Ref) -> String {
    let found = scope.refs(reference).unwrap_or_default();
    match found.as_slice() {
        [Target::Object(one)] => scope
            .state
            .object(one.id)
            .filter(|object| {
                object.face_down().is_none()
                    && !matches!(object.zone(), Zone::Hand(_) | Zone::Library(_))
            })
            .map_or_else(|| "it".to_owned(), |object| object.card().name.clone()),
        [Target::Player(_)] => "that player".to_owned(),
        [_, _, ..] => "they".to_owned(),
        [] => "it".to_owned(),
    }
}

/// Whether the amount is more than a printed number or a share announced with the spell.
fn varies(amount: &Amount) -> bool {
    !matches!(
        amount,
        Amount::Fixed(_) | Amount::Divided | Amount::EvenShare(_) | Amount::Drafted(_)
    )
}

/// Whether the amount looks into a hand or a library, whose count of a kind of card is no one else's to read.
fn reads_hidden(amount: &Amount) -> bool {
    serde_json::to_string(amount)
        .is_ok_and(|json| json.contains("\"Hand\"") || json.contains("\"Library\""))
}

/// The noted amounts with the name of `source` for `~`.
pub(super) fn named(state: &GameState, source: ObjectRef, noted: Vec<Counted>) -> Vec<Counted> {
    let name = state
        .object(source.id)
        .map_or_else(|| "this".to_owned(), |object| object.card().name.clone());
    noted
        .into_iter()
        .map(|counted| Counted {
            reason: counted.reason.replace('~', &name),
            ..counted
        })
        .collect()
}

/// The variable amounts the spell or ability `id` on the stack would work out if it resolved now, each effect of its
/// rules read in the state as it is: a preview that changes with the game, empty when it counts nothing.
pub fn amounts_ahead(state: &GameState, id: ObjectId) -> Vec<Counted> {
    crate::faces::remembered(state, crate::faces::amounts_table, id, || {
        amounts_now(state, id)
    })
}

/// [`amounts_ahead`], worked out afresh.
fn amounts_now(state: &GameState, id: ObjectId) -> Vec<Counted> {
    let Some(object) = state
        .object(id)
        .filter(|object| state.stack().contains(&object.id()))
    else {
        return Vec::new();
    };
    let Some(rules) = rules_of(state, object) else {
        return Vec::new();
    };
    let resolving = Resolving::begin(id);
    let noted = RefCell::new(Vec::new());
    let effects = rules.effects();
    let chosen = &object.choices().modes;
    for position in steps_ahead(effects, chosen) {
        let Some(effect) = tree::effect_at(effects, chosen, &position) else {
            continue;
        };
        let at = Resolving {
            position,
            ..resolving.clone()
        };
        let scope = Scope {
            noted: Some(&noted),
            ..scope_of(state, object, &at, &rules)
        };
        let source = scope.source;
        let cx = Cx {
            scope,
            resolving: &at,
        };
        // A step that asks or needs an earlier step's names still notes what it counted before it stopped.
        let _ = prim::run(&cx, effect);
        if noted.borrow().len() >= MOST {
            return named(state, source, noted.take());
        }
    }
    let source = object.ability().map_or_else(
        || object.reference(),
        crate::abilities::AbilityObject::source,
    );
    named(state, source, noted.take())
}

/// The positions `amounts_ahead` reads: each effect of the list, and for a `Modal` the effects of the modes chosen in
/// the order they happen (a branch per mode chosen, `tree`), since which run is known from the announcement.
fn steps_ahead(effects: &[mtg_cards::effect::Effect], chosen: &[usize]) -> Vec<Vec<usize>> {
    let mut positions = Vec::new();
    for (index, effect) in effects.iter().enumerate() {
        let mtg_cards::effect::Effect::Modal { modes, .. } = effect else {
            positions.push(vec![index]);
            continue;
        };
        for (branch, mode) in chosen.iter().enumerate() {
            let steps = modes.get(*mode).map_or(0, |mode| mode.effects.len());
            positions.extend((0..steps).map(|step| vec![index, branch, step]));
        }
    }
    positions
}

impl<'a> Scope<'a> {
    /// The scope with the amounts it works out noted in `noted`.
    pub(super) fn noting(self, noted: &'a RefCell<Vec<Counted>>) -> Self {
        Scope {
            noted: Some(noted),
            ..self
        }
    }
}

/// How the step `effect` judged a condition on the way its source was cast, in words ("Desolation Giant was kicked");
/// none for a step that is no `If` or judges anything else.
pub(super) fn branch(cx: &Cx<'_>, effect: &mtg_cards::effect::Effect) -> Option<String> {
    let mtg_cards::effect::Effect::If { condition, .. } = effect else {
        return None;
    };
    let source = cx.scope.state.object(cx.scope.source.id)?;
    let held = cx.scope.holds(condition).ok()?;
    crate::announce::branch_words(&source.card().name, source.card(), condition, held)
}
