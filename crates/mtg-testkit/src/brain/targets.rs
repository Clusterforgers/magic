//! Target ranking: the likeliest targets of a spell or ability first, so a search tries them first and a quick answer
//! takes the first. Teammates count as the seat's own side.

use std::cell::OnceCell;

use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice, TargetOptions};
use mtg_engine::decision::Answer;
use mtg_engine::object::{GameObject, PermanentState};
use mtg_engine::zones::Zone;

use super::aim;
use super::combo;
use super::eval::{creature_value, permanent_value};
use super::knobs::{Rule, follows};
use super::seen::Seen;
use crate::bot::rmt1_within_total;

/// What each player still in the game is worth as an aim ([`super::threat::aim_worths`]), read once for all the targets
/// of one question about one table.
#[derive(Default)]
struct Aims(OnceCell<Vec<(PlayerId, f64)>>);

impl Aims {
    /// The players and their worth at the table of `seen`, the same at every call.
    fn at(&self, seen: &Seen<'_>) -> &[(PlayerId, f64)] {
        self.0.get_or_init(|| {
            let players = seen.alive();
            let worths = super::threat::aim_worths(seen, &players, &seen.bodies());
            players.into_iter().zip(worths).collect()
        })
    }
}

/// Whether an opponent holds `target`.
fn opposes(seen: &Seen<'_>, target: Target) -> bool {
    let holder = match target {
        Target::Player(player) => Some(player),
        Target::Object(object) => seen.controller(object.id),
    };
    holder.is_some_and(|holder| !seen.is_teammate(holder))
}

/// What `target` is worth to whoever holds it, as the seat reads it, and whether that is an opponent.
pub(super) fn worth(seen: &Seen<'_>, target: Target) -> (f64, bool) {
    worth_among(seen, &Aims::default(), target)
}

/// [`worth`] with the `aims` of the question.
fn worth_among(seen: &Seen<'_>, aims: &Aims, target: Target) -> (f64, bool) {
    match target {
        Target::Player(player) => {
            // A boss's side reads the spotlight; at a table of several opponents the threat counts, never low life alone;
            // in a duel the lower an opponent's life, the more a hit at them is worth.
            let worth = if super::spotlight::boss_seat(seen) {
                20.0 + super::spotlight::lean(seen, player)
            } else if archenemy(seen) {
                let aim = aims.at(seen).iter().find(|(p, _)| *p == player);
                aim.map_or(0.0, |(_, worth)| *worth)
            } else {
                30.0 - f64::from(seen.life(player)).min(30.0)
            };
            (worth, !seen.is_teammate(player))
        }
        Target::Object(object) => {
            let id = object.id;
            let Some(controller) = seen.controller(id) else {
                return (0.0, false);
            };
            let worth = match seen.zone(id) {
                Some(Zone::Battlefield) => seen.body(id).map_or(0.0, |body| {
                    let worth = if body.is_creature() {
                        creature_value(&body)
                    } else {
                        permanent_value(&body)
                    };
                    worth + combo_part(seen, id, controller)
                }),
                _ => 1.0 + f64::from(seen.mana_value(id)),
            };
            let worth = worth * super::spotlight::object_factor(seen, controller);
            let worth = worth * threat_factor(seen, aims, controller);
            (worth, !seen.is_teammate(controller))
        }
    }
}

/// What the combos that hang on the permanent `id` of `controller` add to its worth as a target.
fn combo_part(seen: &Seen<'_>, id: mtg_core::ids::ObjectId, controller: PlayerId) -> f64 {
    let card = seen.card(id).filter(|card| combo::piece(card).is_some());
    match card {
        Some(card) if combo::counts(seen, controller) => {
            combo::piece_worth(seen, card, controller, &seen.bodies())
        }
        _ => 0.0,
    }
}

/// Whether the seat aims by threat: several opponents and the archenemy knob on.
fn archenemy(seen: &Seen<'_>) -> bool {
    super::knobs::knobs().archenemy > 0.0 && super::threat::many_opponents(seen)
}

/// At a table of several opponents, what `controller`'s threat makes their permanents worth as targets: from 0.85 for
/// the least threatening opponent to 1.15 for the archenemy.
fn threat_factor(seen: &Seen<'_>, aims: &Aims, controller: PlayerId) -> f64 {
    if seen.is_teammate(controller) || super::spotlight::boss_seat(seen) || !archenemy(seen) {
        return 1.0;
    }
    let mut threats = aims.at(seen).to_vec();
    threats.retain(|(player, _)| !seen.is_teammate(*player));
    let most = threats.iter().map(|(_, t)| *t).fold(f64::MIN, f64::max);
    let least = threats.iter().map(|(_, t)| *t).fold(f64::MAX, f64::min);
    let own = threats
        .iter()
        .find(|(p, _)| *p == controller)
        .map_or(least, |(_, t)| *t);
    if most - least < 1e-9 {
        return 1.0;
    }
    0.85 + 0.3 * (own - least) / (most - least)
}

/// The targets `options` offers, likeliest first. What helps its target ([`aim`]) keeps to the seat's own side, the most
/// valuable first, and what harms it to the opponents'; with too few targets on the right side the least valuable of the
/// wrong one follow, and with none where none need be taken the ranking is empty. Where either side may be right: the
/// most valuable opposing permanent or spell, then the seat's own most valuable one, then the opponent most worth
/// hitting, and so on alternating, then the seat's side's players; removal and burn keep only opposing targets while
/// there are any.
pub fn rank_targets(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Target> {
    let pieces = combo::going::aimed(seen, options);
    if !pieces.is_empty() {
        return pieces;
    }
    let ranked = burnt(seen, options, sides_ranked(seen, options));
    let ranked = if combo::going::lets_go() {
        combo::going::let_go(seen, ranked)
    } else {
        ranked
    };
    let mut ranked = spotlit(seen, options, ranked);
    if let Some(target) = super::volley::aimed(seen, options) {
        ranked.retain(|other| *other != target);
        ranked.insert(0, target);
    }
    ranked
}

/// Whether `amount` damage takes the permanent `target` off the table; `false` for a player.
fn dies(seen: &Seen<'_>, target: Target, amount: u32) -> bool {
    let Some(body) = target.object().and_then(|object| seen.body(object.id)) else {
        return false;
    };
    let marked = seen
        .state()
        .object(body.id)
        .and_then(GameObject::permanent)
        .map_or(0, PermanentState::damage);
    let left = i64::from(body.toughness()) - i64::from(marked);
    let creature = body.is_creature();
    let walker = body.chars.types.contains(CardType::Planeswalker);
    (creature && !body.keys.indestructible && left <= i64::from(amount))
        || (walker && body.loyalty <= amount)
}

/// `ranked` with the opposing permanents a burn kills before the opposing players, and those it leaves alive behind them,
/// each group in its order; as it is for anything else than burn of a known amount.
fn burnt(seen: &Seen<'_>, options: &TargetOptions, mut ranked: Vec<Target>) -> Vec<Target> {
    if !follows(Rule::Burnt) || aim::of_options(seen, options).wants_own() == Some(true) {
        return ranked;
    }
    let Some((least, most)) = aim::burn(seen, options) else {
        return ranked;
    };
    ranked.sort_by_cached_key(|target| {
        if aim::own(seen, *target) {
            4
        } else if target.player().is_some() {
            2
        } else if dies(seen, *target, least) {
            0
        } else if dies(seen, *target, most) {
            1
        } else {
            3
        }
    });
    ranked
}

/// The targets of [`rank_targets`] by side and worth alone.
fn sides_ranked(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Target> {
    aim::of_options(seen, options).wants_own().map_or_else(
        || alternating(seen, options),
        |own| sided(seen, options, own),
    )
}

/// The targets on the right side, the seat's own when `own`, best first; the least valuable others after them only as
/// far as the least count needs them.
fn sided(seen: &Seen<'_>, options: &TargetOptions, own: bool) -> Vec<Target> {
    let mut right: Vec<(bool, f64, Target)> = Vec::new();
    let mut wrong: Vec<(f64, Target)> = Vec::new();
    let aims = Aims::default();
    for target in options.c10_dice_choosable() {
        let (worth, opposing) = worth_among(seen, &aims, *target);
        if opposing == own {
            wrong.push((worth, *target));
            continue;
        }
        let worth = match target {
            // The seat itself before its teammates.
            Target::Player(player) if own => f64::from(u8::from(*player == seen.seat())),
            // What the seat only borrows goes back with the gift.
            Target::Object(object) if own && borrowed(seen, object.id) => 0.3 * worth,
            _ => worth,
        };
        right.push((target.player().is_some(), worth, *target));
    }
    // A gift a player can take is for the player only when it is a player's: cards, life.
    let players_first = own && helps_players(seen, options);
    right.sort_by(|a, b| {
        let first = |player: bool| player != players_first;
        first(a.0).cmp(&first(b.0)).then(b.1.total_cmp(&a.1))
    });
    let mut ranked: Vec<Target> = right.into_iter().map(|(_, _, target)| target).collect();
    let least = options.min as usize;
    if ranked.len() < least {
        wrong.sort_by(|a, b| a.0.total_cmp(&b.0));
        ranked.extend(wrong.into_iter().map(|(_, target)| target));
    }
    ranked
}

/// Whether the seat's side controls `id` but an opponent owns it.
fn borrowed(seen: &Seen<'_>, id: mtg_core::ids::ObjectId) -> bool {
    seen.zone(id) == Some(Zone::Battlefield)
        && seen
            .state()
            .object(id)
            .is_some_and(|object| !seen.is_teammate(object.owner()))
}

/// The targets of both sides in turns, the opponents' first ([`rank_targets`]).
fn alternating(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Target> {
    let mut theirs: Vec<(f64, Target)> = Vec::new();
    let mut ours: Vec<(f64, Target)> = Vec::new();
    let mut their_players: Vec<(f64, Target)> = Vec::new();
    let mut our_players: Vec<(f64, Target)> = Vec::new();
    let aims = Aims::default();
    for target in options.c10_dice_choosable() {
        let (worth, opposing) = worth_among(seen, &aims, *target);
        let list = match (target.player().is_some(), opposing) {
            (false, true) => &mut theirs,
            (false, false) => &mut ours,
            (true, true) => &mut their_players,
            (true, false) => &mut our_players,
        };
        list.push((worth, *target));
    }
    for list in [&mut theirs, &mut ours, &mut their_players] {
        list.sort_by(|a, b| b.0.total_cmp(&a.0));
    }
    // The seat itself before its teammates.
    our_players.sort_by_key(|(_, target)| target.player() != Some(seen.seat()));
    let mut ranked = Vec::new();
    // A draw, a life gain or a look at the library goes to the seat's own side first.
    if helps_players(seen, options) {
        ranked.extend(our_players.drain(..).map(|(_, target)| target));
    }
    let longest = theirs.len().max(ours.len()).max(their_players.len());
    for at in 0..longest {
        for list in [&theirs, &ours, &their_players] {
            if let Some((_, target)) = list.get(at) {
                ranked.push(*target);
            }
        }
    }
    ranked.extend(our_players.into_iter().map(|(_, target)| target));
    // Removal and burn never aim at the seat's side while an opposing target is offered.
    let harmful = seen.card(options.source).is_some_and(|card| {
        let traits = super::threat::traits(card);
        traits.removal || traits.burn
    });
    if harmful && ranked.iter().any(|target| opposes(seen, *target)) {
        ranked.retain(|target| opposes(seen, *target));
    }
    ranked
}

/// `ranked` as a boss's side takes it: the heroes the spotlight spares are left out, and what is aimed at one hero goes
/// at that one.
fn spotlit(seen: &Seen<'_>, options: &TargetOptions, mut ranked: Vec<Target>) -> Vec<Target> {
    // A boss's side spares the heroes the spotlight spares while it has another opposing target.
    if super::spotlight::boss_seat(seen) {
        let fair = |target: &Target| {
            super::spotlight::holder(seen, *target)
                .is_none_or(|p| seen.is_teammate(p) || super::spotlight::may_aim(seen, p))
        };
        let spared = |target: &Target| !fair(target);
        if ranked.iter().any(spared)
            && ranked
                .iter()
                .any(|target| fair(target) && opposes(seen, *target))
        {
            ranked.retain(fair);
        }
    }
    // Binding: its targeted effects go at the hero the seat eyes, unless the engine finds a reason not to.
    if let Some(aim) = super::spotlight::target_aim(seen, options) {
        let aimed = |target: &Target| super::spotlight::holder(seen, *target) == Some(aim.hero);
        if ranked.iter().any(aimed) {
            ranked.retain(|target| {
                aimed(target)
                    || super::spotlight::holder(seen, *target).is_none_or(|p| seen.is_teammate(p))
            });
        }
    }
    ranked
}

/// Whether the spell or ability choosing `options` starts by giving its target player something: cards, life or a look
/// at the library (a loot, Jace's "target player draws"), not a mill or a discard.
fn helps_players(seen: &Seen<'_>, options: &TargetOptions) -> bool {
    use mtg_cards::effect::Effect;
    let state = seen.state();
    let Some(object) = state.object(options.source) else {
        return false;
    };
    let helps = |effects: &[Effect]| {
        matches!(
            effects.first(),
            Some(
                Effect::Draw { .. }
                    | Effect::GainLife { .. }
                    | Effect::Scry { .. }
                    | Effect::Surveil { .. }
            )
        )
    };
    if let Some(ability) = object.ability() {
        return helps(ability.rules().effects());
    }
    // A spell, still where it is cast from while it is announced, or a permanent whose ability is: every rule of its kind
    // that targets must help, since which one asks is not shown.
    let spell = seen.zone(options.source) != Some(Zone::Battlefield);
    let mut rules = object
        .card()
        .rules
        .iter()
        .filter(|rule| match rule.as_ref() {
            mtg_cards::ability::Ability::Spell { targets, .. } => spell && !targets.is_empty(),
            mtg_cards::ability::Ability::Activated { targets, .. }
            | mtg_cards::ability::Ability::Loyalty { targets, .. } => {
                !spell && !targets.is_empty() && !rule.is_mana_ability()
            }
            _ => false,
        })
        .peekable();
    rules.peek().is_some() && rules.all(|rule| helps(rule.effects()))
}

/// The answer naming `picked`, topped up to the least count from the legal targets and cut to the total the options
/// allow.
pub fn target_answer(options: &TargetOptions, mut picked: Vec<Target>) -> Answer {
    for target in options.c10_dice_choosable() {
        if picked.len() >= options.min as usize {
            break;
        }
        if !picked.contains(target) {
            picked.push(*target);
        }
    }
    picked.truncate(options.max.max(options.min) as usize);
    Answer::ChooseTargets(TargetChoice::Targets(rmt1_within_total(options, picked)))
}

/// `picked` with the first target alone of each player, for a specification that takes one for each of several players.
fn kept_apart(options: &TargetOptions, picked: Vec<Target>) -> Vec<Target> {
    let whose = |target: &Target| {
        let at = options.legal.iter().position(|legal| legal == target)?;
        options.apart.get(at).copied()
    };
    let mut taken = Vec::new();
    picked
        .into_iter()
        .filter(|target| {
            let Some(player) = whose(target) else {
                return true;
            };
            let first = !taken.contains(&player);
            taken.push(player);
            first
        })
        .collect()
}

/// The most targets a set of the likeliest few is made of.
const FEW: usize = 3;

/// The answers worth trying for `options`, the likeliest first: sets of targets where several may be chosen, at most
/// `most` single ones otherwise.
pub fn likely(seen: &Seen<'_>, options: &TargetOptions, most: usize) -> Vec<Answer> {
    let sets = if follows(Rule::Sets) {
        target_sets(seen, options)
    } else {
        Vec::new()
    };
    if !sets.is_empty() {
        return sets;
    }
    let ranked = rank_targets(seen, options).into_iter();
    ranked
        .take(most)
        .map(|target| target_answer(options, vec![target]))
        .collect()
}

/// The sets of targets worth trying when more than one may be chosen: every one on the right side, or where either may
/// be right the likeliest few alone, every one of the seat's side, every opposing one, and none where none is needed.
/// Targets that share an amount come with their shares ([`super::questions::shared`]). Empty for a specification of one
/// target or one whose targets share a trait.
pub fn target_sets(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Answer> {
    if options.max > 1
        && options.divide.is_none()
        && let Some(pieces) = combo::going::aimed_together(seen, options)
    {
        return vec![target_answer(options, pieces)];
    }
    if options.max > 1 && options.divide.is_none() && combo::going::lets_go() {
        let others = rank_targets(seen, options).into_iter();
        let least = others.take(options.min as usize).collect();
        return vec![target_answer(options, least)];
    }
    let shared = super::questions::shared(seen, options);
    if !shared.is_empty() {
        return shared;
    }
    let plain = options.max > 1
        && options.together.is_none()
        && options.divide.is_none()
        && (follows(Rule::EachPlayer) || (options.apart.is_empty() && options.total.is_none()));
    if !follows(Rule::Sides) || !plain {
        return Vec::new();
    }
    let ranked = rank_targets(seen, options);
    let all = |own: Option<bool>| {
        let side = |target: &Target| own.is_none_or(|own| aim::own(seen, *target) == own);
        let picked = kept_apart(options, ranked.iter().copied().filter(side).collect());
        (picked.len() >= options.min as usize).then(|| target_answer(options, picked))
    };
    let likeliest = |count: usize| {
        let picked = ranked.iter().copied().take(count.max(options.min as usize));
        target_answer(options, picked.collect())
    };
    // The ranking holds the wrong side only as far as the least count needs it. Each target may cost mana or take its
    // share of the damage: a few are tried beside them all.
    if aim::of_options(seen, options).wants_own().is_some() {
        let few = if follows(Rule::Fewer) { FEW } else { 0 };
        let few = (1..ranked.len().min(few + 1)).map(likeliest);
        return all(None).into_iter().chain(few).collect();
    }
    let first = likeliest(1);
    let none = (options.min == 0).then(|| target_answer(options, Vec::new()));
    std::iter::once(first)
        .chain(
            [all(Some(true)), all(Some(false)), none]
                .into_iter()
                .flatten(),
        )
        .collect()
}
