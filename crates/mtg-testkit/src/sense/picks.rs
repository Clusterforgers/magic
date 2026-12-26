//! What one choice among cards, targets or numbers says about the seat that made it, read against the other choices it
//! was offered.

use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{
    CardsChoice, CardsOptions, ModeChoice, NumberChoice, NumberOptions, ScryChoice, Target,
    TargetChoice, TargetOptions,
};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::Slip;
use super::read::{after, holds_after_combat, is_land, name, names, standing};
use crate::bot::apply_answer;
use crate::brain::aim;
use crate::brain::choices::crew_asked;
use crate::brain::combat::{Attack, lethal, risked, sure_damage};
use crate::brain::needs::{self, Goes, Needs};
use crate::brain::rules;
use crate::brain::seen::Seen;
use crate::brain::targets::target_answer;
use crate::brain::threat::{object_threat, open_mana};

/// What another choice must be worth more for the one made to be a slip.
const CLEARLY: f64 = 5.0;
/// The lands, in play and in hand, below which a seat needs more of them.
const ENOUGH_LANDS: usize = 5;

/// Whether `x` is as big as it can be though the mana pays for more: an X that counts targets ends where they do.
fn out_of_targets(seen: &Seen<'_>, options: &NumberOptions, x: u32) -> bool {
    let next = options.cost.as_ref().map_or(0, ManaCost::mana_value) + options.per_x * (x + 1);
    x > 0 && options.max == Some(x) && open_mana(seen, &seen.bodies()) >= next
}

/// The slips of one choice.
pub(super) fn slips(engine: &Engine, decision: &Decision, answer: &Answer) -> Vec<(Slip, String)> {
    let seen = Seen::new(engine.state(), decision.player);
    match (&decision.kind, answer) {
        (DecisionKind::ChooseCards(options), Answer::ChooseCards(CardsChoice(cards))) => {
            cards_picked(engine, decision, &seen, options, cards)
        }
        (
            DecisionKind::ChooseTargets(options),
            Answer::ChooseTargets(TargetChoice::Targets(aims)),
        ) => {
            let mut slips = Vec::new();
            slips.extend(small_target(engine, &seen, options, aims));
            slips.extend(worse_targets(engine, decision, &seen, options, aims));
            slips
        }
        // No X, or a small one for what could wait.
        (DecisionKind::ChooseNumber(options), Answer::ChooseNumber(NumberChoice::Number(x)))
            if *x < 3 =>
        {
            let more =
                options.max.is_none_or(|most| most > 0) && !out_of_targets(&seen, options, *x);
            let spell = seen
                .card(options.source)
                .is_some_and(|card| card.x_in_cost > 0)
                && seen.zone(options.source) != Some(Zone::Battlefield);
            let early = spell && lands(&seen).0 < 9 && seen.is_active(seen.seat());
            if options.cost.is_some() && more && options.min == 0 && (*x == 0 || early) {
                vec![(
                    Slip::ZeroForX,
                    format!("{} for {x}", name(engine, options.source)),
                )]
            } else {
                Vec::new()
            }
        }
        (DecisionKind::ChooseMode(options), Answer::ChooseMode(ModeChoice::Modes(modes)))
            if options.max > 1 =>
        {
            let offered: Vec<_> = options
                .modes
                .iter()
                .map(|mode| mode.index)
                .take(5)
                .collect();
            let sets = (1_u32..1 << offered.len())
                .filter(|set| (options.min..=options.max).contains(&set.count_ones()))
                .map(|set| {
                    let chosen = offered.iter().enumerate();
                    let chosen = chosen.filter(|(at, _)| set & (1 << at) != 0);
                    chosen.map(|(_, mode)| *mode).collect::<Vec<_>>()
                })
                .filter(|set| set != modes)
                .map(|set| Answer::ChooseMode(ModeChoice::Modes(set)));
            better(engine, decision, answer, sets, options.source)
                .into_iter()
                .collect()
        }
        (DecisionKind::Scry(_), Answer::Scry(choice)) => {
            scried(engine, &seen, choice).into_iter().collect()
        }
        (DecisionKind::PayMana(_), Answer::PayMana(PayChoice::Auto)) => {
            treasure_spent(engine, decision, &seen)
                .into_iter()
                .collect()
        }
        (DecisionKind::DeclareAttackers(_), Answer::DeclareAttackers(attack)) => {
            let mut slips = risks_engine(engine, &seen, attack);
            slips.extend(overkill(engine, &seen, attack));
            slips
        }
        _ => Vec::new(),
    }
}

/// The lands the seat has in play and in hand.
fn lands(seen: &Seen<'_>) -> (usize, usize) {
    let out = seen
        .battlefield()
        .iter()
        .filter(|id| seen.controller(**id) == Some(seen.seat()) && is_land(seen, **id))
        .count();
    let held = seen.own_hand().iter().filter(|id| is_land(seen, **id));
    (out, held.count())
}

/// The slip of an answer worth clearly less than one of `others`.
fn better(
    engine: &Engine,
    decision: &Decision,
    answer: &Answer,
    others: impl Iterator<Item = Answer>,
    source: ObjectId,
) -> Option<(Slip, String)> {
    let seat = decision.player;
    let held = standing(&after(engine, decision, answer)?, seat);
    let (worth, other) = others
        .filter(|other| other != answer)
        .filter_map(|other| {
            after(engine, decision, &other).map(|then| (standing(&then, seat), other))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    let slip = worth > held + CLEARLY && holds_after_combat(engine, decision, answer, &other);
    slip.then(|| {
        let note = format!(
            "{}: {} {held:.0}, {} {worth:.0}",
            name(engine, source),
            said(engine, answer),
            said(engine, &other)
        );
        (Slip::WorsePick, note)
    })
}

/// An answer in the names of its cards.
fn said(engine: &Engine, answer: &Answer) -> String {
    match answer {
        Answer::ChooseCards(CardsChoice(cards)) => names(engine, cards.iter().copied()),
        Answer::ChooseTargets(TargetChoice::Targets(aims)) => {
            let all: Vec<String> = aims
                .iter()
                .map(|aim| match aim {
                    Target::Player(player) => format!("seat {}", player.index()),
                    Target::Object(object) => name(engine, object.id),
                })
                .collect();
            all.join(", ")
        }
        other => format!("{other:?}"),
    }
}

/// The slips of cards or permanents picked.
fn cards_picked(
    engine: &Engine,
    decision: &Decision,
    seen: &Seen<'_>,
    options: &CardsOptions,
    cards: &[ObjectId],
) -> Vec<(Slip, String)> {
    let mut slips = Vec::new();
    let from =
        |zone: fn(&Seen<'_>, ObjectId) -> bool| options.from.iter().all(|id| zone(seen, *id));
    if let Some(asked) = crew_asked(options) {
        let power = |id: &ObjectId| seen.body(*id).map_or(0, |body| body.power().max(0));
        let all: i32 = cards.iter().map(power).sum();
        if cards.iter().any(|id| all - power(id) >= asked) {
            let crew = names(engine, cards.iter().copied());
            let note = format!("{crew} for {asked} of {}", name(engine, options.source));
            slips.push((Slip::OverCrews, note));
        }
        return slips;
    }
    let hand = seen.own_hand();
    let given = options.max > options.min && options.from.iter().all(|id| hand.contains(id));
    if given && needs::redraws(seen, options.source) {
        let spares = Needs::of(seen).spares(seen, &options.from);
        if cards.len() < spares.len().min(options.max as usize) {
            let kept = spares.iter().copied().filter(|id| !cards.contains(id));
            let note = format!(
                "{} for {}",
                names(engine, kept),
                name(engine, options.source)
            );
            slips.push((Slip::KeepsSpares, note));
        }
        return slips;
    }
    let own_library = |seen: &Seen<'_>, id| seen.zone(id) == Some(Zone::Library(seen.seat()));
    let (out, held) = lands(seen);
    if from(own_library) && options.text.contains("into your graveyard") {
        let buried = names(
            engine,
            cards.iter().copied().filter(|id| is_land(seen, *id)),
        );
        if !buried.is_empty() && out + held < ENOUGH_LANDS {
            slips.push((
                Slip::BuriesLand,
                format!("{buried} with {out} and {held} lands"),
            ));
        }
    } else if from(own_library) {
        slips.extend(tutored(engine, seen, options, cards));
    }
    if !from(|seen, id| seen.zone(id) == Some(Zone::Battlefield)) {
        return slips;
    }
    let own = |id: &ObjectId| seen.controller(*id).is_some_and(|p| seen.is_teammate(p));
    if needs::goes(seen, options.source) == Goes::Hand && options.from.iter().all(own) {
        let fresh = |id: ObjectId| {
            id == options.source
                || (is_land(seen, id) && seen.body(id).is_some_and(|body| !body.tapped))
        };
        let spent = |id: &ObjectId| !cards.contains(id) && is_land(seen, *id) && !fresh(*id);
        if cards.iter().any(|id| is_land(seen, *id) && fresh(*id)) && options.from.iter().any(spent)
        {
            slips.push((
                Slip::ReturnsBetter,
                format!(
                    "{} for {}",
                    names(engine, cards.iter().copied()),
                    name(engine, options.source)
                ),
            ));
        }
    }
    if options.max > options.min && !options.can_cancel {
        let side = |wanted: bool| {
            let picked: Vec<ObjectId> = options
                .from
                .iter()
                .copied()
                .filter(|id| own(id) == wanted)
                .collect();
            let fits = (options.min as usize..=options.max as usize).contains(&picked.len());
            fits.then_some(Answer::ChooseCards(CardsChoice(picked)))
        };
        let answer = Answer::ChooseCards(CardsChoice(cards.to_vec()));
        let others = [
            side(true),
            side(false),
            Some(Answer::ChooseCards(CardsChoice(Vec::new()))),
        ];
        let none = |other: &Answer| {
            options.min == 0
                || !matches!(other, Answer::ChooseCards(CardsChoice(c)) if c.is_empty())
        };
        let others = others.into_iter().flatten().filter(none);
        slips.extend(better(engine, decision, &answer, others, options.source));
    }
    slips
}

/// A search that takes a land late, or a card far out of reach with one in reach beside it.
fn tutored(
    engine: &Engine,
    seen: &Seen<'_>,
    options: &CardsOptions,
    cards: &[ObjectId],
) -> Option<(Slip, String)> {
    let (out, held) = lands(seen);
    let reach = u32::try_from(out + held).unwrap_or(0) + 2;
    let one = *cards.first().filter(|_| cards.len() == 1)?;
    let spell = |id: &ObjectId| !is_land(seen, *id) && seen.mana_value(*id) >= 2;
    let bad = if is_land(seen, one) {
        out >= 8 && options.from.iter().any(spell)
    } else {
        // Only a card on its way to the hand has to be cast.
        !options.text.contains("onto the battlefield")
            && seen.mana_value(one) > reach
            && options
                .from
                .iter()
                .any(|id| spell(id) && (3..=reach).contains(&seen.mana_value(*id)))
    };
    bad.then(|| {
        let note = format!(
            "{} finds {} with {out} lands",
            name(engine, options.source),
            name(engine, one)
        );
        (Slip::TutorsBadly, note)
    })
}

/// A land put under the library or an expensive card kept on top by a seat short of lands.
fn scried(engine: &Engine, seen: &Seen<'_>, choice: &ScryChoice) -> Option<(Slip, String)> {
    let (out, held) = lands(seen);
    if out + held >= ENOUGH_LANDS {
        return None;
    }
    let buried: Vec<ObjectId> = choice
        .bottom
        .iter()
        .copied()
        .filter(|id| is_land(seen, *id))
        .collect();
    let far =
        choice.top.first().copied().filter(|id| {
            held == 0 && !is_land(seen, *id) && seen.mana_value(*id) as usize > out + 1
        });
    let kept = (!buried.is_empty())
        .then(|| names(engine, buried))
        .or_else(|| far.map(|id| name(engine, id)))?;
    Some((
        Slip::BuriesLand,
        format!("scry {kept} with {out} and {held} lands"),
    ))
}

/// Removal at a permanent worth next to nothing beside a far better one it could have taken.
fn small_target(
    engine: &Engine,
    seen: &Seen<'_>,
    options: &TargetOptions,
    aims: &[Target],
) -> Option<(Slip, String)> {
    let source = engine.state().source_object(options.source)?.card();
    let away = |effect: &Effect| matches!(effect, Effect::Destroy { .. } | Effect::Exile { .. });
    if !rules::card_does(source, &away) || aim::of_options(seen, options) != aim::Aim::Bad {
        return None;
    }
    let bodies = seen.bodies();
    let worth = |target: &Target| {
        let id = target.object()?.id;
        let body = bodies.iter().find(|body| body.id == id)?;
        (!seen.is_teammate(body.controller) && !body.keys.indestructible)
            .then(|| (object_threat(seen, body, &bodies), id))
    };
    let (low, taken) = worth(aims.first().filter(|_| aims.len() == 1)?)?;
    let (high, left) = options
        .legal
        .iter()
        .filter_map(worth)
        .max_by(|a, b| a.0.total_cmp(&b.0))?;
    (low < 5.0 && high > low + 8.0).then(|| {
        let note = format!(
            "{} at {} ({low:.0}) beside {} ({high:.0})",
            name(engine, options.source),
            name(engine, taken),
            name(engine, left)
        );
        (Slip::SmallTarget, note)
    })
}

/// Targets worth clearly less than none, all of one side, or another single one.
fn worse_targets(
    engine: &Engine,
    decision: &Decision,
    seen: &Seen<'_>,
    options: &TargetOptions,
    aims: &[Target],
) -> Option<(Slip, String)> {
    if options.legal.len() < 2 || options.total.is_some() || options.divide.is_some() {
        return None;
    }
    let side = |wanted: bool| -> Vec<Target> {
        let own = options.legal.iter().copied();
        own.filter(|target| aim::own(seen, *target) == wanted)
            .collect()
    };
    let (ours, theirs) = (side(true), side(false));
    let mut others: Vec<Answer> = Vec::new();
    if options.min == 0 {
        others.push(Answer::ChooseTargets(TargetChoice::Targets(Vec::new())));
    }
    for all in [&ours, &theirs] {
        others.extend(
            all.iter()
                .take(3)
                .map(|one| target_answer(options, vec![*one])),
        );
        if options.max > 1 {
            others.push(target_answer(options, all.clone()));
        }
    }
    let answer = Answer::ChooseTargets(TargetChoice::Targets(aims.to_vec()));
    better(
        engine,
        decision,
        &answer,
        others.into_iter(),
        options.source,
    )
}

/// Treasure given up for mana with as many lands left untapped.
fn treasure_spent(engine: &Engine, decision: &Decision, seen: &Seen<'_>) -> Option<(Slip, String)> {
    let mut paid = engine.clone();
    apply_answer(&mut paid, decision, Answer::PayMana(PayChoice::Auto)).ok()?;
    let then = Seen::new(paid.state(), seen.seat());
    let treasure = |seen: &Seen<'_>| {
        let own = seen.battlefield().iter().filter(|id| {
            seen.controller(**id) == Some(seen.seat())
                && seen.card(**id).is_some_and(|card| card.name == "Treasure")
        });
        own.count()
    };
    let spent = treasure(seen).saturating_sub(treasure(&then));
    let open = then
        .bodies()
        .iter()
        .filter(|b| b.controller == then.seat() && b.is_land() && b.makes_mana && !b.tapped)
        .count();
    (spent > 0 && open > spent).then(|| {
        let what = engine
            .state()
            .stack()
            .last()
            .map_or_default(|id| name(engine, *id));
        (
            Slip::TreasureSpent,
            format!("{spent} for {what} with {open} lands open"),
        )
    })
}

/// More than twice the damage that surely kills one player sent at it, with another opponent open to what is over.
fn overkill(engine: &Engine, seen: &Seen<'_>, attack: &Attack) -> Option<(Slip, String)> {
    let bodies = seen.bodies();
    seen.opponents().into_iter().find_map(|player| {
        let sent: Vec<ObjectId> = attack
            .iter()
            .filter(|(_, target)| *target == AttackTarget::Player(player))
            .map(|(id, _)| *id)
            .collect();
        let dealt = sure_damage(seen, &bodies, &sent, player);
        let life = seen.life(player);
        if sent.len() < 2 || dealt < 2 * life + 6 {
            return None;
        }
        let open = seen.opponents().into_iter().find(|other| {
            !seen.same_team(*other, player)
                && !attack
                    .iter()
                    .any(|(_, target)| *target == AttackTarget::Player(*other))
                && !bodies
                    .iter()
                    .any(|b| b.is_creature() && !b.tapped && seen.same_team(b.controller, *other))
        })?;
        let sent = names(engine, sent);
        let note = format!(
            "{dealt} for {life} life with {sent}, seat {} open",
            open.index()
        );
        Some((Slip::Overkill, note))
    })
}

/// An engine or a commander sent where a creature worth far less can trade with it, for no kill.
fn risks_engine(engine: &Engine, seen: &Seen<'_>, attack: &Attack) -> Vec<(Slip, String)> {
    if lethal(seen, attack) {
        return Vec::new();
    }
    let bodies = seen.bodies();
    let mut slips = Vec::new();
    for (id, target) in attack {
        let AttackTarget::Player(player) = target else {
            continue;
        };
        let Some(sent) = bodies.iter().find(|body| body.id == *id) else {
            continue;
        };
        if let Some(wall) = risked(seen, &bodies, sent, *player) {
            let note = format!("{} into {}", name(engine, *id), name(engine, wall.id));
            slips.push((Slip::RisksEngine, note));
        }
    }
    slips
}
