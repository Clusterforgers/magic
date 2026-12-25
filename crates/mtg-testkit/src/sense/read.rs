//! The rules of the detectors: what one answer, and one resolved play, says about the seat that gave it.

use std::collections::BTreeSet;

use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{
    CardsChoice, ChoiceOption, CostsChoice, ModeChoice, NumberChoice, OptionChoice, Target,
    TargetChoice, YesNoChoice,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, AttackOptions, DecisionKind, PriorityAction, PriorityOptions};
use mtg_engine::object::PermanentState;
use mtg_engine::state::GameState;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, GameResult};

use super::Slip;
use crate::bot::apply_answer;
use crate::brain::combat::{Attack, eats, greedy_blocks, sure_damage};
use crate::brain::eval::{Weights, creature_value, evaluate_with, player_standing};
use crate::brain::seen::{Body, Seen};
use crate::brain::table::alike;
use crate::brain::targets::{rank_targets, target_answer};
use crate::brain::threat::{self, traits};
use crate::brain::{Search, Settings};

/// The most answers a play takes to settle.
const SETTLE: usize = 300;

/// The targets tried for one question of a play's effects.
const TRIED: usize = 5;

/// The evaluation the detectors read: what stands on the table, without what a hand might do or an attack might bring.
const PLAIN: Weights = Weights {
    defend: 0.0,
    press: 0.0,
    held: 0.0,
    lethal_against: 0.0,
    lethal_for: 0.0,
    rivals: 0.0,
    ..Weights::NORMAL
};

/// The name of `object`, whatever its zone.
pub(super) fn name(engine: &Engine, object: ObjectId) -> String {
    engine
        .state()
        .source_object(object)
        .map_or_default(|found| found.card().name.clone())
}

/// The names of `objects`, in one string.
pub(super) fn names(engine: &Engine, objects: impl IntoIterator<Item = ObjectId>) -> String {
    let all: Vec<String> = objects.into_iter().map(|id| name(engine, id)).collect();
    all.join(", ")
}

/// The object a play that uses the stack comes from.
pub(super) fn played_object(play: &PriorityAction) -> Option<ObjectId> {
    match play {
        PriorityAction::CastSpell(id) => Some(*id),
        PriorityAction::Activate(ability) => Some(ability.object),
        _ => None,
    }
}

/// Whether `object` is an Equipment.
pub(super) fn is_equipment(engine: &Engine, object: ObjectId) -> bool {
    engine.state().object(object).is_some_and(|found| {
        found
            .card()
            .subtypes
            .iter()
            .any(|kind| kind.0 == "Equipment")
    })
}

/// `engine` once everything on the stack has resolved with every player passing and each question answered quickly.
/// Each target question of `seat` takes the target that leaves it best off among the likeliest few.
fn settled(engine: Engine, seat: PlayerId) -> Engine {
    settled_within(engine, seat, 2)
}

/// [`settled`] with `depth` more target questions tried rather than guessed.
fn settled_within(mut engine: Engine, seat: PlayerId, depth: u8) -> Engine {
    let mut search = Search::new(
        seat,
        Settings {
            fair: true,
            ..Settings::NORMAL.untimed()
        },
        7,
    );
    let turn = engine.state().turn().number();
    for _ in 0..SETTLE {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let state = engine.state();
        let open = matches!(decision.kind, DecisionKind::Priority(_)) && !engine.announcing();
        if open && (state.stack().is_empty() || state.turn().number() != turn) {
            break;
        }
        if depth > 0
            && decision.player == seat
            && let DecisionKind::ChooseTargets(options) = &decision.kind
            && options.min <= 1
        {
            let ranked = rank_targets(&Seen::new(state, seat), options);
            let tried = ranked
                .into_iter()
                .take(TRIED)
                .filter_map(|target| {
                    let mut copy = engine.clone();
                    let answer = target_answer(options, vec![target]);
                    apply_answer(&mut copy, &decision, answer).ok()?;
                    let then = settled_within(copy, seat, depth - 1);
                    Some((standing(&then, seat), then))
                })
                .max_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, then)) = tried {
                return then;
            }
        }
        let answer = search.quick(&engine, &decision);
        if apply_answer(&mut engine, &decision, answer).is_err() {
            let Some(least) = crate::brain::sim::minimal(&decision) else {
                break;
            };
            if apply_answer(&mut engine, &decision, least).is_err() {
                break;
            }
        }
    }
    engine
}

/// `engine` once `answer` is given and everything has settled; `None` when the answer is refused.
pub(super) fn after(engine: &Engine, decision: &Decision, answer: &Answer) -> Option<Engine> {
    let mut copy = engine.clone();
    apply_answer(&mut copy, decision, answer.clone()).ok()?;
    Some(settled(copy, decision.player))
}

/// Whether `seat`'s team has lost in `engine`.
fn lost(engine: &Engine, seat: PlayerId) -> bool {
    let state = engine.state();
    match state.result() {
        Some(GameResult::Winner(winner)) => !state.are_teammates(winner, seat),
        Some(GameResult::Team(team)) => state.team_of(seat) != team,
        Some(GameResult::Draw) => false,
        None => !state.is_alive(seat),
    }
}

/// Whether `seat`'s team has won in `engine`.
fn won(engine: &Engine, seat: PlayerId) -> bool {
    Seen::new(engine.state(), seat).over() == Some(true)
}

/// What stands on the table for `seat` in `engine`.
pub(super) fn standing(engine: &Engine, seat: PlayerId) -> f64 {
    evaluate_with(&Seen::new(engine.state(), seat), PLAIN)
}

/// Whether nothing a player would see differs between `idle` and `done` but the seat's own mana, taps and spent card.
fn same_table(idle: &Engine, done: &Engine, seat: PlayerId) -> bool {
    if !alike(idle, done, seat) {
        return false;
    }
    let (a, b) = (idle.state(), done.state());
    if a.effects().len() != b.effects().len()
        || a.rule_effects().len() != b.rule_effects().len()
        || a.delayed().len() != b.delayed().len()
        || a.extra_turns().len() != b.extra_turns().len()
        || a.combat() != b.combat()
        || a.rng_index() != b.rng_index()
    {
        return false;
    }
    for player in a.players() {
        let id = player.id();
        if a.zone(Zone::Library(id)) != b.zone(Zone::Library(id))
            || b.player(id).is_none_or(|now| now.mana() != player.mana())
        {
            return false;
        }
    }
    // Damage before blocks or the combat damage adds to it.
    let fighting = matches!(
        b.turn().step(),
        Step::DeclareAttackers | Step::DeclareBlockers | Step::CombatDamage
    );
    let hurt = |state: &GameState, id: ObjectId| {
        state
            .object(id)
            .and_then(|found| found.permanent().map(PermanentState::damage))
    };
    if fighting
        && a.zone(Zone::Battlefield)
            .iter()
            .any(|id| hurt(a, *id) != hurt(b, *id))
    {
        return false;
    }
    let (old, new) = (Seen::new(a, seat), Seen::new(b, seat));
    let kept: BTreeSet<ObjectId> = new.own_hand().iter().copied().collect();
    if new.own_hand().len() == old.own_hand().len()
        && !old.own_hand().iter().all(|id| kept.contains(id))
    {
        return false;
    }
    old.battlefield().iter().all(|id| {
        let (Some(was), Some(is)) = (old.body(*id), new.body(*id)) else {
            return false;
        };
        let tapped = if was.controller == seat {
            // The seat's own taps pay for the play; only an untap is something gained.
            was.tapped && !is.tapped
        } else {
            was.tapped != is.tapped
        };
        !tapped
            && was.chars == is.chars
            && was.cant_attack == is.cant_attack
            && was.cant_block == is.cant_block
    })
}

/// What a play that has been announced whole does with no reply: `now` holds it on the stack, `before` is the game it
/// was made in.
pub(super) fn outcome(
    before: &Engine,
    now: &Engine,
    seat: PlayerId,
    play: &PriorityAction,
    played: &str,
) -> Vec<(Slip, String)> {
    let mut slips = Vec::new();
    if now.state().stack().len() <= before.state().stack().len() {
        return slips;
    }
    let idle = if before.state().stack().is_empty() {
        before.clone()
    } else {
        let mut copy = before.clone();
        let Some(decision) = copy.decision().cloned() else {
            return slips;
        };
        if apply_answer(&mut copy, &decision, Answer::Priority(PriorityAction::Pass)).is_err() {
            return slips;
        }
        settled(copy, seat)
    };
    let done = settled(now.clone(), seat);
    let seen = Seen::new(before.state(), seat);
    let object = now
        .state()
        .stack()
        .last()
        .and_then(|id| now.state().object(*id));
    let aimed: Vec<Target> =
        object.map_or_default(|found| found.choices().targets.iter().flatten().copied().collect());
    let aims = names(
        now,
        aimed
            .iter()
            .filter_map(|target| target.object().map(|aim| aim.id)),
    );
    let note = |more: String| {
        format!(
            "{played} at [{aims}] in {:?}{more}",
            before.state().turn().step()
        )
    };
    if lost(&done, seat) && !lost(&idle, seat) {
        slips.push((Slip::Suicide, note(String::new())));
        return slips;
    }
    if lost(&idle, seat) || idle.result().is_some() || done.result().is_some() {
        return slips;
    }
    let spell = matches!(play, PriorityAction::CastSpell(_));
    let card = seen.card(played_object(play).unwrap_or(ObjectId(0)));
    let read = card.map_or_default(traits);
    if spell && read.counter {
        slips.extend(countered(
            before,
            &seen,
            &aimed,
            played,
            &note(String::new()),
        ));
    }
    if same_table(&idle, &done, seat) {
        slips.push((
            if spell {
                Slip::SpellForNothing
            } else {
                Slip::AbilityForNothing
            },
            note(String::new()),
        ));
        return slips;
    }
    if spell && read.removal && wasted_removal(before, &idle, &seen, &aimed) {
        slips.push((Slip::RemovalOfTheDying, note(String::new())));
    }
    let library = |engine: &Engine| engine.state().zone(Zone::Library(seat)).len();
    if library(&done) == 0 && library(&idle) > 0 {
        slips.push((Slip::EmptiesLibrary, note(String::new())));
    }
    let (had, has) = (standing(&idle, seat), standing(&done, seat));
    if has < had - 6.0 {
        let slip = if read.wipe {
            Slip::WipesItself
        } else {
            Slip::HurtsItself
        };
        slips.push((slip, note(format!(": {had:.0} to {has:.0}"))));
    }
    let (ours, theirs) = power_lost(&idle, &done, seat);
    if read.wipe && ours > theirs && has >= had - 6.0 {
        slips.push((
            Slip::WipesItself,
            note(format!(": {ours} power lost for {theirs}")),
        ));
    }
    if let Some(change) = hurts_a_mate(&idle, &done, &seen) {
        slips.push((Slip::HurtsTeammate, note(format!(": {change:.1}"))));
    }
    slips
}

/// What is wrong with the counterspell `played` at `aimed`: it answers its own side, or a spell that does no harm.
fn countered(
    before: &Engine,
    seen: &Seen<'_>,
    aimed: &[Target],
    played: &str,
    note: &str,
) -> Option<(Slip, String)> {
    let top = before.state().stack().last()?;
    let answers = |target: &Target| target.object().is_some_and(|aim| aim.id == *top);
    if !aimed.iter().any(answers) {
        return None;
    }
    if seen.controller(*top).is_some_and(|p| seen.is_teammate(p)) {
        return Some((Slip::CountersItself, note.to_owned()));
    }
    let harmless = seen.mana_value(*top) <= 2
        && threat::spell_threat(seen, *top) < 6.0
        && !aims_at_us(before, *top, seen.seat());
    let on = || format!("{played} on {}", name(before, *top));
    harmless.then(|| (Slip::CountersHarmless, on()))
}

/// The power on the table that the side of `seat` and all its opponents have in `idle` and no more in `done`.
fn power_lost(idle: &Engine, done: &Engine, seat: PlayerId) -> (i32, i32) {
    let power = |engine: &Engine, own: bool| -> i32 {
        let seen = Seen::new(engine.state(), seat);
        let bodies = seen.bodies();
        let side = bodies
            .iter()
            .filter(|body| body.is_creature() && seen.is_teammate(body.controller) == own);
        side.map(|body| body.power().max(0)).sum()
    };
    let lost = |own| power(idle, own) - power(done, own);
    (lost(true), lost(false))
}

/// Whether removal at `aimed` in `before` takes an opponent's creature that dies anyway: with the stack settled in
/// `idle`, or in a fight that costs the seat's side nothing.
fn wasted_removal(before: &Engine, idle: &Engine, seen: &Seen<'_>, aimed: &[Target]) -> bool {
    let fight = mtg_engine::forecast::pending_combat_forecast(before.state());
    let theirs = |id: ObjectId| {
        seen.controller(id)
            .is_some_and(|holder| !seen.is_teammate(holder))
    };
    aimed
        .iter()
        .filter_map(|target| target.object().map(|aim| aim.id))
        .any(|target| {
            let gone = idle
                .state()
                .object(target)
                .is_none_or(|found| found.zone() != Zone::Battlefield);
            let dies_in_fight = fight.as_ref().is_some_and(|fight| {
                fight.dying().any(|id| id == target) && fight.dying().all(theirs)
            });
            theirs(target)
                && seen.zone(target) == Some(Zone::Battlefield)
                && (gone || dies_in_fight)
        })
}

/// What a play that ends in `done` instead of `idle` costs a teammate of `seen`'s seat, when it costs the opponents
/// less.
fn hurts_a_mate(idle: &Engine, done: &Engine, seen: &Seen<'_>) -> Option<f64> {
    let worth = |engine: &Engine, player: PlayerId| {
        let read = Seen::new(engine.state(), seen.seat());
        player_standing(&read, player, &read.bodies())
    };
    let theirs: f64 = seen
        .opponents()
        .into_iter()
        .map(|player| worth(idle, player) - worth(done, player))
        .sum();
    seen.alive()
        .into_iter()
        .filter(|player| *player != seen.seat() && seen.is_teammate(*player))
        .map(|mate| worth(done, mate) - worth(idle, mate))
        .find(|change| *change < -2.0 && theirs < -change)
}

/// Whether the object `id` on the stack targets `seat`'s side.
fn aims_at_us(engine: &Engine, id: ObjectId, seat: PlayerId) -> bool {
    let seen = Seen::new(engine.state(), seat);
    engine.state().object(id).is_some_and(|object| {
        object
            .choices()
            .targets
            .iter()
            .flatten()
            .any(|target| match target {
                Target::Player(player) => seen.is_teammate(*player),
                Target::Object(aim) => seen.controller(aim.id).is_some_and(|p| seen.is_teammate(p)),
            })
    })
}

/// The slips an answer shows by itself.
pub(super) fn slips(engine: &Engine, decision: &Decision, answer: &Answer) -> Vec<(Slip, String)> {
    let seat = decision.player;
    let seen = Seen::new(engine.state(), seat);
    let mut slips = life_paid(engine, decision, answer);
    match (&decision.kind, answer) {
        (DecisionKind::Priority(options), Answer::Priority(PriorityAction::Pass)) => {
            slips.extend(passes(engine, decision, options));
        }
        (
            DecisionKind::Mulligan(options),
            Answer::Mulligan(mtg_engine::decision::MulliganChoice::Keep),
        ) => {
            let lands = options
                .hand
                .iter()
                .filter(|id| is_land(&seen, **id))
                .count();
            let kept = options.hand.len().saturating_sub(options.bottom_if_keep);
            if options.can_mulligan && kept >= 6 && (lands <= 1 || lands + 1 >= options.hand.len())
            {
                slips.push((
                    Slip::KeepsBadHand,
                    format!("{lands} lands of {}", options.hand.len()),
                ));
            }
        }
        (DecisionKind::DeclareAttackers(options), Answer::DeclareAttackers(attack)) => {
            slips.extend(attacks(engine, &seen, options, attack));
        }
        (DecisionKind::DeclareAttackers(options), Answer::DeclareExerting { attackers, .. }) => {
            slips.extend(attacks(engine, &seen, options, attackers));
        }
        (DecisionKind::DeclareBlockers(options), Answer::DeclareBlockers(blocks)) => {
            slips.extend(blocked(engine, &seen, options, blocks));
        }
        (DecisionKind::Discard(options), Answer::Discard(cards)) => {
            slips.extend(discards(engine, &seen, &options.hand, cards));
        }
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards))) => {
            let text = options.text.to_lowercase();
            let in_hand = options
                .from
                .iter()
                .all(|id| seen.zone(*id) == Some(Zone::Hand(seat)));
            if in_hand && text.contains("discard") {
                slips.extend(discards(engine, &seen, &options.from, cards));
            }
            if text.contains("sacrific") && options.total.is_none() {
                slips.extend(sacrifices(engine, decision, &options.from, cards));
            }
        }
        (DecisionKind::ChooseCosts(options), Answer::ChooseCosts(CostsChoice::Costs(costs)))
            if !costs.is_empty() =>
        {
            let without = Answer::ChooseCosts(CostsChoice::Costs(Vec::new()));
            if let (Some(with), Some(without)) = (
                after(engine, decision, answer),
                after(engine, decision, &without),
            ) && !without.announcing()
                && same_table(&without, &with, seat)
            {
                slips.push((Slip::CostForNothing, name(engine, options.source)));
            }
        }
        (DecisionKind::ChooseName(options), Answer::ChooseName(choice)) if choice.0.is_empty() => {
            slips.push((
                Slip::EmptyName,
                format!("{}: no name", name(engine, options.source)),
            ));
        }
        _ => {}
    }
    slips.extend(worse_choice(engine, decision, answer));
    slips
}

/// Life paid down to three or less by the answer itself.
fn life_paid(engine: &Engine, decision: &Decision, answer: &Answer) -> Vec<(Slip, String)> {
    let seat = decision.player;
    let pays = matches!(
        decision.kind,
        DecisionKind::PayMana(_)
            | DecisionKind::ChooseCosts(_)
            | DecisionKind::YesNo(_)
            | DecisionKind::ChooseNumber(_)
    );
    let life = Seen::new(engine.state(), seat).life(seat);
    if !pays || life > 12 {
        return Vec::new();
    }
    let mut copy = engine.clone();
    if apply_answer(&mut copy, decision, answer.clone()).is_err() {
        return Vec::new();
    }
    let left = Seen::new(copy.state(), seat).life(seat);
    if left < life && left <= 3 && !won(&copy, seat) {
        let source = engine.state().stack().last().copied();
        let what = source.map_or_default(|id| name(engine, id));
        return vec![(Slip::PaysLifeLow, format!("{what}: {life} to {left}"))];
    }
    Vec::new()
}

/// Whether `id` is a land as `seen` reads it.
pub(super) fn is_land(seen: &Seen<'_>, id: ObjectId) -> bool {
    seen.chars(id)
        .is_some_and(|chars| chars.types.contains(CardType::Land))
}

/// The slips of a pass.
fn passes(engine: &Engine, decision: &Decision, options: &PriorityOptions) -> Vec<(Slip, String)> {
    let mut slips = Vec::new();
    if engine.announcing() {
        return slips;
    }
    let seat = decision.player;
    let seen = Seen::new(engine.state(), seat);
    if let Some(top) = seen.stack().last() {
        let counter = options
            .castable
            .iter()
            .find(|id| seen.card(**id).is_some_and(|card| traits(card).counter));
        if let Some(counter) = counter
            && seen.controller(*top).is_some_and(|p| !seen.is_teammate(p))
            && after(engine, decision, &Answer::Priority(PriorityAction::Pass))
                .is_some_and(|then| lost(&then, seat))
        {
            let note = format!("{} under {}", name(engine, *counter), name(engine, *top));
            slips.push((Slip::LetsWinThrough, note));
        }
        return slips;
    }
    if !(seen.is_active(seat) && seen.turn().step() == Step::Main2) {
        return slips;
    }
    if !options.playable_lands.is_empty() {
        let note = names(engine, options.playable_lands.iter().copied());
        slips.push((Slip::LandNotPlayed, note));
    }
    let had = standing(engine, seat);
    let holds = !threat::fast_interaction(&seen, None).is_empty();
    let idle: Vec<ObjectId> = options
        .castable
        .iter()
        .copied()
        .filter(|id| {
            seen.card(*id).is_some_and(|card| {
                let read = traits(card);
                read.permanent && !read.fast && seen.mana_value(*id) >= 2
            })
        })
        // One that leaves the seat no better off is kept for a reason (a devourer without prey).
        .filter(|id| {
            !holds
                && after(
                    engine,
                    decision,
                    &Answer::Priority(PriorityAction::CastSpell(*id)),
                )
                .is_some_and(|then| !lost(&then, seat) && standing(&then, seat) > had + 0.5)
        })
        .collect();
    if !holds && !idle.is_empty() {
        slips.push((Slip::PermanentNotCast, names(engine, idle)));
    }
    if let Some(note) = win_held(engine, decision, options) {
        slips.push((Slip::HoldsWin, note));
    }
    slips
}

/// The play that would win at once, when the last opposing team is low.
fn win_held(engine: &Engine, decision: &Decision, options: &PriorityOptions) -> Option<String> {
    let seat = decision.player;
    let seen = Seen::new(engine.state(), seat);
    let teams: BTreeSet<u32> = seen
        .opponents()
        .into_iter()
        .map(|p| seen.team_of(p))
        .collect();
    let victim = seen.opponents().into_iter().min_by_key(|p| seen.life(*p))?;
    if teams.len() != 1 || seen.life(victim) > 10 {
        return None;
    }
    let plays = options
        .castable
        .iter()
        .map(|id| PriorityAction::CastSpell(*id))
        .chain(
            options
                .abilities
                .iter()
                .copied()
                .map(PriorityAction::Activate),
        );
    for play in plays.take(12) {
        let mut copy = engine.clone();
        if apply_answer(&mut copy, decision, Answer::Priority(play.clone())).is_err() {
            continue;
        }
        // Everything offered goes at the player: the target, the whole number.
        for _ in 0..12 {
            let Some(next) = copy.decision().cloned() else {
                break;
            };
            let aimed = match &next.kind {
                DecisionKind::ChooseTargets(aims) if next.player == seat => {
                    let at = Target::Player(victim);
                    if !aims.legal.contains(&at) || aims.min > 1 {
                        break;
                    }
                    Answer::ChooseTargets(TargetChoice::Targets(vec![at]))
                }
                DecisionKind::ChooseNumber(number)
                    if next.player == seat && number.max.is_some() =>
                {
                    Answer::ChooseNumber(NumberChoice::Number(number.max.unwrap_or(0)))
                }
                _ => break,
            };
            if apply_answer(&mut copy, &next, aimed).is_err() {
                break;
            }
        }
        if won(&settled(copy, seat), seat) {
            return played_object(&play).map(|id| name(engine, id));
        }
    }
    None
}

/// The slips of a declaration of attackers.
fn attacks(
    engine: &Engine,
    seen: &Seen<'_>,
    options: &AttackOptions,
    attack: &Attack,
) -> Vec<(Slip, String)> {
    let mut slips = Vec::new();
    let bodies = seen.bodies();
    let body = |id: ObjectId| bodies.iter().find(|body| body.id == id);
    let at = |player: PlayerId| -> Vec<ObjectId> {
        attack
            .iter()
            .filter(|(_, target)| matches!(target, AttackTarget::Player(p) if seen.same_team(*p, player)))
            .map(|(id, _)| *id)
            .collect()
    };
    let teams: BTreeSet<u32> = seen
        .opponents()
        .into_iter()
        .map(|p| seen.team_of(p))
        .collect();
    let kills = seen
        .opponents()
        .into_iter()
        .any(|player| sure_damage(seen, &bodies, &at(player), player) >= seen.life(player));
    let free = options
        .attackers
        .iter()
        .all(|option| option.tax.is_empty() && option.life.is_empty());
    for player in seen.opponents() {
        let able: Vec<ObjectId> = options
            .attackers
            .iter()
            .filter(|option| option.defenders.contains(&AttackTarget::Player(player)))
            .map(|option| option.object)
            .collect();
        if !kills && free && sure_damage(seen, &bodies, &able, player) >= seen.life(player) {
            let slip = if teams.len() == 1 {
                Slip::MissesWinningAttack
            } else {
                Slip::MissesKill
            };
            slips.push((
                slip,
                format!("life {} with {}", seen.life(player), names(engine, able)),
            ));
            break;
        }
    }
    if kills {
        return slips;
    }
    // Attackers that all die for nothing: as many blockers wait that eat one as there are attackers.
    for player in seen.opponents() {
        let sent = at(player);
        let walls: Vec<&Body> = bodies
            .iter()
            .filter(|b| b.is_creature() && !b.tapped && seen.same_team(b.controller, player))
            .collect();
        let doomed: Vec<ObjectId> = sent
            .iter()
            .copied()
            .filter(|id| !options.required.contains(id))
            .filter(|id| body(*id).is_some_and(|a| walls.iter().any(|b| eats(b, a))))
            .collect();
        let eaters = walls
            .iter()
            .filter(|b| sent.iter().filter_map(|id| body(*id)).any(|a| eats(b, a)))
            .count();
        if !doomed.is_empty() && doomed.len() == sent.len() && eaters >= sent.len() {
            slips.push((
                Slip::ChumpAttack,
                format!(
                    "{} into {}",
                    names(engine, doomed),
                    names(engine, walls.iter().map(|b| b.id))
                ),
            ));
        }
    }
    // A player without blockers, spared by a creature that could go without danger; a kill missed says it already.
    if attack.is_empty()
        && slips.is_empty()
        && free
        && let Some(player) = seen.opponents().into_iter().find(|player| {
            !bodies
                .iter()
                .any(|b| b.is_creature() && !b.tapped && seen.same_team(b.controller, *player))
        })
    {
        let able: Attack = options
            .attackers
            .iter()
            .filter(|option| option.defenders.contains(&AttackTarget::Player(player)))
            .filter(|option| body(option.object).is_some_and(|b| b.power() >= 2))
            .map(|option| (option.object, AttackTarget::Player(player)))
            .collect();
        let back = crate::brain::combat::crack_back(seen, &able);
        if !able.is_empty() && 2 * back < seen.life(seen.seat()) {
            slips.push((
                Slip::SparesOpenPlayer,
                names(engine, able.iter().map(|(id, _)| *id)),
            ));
        }
    }
    slips
}

/// The slips of a declaration of blockers.
fn blocked(
    engine: &Engine,
    seen: &Seen<'_>,
    options: &mtg_engine::decision::BlockOptions,
    blocks: &[(ObjectId, ObjectId)],
) -> Vec<(Slip, String)> {
    let seat = seen.seat();
    let forecast = |blocks: &[(ObjectId, ObjectId)]| {
        engine
            .preview_forecast(seat, &Answer::DeclareBlockers(blocks.to_vec()))
            .ok()
    };
    let life = |forecast: &mtg_engine::forecast::CombatForecast| {
        forecast
            .players
            .iter()
            .find(|p| p.player == seat)
            .map_or((seen.life(seat), false), |p| (p.life_after, p.lethal))
    };
    let mut slips = Vec::new();
    let Some(chosen) = forecast(blocks) else {
        return slips;
    };
    if life(&chosen).1 {
        let mut budget = 400;
        let other = greedy_blocks(engine, seat, options, &mut budget, true);
        if forecast(&other).is_some_and(|other| !life(&other).1) {
            slips.push((Slip::DiesUnblocked, format!("at {} life", seen.life(seat))));
        }
        return slips;
    }
    for (blocker, attacker) in blocks {
        if options.required.contains(blocker) {
            continue;
        }
        let dies = |id: ObjectId| chosen.dying().any(|dead| dead == id);
        if !dies(*blocker) || dies(*attacker) {
            continue;
        }
        let fewer: Vec<_> = blocks
            .iter()
            .copied()
            .filter(|(b, _)| b != blocker)
            .collect();
        let Some(without) = forecast(&fewer) else {
            continue;
        };
        let (left, lethal) = life(&without);
        let saved = life(&chosen).0 - left;
        // At half its life or more without the block, and saving less than a fifth of it, the block buys nothing.
        if lethal || 2 * left < seen.life(seat) || left < 10 || saved * 5 > seen.life(seat) {
            continue;
        }
        let note = format!(
            "{} under {} to save {saved} of {}",
            name(engine, *blocker),
            name(engine, *attacker),
            seen.life(seat)
        );
        if seen.is_commander(*blocker) {
            slips.push((Slip::CommanderChump, note));
        } else if seen
            .body(*blocker)
            .is_some_and(|b| creature_value(&b) >= 6.0)
        {
            slips.push((Slip::PointlessChump, note));
        }
    }
    slips
}

/// A card worth casting discarded with a spare land in hand, or a needed land with a card far out of reach.
fn discards(
    engine: &Engine,
    seen: &Seen<'_>,
    hand: &[ObjectId],
    cards: &[ObjectId],
) -> Vec<(Slip, String)> {
    let lands = seen
        .bodies()
        .iter()
        .filter(|body| body.controller == seen.seat() && body.is_land())
        .count();
    let kept: Vec<ObjectId> = hand
        .iter()
        .copied()
        .filter(|id| !cards.contains(id))
        .collect();
    let reach = u32::try_from(lands).unwrap_or(0) + 1;
    let spare = lands >= 7 && kept.iter().any(|id| is_land(seen, *id));
    let far = lands + hand.iter().filter(|id| is_land(seen, **id)).count() <= 3
        && kept
            .iter()
            .any(|id| !is_land(seen, *id) && seen.mana_value(*id) >= 6);
    cards
        .iter()
        .filter(|id| {
            if is_land(seen, **id) {
                far
            } else {
                spare && (2..=reach).contains(&seen.mana_value(**id))
            }
        })
        .map(|id| {
            let note = format!(
                "{} over {}, {lands} lands out",
                name(engine, *id),
                names(engine, kept.clone())
            );
            (Slip::DiscardsBetter, note)
        })
        .collect()
}

/// A permanent sacrificed that is worth far more than one kept.
fn sacrifices(
    engine: &Engine,
    decision: &Decision,
    from: &[ObjectId],
    cards: &[ObjectId],
) -> Vec<(Slip, String)> {
    let seen = &Seen::new(engine.state(), decision.player);
    let bodies = seen.bodies();
    let worth = |id: ObjectId| {
        bodies
            .iter()
            .find(|body| body.id == id && seen.is_teammate(body.controller))
            .map(|body| {
                let land = if body.is_land() { 3.0 } else { 0.0 };
                threat::object_threat(seen, body, &bodies) + land
            })
    };
    let least = from
        .iter()
        .filter(|id| !cards.contains(id))
        .filter_map(|id| worth(*id).map(|value| (value, *id)))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    let most = cards
        .iter()
        .filter_map(|id| worth(*id).map(|value| (value, *id)))
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match (least, most) {
        (Some((low, kept)), Some((high, gone))) if high > low + 3.0 => {
            // What scales with the sacrifice may be worth it: the other one must leave the seat better off.
            let swapped: Vec<ObjectId> = cards
                .iter()
                .map(|id| if *id == gone { kept } else { *id })
                .collect();
            let left = |cards: &[ObjectId]| {
                let answer = Answer::ChooseCards(CardsChoice(cards.to_vec()));
                after(engine, decision, &answer).map(|then| standing(&then, decision.player))
            };
            let (Some(is), Some(other)) = (left(cards), left(&swapped)) else {
                return Vec::new();
            };
            if other < is + 2.0 {
                return Vec::new();
            }
            let note = format!(
                "{} ({high:.0}) over {} ({low:.0})",
                name(engine, gone),
                name(engine, kept)
            );
            vec![(Slip::SacrificesBetter, note)]
        }
        _ => Vec::new(),
    }
}

/// A choice worth far less than another one offered, and a colour or creature type none of the seat's cards has.
fn worse_choice(engine: &Engine, decision: &Decision, answer: &Answer) -> Vec<(Slip, String)> {
    let seat = decision.player;
    let seen = Seen::new(engine.state(), seat);
    let (source, others): (ObjectId, Vec<Answer>) = match &decision.kind {
        DecisionKind::YesNo(options) if !options.only_no => (
            options.source,
            [true, false]
                .into_iter()
                .map(|yes| Answer::YesNo(YesNoChoice(yes)))
                .collect(),
        ),
        DecisionKind::ChooseMode(options) if options.min <= 1 && options.max == 1 => (
            options.source,
            options
                .modes
                .iter()
                .take(6)
                .map(|mode| Answer::ChooseMode(ModeChoice::Modes(vec![mode.index])))
                .collect(),
        ),
        DecisionKind::ChooseOption(options) => {
            if let Answer::ChooseOption(OptionChoice(at)) = answer
                && let Some(note) = foreign_option(&seen, &options.text, &options.options, *at)
            {
                let note = format!("{}: {note}", name(engine, options.source));
                return vec![(Slip::EmptyName, note)];
            }
            (
                options.source,
                (0..options.options.len().min(6))
                    .map(|at| Answer::ChooseOption(OptionChoice(at)))
                    .collect(),
            )
        }
        _ => return Vec::new(),
    };
    let Some(chosen) = after(engine, decision, answer) else {
        return Vec::new();
    };
    let held = standing(&chosen, seat);
    let best = others
        .into_iter()
        .filter(|other| other != answer)
        .filter_map(|other| {
            after(engine, decision, &other).map(|then| (standing(&then, seat), other))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0));
    match best {
        Some((worth, other)) if worth > held + 8.0 => {
            let note = format!(
                "{}: {answer:?} {held:.0}, {other:?} {worth:.0}",
                name(engine, source)
            );
            vec![(Slip::WorseChoice, note)]
        }
        _ => Vec::new(),
    }
}

/// Why option `at` fits none of the seat's cards while another fits several.
fn foreign_option(
    seen: &Seen<'_>,
    text: &str,
    options: &[ChoiceOption],
    at: usize,
) -> Option<String> {
    let cards: Vec<ObjectId> = seen
        .own_hand()
        .iter()
        .copied()
        .chain(
            seen.battlefield()
                .iter()
                .copied()
                .filter(|id| seen.controller(*id) == Some(seen.seat())),
        )
        .collect();
    let fits = |option: &ChoiceOption| match option {
        ChoiceOption::Label(kind) if text.contains("creature type") => cards
            .iter()
            .filter(|id| {
                seen.creature_types(**id)
                    .iter()
                    .any(|found| found.0 == *kind)
            })
            .count(),
        ChoiceOption::Color(color) => seen
            .battlefield()
            .iter()
            .chain(seen.own_hand())
            .filter(|id| {
                seen.chars(**id)
                    .is_some_and(|chars| chars.colors.contains(*color))
            })
            .count(),
        _ => 0,
    };
    let chosen = options.get(at)?;
    let best = options.iter().max_by_key(|option| fits(option))?;
    (fits(chosen) == 0 && fits(best) >= 2)
        .then(|| format!("{chosen:?}, {best:?} fits {}", fits(best)))
}

/// The player far behind an attack or a removal spell goes at while a stronger one could be hit as well.
pub(super) fn picks_on(engine: &Engine, decision: &Decision, answer: &Answer) -> Option<PlayerId> {
    let seen = Seen::new(engine.state(), decision.player);
    if seen.opponents().len() < 3 {
        return None;
    }
    let bodies = seen.bodies();
    let weak = |player: PlayerId| {
        let threats: Vec<f64> = seen
            .opponents()
            .into_iter()
            .map(|p| threat::player_threat(&seen, p, &bodies))
            .collect();
        let most = threats.iter().copied().fold(0.0, f64::max);
        threat::player_threat(&seen, player, &bodies) < 0.4 * most
    };
    match (&decision.kind, answer) {
        (DecisionKind::DeclareAttackers(_), Answer::DeclareAttackers(attack)) => {
            let AttackTarget::Player(player) = attack.first()?.1 else {
                return None;
            };
            let sent: Vec<ObjectId> = attack.iter().map(|(id, _)| *id).collect();
            let kills = sure_damage(&seen, &bodies, &sent, player) >= seen.life(player);
            // A stronger player whose creatures eat no attacker could take the attack instead.
            let open = seen.opponents().into_iter().any(|other| {
                other != player
                    && !weak(other)
                    && !bodies.iter().any(|b| {
                        b.controller == other
                            && b.is_creature()
                            && !b.tapped
                            && bodies.iter().any(|a| sent.contains(&a.id) && eats(b, a))
                    })
            });
            (weak(player) && !kills && open).then_some(player)
        }
        _ => None,
    }
}
