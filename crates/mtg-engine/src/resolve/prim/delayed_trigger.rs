//! `Effect::DelayedTrigger`: a delayed triggered ability is set up (CR 603.7).

use mtg_cards::effect::Effect;
use mtg_cards::modify::Duration;
use mtg_cards::refs::Ref;
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::Amount;

use mtg_core::ids::EffectId;

use std::sync::Arc;

use super::wrong_effect;
use crate::abilities::AbilitySource;
use crate::choose::Target;
use crate::copies::KeptSpell;
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::cls2_new_object::CLS2_FOUND;
use crate::resolve::{Cx, ResolveError, Run, spell_ability};
use crate::rules::{Rule, RuleEffect};
use crate::snapshot::{Snapshot, snapshot};
use crate::triggers::{DelayedCreated, DelayedId};
use crate::zones::Zone;

/// What a trigger set up by a resolution remembers of it.
pub(super) struct Origin {
    pub(super) source: ObjectRef,
    pub(super) snapshot: Snapshot,
    pub(super) ability: usize,
    /// Where that ability comes from: the trigger it sets up is named after it.
    pub(super) from: AbilitySource,
    pub(super) bindings: Vec<(String, Vec<Target>)>,
}

/// The source as it is (else as the resolution knows it), the ability whose resolution this is and the names bound so far.
pub(super) fn origin(cx: &Cx<'_>) -> Result<Origin, ResolveError> {
    let state = cx.state();
    let source = cx.scope.source;
    let gone = || ResolveError::Invalid("the source of a delayed trigger is gone".into());
    // The source as it is, else as the resolution knows it (it may have left the battlefield since it was chosen).
    let mut snapshot = snapshot(state, source.id)
        .filter(|shot| shot.counter == source.counter)
        .or_else(|| {
            cx.scope
                .snapshots
                .iter()
                .find(|shot| shot.reference() == source)
                .map(|shot| (*shot).clone())
        })
        // A shield whose spell has left the stack (CR 611.2c) sets the trigger up with the card as it is now, for the
        // spell it was: "exile it instead. Return it ... at the beginning of the next end step".
        .or_else(|| {
            let mut shot = snapshot(state, source.id)?;
            shot.counter = source.counter;
            Some(shot)
        })
        .ok_or_else(gone)?;
    // It reads the X of the spell or ability that sets it up, whatever its source remembers (CR 107.3k).
    snapshot.x = cx.scope.announced_x();
    let object = state.object(cx.resolving.object()).ok_or_else(gone)?;
    // The ability whose resolution this is: the one an ability object came from, else the spell ability of the card.
    let ability = object.ability().map_or_else(
        || spell_ability(state, object.id()).map_or(0, |(address, _)| address.ability),
        crate::abilities::AbilityObject::index,
    );
    let from = object.ability().map_or_else(
        AbilitySource::default,
        crate::abilities::AbilityObject::origin,
    );
    // What a step did belongs to the resolution that ran it: the delayed trigger reads its own steps by position.
    let mut bindings: Vec<(String, Vec<Target>)> = cx
        .resolving
        .bindings()
        .iter()
        .filter(|(name, _)| !name.starts_with("?performed"))
        .map(|(name, targets)| (name.clone(), targets.clone()))
        .collect();
    if let Some(triggering) = carried_triggering(cx)? {
        bindings.retain(|(name, _)| name != crate::resolve::CARRIED_TRIGGERING);
        bindings.push((crate::resolve::CARRIED_TRIGGERING.to_owned(), triggering));
    }
    // "That player" of the event that began it all, for an event of its own that is about no player.
    if cx.scope.cause.is_some() {
        let players = cx.scope.refs(&Ref::TriggeringPlayer)?;
        bindings.retain(|(name, _)| name != crate::resolve::CARRIED_PLAYER);
        if !players.is_empty() {
            bindings.push((crate::resolve::CARRIED_PLAYER.to_owned(), players));
        }
    }
    // The card the ability found again after its own event stays found (CR 400.7e): "when this creature dies, return it
    // to the battlefield at the beginning of the next end step". So does one the cost of an activated ability took.
    bindings.retain(|(name, _)| name != CLS2_FOUND);
    let left = |object: &crate::object::GameObject| object.counter() == source.counter + 1;
    if cx.scope.cls2_found_again(source).is_some()
        || (cx.scope.cause.is_none() && state.object(source.id).is_some_and(left))
    {
        bindings.push((CLS2_FOUND.to_owned(), vec![Target::Object(source)]));
    }
    // The counters the steps before put, so "for each counter put this way, remove one" reads them later (CR 603.7c).
    bindings.extend(super::r110_remove_put::r110_carried(cx.resolving));
    // The numbers `Let` kept travel as names too, so the trigger reads them as the setup fixed them.
    // They are this run's own: effects a replacement runs keep theirs apart from the resolution the event is in.
    bindings.extend(
        cx.resolving
            .lets
            .iter()
            .map(|(name, value)| (format!("{}{value}:{name}", crate::resolve::LET), Vec::new())),
    );
    Ok(Origin {
        source,
        snapshot,
        ability,
        from,
        bindings,
    })
}

/// Leaves out of every name what a step meant to put onto the battlefield and another effect put elsewhere ("exile it
/// instead"): "return it to its owner's hand at the beginning of the next end step" speaks of the permanent, which never
/// came to be (CR 603.7c, 614.6).
fn forget_what_never_entered(cx: &Cx<'_>, bindings: &mut [(String, Vec<Target>)]) {
    let Some(arrived) = cx.scope.bindings.get(crate::resolve::R4007_ARRIVED) else {
        return;
    };
    let never: Vec<Target> = (arrived.iter().copied())
        .filter(|target| {
            target.object().is_some_and(|named| {
                (cx.state().object(named.id)).is_some_and(|live| {
                    live.counter() == named.counter && live.zone() != Zone::Battlefield
                })
            })
        })
        .collect();
    if never.is_empty() {
        return;
    }
    for (_, targets) in bindings {
        targets.retain(|target| !never.contains(target));
    }
}

/// What this resolution calls `Triggering`, kept for the delayed ability (CR 603.7c): an object that left the battlefield
/// by the triggering event is the card it became ("return that card", CR 400.7), so it is found again only while it
/// stays where that event put it. Nothing for a resolution without a triggering event.
pub(super) fn carried_triggering(cx: &Cx<'_>) -> Result<Option<Vec<Target>>, ResolveError> {
    if cx.scope.cause.is_none() {
        return Ok(None);
    }
    let followed = cx.scope.followed_cards(&Ref::Triggering);
    let mut named: Vec<Target> = Vec::new();
    for subject in cx.scope.refs(&Ref::Triggering)? {
        let became = subject.object().and_then(|object| {
            followed
                .iter()
                .find(|card| card.id() == object.id)
                .map(|card| Target::Object(card.reference()))
        });
        named.push(became.unwrap_or(subject));
        // A merged permanent became more cards than one (CR 713.8c).
        let apart = subject.object().map(|object| cx.scope.apart_of(object));
        named.extend(
            apart
                .into_iter()
                .flatten()
                .map(|card| Target::Object(card.reference())),
        );
    }
    Ok(Some(named))
}

/// Sets the delayed trigger up with the names this resolution has bound so far, as they are now; it triggers on the
/// next event its pattern describes (`docs/cards-dsl.md`, Triggers, replacement and layers).
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let trigger = created(cx, effect)?;
    let mut events = Vec::new();
    if let Effect::DelayedTrigger {
        unless_paid: Some(price),
        ..
    } = effect
    {
        // Each player named may pay for all: the first payment calls the trigger off.
        let state = cx.state();
        for (payer, at) in cx.scope.players(&price.who)?.into_iter().zip(0u64..) {
            events.push(Event::RuleCreated {
                effect: Box::new(RuleEffect {
                    id: EffectId(state.next_effect + at),
                    rule: Rule::PayToCallOff {
                        cost: price.cost.rest().clone(),
                        trigger: trigger.id,
                    },
                    duration: Duration::Forever,
                    source: Some(cx.scope.source),
                    controller: payer,
                    turn: state.turn().number(),
                }),
            });
        }
    }
    events.insert(0, Event::DelayedTriggerCreated(Box::new(trigger)));
    Ok(Run::events(events))
}

/// The delayed trigger `effect` sets up.
fn created(cx: &Cx<'_>, effect: &Effect) -> Result<DelayedCreated, ResolveError> {
    let Effect::DelayedTrigger {
        intervening_if,
        when,
        once,
        this_turn,
        later_turn,
        until,
        targets,
        effects,
        unless_paid: _,
    } = effect
    else {
        return Err(wrong_effect("DelayedTrigger"));
    };
    let Origin {
        source,
        snapshot,
        ability,
        from,
        mut bindings,
    } = origin(cx)?;
    // The face it shows now: the same resolution may have turned it over first.
    let shown = cx
        .state()
        .object(source.id)
        .filter(|object| object.reference() == source);
    let snapshot = crate::snapshot::Snapshot {
        face: shown.map_or(snapshot.face, crate::object::GameObject::face),
        ..snapshot
    };
    // The delayed ability reads the targets of this resolution under the names they have in it. The resolution binds them
    // as its first step ends, so a trigger that step sets up takes them from here.
    if targets.is_empty() {
        for (name, chosen) in super::r370_bound::r370_shield_targets(cx)? {
            bindings.retain(|(bound, _)| *bound != name);
            bindings.push((name, chosen));
        }
    } else {
        bindings.retain(|(name, _)| !name.starts_with(crate::resolve::W7D_LEGAL));
    }
    forget_what_never_entered(cx, &mut bindings);
    let when = name_targets(cx, &super::clw_named_object::of(when), &mut bindings)?;
    // Its "if" names the targets of this resolution as they are now, as its event does.
    let intervening_if = intervening_if
        .as_ref()
        .map(|condition| name_targets(cx, condition, &mut bindings))
        .transpose()?;
    let when = r112_fix_chosen(cx, &when)?;
    let state = cx.state();
    // "That combat" is the combat phase added last, fixed as the trigger is set up.
    let when = match when {
        TriggerPattern::R110ThatCombatBegins(0) => {
            TriggerPattern::R110ThatCombatBegins(state.turn().r109_latest_mark())
        }
        other => other,
    };
    Ok(DelayedCreated {
        id: DelayedId(state.next_delayed),
        source,
        snapshot,
        controller: cx.controller(),
        ability,
        when,
        once: *once,
        this_turn: *this_turn,
        later_turn: *later_turn,
        until: until.clone(),
        // With targets of its own, `Target(i)` in its effects names them, not the targets of this resolution.
        effects: if targets.is_empty() {
            fixed_target_stats(cx, effects)?
        } else {
            effects.clone()
        },
        targets: targets.clone(),
        intervening_if,
        bindings,
        kept: kept(cx, effects),
        origin: from,
        shield: None,
    })
}

/// The trigger set up for `effects` on the next event `when` describes this turn, with the names bound so far.
pub(super) fn waiting(
    cx: &Cx<'_>,
    when: &TriggerPattern,
    effects: &[Effect],
) -> Result<DelayedCreated, ResolveError> {
    let effect = Effect::DelayedTrigger {
        when: when.clone(),
        once: true,
        this_turn: true,
        later_turn: false,
        until: None,
        targets: Vec::new(),
        effects: effects.to_vec(),
        intervening_if: None,
        unless_paid: None,
    };
    created(cx, &effect)
}

/// The spell whose resolution this is, as it is now, when the delayed ability copies it ("copy this spell", epic CR
/// 702.50a): the spell will have left the stack when the ability resolves. Nothing for an ability, or for effects that
/// do not copy it.
fn kept(cx: &Cx<'_>, effects: &[Effect]) -> Option<Box<KeptSpell>> {
    let copies_this = effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::CopySpell {
                what: Ref::This,
                ..
            }
        )
    });
    let spell = cx.state().object(cx.resolving.object())?;
    if !copies_this || spell.ability().is_some() {
        return None;
    }
    let mut choices = spell.choices().clone();
    choices.forget_cost_picks();
    let (definition, parts) = crate::copies::spell_values(spell);
    if !parts {
        choices.face = None;
    }
    Some(Box::new(KeptSpell {
        of: spell.reference(),
        definition: Arc::new(definition),
        choices,
    }))
}

/// The event pattern (or condition) with each `Target` it names replaced by a bound name that holds the targets as chosen now: the delayed
/// ability has no targets of its own, and "when that creature dies" must keep the creature the spell chose.
fn name_targets<T: serde::Serialize + serde::de::DeserializeOwned>(
    cx: &Cx<'_>,
    when: &T,
    bindings: &mut Vec<(String, Vec<Target>)>,
) -> Result<T, ResolveError> {
    let bad = |error: serde_json::Error| ResolveError::Invalid(format!("delayed event: {error}"));
    let mut tree = serde_json::to_value(when).map_err(bad)?;
    let mut named = Vec::new();
    rename_targets(&mut tree, &mut named);
    for index in named {
        if bindings.iter().any(|(name, _)| *name == target_name(index)) {
            continue;
        }
        let chosen = cx.scope.refs(&Ref::Target(index))?;
        bindings.push((target_name(index), chosen));
    }
    serde_json::from_value(tree).map_err(bad)
}

fn target_name(index: u8) -> String {
    format!("?target{index}")
}

fn rename_targets(tree: &mut serde_json::Value, named: &mut Vec<u8>) {
    match tree {
        serde_json::Value::Object(fields) => {
            let index = (fields.len() == 1)
                .then(|| fields.get("Target").and_then(serde_json::Value::as_u64))
                .flatten()
                .and_then(|index| u8::try_from(index).ok());
            if let Some(index) = index {
                if !named.contains(&index) {
                    named.push(index);
                }
                *tree = serde_json::json!({ "Bound": target_name(index) });
            } else {
                fields
                    .values_mut()
                    .for_each(|field| rename_targets(field, named));
            }
        }
        serde_json::Value::Array(items) => items
            .iter_mut()
            .for_each(|item| rename_targets(item, named)),
        _ => {}
    }
}

/// The delayed effects with every stat of a target of this resolution that is no permanent read now (CR 608.2h): the
/// delayed ability has no targets of its own, and "that spell's mana value" is the last known value of a spell this
/// resolution countered. A permanent is read as the delayed ability resolves, as it is then or as it last was.
fn fixed_target_stats(cx: &Cx<'_>, effects: &[Effect]) -> Result<Vec<Effect>, ResolveError> {
    let bad = |error: serde_json::Error| ResolveError::Invalid(format!("delayed effects: {error}"));
    let mut tree = serde_json::to_value(effects).map_err(bad)?;
    fix_stats(cx, &mut tree)?;
    serde_json::from_value(tree).map_err(bad)
}

/// Replaces each `{"Stat":{"of":{"Target":i},..}}` under `tree` with the number it reads now.
fn fix_stats(cx: &Cx<'_>, tree: &mut serde_json::Value) -> Result<(), ResolveError> {
    let is_target_stat = tree
        .get("Stat")
        .and_then(|stat| stat.get("of"))
        .is_some_and(|of| of.get("Target").is_some());
    if is_target_stat {
        let of = tree["Stat"]["of"]["Target"]
            .as_u64()
            .and_then(|index| u8::try_from(index).ok());
        if let Some(index) = of
            && cx
                .scope
                .live_objects(&Ref::Target(index))?
                .iter()
                .any(|object| object.zone() == crate::zones::Zone::Battlefield)
        {
            return Ok(());
        }
        let amount: Amount = serde_json::from_value(tree.clone())
            .map_err(|error| ResolveError::Invalid(format!("delayed stat: {error}")))?;
        *tree = serde_json::Value::from(cx.scope.amount(&amount)?);
        return Ok(());
    }
    match tree {
        serde_json::Value::Array(items) => {
            items.iter_mut().try_for_each(|item| fix_stats(cx, item))
        }
        serde_json::Value::Object(fields) => fields
            .values_mut()
            .try_for_each(|field| fix_stats(cx, field)),
        _ => Ok(()),
    }
}

/// The event pattern with each value the resolution chose under a name (`Pred::ChosenAs`) written in as the
/// characteristic it is: "a creature spell of that type" keeps the type noted now (CR 603.7c).
fn r112_fix_chosen(cx: &Cx<'_>, when: &TriggerPattern) -> Result<TriggerPattern, ResolveError> {
    let bad = |error: serde_json::Error| ResolveError::Invalid(format!("delayed event: {error}"));
    let mut tree = serde_json::to_value(when).map_err(bad)?;
    if !r112_names_chosen(&tree) {
        return Ok(when.clone());
    }
    r112_write_chosen(cx, &mut tree).map_err(bad)?;
    serde_json::from_value(tree).map_err(bad)
}

fn r112_names_chosen(tree: &serde_json::Value) -> bool {
    match tree {
        serde_json::Value::Object(fields) => {
            fields.contains_key("ChosenAs") || fields.values().any(r112_names_chosen)
        }
        serde_json::Value::Array(items) => items.iter().any(r112_names_chosen),
        _ => false,
    }
}

fn r112_write_chosen(cx: &Cx<'_>, tree: &mut serde_json::Value) -> Result<(), serde_json::Error> {
    use crate::object::Chosen;
    use mtg_cards::refs::Pred;
    match tree {
        serde_json::Value::Object(fields) => {
            let named = (fields.len() == 1)
                .then(|| fields.get("ChosenAs").and_then(serde_json::Value::as_str))
                .flatten()
                .map(str::to_owned);
            if let Some(name) = named {
                let fixed = match cx.scope.chosen_value(&name) {
                    Some(
                        Chosen::CreatureType(subtype)
                        | Chosen::LandType(subtype)
                        | Chosen::R6700PlaneswalkerType(subtype),
                    ) => Some(Pred::Subtype(subtype.clone())),
                    Some(Chosen::Color(color)) => Some(Pred::Color(*color)),
                    Some(Chosen::CardType(kind)) => Some(Pred::Type(*kind)),
                    _ => None,
                };
                if let Some(fixed) = fixed {
                    *tree = serde_json::to_value(fixed)?;
                }
                return Ok(());
            }
            for value in fields.values_mut() {
                r112_write_chosen(cx, value)?;
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                r112_write_chosen(cx, item)?;
            }
        }
        _ => {}
    }
    Ok(())
}
