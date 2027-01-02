//! The seat's answers to every question besides priority and combat: mulligans by land count, the least useful cards
//! bottomed or discarded, scry by what the seat needs, and the other choices searched among a few candidates.

use mtg_cards::effect::Effect;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_engine::choose::{
    CardsChoice, CardsOptions, ChoiceOption, CostsChoice, CostsOptions, DivideChoice, ModeChoice,
    ModeOptions, NumberChoice, NumberOptions, OptionChoice, ScryChoice, ScryOptions, YesNoChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, MulliganOptions, PayChoice};
use mtg_engine::object::GameObject;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::aim;
use super::eval::permanent_value;
use super::knobs::{Rule, follows};
use super::needs::{self, Goes, Needs, is_land};
use super::openings;
use super::questions;
use super::rules;
use super::seen::{Body, Seen};
use super::sim::{Horizon, Search};
use super::truce;
use crate::bot::RandomBot;
use crate::loop_answer::piled_on_top;

/// Whether `effect` chooses some cards and does something with the rest.
fn splits(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::Choose {
            rest_as: Some(_),
            ..
        } | Effect::ChooseWithin {
            rest_as: Some(_),
            ..
        }
    )
}

/// The lands the seat controls.
fn lands_out(seen: &Seen<'_>) -> usize {
    seen.battlefield()
        .iter()
        .filter(|id| seen.controller(**id) == Some(seen.seat()) && is_land(seen, **id))
        .count()
}

/// The most new hands a seat takes, however many are free: a deck without lands would look for a better one for ever.
const MOST_NEW_HANDS: u32 = 4;

/// Whether to keep the opening hand, by a small opening book: three to five lands in seven cards, two only with a
/// spell of mana value two or less to cast early (fewer cards ask for fewer lands); always when no mulligan
/// is offered, after two mulligans unless it has at most one land, or lands alone, with six cards left, and after
/// [`MOST_NEW_HANDS`].
pub fn keep(seen: &Seen<'_>, options: &MulliganOptions) -> bool {
    if !options.can_mulligan || options.mulligans_taken >= MOST_NEW_HANDS {
        return true;
    }
    let lands = options.hand.iter().filter(|id| is_land(seen, **id)).count();
    let kept = options.hand.len().saturating_sub(options.bottom_if_keep);
    if options.mulligans_taken >= 2 {
        let few = usize::from(follows(Rule::OneLand));
        let hopeless = lands <= few || lands == options.hand.len();
        return !(follows(Rule::BadHand) && hopeless && kept > 5);
    }
    if kept >= 7 {
        let early = options
            .hand
            .iter()
            .any(|id| !is_land(seen, *id) && seen.mana_value(*id) <= 2);
        return (3..=5).contains(&lands) || (lands == 2 && early);
    }
    let (least, most) = (2.min(kept), kept.saturating_sub(2).max(2));
    (least..=most).contains(&lands)
}

/// How useful a card of the seat's hand is: a land while the seat wants lands, a spell it can cast soon, then the
/// rest by how far out of reach they are.
fn usefulness(seen: &Seen<'_>, id: ObjectId, lands: usize) -> f64 {
    if is_land(seen, id) {
        return if count(lands) < super::knobs::knobs().lands_wanted {
            8.0 - 0.5 * count(lands)
        } else {
            0.5
        };
    }
    let cost = count(seen.mana_value(id) as usize);
    let reach = count(lands + 1);
    if cost <= reach {
        5.0 + 0.5 * cost
    } else {
        5.0 - (cost - reach)
    }
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// The `n` least useful cards of `hand`: lands go once the lands in hand and in play are enough, else the spells
/// furthest out of reach. Each card taken changes what the rest are worth.
pub fn least_useful(seen: &Seen<'_>, hand: &[ObjectId], n: usize) -> Vec<ObjectId> {
    if follows(Rule::Shown) {
        return needs::least(seen, hand, n);
    }
    let mut kept: Vec<ObjectId> = hand.to_vec();
    let mut out = Vec::new();
    for _ in 0..n.min(hand.len()) {
        let lands = lands_out(seen) + kept.iter().filter(|id| is_land(seen, **id)).count();
        let Some((at, _)) = kept
            .iter()
            .enumerate()
            .map(|(at, id)| {
                // A land counts itself among the lands it would be one of.
                let without = if is_land(seen, *id) {
                    lands.saturating_sub(1)
                } else {
                    lands
                };
                (at, usefulness(seen, *id, without.min(lands_out(seen) + 3)))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
        else {
            break;
        };
        out.push(kept.remove(at));
    }
    out
}

/// Scry: lands stay on top while the seat wants lands, spells while it can cast them soon; the rest go to the bottom.
pub fn scry(seen: &Seen<'_>, options: &ScryOptions) -> ScryChoice {
    if follows(Rule::Shown) {
        let needs = Needs::of(seen);
        let (top, bottom) = options.cards.iter().partition(|id| needs.wants(seen, **id));
        return ScryChoice { top, bottom };
    }
    let lands = lands_out(seen)
        + seen
            .own_hand()
            .iter()
            .filter(|id| is_land(seen, **id))
            .count();
    let (top, bottom) = options
        .cards
        .iter()
        .partition(|id| usefulness(seen, **id, lands) >= 4.0);
    ScryChoice { top, bottom }
}

/// The most cards whose every split into two piles is looked at.
const SPLIT: usize = 10;

/// One of two piles as even as they get, when the seat separates cards of another player's library into the pile that
/// is kept and the rest. `None` for any other question.
fn split_evenly(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let cards = &options.from;
    let theirs = |id: &ObjectId| matches!(seen.zone(*id), Some(Zone::Library(owner)) if !seen.is_teammate(owner));
    if !follows(Rule::Piles)
        || options.min > 0
        || !(2..=SPLIT).contains(&cards.len())
        || (options.max as usize) < cards.len()
        || !cards.iter().all(theirs)
        || !seen.card(options.source).is_some_and(|card| {
            card.rules
                .iter()
                .any(|rule| rules::any(rule.effects(), &splits))
        })
    {
        return None;
    }
    let worth = |id: &ObjectId| {
        2 + if is_land(seen, *id) {
            0
        } else {
            seen.mana_value(*id).min(7)
        }
    };
    let all: u32 = cards.iter().map(worth).sum();
    let pile = |set: usize| {
        let taken = move |(at, _): &(usize, &ObjectId)| set & (1 << at) != 0;
        cards.iter().enumerate().filter(taken).map(|(_, id)| *id)
    };
    let even = |set: &usize| (2 * pile(*set).map(|id| worth(&id)).sum::<u32>()).abs_diff(all);
    let best = (0..1_usize << cards.len()).min_by_key(even)?;
    Some(pile(best).collect())
}

/// The cards taken from the seat's own library, by what it needs: into the graveyard those it would rather not draw,
/// else those worth most where they go, each judged with the ones before it taken. `None` when the cards lie elsewhere
/// or go nowhere the seat can judge.
fn from_library(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let library = Some(Zone::Library(seen.seat()));
    if !follows(Rule::Shown)
        || options.from.is_empty()
        || options.can_cancel
        || !options.from.iter().all(|id| seen.zone(*id) == library)
    {
        return None;
    }
    let mut needs = Needs::of(seen);
    let (least, most) = (options.min as usize, options.max as usize);
    if options.text.contains("into your graveyard") {
        let mut order = options.from.clone();
        order.sort_by_key(|id| needs.wants(seen, *id));
        let unwanted = order.iter().filter(|id| !needs.wants(seen, **id)).count();
        order.truncate(unwanted.clamp(least, most.max(least)));
        return Some(order);
    }
    let goes = needs::goes(seen, options.source);
    if goes == Goes::Elsewhere {
        return None;
    }
    let mut left = options.from.clone();
    let mut taken = Vec::new();
    while taken.len() < most.max(least) {
        let worth = |id: ObjectId| match goes {
            Goes::Hand => needs.worth(seen, id),
            _ => needs.land_or_cost(seen, id),
        };
        let best = left
            .iter()
            .copied()
            .enumerate()
            .max_by(|a, b| worth(a.1).total_cmp(&worth(b.1)).then(b.0.cmp(&a.0)));
        let Some((at, id)) = best else { break };
        left.remove(at);
        needs.take(seen, id, goes == Goes::Hand);
        taken.push(id);
    }
    Some(taken)
}

/// Counters that do their permanent harm.
fn harmful(kind: &CounterKind) -> bool {
    match kind {
        CounterKind::MinusOneMinusOne => true,
        CounterKind::Other(name) => matches!(name.as_str(), "stun" | "doom" | "bounty" | "rust"),
        _ => false,
    }
}

/// The permanents to proliferate: the seat's side's with a counter that does no harm, the opponents' with only harmful
/// ones. `None` for any other question.
fn proliferated(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    if !follows(Rule::Sides) || !options.text.contains("proliferate") {
        return None;
    }
    let helped = |id: &ObjectId| {
        let own = seen.controller(*id).is_some_and(|p| seen.is_teammate(p));
        let object = seen.state().object(*id);
        object
            .and_then(GameObject::permanent)
            .is_some_and(|permanent| {
                let mut kinds = permanent.counters().map(|(kind, _)| harmful(kind));
                if own {
                    kinds.any(|harm| !harm)
                } else {
                    kinds.all(|harm| harm)
                }
            })
    };
    let picked: Vec<ObjectId> = options.from.iter().copied().filter(helped).collect();
    (picked.len() >= options.min as usize && picked.len() <= options.max as usize).then_some(picked)
}

/// Whether the cards of `options` are asked for to cast them now without their cost.
fn cast_free(options: &CardsOptions) -> bool {
    follows(Rule::Singles) && options.text.contains(" to cast without paying")
}

/// The offered cards by what they cost, the dearest first and no name twice.
fn dearest(seen: &Seen<'_>, options: &CardsOptions) -> Vec<ObjectId> {
    let mut order = options.from.clone();
    order.sort_by_key(|id| std::cmp::Reverse(seen.mana_value(*id)));
    let mut names: Vec<&str> = Vec::new();
    order.retain(|id| {
        let name = seen.card(*id).map_or("", |card| card.name.as_str());
        let new = name.is_empty() || !names.contains(&name);
        names.push(name);
        new
    });
    order
}

/// The most cards tried one at a time.
const SINGLES: usize = 8;

/// The offered cards one at a time, and none when `options` allows it.
fn singles(seen: &Seen<'_>, options: &CardsOptions) -> Vec<Answer> {
    let one = |id: ObjectId| Answer::ChooseCards(CardsChoice(vec![id]));
    let none = (options.min == 0).then(|| Answer::ChooseCards(CardsChoice(Vec::new())));
    dearest(seen, options)
        .into_iter()
        .take(SINGLES)
        .map(one)
        .chain(none)
        .collect()
}

/// The total power a question for creatures to tap asks for ("with total power 3 or more").
pub fn crew_asked(options: &CardsOptions) -> Option<i32> {
    let (_, rest) = options.text.split_once("with total power ")?;
    let (number, _) = rest.split_once(" or more")?;
    number.parse().ok()
}

/// The creatures that are enough together for the power `options` asks for: those that cannot attack this turn first,
/// then the least valuable, none that the others make needless.
fn least_crew(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let asked = crew_asked(options)?;
    let mut able: Vec<Body> = options
        .from
        .iter()
        .filter_map(|id| seen.body(*id))
        .collect();
    let field = seen.bodies();
    able.sort_by_cached_key(|body| {
        let idle = body.cant_attack || mtg_engine::keywords::summoning_sick(seen.state(), body.id);
        let worth = permanent_value(body) + super::threat::engine_value(seen, body, &field);
        (!idle, ordered(worth), body.id)
    });
    let power = |crew: &[Body]| -> i32 { crew.iter().map(|body| body.power().max(0)).sum() };
    let mut crew: Vec<Body> = Vec::new();
    for body in able {
        if power(&crew) < asked {
            crew.push(body);
        }
    }
    if power(&crew) < asked {
        return None;
    }
    // The dearest goes first when the rest are enough without it.
    for at in (0..crew.len()).rev() {
        let mut without = crew.clone();
        without.remove(at);
        if power(&without) >= asked {
            crew = without;
        }
    }
    Some(crew.into_iter().map(|body| body.id).collect())
}

/// The cards of the seat's own hand it gives gladly: the dearest onto the battlefield, and up to a number the spares
/// where each brings another card.
fn from_hand(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    let hand = seen.own_hand();
    let own = !options.from.is_empty() && options.from.iter().all(|id| hand.contains(id));
    if own && follows(Rule::PutBack) && needs::put_back(seen, options.source) {
        let few = options.min as usize;
        return Some(Needs::of(seen).later(seen, &options.from, few));
    }
    if !follows(Rule::Rummage) || !own {
        return None;
    }
    let most = options.max as usize;
    let chosen = options.text.starts_with("Choose");
    if chosen && needs::goes(seen, options.source) == Goes::Battlefield {
        let mut dear = options.from.clone();
        dear.sort_by_key(|id| std::cmp::Reverse(seen.mana_value(*id)));
        dear.truncate(most);
        return Some(dear);
    }
    if options.max == options.min || !needs::redraws(seen, options.source) {
        return None;
    }
    let spares = Needs::of(seen).spares(seen, &options.from);
    let few = options.min as usize;
    (spares.len() >= few).then(|| spares.into_iter().take(most).collect())
}

/// The share of its worth a creature that dies in the combat under way still has.
const DOOMED: f64 = 0.05;

/// Cards chosen from `options` without a search: the seat's own permanents least valuable first (a sacrifice), its
/// hand least useful first (a discard), anything else most valuable first; as many as the least count asks, or as
/// many as allowed when they are not the seat's own.
pub fn pick_cards(seen: &Seen<'_>, options: &CardsOptions) -> Vec<ObjectId> {
    let known = super::combo::going::taken(seen, options)
        .or_else(|| questions::untapped(seen, options))
        .or_else(|| questions::gained(seen, options))
        .or_else(|| split_evenly(seen, options))
        .or_else(|| from_library(seen, options))
        .or_else(|| proliferated(seen, options));
    if let Some(picked) = known {
        return picked;
    }
    if cast_free(options) {
        return dearest(seen, options)
            .into_iter()
            .take(options.max as usize)
            .collect();
    }
    if follows(Rule::Crew)
        && let Some(crew) = least_crew(seen, options)
    {
        return crew;
    }
    if let Some(given) = from_hand(seen, options) {
        return given;
    }
    let bodies = seen.bodies();
    let returned = follows(Rule::Returns) && needs::goes(seen, options.source) == Goes::Hand;
    let sources = bodies
        .iter()
        .filter(|body| body.controller == seen.seat() && (body.is_land() || body.makes_mana))
        .count();
    let doomed = if follows(Rule::Doomed) {
        let fight = mtg_engine::forecast::pending_combat_forecast(seen.state());
        fight.map_or_default(|fight| fight.dying().collect())
    } else {
        Vec::new()
    };
    let held = |body: &Body| {
        if !follows(Rule::LeastLoss) {
            return permanent_value(body);
        }
        let mana = if !body.is_land() && !body.makes_mana {
            0.0
        } else if sources <= 6 {
            3.0
        } else {
            0.6
        };
        // A land returned to hand is played again: the tapped one has given its mana, the asking one just came.
        let fresh = if returned && body.id == options.source {
            6.0
        } else if follows(Rule::Returns) && body.is_land() && !body.tapped {
            0.5
        } else {
            0.0
        };
        let worth =
            fresh + permanent_value(body) + super::threat::engine_value(seen, body, &bodies) + mana;
        if doomed.contains(&body.id) {
            DOOMED * worth
        } else {
            worth
        }
    };
    let own = |id: ObjectId| match seen.zone(id) {
        Some(Zone::Battlefield) => seen.controller(id).is_some_and(|p| seen.is_teammate(p)),
        Some(Zone::Hand(owner)) => owner == seen.seat(),
        _ => false,
    };
    let needs = Needs::of(seen);
    let mut scored: Vec<(f64, ObjectId)> = options
        .from
        .iter()
        .map(|id| {
            let worth = match seen.zone(*id) {
                Some(Zone::Battlefield) => seen.body(*id).map_or(0.0, |body| held(&body)),
                Some(Zone::Hand(_)) if follows(Rule::Shown) => needs.worth(seen, *id),
                Some(Zone::Hand(_)) => usefulness(seen, *id, lands_out(seen)),
                _ => 1.0 + count(seen.mana_value(*id) as usize),
            };
            (if own(*id) { worth } else { -worth }, *id)
        })
        .collect();
    scored.sort_by(|a, b| a.0.total_cmp(&b.0));
    let taking_own = scored.first().is_some_and(|(_, id)| own(*id));
    let wanted = if taking_own || options.max == 0 {
        options.min
    } else {
        options.max
    } as usize;
    // A cost that takes any number of creatures for their power (crew) is asked only because together they are enough.
    let wanted = if options.can_cancel && options.max > options.min {
        options.from.len()
    } else {
        wanted
    };
    scored.into_iter().take(wanted).map(|(_, id)| id).collect()
}

/// The life at which a seat stops paying life unasked, and the most it has when a payment is looked at.
const LAST_LIFE: i32 = 3;
const NEARLY_DEAD: i32 = 10;

/// Whether a yes to `decision` costs life the seat cannot spare and a no would keep. A search weighs its own question; the ones after it
/// are answered here, so a yes to each of them would make every answer to the first look equally deadly.
fn pays_the_last_life(engine: &Engine, decision: &Decision) -> bool {
    let seat = decision.player;
    let life = Seen::new(engine.state(), seat).life(seat);
    if life > NEARLY_DEAD {
        return false;
    }
    let left_after = |yes| {
        let mut answered = engine.clone();
        crate::bot::apply_answer(&mut answered, decision, Answer::YesNo(YesNoChoice(yes))).ok()?;
        Some(Seen::new(answered.state(), seat).life(seat))
    };
    left_after(true).is_some_and(|left| {
        left < life && left <= LAST_LIFE && left_after(false).is_some_and(|kept| left < kept)
    })
}

/// The seat's answer to `decision` without a search: the heuristics above where they apply, an automatic payment,
/// yes to a "you may" that does not cost the last life, and otherwise the question alone decides ([`RandomBot::choose`]).
pub fn quick_choice(engine: &Engine, decision: &Decision, random: &mut RandomBot) -> Answer {
    let seen = Seen::new(engine.state(), decision.player);
    if let Some(aim::Narrowed::Answer(answer)) = aim::placed(engine, decision) {
        return answer;
    }
    match &decision.kind {
        DecisionKind::Mulligan(options) => Answer::Mulligan(if keep(&seen, options) {
            mtg_engine::decision::MulliganChoice::Keep
        } else {
            mtg_engine::decision::MulliganChoice::Mulligan
        }),
        DecisionKind::BottomCards(options) => {
            Answer::BottomCards(least_useful(&seen, &options.hand, options.count))
        }
        DecisionKind::Discard(options) => {
            Answer::Discard(least_useful(&seen, &options.hand, options.count))
        }
        DecisionKind::Scry(options) => Answer::Scry(scry(&seen, options)),
        DecisionKind::ChooseCards(options)
            if !options.one_per_name && options.groups.is_empty() && options.kinds.is_empty() =>
        {
            // From a single graveyard: the cards of the owner of the card it would take first.
            let narrowed;
            let options = if crate::bot::r112_one_graveyard(options) {
                let first = pick_cards(&seen, options).first().copied();
                narrowed = crate::bot::r112_one_owner(options, engine.state(), first);
                &narrowed
            } else {
                options
            };
            Answer::ChooseCards(CardsChoice(
                options.within_total(pick_cards(&seen, options)),
            ))
        }
        DecisionKind::YesNo(options) => Answer::YesNo(YesNoChoice(
            !(options.only_no
                || (follows(Rule::Enough) && options.text.starts_with("Repeat this process"))
                || pays_the_last_life(engine, decision)),
        )),
        DecisionKind::PayMana(options) if options.auto_available => {
            Answer::PayMana(PayChoice::Auto)
        }
        // Only a mana ability that does more than add mana (Vexing Puzzlebox) pays the rest: it is activated first.
        DecisionKind::PayMana(options) if !options.announced.is_empty() => {
            Answer::PayMana(PayChoice::Activate(options.announced[0]))
        }
        DecisionKind::ChooseName(options) if follows(Rule::Naming) => Answer::ChooseName(
            mtg_engine::choose::NameChoice(super::naming::card_name(&seen, options)),
        ),
        DecisionKind::ChooseOption(options) => super::naming::kinds(&seen, options)
            .first()
            .copied()
            .or_else(|| super::naming::own_type(&seen, options))
            .or_else(|| tap_or_untap(&seen, &options.options))
            .or_else(|| super::naming::own_color(&seen, options))
            .or_else(|| threatening_color(&seen, &options.options))
            .map_or_else(
                || random.choose_in(decision, engine.state()),
                |at| Answer::ChooseOption(OptionChoice(at)),
            ),
        // High results are taken as better: low dice are rerolled, and an opponent's best roll is the one ignored.
        DecisionKind::R706ChooseDice(options) => Answer::R706ChooseDice(
            options.favoured(seen.is_teammate(options.roller) || options.roller == decision.player),
        ),
        DecisionKind::R509BlockPiles(options) => Answer::R509BlockPiles(safe_piles(&seen, options)),
        DecisionKind::DivideAmount(options) if options.aimed.is_some() || follows(Rule::Shares) => {
            Answer::DivideAmount(DivideChoice::Division(questions::divided(&seen, options)))
        }
        DecisionKind::ChooseCosts(options) if follows(Rule::Looks) => {
            questions::dearest_cost(options)
        }
        DecisionKind::ChooseNumber(NumberOptions {
            cost: Some(_),
            max: Some(most),
            except,
            ..
        }) if follows(Rule::Looks) && !except.contains(most) => {
            Answer::ChooseNumber(NumberChoice::Number(*most))
        }
        DecisionKind::ChooseMode(options)
            if follows(Rule::Priced) && !options.cheapest.is_empty() && options.min <= 1 =>
        {
            let fit = questions::fitting(&seen, options);
            let mut cheap = options.cheapest.iter();
            let mode = cheap.find(|mode| fit.contains(mode));
            let mode = *mode.unwrap_or(&options.cheapest[0]);
            Answer::ChooseMode(ModeChoice::Modes(vec![mode]))
        }
        DecisionKind::ChooseMode(options)
            if follows(Rule::Looks) && options.cheapest.is_empty() && !options.repeat =>
        {
            random.choose_in(&fitting_modes(&seen, options), engine.state())
        }
        DecisionKind::OrderCards(options) if follows(Rule::Orders) => {
            questions::ordered(&seen, options)
        }
        _ => random.choose_in(decision, engine.state()),
    }
}

/// The question for modes with only those that fit the seat ([`questions::fitting`]).
fn fitting_modes(seen: &Seen<'_>, options: &ModeOptions) -> Decision {
    let fit = questions::fitting(seen, options);
    let mut fitting = options.clone();
    fitting.modes.retain(|mode| fit.contains(&mode.index));
    let fits = u32::try_from(fit.len()).unwrap_or(u32::MAX);
    fitting.max = if fitting.none_or_most && fits < fitting.max {
        0
    } else {
        fitting.max.min(fits)
    };
    Decision {
        player: seen.seat(),
        kind: DecisionKind::ChooseMode(fitting),
    }
}

/// Whether the permanent the ability resolving now targets is tapped or untapped, when that is the question: an
/// opponent's is tapped, the seat's own untapped.
fn tap_or_untap(seen: &Seen<'_>, options: &[ChoiceOption]) -> Option<usize> {
    if !follows(Rule::Sides) || options.len() != 2 {
        return None;
    }
    let at = |word: &str| {
        options
            .iter()
            .position(|option| matches!(option, ChoiceOption::Label(label) if label == word))
    };
    let (tap, untap) = (at("Tap")?, at("Untap")?);
    let asking = seen.state().object(*seen.stack().last()?)?;
    let target = asking.choices().targets.first()?.first()?.object()?.id;
    let own = seen.controller(target).is_some_and(|p| seen.is_teammate(p));
    Some(if own { untap } else { tap })
}

/// Piles of the creatures that survive blocking any of the attackers (toughness above each attacker's power), spread
/// over the piles: a block at random is worth making only with a creature that does not die to it.
fn safe_piles(
    seen: &Seen<'_>,
    options: &mtg_engine::r509_piles::R509PilesOptions,
) -> Vec<Vec<mtg_core::ids::ObjectId>> {
    let strongest = options
        .attackers
        .iter()
        .filter_map(|id| seen.chars(*id))
        .map(|chars| chars.power.unwrap_or(0))
        .max()
        .unwrap_or(0);
    let safe: Vec<mtg_core::ids::ObjectId> = options
        .creatures
        .iter()
        .map(|creature| creature.object)
        .filter(|id| {
            seen.chars(*id)
                .is_some_and(|chars| chars.toughness.unwrap_or(0) > strongest)
        })
        .collect();
    options.spread(&safe)
}

/// Among colour options, the colour of the opposing spell or ability nearest the top of the stack, else the colour
/// most opposing permanents share: what protection or a hoser is best named for.
fn threatening_color(seen: &Seen<'_>, options: &[ChoiceOption]) -> Option<usize> {
    let colors: Vec<(usize, mtg_core::color::Color)> = options
        .iter()
        .enumerate()
        .filter_map(|(at, option)| match option {
            ChoiceOption::Color(color) => Some((at, *color)),
            _ => None,
        })
        .collect();
    if colors.is_empty() {
        return None;
    }
    let opposing = |id: &mtg_core::ids::ObjectId| {
        seen.controller(*id)
            .is_some_and(|player| !seen.is_teammate(player))
    };
    for id in seen.stack().iter().rev().filter(|id| opposing(id)) {
        if let Some(chars) = seen.chars(*id)
            && let Some((at, _)) = colors
                .iter()
                .find(|(_, color)| chars.colors.contains(*color))
        {
            return Some(*at);
        }
    }
    let bodies = seen.bodies();
    colors
        .iter()
        .map(|(at, color)| {
            let shared = bodies
                .iter()
                .filter(|body| {
                    !seen.is_teammate(body.controller) && body.chars.colors.contains(*color)
                })
                .count();
            (shared, std::cmp::Reverse(*at))
        })
        .max()
        .filter(|(shared, _)| *shared > 0)
        .map(|(_, std::cmp::Reverse(at))| at)
}

/// Whether `options` offers cards of the asked seat's own hand alone.
fn from_own_hand(engine: &Engine, decision: &Decision, options: &CardsOptions) -> bool {
    let hand = Zone::Hand(decision.player);
    let zone = |id: ObjectId| {
        engine
            .state()
            .object(id)
            .map(mtg_engine::object::GameObject::zone)
    };
    options.from.iter().all(|id| zone(*id) == Some(hand))
}

/// The most modes a set is made of, and the most sets tried.
const MODES: usize = 6;
const MODE_SETS: usize = 14;

/// The sets of modes worth trying, larger ones first: none with a target only on the wrong side while others are
/// enough. With modes that cost mana the cheapest ones together come first: the mana pays for them, and the engine
/// refuses a simulation the sets it does not pay for.
fn mode_sets(engine: &Engine, decision: &Decision, options: &ModeOptions) -> Vec<Answer> {
    let (least, most) = (options.min.max(1) as usize, options.max.max(1) as usize);
    let modes = |set: Vec<usize>| Answer::ChooseMode(ModeChoice::Modes(set));
    let costed = !options.cheapest.is_empty();
    if costed && !follows(Rule::Priced) {
        let sizes = least..=most.min(options.cheapest.len());
        return sizes
            .rev()
            .map(|n| modes(options.cheapest[..n].to_vec()))
            .chain(options.cheapest.iter().map(|mode| modes(vec![*mode])))
            .take(MODE_SETS)
            .collect();
    }
    let seen = Seen::new(engine.state(), decision.player);
    let offered: Vec<usize> = options.modes.iter().map(|mode| mode.index).collect();
    let mut fit: Vec<usize> = offered
        .iter()
        .copied()
        .filter(|mode| !aim::mode_misaimed(&seen, options.source, *mode))
        .collect();
    if fit.len() < least {
        fit = offered;
    }
    fit.truncate(MODES);
    let mut sets: Vec<Vec<usize>> = (1_u32..1 << fit.len())
        .map(|set| {
            let chosen = fit.iter().enumerate();
            let chosen = chosen.filter(|(at, _)| set & (1 << at) != 0);
            chosen.map(|(_, mode)| *mode).collect()
        })
        .filter(|set: &Vec<usize>| {
            (least..=most).contains(&set.len()) && (!options.none_or_most || set.len() == most)
        })
        .collect();
    sets.sort_by_key(|set| std::cmp::Reverse(set.len()));
    if costed {
        sets.insert(
            0,
            options.cheapest[..most.min(options.cheapest.len())].to_vec(),
        );
    }
    sets.into_iter().take(MODE_SETS).map(modes).collect()
}

/// Whether `options` offers permanents alone.
fn on_the_table(engine: &Engine, options: &CardsOptions) -> bool {
    options.from.iter().all(|id| {
        engine
            .state()
            .object(*id)
            .is_some_and(|object| object.zone() == Zone::Battlefield)
    })
}

/// A worth as a whole number of hundredths, to sort by.
// In range: worths are small.
#[allow(clippy::cast_possible_truncation)]
fn ordered(worth: f64) -> i64 {
    (worth * 100.0) as i64
}

/// `set` without the cards that share a group or a name with one before them, when `options` keeps those apart.
fn apart(seen: &Seen<'_>, options: &CardsOptions, set: Vec<ObjectId>) -> Vec<ObjectId> {
    let group = |id: ObjectId| {
        let at = options.from.iter().position(|card| *card == id)?;
        options.groups.get(at).copied()
    };
    let name = |id: ObjectId| seen.card(id).map(|card| card.name.as_str());
    let mut kept: Vec<ObjectId> = Vec::new();
    for id in set {
        let shares = kept.iter().any(|other| {
            (group(id).is_some() && group(*other) == group(id))
                || (options.one_per_name && name(*other) == name(id))
        });
        if !shares {
            kept.push(id);
        }
    }
    kept
}

/// Every permanent of the seat's side, every one of the opponents' and none, as far as `options` allows, the most
/// valuable first.
fn sides(seen: &Seen<'_>, options: &CardsOptions) -> Vec<Answer> {
    let of = |own: bool| -> Vec<ObjectId> {
        let side = |id: &ObjectId| seen.controller(*id).is_some_and(|p| seen.is_teammate(p)) == own;
        let mut set: Vec<ObjectId> = options.from.iter().copied().filter(side).collect();
        set.sort_by_cached_key(|id| {
            let worth = seen.body(*id).map_or(0.0, |body| permanent_value(&body));
            std::cmp::Reverse(ordered(worth))
        });
        let mut set = apart(seen, options, set);
        set.truncate(options.max as usize);
        set
    };
    [of(true), of(false), Vec::new()]
        .into_iter()
        .filter(|set| set.len() >= options.min as usize)
        .map(|set| Answer::ChooseCards(CardsChoice(options.within_total(set))))
        .collect()
}

/// The numbers of `options` worth trying: the ends and the middle, and every one of a short range.
fn numbers(options: &NumberOptions) -> Vec<Answer> {
    let top = options.max.unwrap_or(options.min.saturating_add(3));
    let mut numbers = vec![top, options.min, options.min.midpoint(top)];
    // Each step may spare or strike other permanents.
    if follows(Rule::Numbers) && top.saturating_sub(options.min) <= NUMBERS {
        numbers.extend(options.min..=top);
    }
    numbers.retain(|number| !options.except.contains(number));
    let answer = |number| Answer::ChooseNumber(NumberChoice::Number(number));
    numbers.into_iter().map(answer).collect()
}

/// The sets of optional costs worth trying. The fewest that can be paid come first and win a tie: an optional cost is
/// paid for what it changes.
fn costs_tried(engine: &Engine, decision: &Decision, options: &CostsOptions) -> Vec<Answer> {
    if follows(Rule::Promises) {
        return questions::cost_sets(&Seen::new(engine.state(), decision.player), options);
    }
    let costs: Vec<usize> = options.optional.iter().take(4).map(|c| c.index).collect();
    let mut answers = vec![Answer::ChooseCosts(options.least())];
    let alone = |cost: &usize| Answer::ChooseCosts(CostsChoice::Costs(vec![*cost]));
    answers.extend(costs.iter().map(alone));
    if costs.len() > 1 {
        answers.push(Answer::ChooseCosts(CostsChoice::Costs(costs)));
    }
    answers
}

/// Puts the answers that take one side of the table ([`sides`]) to `answers`, before the quick one where that is a guess.
fn by_side(
    engine: &Engine,
    decision: &Decision,
    options: &CardsOptions,
    answers: &mut Vec<Answer>,
) {
    let seen = Seen::new(engine.state(), decision.player);
    // Cards kept apart by a name or a group have only a random quick answer: it comes last.
    let guessed = options.one_per_name || !options.groups.is_empty();
    let at = if guessed { 0 } else { answers.len() };
    answers.splice(at..at, sides(&seen, options));
}

/// A few candidate answers to a choice that a search can tell apart: the quick answer, then each simple alternative.
fn candidates(engine: &Engine, decision: &Decision, random: &mut RandomBot) -> Vec<Answer> {
    // Where an Aura goes is known from what it does.
    if let Some(aim::Narrowed::Answer(answer)) = aim::placed(engine, decision) {
        return vec![answer];
    }
    if let DecisionKind::ChooseCosts(options) = &decision.kind
        && follows(Rule::CostsLast)
    {
        return costs_tried(engine, decision, options);
    }
    let mut answers = vec![quick_choice(engine, decision, random)];
    match &decision.kind {
        DecisionKind::YesNo(options) if !options.only_no => {
            // What is paid for nothing is not paid.
            if follows(Rule::SpareMana) && options.text.starts_with("Pay ") {
                answers = [false, true]
                    .map(|yes| Answer::YesNo(YesNoChoice(yes)))
                    .into();
            }
            answers.push(Answer::YesNo(YesNoChoice(false)));
        }
        DecisionKind::ChooseMode(options) if follows(Rule::Modes) => {
            answers.extend(mode_sets(engine, decision, options));
        }
        DecisionKind::ChooseCards(options)
            if follows(Rule::Sides)
                && options.max > options.min
                && !options.can_cancel
                && on_the_table(engine, options) =>
        {
            by_side(engine, decision, options, &mut answers);
        }
        DecisionKind::ChooseMode(options) if options.min <= 1 && options.cheapest.is_empty() => {
            for mode in options.modes.iter().take(6) {
                answers.push(Answer::ChooseMode(ModeChoice::Modes(vec![mode.index])));
            }
        }
        DecisionKind::ChooseNumber(options) => {
            answers.extend(numbers(options));
            // The quick answer is a number at random: where nothing tells them apart the largest is taken.
            if follows(Rule::Numbers) && answers.len() > 1 {
                answers.rotate_left(1);
            }
        }
        DecisionKind::ChooseOption(options) => {
            let seen = Seen::new(engine.state(), decision.player);
            let kinds = super::naming::kinds(&seen, options).into_iter();
            let tried = kinds.chain(0..options.options.len().min(6));
            answers.extend(tried.map(|at| Answer::ChooseOption(OptionChoice(at))));
        }
        // Which cards leave the hand shows nowhere on the table: the least useful, never one at random.
        DecisionKind::ChooseCards(options)
            if follows(Rule::LeastLoss)
                && from_own_hand(engine, decision, options)
                && !cast_free(options) => {}
        // How the owner of two piles picks between them shows in no simulation.
        DecisionKind::ChooseCards(options)
            if split_evenly(&Seen::new(engine.state(), decision.player), options).is_some() => {}
        // What a card does when it comes back, is cast or enters is on the table: each is worth a look.
        DecisionKind::ChooseCards(options)
            if follows(Rule::Singles)
                && options.min <= 1
                && options.max >= 1
                && !options.can_cancel
                && !on_the_table(engine, options) =>
        {
            let seen = Seen::new(engine.state(), decision.player);
            answers.extend(singles(&seen, options));
        }
        // A card of the seat's own hand, for an ability that checks the name against it.
        DecisionKind::ChooseName(_) if follows(Rule::Naming) => {
            let seen = Seen::new(engine.state(), decision.player);
            if let Some(name) = super::naming::own_hand_name(&seen) {
                answers.push(Answer::ChooseName(mtg_engine::choose::NameChoice(name)));
            }
        }
        DecisionKind::OrderTriggers(options) if follows(Rule::Orders) => {
            if let Some(piled) = piled_on_top(engine, decision.player, options) {
                return vec![piled];
            }
            answers.extend(questions::trigger_orders(options));
        }
        DecisionKind::ChooseReplacement(options) if follows(Rule::Orders) => {
            answers.extend(questions::replacements(options));
        }
        DecisionKind::ChooseCards(options)
            if follows(Rule::Swaps)
                && options.min == options.max
                && !options.one_per_name
                && options.groups.is_empty()
                && options.kinds.is_empty()
                && !crate::bot::r112_one_graveyard(options) =>
        {
            let seen = Seen::new(engine.state(), decision.player);
            answers.extend(swaps(&seen, options));
        }
        DecisionKind::ChooseCards(_)
        | DecisionKind::ChooseCosts(_)
        | DecisionKind::DivideAmount(_)
        | DecisionKind::ChooseMode(_) => {
            for _ in 0..3 {
                answers.push(random.choose(decision));
            }
        }
        _ => {}
    }
    unique(answers)
}

/// `answers` with each one once, where it comes first.
fn unique(answers: Vec<Answer>) -> Vec<Answer> {
    let mut unique: Vec<Answer> = Vec::new();
    for answer in answers {
        if !unique.contains(&answer) {
            unique.push(answer);
        }
    }
    unique
}

/// How far a simulation of an answer plays: until the stack has settled, and in a combat whose damage is still to come
/// until the turn is over, for what a trick or an ability does there ends with it. A target chosen before the seat's own
/// combat is played on through that combat as well.
pub(super) fn moment(engine: &Engine) -> Horizon {
    let turn = engine.state().turn();
    let kind = engine.decision().map(|decision| &decision.kind);
    let fighting = matches!(turn.step(), Step::DeclareAttackers | Step::DeclareBlockers);
    // What the modes and extra costs of an instant give for the turn is worth only what it does in the turn.
    let instant = match kind {
        Some(DecisionKind::ChooseMode(options)) => Some(options.source),
        Some(DecisionKind::ChooseCosts(options)) => Some(options.source),
        _ => None,
    }
    .and_then(|id| engine.state().object(id))
    .is_some_and(|object| object.card().types.contains(&CardType::Instant));
    let before_combat = match kind {
        Some(DecisionKind::ChooseTargets(_)) => follows(Rule::Ahead),
        Some(DecisionKind::ChooseNumber(options)) => options.cost.is_some() && follows(Rule::Reach),
        _ => false,
    };
    let ahead = before_combat
        && matches!(turn.step(), Step::Main1 | Step::BeginCombat)
        && engine
            .decision()
            .is_some_and(|decision| engine.state().is_active(decision.player));
    if ((fighting || instant) && follows(Rule::Moments)) || ahead {
        Horizon::EndOfTurn
    } else {
        Horizon::Settle
    }
}

/// Sets of as many cards as `options` asks for: in the order of [`pick_cards`] the first ones, then in place of the last
/// one the next, the one in the middle and the two at the end, for what is paid may be worth more the bigger it is.
fn swaps(seen: &Seen<'_>, options: &CardsOptions) -> Vec<Answer> {
    let wanted = options.min as usize;
    let mut all = options.clone();
    all.min = u32::try_from(options.from.len()).unwrap_or(u32::MAX);
    all.max = all.min;
    let order = pick_cards(seen, &all);
    let Some(kept) = wanted
        .checked_sub(1)
        .and_then(|kept| order.get(..kept))
        .filter(|_| order.len() == options.from.len())
    else {
        return Vec::new();
    };
    let look = |id: ObjectId| {
        let name = seen.card(id).map(|card| card.name.clone());
        (name, seen.body(id).map(|body| (body.power(), body.tapped)))
    };
    let mut met = Vec::new();
    let others: Vec<ObjectId> = order[kept.len()..]
        .iter()
        .copied()
        .filter(|id| {
            let look = look(*id);
            let new = !met.contains(&look);
            met.push(look);
            new
        })
        .collect();
    let last = others.len().saturating_sub(1);
    let mut tried = Vec::new();
    for at in [0, 1, last, last.saturating_sub(1), last / 2] {
        if let Some(id) = others.get(at)
            && !tried.contains(id)
        {
            tried.push(*id);
        }
    }
    tried
        .into_iter()
        .map(|id| {
            let set = kept.iter().copied().chain([id]).collect();
            Answer::ChooseCards(CardsChoice(options.within_total(set)))
        })
        .collect()
}

/// The most answers to a question of a play a simulation looks at.
const LOOKED: usize = 6;

/// The answers a simulation of the seat's own play looks at for the modes and extra costs it asks for; empty for any
/// other question and where there is one alone.
pub(super) fn looked(engine: &Engine, decision: &Decision) -> Vec<Answer> {
    let mut answers = match &decision.kind {
        _ if !follows(Rule::Looks) => Vec::new(),
        DecisionKind::ChooseMode(options) => mode_sets(engine, decision, options),
        // A piece pays for what its combo needs (buyback) before the mana it makes is there.
        DecisionKind::ChooseCosts(options)
            if super::combo::going::piece_asks(
                &Seen::new(engine.state(), decision.player),
                options.source,
            ) =>
        {
            Vec::new()
        }
        DecisionKind::ChooseCosts(options) => {
            questions::cost_sets(&Seen::new(engine.state(), decision.player), options)
        }
        _ => Vec::new(),
    };
    answers.truncate(LOOKED);
    if answers.len() < 2 {
        answers.clear();
    }
    answers
}

/// The widest range of which each number is tried.
const NUMBERS: u32 = 12;

/// The seat's answer to a choice, searched among [`candidates`] played on until what asked it has resolved; the quick
/// answer when there is one candidate or no search is possible.
pub fn searched_choice(
    search: &mut Search,
    engine: &Engine,
    decision: &Decision,
    random: &mut RandomBot,
) -> Answer {
    let mut answers = candidates(engine, decision, random);
    if answers.len() < 2 || engine.decision() != Some(decision) {
        return answers.swap_remove(0);
    }
    let fallback = answers[0].clone();
    let horizon = moment(engine);
    let mut best: Option<(Answer, f64)> = None;
    for answer in answers {
        let Some((outcome, mut after)) = search.played(engine, answer.clone(), horizon) else {
            continue;
        };
        // The evaluation sees no attack that is given up.
        let given_up = truce::cost(engine, &after, decision.player);
        let brought = if follows(Rule::Prized) {
            let now = Seen::new(engine.state(), decision.player);
            needs::brought(&now, &Seen::new(after.state(), decision.player))
        } else {
            0.0
        };
        let score = openings::next_cast(search, &outcome, &mut after) - given_up + brought;
        if best.as_ref().is_none_or(|(_, held)| score > *held) {
            best = Some((answer, score));
        }
    }
    best.map_or(fallback, |(answer, _)| answer)
}

#[cfg(test)]
mod tests {
    //! Goal: an X is judged by the combat ahead while the seat still has one, and once the stack has settled after it.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::super::knobs::{Knobs, knobs, with_knobs};
    use super::*;
    use crate::cards::island;
    use crate::corpus::card;
    use crate::driver::Driver;
    use crate::{Scenario, ready};

    #[rstest]
    #[case::before_the_attack(Step::Main1, 0, 0.0, Horizon::EndOfTurn)]
    #[case::after_it(Step::Main2, 0, 0.0, Horizon::Settle)]
    #[case::in_the_turn_of_another(Step::Main1, 1, 0.0, Horizon::Settle)]
    #[case::without_the_rule(Step::Main1, 0, 78.0, Horizon::Settle)]
    fn an_x_is_judged_by_the_combat_ahead(
        #[case] step: Step,
        #[case] active: usize,
        #[case] without: f64,
        #[case] expected: Horizon,
    ) {
        let lands = (0..4).map(|_| ready(island()));
        let scenario = Scenario::new(2)
            .at(5, active, step)
            .hand(0, [card("Blue Sun's Zenith").unwrap()])
            .battlefield(0, lands);
        let mut driver = Driver::from_scenario(scenario).unwrap();
        while driver.decision().unwrap().player != PlayerId::from_index(0) {
            driver.pass().unwrap();
        }
        driver.begin_cast("Blue Sun's Zenith").unwrap();
        let asked = driver.decision().unwrap();
        assert!(matches!(asked.kind, DecisionKind::ChooseNumber(_)));
        let judged = with_knobs(Knobs { without, ..knobs() }, || moment(driver.engine()));
        assert_eq!(judged, expected);
    }
}
