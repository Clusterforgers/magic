//! Combos that win in combat: another combat each turn of the pieces (Combat Celebrant with Kiki-Jiki, Aggravated Assault
//! with what pays for it). No list of plays says them, for who attacks changes with every round, so the seat plays the
//! rest of its turn by one simple way ([`play`]) when a simulation of that way wins ([`wins`]).

use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, AttackOptions, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::turn::Step;
use mtg_engine::{Decision, Engine};

use super::super::knobs::{Rule, follows};
use super::super::priority::equipment;
use super::super::rules;
use super::super::seen::Seen;
use super::super::sim::Search;
use super::table::Table;
use super::{going, near, piece};
use crate::bot::{apply_answer, w11a_declaration};

/// The redealt worlds the way has to win in, and the answers of all seats it may take in each.
const WORLDS: u64 = 2;
const ANSWERS: usize = 2_500;
/// The answers that count as one simulation.
const A_SIMULATION: usize = 60;

/// Whether the seat of `search` wins this turn from `engine` when it goes on by [`play`] with the cards `pieces`.
pub fn wins(search: &mut Search, engine: &Engine, pieces: &[u16], key: u64) -> bool {
    let seen = Seen::new(engine.state(), search.seat());
    follows(Rule::Assault)
        && seen.is_active(search.seat())
        && matches!(seen.turn().step(), Step::Main1 | Step::DeclareAttackers)
        && adds_combats(&seen, pieces)
        && going::with(pieces, || {
            (0..WORLDS).all(|world| wins_in(search, engine, pieces, key ^ (world + 1)))
        })
}

/// The pieces of the seat's combos that lie whole on the table, by their place in the table of combos.
pub fn laid(seen: &Seen<'_>) -> Vec<u16> {
    let lines = near(seen, seen.seat(), &seen.bodies()).lines;
    let whole = lines
        .iter()
        .filter(|line| line.missing.is_none() && line.laid);
    whole
        .filter_map(|line| Table::known().combo(line.combo))
        .flat_map(|combo| combo.parts.iter().map(|part| part.card))
        .collect()
}

/// Whether one of the cards `pieces` the seat holds or has laid names another combat.
fn adds_combats(seen: &Seen<'_>, pieces: &[u16]) -> bool {
    let again = |effect: &Effect| matches!(effect, Effect::AddPhase { .. });
    let own = |id: &ObjectId| seen.controller(*id) == Some(seen.seat());
    let laid = seen.battlefield().iter().copied().filter(own);
    let mut cards = laid
        .chain(seen.own_hand().iter().copied())
        .filter_map(|id| seen.card(id));
    cards.any(|card| {
        piece(card).is_some_and(|card| pieces.contains(&card)) && rules::card_does(card, &again)
    })
}

/// [`wins`] in the world redealt with `key`.
fn wins_in(search: &mut Search, engine: &Engine, pieces: &[u16], key: u64) -> bool {
    let seat = search.seat();
    let turn = engine.state().turn().number();
    let mut world = engine.clone();
    world.redeal(seat, key);
    for asked in 0..ANSWERS {
        if let Some(won) = Seen::new(world.state(), seat).over() {
            return won;
        }
        if world.state().turn().number() != turn || !search.can_simulate() {
            return false;
        }
        if asked % A_SIMULATION == 0 {
            search.charge(1);
        }
        let Some(decision) = world.decision().cloned() else {
            return false;
        };
        let answer = play(&world, &decision, seat, pieces)
            .unwrap_or_else(|| search.quick(&world, &decision));
        if apply_answer(&mut world, &decision, answer).is_err() {
            return false;
        }
    }
    false
}

/// What `seat` answers to `decision` of `engine` as it goes on: it casts the pieces and uses their abilities, those that
/// add a combat once the last one is over, and attacks with everything; none for a question of another seat, one that is no
/// play, or where an opponent's object is on top of the stack.
pub fn play(
    engine: &Engine,
    decision: &Decision,
    seat: PlayerId,
    pieces: &[u16],
) -> Option<Answer> {
    if decision.player != seat {
        return None;
    }
    let seen = Seen::new(engine.state(), seat);
    match &decision.kind {
        DecisionKind::DeclareAttackers(options) => attack(&seen, options),
        DecisionKind::Priority(options) => match seen.stack().last() {
            Some(top) => (seen.controller(*top) == Some(seat))
                .then_some(Answer::Priority(PriorityAction::Pass)),
            None => Some(Answer::Priority(next(&seen, options, pieces))),
        },
        _ => None,
    }
}

/// Every creature that attacks for nothing at the opponent with the least life, and exerted where it may be; none where
/// an attack costs something or the rules require one.
fn attack(seen: &Seen<'_>, options: &AttackOptions) -> Option<Answer> {
    if !options.legal_attack().is_empty() {
        return None;
    }
    let weakest = seen
        .opponents()
        .into_iter()
        .filter(|foe| seen.is_alive(*foe))
        .min_by_key(|foe| (seen.life(*foe), foe.index()))?;
    let target = AttackTarget::Player(weakest);
    let free = options.attackers.iter().filter(|option| {
        option.defenders.contains(&target) && option.tax.is_empty() && option.life.is_empty()
    });
    let (mut sent, mut exerted) = (Vec::new(), Vec::new());
    for option in free {
        sent.push((option.object, target));
        if option.exert {
            exerted.push(option.object);
        }
    }
    (!sent.is_empty()).then(|| w11a_declaration(sent, exerted))
}

/// The next play on an empty stack.
fn next(seen: &Seen<'_>, options: &PriorityOptions, pieces: &[u16]) -> PriorityAction {
    let step = seen.turn().step();
    let is_piece = |id: ObjectId| {
        let card = seen.card(id).and_then(piece);
        card.is_some_and(|card| pieces.contains(&card))
    };
    let main = matches!(step, Step::Main1 | Step::Main2);
    let again = |effect: &Effect| matches!(effect, Effect::AddPhase { .. });
    // Another combat is for creatures that have attacked already.
    let spent = || {
        seen.bodies()
            .iter()
            .any(|body| body.controller == seen.seat() && body.is_creature() && body.tapped)
    };
    // The abilities of pieces that help in this step.
    let wanted = |ability: &&mtg_engine::abilities::AbilityRef| {
        if !is_piece(ability.object) {
            return false;
        }
        if let Some(worn) = equipment(seen.state(), ability.object) {
            return main && !worn;
        }
        match rules::printed(seen, **ability) {
            Some(rule) if rules::any(rule.effects(), &again) => step == Step::Main2 && spent(),
            Some(_) => matches!(step, Step::Main1 | Step::DeclareAttackers),
            None => false,
        }
    };
    let cast = options.castable.iter().find(|id| main && is_piece(**id));
    cast.map(|id| PriorityAction::CastSpell(*id))
        .or_else(|| {
            let ability = options.abilities.iter().find(wanted)?;
            Some(PriorityAction::Activate(*ability))
        })
        .unwrap_or(PriorityAction::Pass)
}
