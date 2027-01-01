//! What an attack brings before anybody blocks, and what is done with its creatures as they attack: the triggers of
//! attacking played on a copy of the game ([`Rule::Onset`]), exert and enlist ([`Rule::Effort`]).

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::Engine;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, AttackOptions, AttackerOption};

use super::clash::of_attacking;
use super::combat::Attack;
use super::eval::{Weights, terms};
use super::knobs::{Rule, follows};
use super::seen::Seen;
use super::sim::{Horizon, Search};

/// The most attackers whose triggers are played on a copy for one declaration.
const PLAYED: usize = 6;
/// What the triggers of one attacker bring at most: what they do once is never worth the game.
const MOST: f64 = 25.0;
/// What a point of power that stays tapped through the seat's next turn costs.
const SPENT: f64 = 0.5;
/// What an exertion must gain.
const GAIN: f64 = 0.5;

/// Whether the permanent `id` has a trigger of attacking.
fn has_trigger(seen: &Seen<'_>, id: ObjectId) -> bool {
    seen.card(id)
        .is_some_and(|card| card.rules.iter().any(|rule| of_attacking(rule)))
}

/// What the table is worth to the seat without the attacks that may come.
fn standing(engine: &Engine, seat: PlayerId) -> f64 {
    let mut terms = terms(&Seen::new(engine.state(), seat));
    terms.threats.clear();
    terms.score(&Weights::NORMAL)
}

/// The attack of everybody that kills an opponent by its triggers, before anybody blocks.
pub fn kills_at_once(
    search: &Search,
    engine: &Engine,
    seen: &Seen<'_>,
    options: &AttackOptions,
) -> Option<Attack> {
    let own = |body: &super::seen::Body| seen.is_teammate(body.controller);
    if !follows(Rule::Onset)
        || !seen
            .bodies()
            .iter()
            .any(|body| own(body) && has_trigger(seen, body.id))
    {
        return None;
    }
    let mut quick = Search::new(search.seat(), search.settings().quick(), 0xC4_A26E);
    seen.opponents().into_iter().find_map(|player| {
        let target = AttackTarget::Player(player);
        let free = |option: &&AttackerOption| {
            option.defenders.contains(&target) && option.tax.iter().all(|(at, _)| *at != target)
        };
        let attack: Attack = options
            .attackers
            .iter()
            .filter(free)
            .map(|option| (option.object, target))
            .collect();
        if attack.is_empty() || !options.accepts(&attack) {
            return None;
        }
        let sent = Answer::DeclareAttackers(attack.clone());
        let (_, after) = quick.played(engine, sent, Horizon::Settle)?;
        (!after.state().is_alive(player)).then_some(attack)
    })
}

/// What the triggers of attacking bring, by attacker: the change of the table once they have resolved, none when the
/// flat worth stands.
pub fn onsets(
    search: &Search,
    engine: &Engine,
    seen: &Seen<'_>,
    options: &AttackOptions,
) -> Vec<(ObjectId, f64)> {
    if !follows(Rule::Onset) {
        return Vec::new();
    }
    let before = standing(engine, search.seat());
    let mut quick = Search::new(search.seat(), search.settings().quick(), 0xC4_A26E);
    let holders = options
        .attackers
        .iter()
        .filter(|option| has_trigger(seen, option.object));
    holders
        .take(PLAYED)
        .filter_map(|option| {
            let attack = vec![(option.object, option.free_defender()?)];
            if !options.accepts(&attack) {
                return None;
            }
            let sent = Answer::DeclareAttackers(attack);
            let (_, after) = quick.played(engine, sent, Horizon::Settle)?;
            let brought = standing(&after, search.seat()) - before;
            Some((option.object, brought.clamp(-MOST, MOST)))
        })
        .collect()
}

/// `attack` as the seat declares it: with the one creature exerted, or enlisted by an attacker, that gains most by the
/// end of the turn for what it costs.
pub fn declared(
    search: &Search,
    engine: &Engine,
    options: &AttackOptions,
    attack: &Attack,
) -> Answer {
    let plain = || Answer::DeclareAttackers(attack.clone());
    let sent: Vec<&AttackerOption> = options
        .attackers
        .iter()
        .filter(|option| attack.iter().any(|(id, _)| *id == option.object))
        .filter(|option| option.exert || !option.r114_enlist.is_empty())
        .collect();
    if !follows(Rule::Effort) || sent.is_empty() {
        return plain();
    }
    let seen = Seen::new(engine.state(), search.seat());
    let strength = |id: ObjectId| seen.body(id).map_or(0, |body| body.strength());
    let home = |id: &ObjectId| !attack.iter().any(|(sent, _)| sent == id);
    let mut efforts: Vec<(Answer, f64)> = Vec::new();
    for option in sent {
        let with = |exert: Vec<ObjectId>, r114_enlist: Vec<(ObjectId, ObjectId)>| {
            Answer::DeclareExerting {
                attackers: attack.clone(),
                exert,
                bands: Vec::new(),
                r114_enlist,
            }
        };
        if option.exert {
            let cost = SPENT * f64::from(strength(option.object)) + GAIN;
            efforts.push((with(vec![option.object], Vec::new()), cost));
        }
        // The strongest of those that stay home adds the most.
        let helper = option.r114_enlist.iter().copied().filter(home);
        if let Some(helper) = helper.max_by_key(|id| strength(*id)) {
            efforts.push((with(Vec::new(), vec![(option.object, helper)]), GAIN));
        }
    }
    let mut quick = Search::new(search.seat(), search.settings().quick(), 0xEF_F027);
    let Some(held) = quick.outcome(engine, plain(), Horizon::EndOfTurn) else {
        return plain();
    };
    let mut best = (held.score, plain());
    for (answer, cost) in efforts {
        if let Some(outcome) = quick.outcome(engine, answer.clone(), Horizon::EndOfTurn)
            && outcome.score - cost > best.0
        {
            best = (outcome.score - cost, answer);
        }
    }
    best.1
}
