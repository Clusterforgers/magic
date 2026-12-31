//! `Effect::Shield`: a replacement effect that lasts a while, fixed to what its references name now (CR 615, 611.2c).

use mtg_cards::effect::Effect;
use mtg_cards::modify::Duration;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::{ReplaceBy, ReplaceWhen, ShieldShape};
use mtg_core::ids::EffectId;

use super::wrong_effect;
use crate::choose::Target;
use crate::events::Event;
use crate::object::Chosen;
use crate::object::GameObject;
use crate::resolve::{Cx, ResolveError, Run};
use crate::rules::{DamageShield, Rule, RuleEffect};

/// A shield of damage prevention begins for the recipients its `to` names now, whatever their number (none named,
/// none protected: nothing begins), and lasts for its duration. It prevents all the damage or, as `PreventUpTo`, that
/// much in all; `PreventCounted` counts that much as it begins. A shield over deaths, or over leaving the battlefield,
/// covers the permanents its selector names now; a shield over the next draw or loss of the game is judged at that event. Any other shield refuses by the name of its effect (`ShieldShape`).
#[allow(clippy::too_many_lines)] // one arm for each shape of shield
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Shield { when, by, duration } = effect else {
        return Err(wrong_effect("Shield"));
    };
    let shape = ShieldShape::of(when, by).ok_or(ResolveError::Unsupported("Effect.Shield"))?;
    let covered = match (shape, when, by) {
        (
            ShieldShape::Named { leaves },
            ReplaceWhen::ZoneChange { what, .. },
            ReplaceBy::MoveTo(to),
        ) => Some((what, *to, None, false, leaves)),
        (
            ShieldShape::Named { leaves },
            ReplaceWhen::ZoneChange { what, .. },
            ReplaceBy::IntoLibrary { place, .. },
        ) => Some((what, ZoneKind::Library, Some(*place), false, leaves)),
        (ShieldShape::Countered, ReplaceWhen::Countered { what }, ReplaceBy::MoveTo(to)) => {
            Some((what, *to, None, true, false))
        }
        (
            ShieldShape::Countered,
            ReplaceWhen::Countered { what },
            ReplaceBy::BattlefieldUnderYours,
        ) => Some((what, ZoneKind::Battlefield, None, true, false)),
        (
            ShieldShape::Countered,
            ReplaceWhen::Countered { what },
            ReplaceBy::IntoLibrary { place, .. },
        ) => Some((what, ZoneKind::Library, Some(*place), true, false)),
        _ => None,
    };
    // The spells named now that would be put into a graveyard as they resolve (CR 608.2n).
    if let (ShieldShape::R6503Resolving, ReplaceWhen::R6503Resolves { what }) = (shape, when) {
        return r6503_resolving(cx, what, by, duration);
    }
    // A class of events (every creature that dies this turn, every card put into a graveyard) is judged as each happens.
    if matches!(shape, ShieldShape::Class | ShieldShape::Next) {
        let Some(players) = r374_fixed_players(cx, when)? else {
            return Ok(Run::events(Vec::new()));
        };
        let rule = Rule::Replaces {
            when: when.clone(),
            by: by.clone(),
            players,
            bound: super::r370_bound::r370_shield_targets(cx)?,
            lki: Vec::new(),
        };
        return Ok(begin(cx, rule, duration.clone()));
    }
    if let Some((what, to, place, countered, leaves)) = covered {
        let cast = matches!(
            when,
            ReplaceWhen::ZoneChange {
                from: Some(ZoneKind::Stack),
                ..
            }
        );
        // A selector looks on the battlefield or the stack, so a card named from its graveyard or exile is read by its name.
        let named = match what.0.as_slice() {
            [Pred::Is(named)] => named.clone(),
            _ => Ref::Each(what.clone()),
        };
        let objects = cx
            .scope
            .live_objects(&named)?
            .into_iter()
            .map(GameObject::reference)
            .collect();
        return Ok(begin(
            cx,
            Rule::DiesInstead {
                objects,
                to,
                place,
                countered,
                cast,
                leaves,
            },
            duration.clone(),
        ));
    }
    // "If a spell or ability that targets that creature would cause a source to deal damage to that creature".
    if let ReplaceWhen::R123DamageByTargeting { to } = when {
        return match damage_shield(cx, (Some(to), &Selector::default(), None), by)? {
            Some(shield) => Ok(begin(
                cx,
                Rule::PreventDamage(Box::new(DamageShield {
                    r123_by_targeting: true,
                    ..shield
                })),
                duration.clone(),
            )),
            None => Ok(Run::events(Vec::new())),
        };
    }
    let (
        ReplaceWhen::Damage { to, source, combat },
        ReplaceBy::Prevent
        | ReplaceBy::PreventNext
        | ReplaceBy::MultiplyNext(_)
        | ReplaceBy::PreventNextAnd(_)
        | ReplaceBy::PreventHalfNext
        | ReplaceBy::PreventAllButNext(_)
        | ReplaceBy::PreventUpTo(_)
        | ReplaceBy::PreventCounted(_)
        | ReplaceBy::R121PreventCountedNext(_)
        | ReplaceBy::PreventCountedAnd { .. }
        | ReplaceBy::PreventAnd(_)
        | ReplaceBy::PreventedAnd(_)
        | ReplaceBy::Multiply(_)
        | ReplaceBy::Add(_)
        | ReplaceBy::AddAmount(_)
        | ReplaceBy::Instead(_)
        | ReplaceBy::InsteadNext(_)
        | ReplaceBy::RedirectUpTo { .. }
        | ReplaceBy::RedirectCounted { .. }
        | ReplaceBy::Redirect { .. },
    ) = (when, by)
    else {
        return Err(ResolveError::Unsupported("Effect.Shield"));
    };
    if let Some(run) =
        super::rmt2_shares::rmt2_divided_shields(cx, (to.as_ref(), source, *combat), by, duration)?
    {
        return Ok(run);
    }
    match damage_shield(cx, (to.as_ref(), source, *combat), by)? {
        Some(shield) if shield.left != Some(0) => Ok(begin(
            cx,
            Rule::PreventDamage(Box::new(shield)),
            duration.clone(),
        )),
        _ => Ok(Run::events(Vec::new())),
    }
}

/// Whether the shield covers the next damage alone and is used up by it.
const fn covers_only_the_next(by: &ReplaceBy) -> bool {
    matches!(
        by,
        ReplaceBy::PreventNext
            | ReplaceBy::MultiplyNext(_)
            | ReplaceBy::PreventNextAnd(_)
            | ReplaceBy::InsteadNext(_)
            | ReplaceBy::Redirect { next: true, .. }
            | ReplaceBy::PreventHalfNext
            | ReplaceBy::PreventAllButNext(_)
            | ReplaceBy::R121PreventCountedNext(_)
    )
}

/// The shield over damage to the recipients `to` names now from the sources of the selector; none when it would
/// redirect to nothing.
pub(super) fn damage_shield(
    cx: &Cx<'_>,
    (to, source, combat): (Option<&Ref>, &Selector, Option<bool>),
    by: &ReplaceBy,
) -> Result<Option<DamageShield>, ResolveError> {
    let instead = match by {
        ReplaceBy::PreventHalfNext
        | ReplaceBy::PreventAllButNext(_)
        | ReplaceBy::Multiply(_)
        | ReplaceBy::Add(_)
        | ReplaceBy::Instead(_)
        | ReplaceBy::RedirectUpTo { .. }
        | ReplaceBy::Redirect { .. } => Some(by.clone()),
        ReplaceBy::MultiplyNext(times) => Some(ReplaceBy::Multiply(*times)),
        ReplaceBy::InsteadNext(effects) => Some(ReplaceBy::Instead(effects.clone())),
        // "Plus X" of a shield is fixed as it begins, X of the activation that made it (CR 611.2c).
        ReplaceBy::AddAmount(amount) => Some(ReplaceBy::Add(
            u32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(u32::MAX),
        )),
        ReplaceBy::RedirectCounted { most, to } => Some(ReplaceBy::RedirectUpTo {
            most: u32::try_from(cx.scope.amount(most)?.max(0)).unwrap_or(u32::MAX),
            to: to.clone(),
        }),
        _ => None,
    };
    let (left, then) = match by {
        ReplaceBy::PreventUpTo(most) | ReplaceBy::RedirectUpTo { most, .. } => {
            (Some(*most), Vec::new())
        }
        ReplaceBy::PreventCounted(amount)
        | ReplaceBy::R121PreventCountedNext(amount)
        | ReplaceBy::RedirectCounted { most: amount, .. } => {
            let most = u32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(u32::MAX);
            (Some(most), Vec::new())
        }
        ReplaceBy::PreventCountedAnd { most, effects } => {
            let most = u32::try_from(cx.scope.amount(most)?.max(0)).unwrap_or(u32::MAX);
            (Some(most), effects.clone())
        }
        ReplaceBy::PreventAnd(then)
        | ReplaceBy::PreventedAnd(then)
        | ReplaceBy::PreventNextAnd(then) => (None, then.clone()),
        _ => (None, Vec::new()),
    };
    // A kind of object ("creatures you control") is judged as each damage event is replaced (CR 611.2c, 614.6); a
    // player, a target or a bound object is fixed now.
    let (to, each) = match to {
        None => (None, None),
        Some(Ref::Each(kind)) if judged_per_event(&seated(cx, kind)) => {
            (None, Some(seated(cx, kind)))
        }
        // "you and/or permanents you control": the fixed parts and at most one kind judged per event, either covered.
        Some(Ref::Union(parts)) => {
            let mut fixed = Vec::new();
            let mut each = None;
            for part in parts {
                match part {
                    Ref::Each(kind) if each.is_none() && judged_per_event(&seated(cx, kind)) => {
                        each = Some(seated(cx, kind));
                    }
                    named => fixed.extend(cx.scope.refs(named)?),
                }
            }
            (Some(fixed), each)
        }
        Some(named) => (Some(cx.scope.refs(named)?), None),
    };
    // The new recipient of redirected damage is fixed as the shield begins (CR 611.2c); naming none, it redirects nothing.
    let redirect = match by {
        ReplaceBy::RedirectUpTo { to: named, .. }
        | ReplaceBy::RedirectCounted { to: named, .. }
        | ReplaceBy::Redirect { to: named, .. } => match cx.scope.refs(named)?.first() {
            Some(target) => Some(*target),
            None => return Ok(None),
        },
        _ => None,
    };
    let chosen = Selector(
        source
            .0
            .iter()
            .map(|pred| g11b_chosen_fixed(cx, pred))
            .collect(),
    );
    let (from, source) = c9_fight_fixed_sources(cx, &chosen)?;
    let bound = if then.is_empty() && !matches!(instead, Some(ReplaceBy::Instead(_))) {
        Vec::new()
    } else {
        super::r370_bound::r370_shield_targets(cx)?
    };
    Ok(Some(DamageShield {
        to,
        each,
        source,
        from,
        combat,
        left,
        then,
        once: covers_only_the_next(by),
        instead,
        redirect,
        bound,
        r123_by_targeting: false,
        rf1a_anyway: matches!(by, ReplaceBy::PreventAnd(_)),
    }))
}

/// The kind with a player the resolution alone can name ("permanents that player controls") written as that player's seat,
/// so that what comes under their control later is covered too (CR 611.2c).
fn seated(cx: &Cx<'_>, kind: &Selector) -> Selector {
    use crate::later_arrivals::{of_players, written_players};
    let written = |pred: &Pred| match pred {
        Pred::ControlledBy(who) => {
            written_players(&cx.scope, who).map(|players| of_players(players, Pred::ControlledBy))
        }
        Pred::OwnedBy(who) => {
            written_players(&cx.scope, who).map(|players| of_players(players, Pred::OwnedBy))
        }
        _ => None,
    };
    Selector(
        kind.0
            .iter()
            .map(|pred| written(pred).unwrap_or_else(|| pred.clone()))
            .collect(),
    )
}

/// Whether a kind of protected object reads the same after the resolution: its words name no target, binding or
/// choice of the resolution, only characteristics, status and players the shield's controller can name later.
fn judged_per_event(kind: &Selector) -> bool {
    fn player(named: &Ref) -> bool {
        matches!(
            named,
            Ref::You
                | Ref::YourTeam
                | Ref::Opponents
                | Ref::OtherPlayers
                | Ref::EachPlayer
                | Ref::R110Seat(_)
        )
    }
    fn plain(pred: &Pred) -> bool {
        match pred {
            Pred::Type(_)
            | Pred::Supertype(_)
            | Pred::Subtype(_)
            | Pred::Color(_)
            | Pred::Colorless
            | Pred::Token
            | Pred::Commander
            | Pred::Other
            | Pred::Tapped
            | Pred::Untapped
            | Pred::Attacking
            | Pred::Blocking
            | Pred::Unblocked
            | Pred::Blocked
            | Pred::HasKeyword(_)
            | Pred::HasCounter(_)
            | Pred::HasAnyCounter
            | Pred::Named(_)
            | Pred::OriginallyPrintedIn(_) => true,
            Pred::ControlledBy(named) | Pred::OwnedBy(named) => player(named),
            Pred::Not(inner) => plain(inner),
            Pred::AnyOf(parts) => parts.iter().all(plain),
            _ => false,
        }
    }
    !kind.is_empty() && kind.0.iter().all(plain)
}

/// The rule of a shield begins for its duration, unless it names nothing.
/// The players a draw shield names by a target, fixed as it begins (CR 611.2c): empty for a shield whose event names
/// them by class, `None` when the reference names no player now.
fn r374_fixed_players(
    cx: &Cx<'_>,
    when: &ReplaceWhen,
) -> Result<Option<Vec<mtg_core::ids::PlayerId>>, ResolveError> {
    match when {
        ReplaceWhen::Draw { who, .. }
            if !matches!(
                who,
                Ref::You | Ref::YourTeam | Ref::Opponents | Ref::OtherPlayers | Ref::EachPlayer
            ) =>
        {
            let players = cx.scope.players(who)?;
            Ok((!players.is_empty()).then_some(players))
        }
        _ => Ok(Some(Vec::new())),
    }
}

fn begin(cx: &Cx<'_>, rule: Rule, duration: Duration) -> Run {
    if crate::rules::names_nothing(&rule) {
        return Run::events(Vec::new());
    }
    let state = cx.state();
    Run::events(vec![Event::RuleCreated {
        effect: Box::new(RuleEffect {
            id: EffectId(state.next_effect),
            rule,
            duration,
            source: Some(cx.scope.source),
            controller: cx.controller(),
            turn: state.turn().number(),
        }),
    }])
}

/// The sources a shield names as particular objects ("damage target instant or sorcery spell would deal"), fixed now
/// as the objects they are (CR 611.2c), and the rest of its selector, judged when the damage would be dealt.
fn c9_fight_fixed_sources(
    cx: &Cx<'_>,
    source: &Selector,
) -> Result<(Option<Vec<Target>>, Selector), ResolveError> {
    let mut fixed: Option<Vec<Target>> = None;
    let mut rest = Vec::new();
    for pred in &source.0 {
        let Pred::Is(named) = pred else {
            rest.push(pred.clone());
            continue;
        };
        let now = cx.scope.refs(named)?;
        fixed = Some(match fixed {
            None => now,
            Some(before) => before.into_iter().filter(|t| now.contains(t)).collect(),
        });
    }
    Ok((fixed, Selector(rest)))
}

/// A source named by the value the resolution chose ("sources of the color of your choice") as that value: the shield
/// judges its sources after the resolution and its choices are gone. A choice not made, or one that is no
/// characteristic, stays as it is and matches nothing then.
fn g11b_chosen_fixed(cx: &Cx<'_>, pred: &Pred) -> Pred {
    match pred {
        Pred::ChosenAs(name) => match cx.scope.chosen_value(name) {
            Some(Chosen::Color(color)) => Pred::Color(*color),
            Some(Chosen::Colors(colors)) => {
                Pred::AnyOf(colors.iter().map(|color| Pred::Color(*color)).collect())
            }
            Some(Chosen::CreatureType(subtype) | Chosen::LandType(subtype)) => {
                Pred::Subtype(subtype.clone())
            }
            Some(Chosen::CardType(kind)) => Pred::Type(*kind),
            Some(Chosen::Name(name)) => Pred::Named(name.clone()),
            _ => pred.clone(),
        },
        Pred::Not(inner) => Pred::Not(Box::new(clread24_inner_fixed(cx, inner))),
        Pred::AnyOf(parts) => Pred::AnyOf(
            parts
                .iter()
                .map(|part| clread24_inner_fixed(cx, part))
                .collect(),
        ),
        _ => pred.clone(),
    }
}

/// A word inside "other than" or "either" of a shield's sources. A particular object there ("creatures other than target
/// creature", "it and each creature it's blocking") is fixed as the object it is now (CR 611.2c), as
/// `c9_fight_fixed_sources` fixes one that stands alone: the target and the names of the resolution are gone later.
fn clread24_inner_fixed(cx: &Cx<'_>, pred: &Pred) -> Pred {
    let Pred::Is(named @ (Ref::Target(_) | Ref::Bound(_))) = pred else {
        return g11b_chosen_fixed(cx, pred);
    };
    let now = cx.scope.refs(named).unwrap_or_default();
    Pred::AnyOf(
        now.into_iter()
            .filter_map(Target::object)
            .map(|object| Pred::Is(Ref::R111Object(object.id)))
            .collect(),
    )
}

/// The shield over the spells `what` names now, each replaced by `by` as it would be put into a graveyard as it resolves
/// (CR 608.2n).
fn r6503_resolving(
    cx: &Cx<'_>,
    what: &mtg_cards::refs::Selector,
    by: &ReplaceBy,
    duration: &Duration,
) -> Result<Run, ResolveError> {
    let named = match what.0.as_slice() {
        [Pred::Is(named)] => named.clone(),
        _ => Ref::Each(what.clone()),
    };
    let objects = cx
        .scope
        .live_objects(&named)?
        .into_iter()
        .map(GameObject::reference)
        .collect();
    Ok(begin(
        cx,
        Rule::R6503ResolvesInstead {
            objects,
            by: by.clone(),
        },
        duration.clone(),
    ))
}
