//! zm1: trigger events no event writer words, written as the card prints them around the steps the other writers word
//! for a stand-in event of the same objects. A quality the translator keeps in the moving card's selector is said as an
//! intervening "if" ("When ~ dies, if it's not a token,", "When ~ enters, if its surge cost was paid,"; CR 603.4: the
//! card is the same object at the event and on resolution), "this or another" selectors are the two events, moves
//! between other zones have their own verbs ("is put into your graveyard from your library", "is returned to its
//! owner's hand", "leaves your graveyard", "enters from your graveyard", "enters untapped"), and "leaves the battlefield
//! without dying" is the four zones it may go to (CR 700.4). Causes and spells are `zm1_casts`. A card that triggers
//! from a graveyard or a hand says so only when the ability works from that zone (CR 603.6d, 603.10a).

use crate::compile::read::distinct::Distinct as _;
use crate::seek::Seek as _;
use std::cell::Cell;

use crate::ability::{Ability, Limit};
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::trigger::TriggerPattern;
use crate::value::{Amount, CastWay, Cmp, StatKind};

use super::selectors::{Form, phrase_text};

thread_local! {
    /// Whether this writer is writing an ability now.
    static ZM1_WRITING: Cell<bool> = const { Cell::new(false) };
}

/// Whether this writer is writing an ability now: the wordings written meanwhile leave out its own.
pub(super) fn zm1_writing() -> bool {
    ZM1_WRITING.get()
}

/// Ends this writer's turn, also when a writer panics.
struct Zm1Done;

impl Drop for Zm1Done {
    fn drop(&mut self) {
        ZM1_WRITING.set(false);
    }
}

/// A trigger's event as the other writers word it, and the heads the card prints for the ability's own event.
pub(super) struct Zm1Plan {
    /// The stand-in event: the same objects in an event the other writers word.
    pub(super) stand_in: TriggerPattern,
    /// The zone the stand-in works from.
    pub(super) zone: ZoneKind,
    /// The printed heads, each ending in ", ".
    pub(super) heads: Vec<String>,
}

/// Adds the wordings of a triggered ability whose event only this module words: each printed head before the steps
/// the other writers word after the stand-in's head.
pub(super) fn zm1_event_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Ability::Triggered {
        when,
        intervening_if,
        limit,
        from,
        targets,
        effects,
    } = ability
    else {
        return;
    };
    // The stand-ins are events the other writers word: a stand-in's own wordings never need this writer. Only the
    // card's own discard keeps an intervening "if", which the stand-in words after its event.
    if ZM1_WRITING.get() || intervening_if.is_some() && !zm1a_keeps_if(when) {
        return;
    }
    ZM1_WRITING.set(true);
    let _done = Zm1Done;
    let plan = zm1_move_plan(when, *from, *limit, written)
        .or_else(|| super::zm1_casts::zm1_cast_plan(when, *from, *limit, written));
    // A stand-in that is the event itself has no other words; it also ends the writers' recursion.
    let Some(plan) = plan
        .filter(|plan| !plan.heads.is_empty() && (plan.stand_in != *when || plan.zone != *from))
    else {
        return;
    };
    let stands = zm1_stand_heads(&plan.stand_in, plan.zone, written);
    let probe = Ability::Triggered {
        when: plan.stand_in,
        intervening_if: intervening_if.clone(),
        limit: *limit,
        from: plan.zone,
        targets: targets.clone(),
        effects: effects.clone(),
    };
    let bodies: Vec<String> = written(&probe)
        .iter()
        .filter_map(|text| {
            stands
                .iter()
                .find_map(|head| text.strip_prefix(head.as_str()))
        })
        .map(str::to_owned)
        .collect();
    for body in bodies {
        for head in &plan.heads {
            let text = format!("{head}{body}");
            if !texts.contains(&text) {
                texts.push(text);
            }
        }
    }
}

/// The card's own move by a trigger of its own card that works from the graveyard it went to, said as the card prints
/// it: the card is where the ability triggers (CR 113.6j), so "return it to your hand" (Quagnoth: from exile too) and
/// "put it onto the battlefield" (Narcomoeba) name no zone, and "you return this card from your graveyard to your hand at
/// the beginning of the next end step" (Mangara's Blessing) names the graveyard the card must still be in.
pub(super) fn zm1a_own_move_wordings(ability: &Ability, texts: &mut Vec<String>) {
    let Ability::Triggered { when, from, .. } = ability else {
        return;
    };
    if *from != ZoneKind::Graveyard || crate::r1136j_own_zone::r1136j_own_zone(when) != Some(*from)
    {
        return;
    }
    let next = "at the beginning of the next end step";
    let pairs = [
        (
            "return ~ from your graveyard to your hand".to_owned(),
            "return it to your hand".to_owned(),
        ),
        (
            "return it from your graveyard to the battlefield".to_owned(),
            "put it onto the battlefield".to_owned(),
        ),
        (
            format!("return ~ to its owner's hand {next}"),
            format!("return ~ from your graveyard to your hand {next}"),
        ),
        (
            format!(". Return ~ to its owner's hand {next}"),
            format!(", and you return ~ from your graveyard to your hand {next}"),
        ),
    ];
    let mut found = Vec::new();
    for text in texts.iter() {
        for (written, said) in &pairs {
            if text.contains(written.as_str()) {
                found.push(text.replacen(written.as_str(), said, 1));
            }
        }
    }
    texts.add_new(found);
}

/// Whether the event is the card's own discard, whose plan has no condition of its own beside the intervening "if".
fn zm1a_keeps_if(when: &TriggerPattern) -> bool {
    let discarded = match when {
        TriggerPattern::Caused { inner, .. } => inner,
        other => other,
    };
    matches!(discarded, TriggerPattern::Discarded { what, .. } if *what == Selector::this())
}

/// The heads the other writers give an event, each ending in ", ": its wordings with one draw, without the draw.
pub(super) fn zm1_stand_heads(
    event: &TriggerPattern,
    zone: ZoneKind,
    written: fn(&Ability) -> Vec<String>,
) -> Vec<String> {
    let probe = Ability::Triggered {
        when: event.clone(),
        intervening_if: None,
        limit: None,
        from: zone,
        targets: Vec::new(),
        effects: vec![Effect::Draw {
            who: Ref::You,
            count: Amount::one(),
            bind: None,
        }],
    };
    let mut heads: Vec<String> = Vec::new();
    for text in written(&probe) {
        if let Some(head) = text.strip_suffix("draw a card.")
            && head.ends_with(", ")
            && !heads.iter().any(|known| known == head)
        {
            heads.push(head.to_owned());
        }
    }
    heads
}

/// Each stand-in head with a condition after its event: "When ~ dies, " and "it was equipped" as "When ~ dies, if it
/// was equipped, ".
pub(super) fn zm1_with_conditions(heads: &[String], conditions: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for head in heads {
        let Some(event) = head.strip_suffix(", ") else {
            continue;
        };
        for condition in conditions {
            out.push(format!("{event}, if {condition}, "));
        }
    }
    out
}

/// The plan of a move between zones of objects a selector names.
fn zm1_move_plan(
    when: &TriggerPattern,
    zone: ZoneKind,
    limit: Option<Limit>,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    match when {
        TriggerPattern::ZoneChange { what, from, to } => {
            if what.0.contains(&Pred::This) {
                return zm1_own_move(what, *from, *to, zone);
            }
            zm1_this_or_another(what, *from, *to, zone, written)
                .or_else(|| zm1_other_move(what, *from, *to, zone, limit, written))
        }
        TriggerPattern::Batch(inner) => match &**inner {
            TriggerPattern::AnyOf(events) => zm1_without_dying(events, true, zone, written),
            _ => zm1_batch_move(inner, zone),
        },
        TriggerPattern::AnyOf(events) => zm1_without_dying(events, false, zone, written),
        _ => None,
    }
}

/// The verbs of the card's own move, the stand-in's zones and what the verbs already say of the card: "enters from your
/// graveyard" says the card's owner.
fn zm1_own_verbs(
    from: Option<ZoneKind>,
    to: Option<ZoneKind>,
    zone: ZoneKind,
    rest: &[Pred],
) -> Option<(Vec<&'static str>, TriggerPattern, ZoneKind)> {
    let own = |left: Option<ZoneKind>, gone: Option<ZoneKind>| TriggerPattern::ZoneChange {
        what: Selector::this(),
        from: left,
        to: gone,
    };
    let battlefield = ZoneKind::Battlefield;
    let enters = own(None, Some(battlefield));
    let yours = rest.contains(&Pred::OwnedBy(Ref::You));
    Some(match (from, to) {
        (None, Some(ZoneKind::Battlefield)) if zone == battlefield => {
            let verb = if rest.contains(&Pred::Untapped) {
                "enters untapped"
            } else {
                "enters"
            };
            (vec![verb], enters, battlefield)
        }
        // Only a cast spell enters from the stack and is said so.
        (Some(ZoneKind::Stack), Some(ZoneKind::Battlefield))
            if zone == battlefield && rest.iter().any(zm1_cast_pred) =>
        {
            (vec!["enters"], enters, battlefield)
        }
        // A permanent's controller may not own it: "your hand" and "your graveyard" say the owner.
        (Some(ZoneKind::Hand), Some(ZoneKind::Battlefield)) if zone == battlefield && yours => {
            (vec!["enters from your hand"], enters, battlefield)
        }
        (Some(ZoneKind::Graveyard), Some(ZoneKind::Battlefield))
            if zone == battlefield && yours =>
        {
            (vec!["enters from your graveyard"], enters, battlefield)
        }
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard)) if zone == battlefield => (
            vec!["dies", "is put into a graveyard from the battlefield"],
            own(Some(battlefield), Some(ZoneKind::Graveyard)),
            battlefield,
        ),
        (Some(ZoneKind::Battlefield), None) if zone == battlefield => (
            vec!["leaves the battlefield"],
            own(Some(battlefield), None),
            battlefield,
        ),
        // A card that triggers in the graveyard it was milled into works from there.
        (Some(ZoneKind::Library), Some(ZoneKind::Graveyard)) if zone == ZoneKind::Graveyard => (
            vec!["is put into your graveyard from your library"],
            own(None, Some(ZoneKind::Graveyard)),
            ZoneKind::Graveyard,
        ),
        // A card that triggers in the hand it was returned to works from there.
        (Some(ZoneKind::Graveyard), Some(ZoneKind::Hand)) if zone == ZoneKind::Hand => (
            vec!["is put into your hand from your graveyard"],
            own(Some(battlefield), Some(ZoneKind::Graveyard)),
            battlefield,
        ),
        _ => return None,
    })
}

/// The plan of the card's own move with the qualities its selector keeps: one quality as an intervening "if", the
/// zones by their verbs.
fn zm1_own_move(
    what: &Selector,
    from: Option<ZoneKind>,
    to: Option<ZoneKind>,
    zone: ZoneKind,
) -> Option<Zm1Plan> {
    let mut rest: Vec<Pred> = what
        .0
        .iter()
        .filter(|pred| **pred != Pred::This)
        .cloned()
        .collect();
    let (verbs, stand_in, stand_zone) = zm1_own_verbs(from, to, zone, &rest)?;
    // What the verbs say: the card's owner after "your", that it enters untapped.
    let said_owner = matches!(
        from,
        Some(ZoneKind::Hand | ZoneKind::Graveyard | ZoneKind::Library)
    );
    rest.retain(|pred| {
        let untapped =
            *pred == Pred::Untapped && from.is_none() && to == Some(ZoneKind::Battlefield);
        !(untapped || said_owner && *pred == Pred::OwnedBy(Ref::You))
    });
    // An alternative cost says the card was cast: "its surge cost was paid" needs no "it was cast".
    if rest.iter().any(|pred| matches!(pred, Pred::CastWith(_))) {
        rest.retain(|pred| {
            !matches!(
                pred,
                Pred::WasCast {
                    by: None,
                    from: None
                }
            )
        });
    }
    // A spell cast from a graveyard is its owner's: "if it was cast from your graveyard".
    if rest.iter().any(|pred| {
        matches!(
            pred,
            Pred::WasCast {
                from: Some(ZoneKind::Graveyard | ZoneKind::Hand),
                ..
            }
        )
    }) {
        rest.retain(|pred| *pred != Pred::OwnedBy(Ref::You));
    }
    let past = to != Some(ZoneKind::Battlefield);
    let conditions = match rest.as_slice() {
        [] => Vec::new(),
        [one] => zm1_condition_words(one, past),
        _ => return None,
    };
    if !rest.is_empty() && conditions.is_empty() {
        return None;
    }
    let mut heads = Vec::new();
    for verb in verbs {
        let event = format!("When ~ {verb}");
        if conditions.is_empty() {
            heads.push(format!("{event}, "));
        }
        for condition in &conditions {
            for said in zm1_persons(condition) {
                heads.push(format!("{event}, if {said}, "));
            }
        }
    }
    Some(Zm1Plan {
        stand_in,
        zone: stand_zone,
        heads,
    })
}

/// Whether the predicate is about how a permanent came to be: cast, cast from a zone, cast for a cost, kicked.
fn zm1_cast_pred(pred: &Pred) -> bool {
    match pred {
        Pred::WasCast { .. } | Pred::CastWith(_) | Pred::Kicked => true,
        Pred::Not(inner) => matches!(**inner, Pred::WasCast { .. }),
        _ => false,
    }
}

/// The words of a quality of the object a trigger is about, after "if": "it's not a token", "it had a +1/+1 counter on
/// it", "its surge cost was paid". `past` for an object that left the battlefield, said as it last existed. The trigger
/// checks the quality only at the event (CR 603.4 checks it again on resolution): a permanent that stays is said only
/// with qualities that never change, how it was cast and whether it is a token.
pub(super) fn zm1_condition_words(pred: &Pred, past: bool) -> Vec<String> {
    if !past && !zm1_fixed(pred) {
        return Vec::new();
    }
    let one = |text: String| vec![text];
    match pred {
        Pred::Not(inner) => zm1_negated_words(inner),
        Pred::HasAnyCounter => vec![
            "it had counters on it".to_owned(),
            "it had one or more counters on it".to_owned(),
        ],
        Pred::HasCounter(counter) => {
            let Some(kind) = super::counters::kind_text(counter) else {
                return Vec::new();
            };
            vec![
                format!(
                    "it had {} {kind} counter on it",
                    super::triggers::article(kind)
                ),
                format!("it had one or more {kind} counters on it"),
            ]
        }
        Pred::HasAttached(attached) => match attached.0.as_slice() {
            [Pred::Subtype(kind)] if kind.0 == "Aura" => one("it was enchanted".to_owned()),
            [Pred::Subtype(kind)] if kind.0 == "Equipment" => one("it was equipped".to_owned()),
            _ => Vec::new(),
        },
        Pred::Blocking => one("it was blocking".to_owned()),
        Pred::Subtype(kind) => one(format!(
            "it was {} {}",
            super::triggers::article(&kind.0),
            kind.0
        )),
        Pred::Compare {
            stat: StatKind::Power,
            op,
            to: Amount::Fixed(number),
        } => {
            let how = match op {
                Cmp::Ge => "or greater",
                Cmp::Le => "or less",
                _ => return Vec::new(),
            };
            one(format!("its power was {number} {how}"))
        }
        Pred::WasCast {
            by: None,
            from: None,
        } => one("it was cast".to_owned()),
        Pred::WasCast {
            by: Some(Ref::You),
            from: None,
        } => one("you cast it".to_owned()),
        Pred::WasCast {
            by: None | Some(Ref::You),
            from: Some(ZoneKind::Graveyard),
        } => vec![
            "you cast it from your graveyard".to_owned(),
            "it was cast from your graveyard".to_owned(),
        ],
        Pred::Kicked => one("it was kicked".to_owned()),
        Pred::CastWith(way) => match zm1_cost_name(*way) {
            Some(name) => one(format!("its {name} cost was paid")),
            None => Vec::new(),
        },
        // "historic": an artifact, a legendary or a Saga (CR 700.6).
        Pred::AnyOf(kinds) if zm1_historic(kinds) => one("it was historic".to_owned()),
        // "you didn't cast it from your hand": not cast by you from a hand of yours.
        Pred::AnyOf(kinds) if zm1_not_cast_from_your_hand(kinds) => {
            one("you didn't cast it from your hand".to_owned())
        }
        _ => Vec::new(),
    }
}

/// The words of a negated quality: "it's not a token", "it had no time counters on it", "it wasn't cast".
fn zm1_negated_words(inner: &Pred) -> Vec<String> {
    match inner {
        Pred::Token => vec!["it's not a token".to_owned(), "it isn't a token".to_owned()],
        Pred::HasCounter(counter) => match super::counters::kind_text(counter) {
            Some(kind) => vec![format!("it had no {kind} counters on it")],
            None => Vec::new(),
        },
        Pred::Blocking => vec!["it wasn't blocking".to_owned()],
        Pred::WasCast {
            by: None,
            from: None,
        } => vec!["it wasn't cast".to_owned()],
        _ => Vec::new(),
    }
}

/// The name of an alternative or additional cost in "its surge cost was paid".
fn zm1_cost_name(way: CastWay) -> Option<&'static str> {
    Some(match way {
        CastWay::Surge => "surge",
        CastWay::Sneak => "sneak",
        CastWay::Prowl => "prowl",
        CastWay::Emerge => "emerge",
        CastWay::Mayhem => "mayhem",
        CastWay::Spectacle => "spectacle",
        CastWay::Freerunning => "freerunning",
        CastWay::Madness => "madness",
        _ => return None,
    })
}

/// Whether the alternatives are the historic kinds: artifact, legendary, Saga (CR 700.6).
fn zm1_historic(kinds: &[Pred]) -> bool {
    let historic = [
        Pred::Type(mtg_core::card::CardType::Artifact),
        Pred::Supertype(mtg_core::card::Supertype::Legendary),
        Pred::Subtype(mtg_core::card::Subtype("Saga".to_owned())),
    ];
    kinds.len() == historic.len() && historic.iter().all(|kind| kinds.contains(kind))
}

/// Whether the alternatives are "not cast by you from a hand" or "not yours": you didn't cast it from your hand.
fn zm1_not_cast_from_your_hand(kinds: &[Pred]) -> bool {
    let cast = Pred::Not(Box::new(Pred::WasCast {
        by: Some(Ref::You),
        from: Some(ZoneKind::Hand),
    }));
    let yours = Pred::Not(Box::new(Pred::OwnedBy(Ref::You)));
    kinds.len() == 2 && kinds.contains(&cast) && kinds.contains(&yours)
}

/// A condition about the card in the words of "it" and of a person who is the card ("he was cast", "his sneak cost
/// was paid", "she had counters on her").
fn zm1_persons(condition: &str) -> Vec<String> {
    let mut out = vec![condition.to_owned()];
    for (subject, possessive, object) in [("he", "his", "him"), ("she", "her", "her")] {
        let mut said = if let Some(rest) = condition.strip_prefix("it's ") {
            format!("{subject}'s {rest}")
        } else if let Some(rest) = condition.strip_prefix("its ") {
            format!("{possessive} {rest}")
        } else if let Some(rest) = condition.strip_prefix("it ") {
            format!("{subject} {rest}")
        } else {
            condition.to_owned()
        };
        if let Some(rest) = said.strip_suffix(" it") {
            said = format!("{rest} {object}");
        }
        if !out.contains(&said) {
            out.push(said);
        }
    }
    out
}

/// The conjuncts of one alternative of a translator's "this or another" selector: "not (not a or not b)" is a and b,
/// "not not a" is a; any other predicate stands alone.
pub(super) fn zm1_conjuncts(pred: &Pred) -> Vec<Pred> {
    if let Pred::Not(inner) = pred
        && let Pred::AnyOf(negated) = inner.as_ref()
    {
        let parts: Option<Vec<Pred>> = negated
            .iter()
            .map(|item| match item {
                Pred::Not(part) => Some(zm1_positive(part)),
                _ => None,
            })
            .collect();
        if let Some(parts) = parts {
            return parts;
        }
    }
    vec![pred.clone()]
}

/// The predicate without a double negation: "not not a" is a.
fn zm1_positive(pred: &Pred) -> Pred {
    match pred {
        Pred::Not(inner) => match inner.as_ref() {
            Pred::Not(twice) => (**twice).clone(),
            _ => pred.clone(),
        },
        _ => pred.clone(),
    }
}

/// "Whenever ~ or another creature you control dies": a selector of the card or another object moves as the two events
/// the reader makes of the words, and a quality of both after "if".
fn zm1_this_or_another(
    what: &Selector,
    from: Option<ZoneKind>,
    to: Option<ZoneKind>,
    zone: ZoneKind,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    let plain = matches!(
        (from, to),
        (None, Some(ZoneKind::Battlefield))
            | (
                Some(ZoneKind::Battlefield),
                Some(ZoneKind::Graveyard) | None
            )
    );
    (plain && zone == ZoneKind::Battlefield).then_some(())?;
    let (at, other) = what
        .0
        .iter()
        .enumerate()
        .find_map(|(at, pred)| match pred {
            Pred::AnyOf(either) if either.len() == 2 && either.contains(&Pred::This) => either
                .iter()
                .find(|pred| **pred != Pred::This)
                .map(|other| (at, other)),
            _ => None,
        })?;
    let second = Selector(zm1_conjuncts(other));
    let qualities: Vec<&Pred> = what
        .0
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != at)
        .map(|(_, pred)| pred)
        .collect();
    let moved = |selector: Selector| TriggerPattern::ZoneChange {
        what: selector,
        from,
        to,
    };
    let stand_in = TriggerPattern::AnyOf(vec![moved(Selector::this()), moved(second)]);
    let stands = zm1_stand_heads(&stand_in, zone, written);
    let heads = match qualities.as_slice() {
        [] => stands,
        [one] => {
            let words = zm1_condition_words(one, to != Some(ZoneKind::Battlefield));
            zm1_with_conditions(&stands, &words)
        }
        _ => return None,
    };
    Some(Zm1Plan {
        stand_in,
        zone,
        heads,
    })
}

/// The predicates of another object's selector said after "if": how it entered, or each quality of the attached
/// creature ("Whenever equipped creature dies, if it was a Human").
fn zm1_split_qualities(what: &Selector) -> (Selector, Vec<Pred>) {
    let attached = what.0.contains(&Pred::Is(Ref::Attached));
    let (kept, qualities): (Vec<Pred>, Vec<Pred>) = what.0.iter().cloned().partition(|pred| {
        if attached {
            *pred == Pred::Is(Ref::Attached)
        } else {
            !matches!(pred, Pred::WasCast { .. })
                && !matches!(pred, Pred::Not(inner) if matches!(**inner, Pred::WasCast { .. }))
        }
    });
    (Selector(kept), qualities)
}

/// The plan of another object's move: a quality after "if", or a move between zones the event writers have no verb for.
fn zm1_other_move(
    what: &Selector,
    from: Option<ZoneKind>,
    to: Option<ZoneKind>,
    zone: ZoneKind,
    limit: Option<Limit>,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    (zone == ZoneKind::Battlefield).then_some(())?;
    let (subject, qualities) = zm1_split_qualities(what);
    let past = to != Some(ZoneKind::Battlefield);
    let moved = |selector: Selector, left: Option<ZoneKind>, gone: Option<ZoneKind>| {
        TriggerPattern::ZoneChange {
            what: selector,
            from: left,
            to: gone,
        }
    };
    match (from, to) {
        (None, Some(ZoneKind::Battlefield))
        | (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard) | None)
            if !qualities.is_empty() =>
        {
            let [one] = qualities.as_slice() else {
                return None;
            };
            let words = zm1_condition_words(one, past);
            let stand_in = moved(subject, from, to);
            let heads = zm1_with_conditions(&zm1_stand_heads(&stand_in, zone, written), &words);
            Some(Zm1Plan {
                stand_in,
                zone,
                heads,
            })
        }
        _ if !qualities.is_empty() => None,
        // "Whenever a creature enters from your graveyard": the event writers say "from a graveyard".
        (Some(ZoneKind::Graveyard), Some(ZoneKind::Battlefield)) => {
            let anyone = zm1_without(&subject, &Pred::OwnedBy(Ref::You))?;
            let stand_in = moved(anyone, from, to);
            let heads = zm1_stand_heads(&stand_in, zone, written)
                .into_iter()
                .filter(|head| head.contains(" from a graveyard, "))
                .map(|head| head.swap_once(" from a graveyard, ", " from your graveyard, "))
                .collect();
            Some(Zm1Plan {
                stand_in,
                zone,
                heads,
            })
        }
        // "Whenever a creature is put into an opponent's graveyard from the battlefield".
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Graveyard)) => {
            let mut yours = zm1_without(&subject, &Pred::OwnedBy(Ref::Opponents))?;
            yours.0.push(Pred::OwnedBy(Ref::You));
            let stand_in = moved(yours, from, to);
            let heads = zm1_stand_heads(&stand_in, zone, written)
                .into_iter()
                .filter(|head| head.contains(" is put into your graveyard from the battlefield, "))
                .map(|head| {
                    head.swap_once(" into your graveyard ", " into an opponent's graveyard ")
                })
                .collect();
            Some(Zm1Plan {
                stand_in,
                zone,
                heads,
            })
        }
        (Some(ZoneKind::Battlefield), Some(ZoneKind::Hand)) => {
            Some(zm1_returned(&subject, limit, written))
        }
        (Some(ZoneKind::Library), Some(ZoneKind::Graveyard)) => {
            let noun = zm1_card_noun(&subject)?;
            let stand_in = moved(subject, Some(ZoneKind::Battlefield), to);
            let article = super::triggers::article(&noun);
            Some(Zm1Plan {
                stand_in,
                zone,
                heads: vec![format!(
                    "Whenever {article} {noun} card is put into your graveyard from your library, "
                )],
            })
        }
        (Some(ZoneKind::Graveyard), None) => {
            let noun = zm1_card_noun(&subject)?;
            let stand_in = moved(
                subject,
                Some(ZoneKind::Battlefield),
                Some(ZoneKind::Graveyard),
            );
            let article = super::triggers::article(&noun);
            Some(Zm1Plan {
                stand_in,
                zone,
                heads: vec![format!(
                    "Whenever {article} {noun} card leaves your graveyard, "
                )],
            })
        }
        _ => None,
    }
}

/// The selector without one predicate it holds; `None` when it does not hold it.
fn zm1_without(selector: &Selector, pred: &Pred) -> Option<Selector> {
    selector.0.contains(pred).then_some(())?;
    Some(Selector(
        selector
            .0
            .iter()
            .filter(|kept| *kept != pred)
            .cloned()
            .collect(),
    ))
}

/// The noun of the cards of your library or graveyard a selector names, before "card": "land", "creature". The cards
/// are yours ("your graveyard"); a token is never in those zones.
fn zm1_card_noun(selector: &Selector) -> Option<String> {
    let yours = [Pred::OwnedBy(Ref::You), Pred::ControlledBy(Ref::You)];
    selector
        .0
        .iter()
        .any(|pred| yours.contains(pred))
        .then_some(())?;
    let kinds: Vec<Pred> = selector
        .0
        .iter()
        .filter(|pred| !yours.contains(pred) && **pred != Pred::Not(Box::new(Pred::Token)))
        .cloned()
        .collect();
    let only_types = !kinds.is_empty() && kinds.iter().all(|pred| matches!(pred, Pred::Type(_)));
    only_types.then_some(())?;
    phrase_text(&Selector(kinds), Form::Subject)
}

/// "Whenever another nonland permanent you control is returned to its owner's hand", "Whenever a permanent is returned
/// to your hand" (the ones you own), and with a limit of once a turn "Whenever one or more noncreature permanents are
/// returned to hand": the stand-in leaves the battlefield.
fn zm1_returned(
    subject: &Selector,
    limit: Option<Limit>,
    written: fn(&Ability) -> Vec<String>,
) -> Zm1Plan {
    let yours = zm1_without(subject, &Pred::OwnedBy(Ref::You));
    let owner_free = yours.clone().unwrap_or_else(|| subject.clone());
    let leaves = |selector: Selector| TriggerPattern::ZoneChange {
        what: selector,
        from: Some(ZoneKind::Battlefield),
        to: None,
    };
    let stand_in = leaves(owner_free.clone());
    let zone = ZoneKind::Battlefield;
    let returned: &[&str] = if yours.is_some() {
        &[
            " is returned to your hand, ",
            " is returned to your hand from the battlefield, ",
        ]
    } else {
        &[
            " is returned to its owner's hand, ",
            " is returned to its owner's hand from the battlefield, ",
        ]
    };
    let mut heads: Vec<String> = Vec::new();
    for head in zm1_stand_heads(&stand_in, zone, written) {
        if let Some(subject_words) = head.strip_suffix(" leaves the battlefield, ") {
            heads.extend(returned.iter().map(|verb| format!("{subject_words}{verb}")));
        }
    }
    // Once a turn, the first of the objects returned together triggers it: "one or more ... are returned".
    if yours.is_none() && matches!(limit, Some(Limit::OncePerTurn)) {
        let batch = TriggerPattern::Batch(Box::new(leaves(owner_free)));
        for head in zm1_stand_heads(&batch, zone, written) {
            if let Some(subject_words) = head.strip_suffix(" leave the battlefield, ") {
                heads.push(format!("{subject_words} are returned to hand, "));
                heads.push(format!(
                    "{subject_words} are returned to their owners' hands, "
                ));
            }
        }
    }
    Zm1Plan {
        stand_in,
        zone,
        heads,
    }
}

/// One or more cards of yours put into your graveyard from your library: "Whenever one or more land cards are put into
/// your graveyard from your library".
fn zm1_batch_move(inner: &TriggerPattern, zone: ZoneKind) -> Option<Zm1Plan> {
    let TriggerPattern::ZoneChange {
        what,
        from: Some(ZoneKind::Library),
        to: Some(ZoneKind::Graveyard),
    } = inner
    else {
        return None;
    };
    (zone == ZoneKind::Battlefield).then_some(())?;
    let noun = zm1_card_noun(what)?;
    let stand_in = TriggerPattern::Batch(Box::new(TriggerPattern::ZoneChange {
        what: what.clone(),
        from: Some(ZoneKind::Battlefield),
        to: Some(ZoneKind::Graveyard),
    }));
    Some(Zm1Plan {
        stand_in,
        zone,
        heads: vec![format!(
            "Whenever one or more {noun} cards are put into your graveyard from your library, "
        )],
    })
}

/// "Whenever another creature you control leaves the battlefield without dying": one object's move from the battlefield
/// to each of a hand, exile, a library and the command zone or out of the game with its owner (CR 603.6c, 700.4: dying is
/// going to a graveyard), also "if it
/// didn't die" after the plain verb, and "one or more ... leave the battlefield without dying" for the objects of one
/// batch together, wherever each of them goes (CR 603.2c).
fn zm1_without_dying(
    events: &[TriggerPattern],
    batch: bool,
    zone: ZoneKind,
    written: fn(&Ability) -> Vec<String>,
) -> Option<Zm1Plan> {
    (zone == ZoneKind::Battlefield && events.len() == 5).then_some(())?;
    let mut what: Option<&Selector> = None;
    let mut zones: Vec<ZoneKind> = Vec::new();
    for event in events {
        let TriggerPattern::ZoneChange {
            what: moved,
            from: Some(ZoneKind::Battlefield),
            to: Some(gone),
        } = event
        else {
            return None;
        };
        if what.is_some_and(|known| known != moved) {
            return None;
        }
        what = Some(moved);
        zones.push(*gone);
    }
    let elsewhere = [
        ZoneKind::Hand,
        ZoneKind::Exile,
        ZoneKind::Library,
        ZoneKind::Command,
        ZoneKind::Outside,
    ];
    elsewhere
        .iter()
        .all(|gone| zones.contains(gone))
        .then_some(())?;
    let leaves = TriggerPattern::ZoneChange {
        what: what?.clone(),
        from: Some(ZoneKind::Battlefield),
        to: None,
    };
    let (stand_in, verb) = if batch {
        (
            TriggerPattern::Batch(Box::new(leaves)),
            " leave the battlefield",
        )
    } else {
        (leaves, " leaves the battlefield")
    };
    let mut heads = Vec::new();
    for head in zm1_stand_heads(&stand_in, zone, written) {
        if let Some(event) = head.strip_suffix(&format!("{verb}, ")) {
            heads.push(format!("{event}{verb} without dying, "));
            if !batch {
                heads.push(format!("{event}{verb}, if it didn't die, "));
            }
        }
    }
    // A creature with the ability is one of the creatures you control: "~ or another creature you control".
    let creatures = heads
        .iter()
        .filter_map(|head| head.strip_prefix("Whenever a creature you control "))
        .map(|rest| format!("Whenever ~ or another creature you control {rest}"))
        .collect::<Vec<_>>();
    heads.extend(creatures);
    Some(Zm1Plan {
        stand_in,
        zone,
        heads,
    })
}

/// Whether a permanent keeps the quality while it stays: how it was cast, and whether it is a token.
fn zm1_fixed(pred: &Pred) -> bool {
    match pred {
        Pred::Not(inner) => matches!(**inner, Pred::Token | Pred::WasCast { .. }),
        Pred::WasCast { .. } | Pred::Kicked | Pred::CastWith(_) => true,
        Pred::AnyOf(kinds) => zm1_not_cast_from_your_hand(kinds),
        _ => false,
    }
}
