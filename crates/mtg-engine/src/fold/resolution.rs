//! Folding abilities on the stack and the journal of a resolution.

use std::sync::Arc;

use mtg_cards::ability::{Ability, Limit};
use mtg_cards::effect::Effect;
use mtg_core::ids::ObjectId;

use super::zones::move_object;
use super::{invalid, priority_to_active, reset_passes};
use crate::abilities::{AbilityObject, AbilityRef, PutOnStack};
use crate::ability_reader;
use crate::choose::Target;
use crate::error::EngineError;
use crate::events::{Event, ResolutionOutcome};
use crate::object::{GameObject, ObjectKind};
use crate::resolve::{Bindings, Resolving};
use crate::state::{GameState, Tally};
use crate::zones::{Placement, Zone};

pub(super) fn apply(state: &mut GameState, event: &Event) -> Result<(), EngineError> {
    match event {
        Event::AbilityPutOnStack(put) => put_on_stack(state, put),
        Event::AbilityActivated {
            player,
            source,
            ability,
            origin,
        } => {
            *state
                .tallies
                .activated
                .entry((*source, *origin, *ability))
                .or_insert(0) += 1;
            let Some(object) = state.source_object(source.id) else {
                return Err(invalid(format!(
                    "{source:?} activated an ability and is gone"
                )));
            };
            if object.counter() != source.counter {
                // A cost moved the source (sacrificed it): the new object cannot use the ability again, and the ability
                // goes on the stack with the rules of the snapshot.
                return Ok(());
            }
            let address = AbilityRef {
                object: source.id,
                ability: *ability,
                source: *origin,
            };
            let Some(rules) = ability_reader::ability(state, address) else {
                // A cost moved the permanent whose static ability gave the ability, which reads as another card now: the
                // ability goes on the stack with the rules of what the cost kept, as for a moved source.
                if crate::r60310_granter::r60310_gone(state, address) {
                    return Ok(());
                }
                return Err(invalid(format!("{source:?} has no ability {ability}")));
            };
            if let Ability::Activated {
                limit: Some(limit), ..
            } = &*rules
                && !match crate::r4701_boast::r4701_boast_most(state, source.id, &rules) {
                    Some(most) => state.r4701_spend_boast(most, *source, *origin, *ability),
                    None => state.spend_limit(*limit, *source, *origin, *ability),
                }
                // An exhaust ability activated again under Elvish Refueler finds its use spent already.
                && crate::rules::r6007_limit_holds(state, *player, *limit)
            {
                return Err(invalid(format!(
                    "ability {ability} of {source:?} was already used"
                )));
            }
            // A planeswalker has one loyalty ability activated each turn, whichever it is, or two under a rule that
            // allows it (CR 606.3).
            if matches!(&*rules, Ability::Loyalty { .. }) {
                let printed = origin.is_printed().then_some(*ability);
                if state.r6603_loyalty_spent_by(*source, printed) {
                    return Err(invalid(format!(
                        "a loyalty ability of {source:?} was already activated this turn"
                    )));
                }
                *state.loyalty_used.entry(*source).or_insert(0) += 1;
            }
            Ok(())
        }
        Event::ResolutionBegan { object } => begin(state, *object),
        Event::ChoiceMade { player, choice }
            if state.resolving.is_none() && crate::un33_attractions::r706_visiting(state) =>
        {
            crate::un33_attractions::r706_fold_answer(state, *player, choice)?;
            Ok(())
        }
        Event::ChoiceMade { player, choice } => {
            resolving_mut(state)?
                .journal
                .push((*player, choice.clone()));
            Ok(())
        }
        Event::PilesReopened { stand, .. } => {
            resolving_mut(state)?
                .journal
                .truncate(usize::try_from(*stand).unwrap_or(usize::MAX));
            Ok(())
        }
        Event::StepDone {
            position,
            bound,
            snapshots,
            ..
        } => fold_step_done(state, position, bound, snapshots),
        Event::R115Continued {
            source,
            controller,
            effects,
            position,
            bound,
            snapshots,
        } => crate::resolve::r115_continued::r115_hang(
            resolving_mut(state)?,
            (*source, *controller),
            effects,
            position,
            bound,
            snapshots,
        )
        .map_err(invalid),
        Event::ResolutionEnded { object, outcome } => end(state, *object, *outcome),
        other => Err(invalid(format!("not a resolution event: {other:?}"))),
    }
}

/// Folds a finished step where it was done: in the pass of a player, in an ability continued, or in the resolution.
fn fold_step_done(
    state: &mut GameState,
    position: &[usize],
    bound: &[(String, Vec<Target>)],
    snapshots: &[crate::snapshot::Snapshot],
) -> Result<(), EngineError> {
    spend_when_done(state, bound);
    let resolving = resolving_mut(state)?;
    if crate::resolve::cle2_passes::fold_step(resolving, position, bound, snapshots)
        .map_err(invalid)?
    {
        return Ok(());
    }
    if crate::resolve::r115_continued::r115_step_done(resolving, position, bound, snapshots)
        .map_err(invalid)?
    {
        return Ok(());
    }
    step_done(resolving, position, bound, snapshots).map_err(invalid)?;
    for (name, _) in bound {
        if let Some(asked) = name.strip_prefix(crate::resolve::EXCESS) {
            let (kept, dealt) = excess_dealt(resolving, asked)
                .ok_or_else(|| invalid(format!("`{name}` names no excess damage")))?;
            resolving.lets.retain(|(old, _)| *old != kept);
            resolving.lets.push((kept, dealt));
        }
    }
    Ok(())
}

/// The name `asked` keeps and the excess damage dealt to its objects since the step began
/// (`<entries before the step>:<objects, by commas>:<name>`).
fn excess_dealt(resolving: &Resolving, asked: &str) -> Option<(String, i64)> {
    let (before, rest) = asked.split_once(':')?;
    let (to, name) = rest.split_once(':')?;
    let to: Vec<&str> = to.split(',').collect();
    let dealt = resolving.clexc_excess.iter().skip(before.parse().ok()?);
    let dealt = dealt.filter(|(id, _)| to.contains(&id.0.to_string().as_str()));
    Some((
        name.to_owned(),
        dealt.map(|(_, over)| i64::from(*over)).sum(),
    ))
}

/// Folds a finished step into `resolving`: the next position, the names it bound and the objects it moved away; the
/// journal of the step is cleared. The inline runner of replacement effects folds its steps the same way.
pub(crate) fn step_done(
    resolving: &mut Resolving,
    position: &[usize],
    bound: &[(String, Vec<Target>)],
    snapshots: &[crate::snapshot::Snapshot],
) -> Result<(), String> {
    resolving.position = position.to_vec();
    for (name, targets) in bound {
        // A repeat frees the names its body bound before its next pass, so they may be bound again.
        if let Some(cleared) = name.strip_prefix(crate::resolve::CLEAR) {
            resolving.bindings.remove(cleared);
            continue;
        }
        // What a resolution makes of the damage once it is dealt; a run inside another event keeps what was foreseen.
        if name.starts_with(crate::resolve::EXCESS) {
            continue;
        }
        if let Some(kept) = name.strip_prefix(crate::resolve::LET) {
            let (value, kept) = kept
                .split_once(':')
                .and_then(|(value, kept)| Some((value.parse::<i64>().ok()?, kept)))
                .ok_or_else(|| format!("`{name}` names no kept number"))?;
            resolving.lets.retain(|(old, _)| old != kept);
            resolving.lets.push((kept.to_owned(), value));
            continue;
        }
        if let Some(value) = name.strip_prefix(crate::resolve::CHOSEN_VALUE) {
            let (key, json) = value
                .split_once('\t')
                .ok_or_else(|| format!("`{name}` names no chosen value"))?;
            let chosen = serde_json::from_str(json)
                .map_err(|_| format!("`{name}` names no chosen value"))?;
            resolving.chosen.insert(key.to_owned(), chosen);
            continue;
        }
        if let Some(x) = name.strip_prefix(crate::resolve::W6C_PAID_X) {
            let x = x.parse().map_err(|_| format!("`{name}` names no paid X"))?;
            resolving.w6c_paid_x = Some(x);
            continue;
        }
        if let Some(old) = resolving.bindings.insert(name.clone(), targets.clone())
            // Each payment of the resolution binds what it took anew; "if they do" reads the latest one.
            && name != crate::resolve::R5520_PAID
            && !renews(&old, targets)
            && !grows(&old, targets)
        {
            return Err(format!("`{name}` was bound twice"));
        }
    }
    resolving.snapshots.extend(snapshots.iter().cloned());
    resolving.journal.clear();
    Ok(())
}

/// Whether `new` is `old` with more after it: an adding bind (`Effect::Bind` with `adds`) grows its name.
fn grows(old: &[Target], new: &[Target]) -> bool {
    new.len() > old.len() && new.starts_with(old)
}

/// Whether `new` names the same things as `old` with the objects that have moved on since: the only way a name is bound
/// again, when the step that moved its cards onto the battlefield names the new objects (CR 400.7).
fn renews(old: &[Target], new: &[Target]) -> bool {
    old.len() == new.len()
        && old != new
        && old.iter().zip(new).all(|pair| match pair {
            (Target::Object(old), Target::Object(new)) => {
                old.id == new.id && old.counter <= new.counter
            }
            (old, new) => old == new,
        })
}

/// "Do this only once each turn": the limit of the resolving triggered ability is spent when its first step, a choice,
/// was done; one that offers mana alone waits for the mana ([`spend_on_mana`]).
fn spend_when_done(state: &mut GameState, bound: &[(String, Vec<Target>)]) {
    if bound.is_empty() {
        return;
    }
    let done = |rules: &Ability| {
        let first = clj3_cast_named(rules)
            .unwrap_or_else(|| crate::resolve::first_step_done(rules.effects()));
        !offers_mana(rules)
            && bound
                .iter()
                .any(|(name, who)| *name == first && !who.is_empty())
    };
    spend_if(state, done);
}

/// "If you haven't added mana with this ability this turn": the limit of the resolving triggered ability is spent by the
/// mana it adds, so an offer of no mana leaves it.
pub(super) fn spend_on_mana(state: &mut GameState) {
    spend_if(state, offers_mana);
}

/// The name of the spell of an ability that offers a cast: the cast is what is done, not the yes to it, so a yes to a
/// spell that can't be paid leaves the limit (CR 603.2h).
fn clj3_cast_named(rules: &Ability) -> Option<String> {
    let [Effect::May { effects, .. }, ..] = rules.effects() else {
        return None;
    };
    let Some(Effect::CastFromZone { bind, .. }) = effects.first() else {
        return None;
    };
    bind.clone()
}

/// Whether the ability is an offer of mana and nothing else.
fn offers_mana(rules: &Ability) -> bool {
    matches!(rules.effects(), [Effect::May { effects, .. }]
        if effects.iter().all(|step| matches!(step, Effect::AddMana { .. })))
}

/// Spends the limit "do this only once each turn" of the resolving triggered ability when its rules are `done`.
fn spend_if(state: &mut GameState, done: impl Fn(&Ability) -> bool) {
    let Some(ability) = state
        .resolving
        .as_ref()
        .and_then(|resolving| state.objects.get(&resolving.object))
        .and_then(|object| object.ability())
    else {
        return;
    };
    let counted = matches!(
        ability.rules(),
        Ability::Triggered {
            limit: Some(Limit::OncePerTurnDone),
            ..
        }
    );
    let key = (ability.source(), ability.origin(), ability.index());
    if counted && done(ability.rules()) {
        state.spend_limit(Limit::OncePerTurnDone, key.0, key.1, key.2);
    }
}

fn resolving_mut(state: &mut GameState) -> Result<&mut Resolving, EngineError> {
    state
        .resolving
        .as_mut()
        .ok_or_else(|| invalid("nothing is resolving"))
}

fn put_on_stack(state: &mut GameState, put: &PutOnStack) -> Result<(), EngineError> {
    let id = put.object;
    if state.objects.contains_key(&id) {
        return Err(invalid(format!("{id:?} already exists")));
    }
    for target in put.choices.targeted_objects() {
        state.tally_object(target, Some(put.controller), Tally::Targeted);
    }
    if put.cause.is_none() {
        state.clread25_record_activated(put);
        // Each object an activated ability targets, as it is now, for "the first activated ability ... that targets".
        for target in put.choices.targeted_objects() {
            state.record(
                mtg_cards::value::TallyEvent::R6024ActivatedTargeting,
                Some(put.controller),
                (target.id, None),
                1,
            );
        }
    }
    // The modes this ability chose are kept for the turn ("choose one that hasn't been chosen this turn").
    for mode in &put.choices.modes {
        state
            .tallies
            .modes
            .insert((put.source, put.origin, put.ability, *mode));
    }
    state.rng_index += u64::from(put.choices.random_modes) + u64::from(put.choices.random_targets);
    let source = put.source;
    // A triggered ability leaves the queue as it goes on the stack and takes what waited with it: the rules of a
    // delayed trigger and the names it captured.
    let (rules, bindings, attached) = if put.cause.is_some() {
        let waiting = crate::triggers::take(state, put)?;
        let waiting = Arc::unwrap_or_clone(waiting);
        (waiting.rules, waiting.bindings, waiting.left)
    } else {
        if state.source_object(source.id).is_none() {
            return Err(invalid(format!(
                "the source {source:?} of an ability is gone"
            )));
        }
        let address = AbilityRef {
            object: source.id,
            ability: put.ability,
            source: put.origin,
        };
        let rules = crate::text_change::clj4b_as_changed(state, address, put.as_it_was())
            .ok_or_else(|| invalid(format!("{source:?} has no ability {}", put.ability)))?;
        if let Some(kind) =
            crate::activation_kind::specific_as_it_was(state, address, &rules, put.as_it_was())
        {
            state.record(
                mtg_cards::value::TallyEvent::KindActivated(kind),
                Some(put.controller),
                (source.id, None),
                1,
            );
        }
        crate::r110_cost_taps::r110_record_cost_taps(state, put, &rules);
        (rules, Bindings::new(), Vec::new())
    };
    c11d_keep_modes(state, put, &rules);
    let card = state
        .source_object(source.id)
        .ok_or_else(|| invalid(format!("the source {source:?} of an ability is gone")))?;
    let host_then = crate::last_seen::host_named(state, &rules, &put.snapshot);
    let object = GameObject::on_stack(
        id,
        put.controller,
        card,
        put.choices.clone(),
        AbilityObject {
            host_then,
            source,
            clj3_face: put.snapshot.face,
            snapshot: put.snapshot.clone(),
            attached,
            index: put.ability,
            origin: put.origin,
            rules,
            cause: put.cause.clone(),
            delayed: put.delayed,
            bindings,
        },
    );
    state.objects.insert(id, object);
    state.zones.insert(Zone::Stack, id, Placement::Top);
    state.next_object = state.next_object.max(id.get() + 1);
    crate::rf1a_aimed::note(state, id);
    reset_passes(state);
    Ok(())
}

/// The modes an ability that chooses a mode not yet chosen chose are kept for the rest of the game ("choose one that
/// hasn't been chosen").
fn c11d_keep_modes(state: &mut GameState, put: &PutOnStack, rules: &Ability) {
    if crate::choose::modal_of(rules)
        .is_some_and(|modal| modal.once == crate::choose::C11dOnce::Ever)
    {
        for mode in &put.choices.modes {
            state
                .modes_ever
                .insert((put.source, put.origin, put.ability, *mode));
        }
    }
}

fn begin(state: &mut GameState, id: ObjectId) -> Result<(), EngineError> {
    if state.resolving.is_some() {
        return Err(invalid("another spell or ability is already resolving"));
    }
    if state.zones.get(Zone::Stack).last() != Some(&id) {
        return Err(invalid(format!("{id:?} is not the top of the stack")));
    }
    let mut resolving = Resolving::begin(id);
    let spell = state.objects.get(&id).filter(|o| o.ability().is_none());
    resolving.clw_controller = spell.map(crate::object::GameObject::controller);
    // A delayed trigger starts with the names the resolution that set it up had bound.
    if let Some(ability) = state.objects.get(&id).and_then(|o| o.ability()) {
        resolving.bindings.clone_from(ability.bindings());
        // The numbers the setup kept come as `~let:<number>:<name>` names: they are kept numbers again.
        let kept: Vec<String> = resolving
            .bindings
            .keys()
            .filter(|name| name.starts_with(crate::resolve::LET))
            .cloned()
            .collect();
        for name in kept {
            resolving.bindings.remove(&name);
            let parsed = name
                .strip_prefix(crate::resolve::LET)
                .and_then(|rest| rest.split_once(':'))
                .and_then(|(value, kept)| Some((kept.to_owned(), value.parse::<i64>().ok()?)));
            resolving.lets.extend(parsed);
        }
    }
    let counted = state
        .objects
        .get(&id)
        .and_then(|o| o.ability())
        .map(|ability| (ability.source(), ability.origin(), ability.index()));
    if let Some((source, origin, index)) = counted {
        state.count_resolution(source, origin, index);
    }
    state.resolving = Some(resolving);
    Ok(())
}

/// Takes the object off the stack. An ability ceases to exist (CR 113.7a); a spell that resolved is moved by
/// `SpellResolved`, which follows, and a spell that did not goes to its owner's graveyard.
fn end(state: &mut GameState, id: ObjectId, outcome: ResolutionOutcome) -> Result<(), EngineError> {
    // A copy of a spell that a replacement effect sent elsewhere (Rest in Peace) ceased to exist with that move, so its
    // end finds it apart from the game (CR 111.7, 707.10a).
    let (kind, owner, zone) = state
        .objects
        .get(&id)
        .or_else(|| state.ceased.get(&id))
        .map(|o| (o.kind, o.owner, o.zone))
        .ok_or_else(|| invalid(format!("unknown object {id:?}")))?;
    // A spell that a replacement effect sent elsewhere (exile instead of the graveyard, or the battlefield of the player
    // who countered it: Desertion) is off the stack already.
    let on_stack = state.zones.get(Zone::Stack).contains(&id);
    let resolving_it = state.resolving.as_ref().is_some_and(|r| r.object == id);
    // A spell that put itself onto the battlefield as it resolved ("exile it, then put it onto the battlefield
    // transformed") left the stack by its own effect.
    let elsewhere_ok = zone != Zone::Battlefield
        || (outcome == ResolutionOutcome::Countered && state.r6703_countered_in == Some(id))
        || (outcome == ResolutionOutcome::Resolved && resolving_it);
    if state.r6703_countered_in == Some(id) {
        state.r6703_countered_in = None;
    }
    if !on_stack && (kind == ObjectKind::Ability || !elsewhere_ok) {
        return Err(invalid(format!("{id:?} is not on the stack")));
    }
    if !resolving_it && outcome != ResolutionOutcome::Countered {
        return Err(invalid(format!("{id:?} is not resolving")));
    }
    if resolving_it {
        state.resolving = None;
        if !on_stack && let Some(card) = state.objects.get_mut(&id) {
            card.choices = crate::choose::Choices::default();
        }
        crate::rules::cle2_end_counter_shields(state);
    }
    let keeps = crate::r281_mana_at_priority::r281_keeps_priority(state, id);
    match (kind, outcome) {
        (ObjectKind::Ability, _) => {
            state.r288_resolved_chapter = state
                .objects
                .get(&id)
                .and_then(GameObject::ability)
                .filter(|_| outcome == ResolutionOutcome::Resolved && resolving_it)
                .and_then(|put| {
                    crate::saga::r288_chapter_number(put.rules()).map(|n| (id, put.source(), n))
                });
            crate::copies::keep_left_ability(state, id);
            state.objects.remove(&id);
            state.zones.remove(Zone::Stack, id);
        }
        // `SpellResolved` follows and moves it; the active player receives priority even when a replacement effect
        // sends it elsewhere instead (CR 117.3b, 608.2n).
        (_, ResolutionOutcome::Resolved) => {}
        (
            _,
            ResolutionOutcome::Fizzled | ResolutionOutcome::Countered | ResolutionOutcome::Lapsed,
        ) => {
            if on_stack {
                move_object(state, id, Zone::Graveyard(owner), Placement::Top)?;
            }
        }
    }
    match keeps {
        // The player who activated a mana ability receives priority again (CR 117.3c).
        Some(holder) if !state.turn.ending => {
            state.priority = Some(crate::priority::PriorityState {
                holder,
                passed: std::collections::BTreeSet::default(),
            });
        }
        _ => priority_to_active(state),
    }
    Ok(())
}
