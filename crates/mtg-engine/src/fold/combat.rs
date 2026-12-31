//! Folding combat events: declarations, damage assignment and damage.

use mtg_cards::value::{CounterKind, TallyEvent};
use mtg_core::card::CardType;

use super::{invalid, player_mut};
use crate::characteristics::characteristics;
use crate::choose::Target;
use crate::combat::{Attacker, CombatState, DamageForm, DamageTarget};
use crate::counters::{CountersChanged, change};
use crate::error::EngineError;
use crate::events::Event;
use crate::object::GameObject;
use crate::state::{CombatHit, GameState, Tally};
use crate::zones::Zone;

fn on_battlefield(state: &GameState, id: mtg_core::ids::ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|o| o.zone() == Zone::Battlefield)
}

/// A creature that was not declared as an attacker joins the attack, unblocked (CR 508.4).
pub(crate) fn join_attack(
    state: &mut GameState,
    object: mtg_core::ids::ObjectId,
    target: crate::combat::AttackTarget,
) -> Result<(), EngineError> {
    if !on_battlefield(state, object) || !state.combat.attackers_declared {
        return Err(invalid(
            "a creature joined an attack that was not under way",
        ));
    }
    state.combat.attackers.push(Attacker {
        object,
        target,
        blocked: false,
        blockers: Vec::new(),
        assignment: None,
        target_left: false,
    });
    crate::combat::rul5_note_attacked(state);
    Ok(())
}

/// Damage to a permanent: marked on a creature (CR 120.3e), taken off a planeswalker or a battle as that many counters
/// (CR 120.3c, 120.3h), both for one that is a creature too. A planeswalker or battle is told by the card it prints, so a creature
/// that takes damage never asks the layers.
fn damage_object(
    state: &mut GameState,
    (source, id): (mtg_core::ids::ObjectId, mtg_core::ids::ObjectId),
    amount: u32,
    deathtouch: bool,
    form: DamageForm,
) -> Result<(), EngineError> {
    // One that an effect made something else (Sarkhan, the Dragonspeaker as a Dragon) loses no counters.
    let is = |ty: CardType| {
        state
            .object(id)
            .is_some_and(|o| o.base_types().contains(ty))
            && characteristics(state, id).is_some_and(|c| c.types.contains(ty))
    };
    let (walker, battle) = (is(CardType::Planeswalker), is(CardType::Battle));
    let creature =
        !(walker || battle) || characteristics(state, id).is_some_and(|c| c.is_creature());
    // Any damage from a source with deathtouch marks a creature for destruction (CR 704.5h).
    let deathtouched =
        amount > 0 && deathtouch && characteristics(state, id).is_some_and(|c| c.is_creature());
    let keeps_last = walker && crate::r6700_flips::r6700_keeps_last_loyalty(state, id);
    let perm = state
        .objects
        .get_mut(&id)
        .and_then(|o| o.permanent.as_mut())
        .ok_or_else(|| invalid(format!("{id:?} cannot be dealt damage")))?;
    // Wither and infect: the damage to a creature is -1/-1 counters, not damage marked (CR 120.3d).
    let counters = creature && form.makes_counters();
    if creature {
        if !counters && form != DamageForm::CountersApart {
            perm.damage = perm.damage.saturating_add(amount);
            if amount > 0 {
                let from = perm.damage_by.entry(source).or_default();
                *from = from.saturating_add(amount);
            }
        }
        perm.deathtouched |= deathtouched;
    }
    // The damage dealt is all of it; the counters that go are as many as there are: loyalty for a planeswalker (CR
    // 120.3c) and defense for a battle (CR 120.3h).
    for (is, kind) in [
        (walker, CounterKind::Loyalty),
        (battle, CounterKind::defense()),
    ] {
        let held = perm.counters_of(&kind);
        let mut removed = if is { amount.min(held) } else { 0 };
        // "Instead all but one of those counters are removed" (Deification): only the result of the damage changes.
        if keeps_last && kind == CounterKind::Loyalty && removed > 0 && removed == held {
            removed -= 1;
        }
        if removed > 0 {
            let delta =
                -i32::try_from(removed).map_err(|_| invalid("too many counters removed"))?;
            change(&mut perm.counters, &kind, delta)?;
        }
    }
    if counters && amount > 0 {
        let on = state
            .object(id)
            .map(GameObject::reference)
            .ok_or_else(|| invalid(format!("{id:?} cannot be dealt damage")))?;
        crate::counters::fold(
            state,
            &CountersChanged {
                on: Target::Object(on),
                counter: CounterKind::MinusOneMinusOne,
                delta: i32::try_from(amount)
                    .map_err(|_| invalid("too much damage dealt as counters"))?,
            },
        )?;
    }
    if amount > 0 {
        let by = crate::characteristics::controller_of(state, source);
        if let Some(reference) = state.object(id).map(GameObject::reference) {
            state.tally_object(reference, by, Tally::Damaged);
        }
        crate::r6100_history::r6100_note_struck(state, source, id);
    }
    Ok(())
}

/// Damage to a player: life lost, or with infect poison counters instead (CR 120.3a, 120.3b), and the poison counters of toxic
/// (CR 702.164) on top; combat damage a commander deals counts toward commander damage (CR 903.10a).
fn damage_player(
    state: &mut GameState,
    source: mtg_core::ids::ObjectId,
    id: mtg_core::ids::PlayerId,
    (amount, form, toxic): (u32, DamageForm, u32),
) -> Result<(), EngineError> {
    let in_combat = crate::replace::in_combat_damage(state);
    let combat = state.commanders.any() && in_combat;
    if in_combat && amount > 0 {
        record_hit(state, source);
        tally(state, source, Tally::R6018HitPlayer);
    }
    let loses_life = form.life_lost(amount) > 0;
    // The damage is dealt in full; a life floor only changes the life lost (CR 120.3a, 614.1).
    let lost = if loses_life {
        let before = player_mut(state, id)?.life;
        let wanted = i32::try_from(form.life_lost(amount)).unwrap_or(i32::MAX);
        let wanted = match crate::rules::damage_life_floor(state, id, before) {
            Some(floor) => wanted.min(before.saturating_sub(floor)),
            _ => wanted,
        };
        crate::spotlight::graced_damage(state, source, id, wanted, before)
    } else {
        0
    };
    if amount > 0 {
        crate::r5522_history::r5522_note_hit(state, source, id, in_combat);
        state.tally_by(id, Tally::Hurt, amount);
        if in_combat {
            state.r379_combat_hurt(id);
        }
        let kind = if in_combat {
            Tally::E16aCombatHurt
        } else {
            Tally::E16aNoncombatHurt
        };
        state.tally_by(id, kind, amount);
        if lost > 0 {
            state.tally_loss(id, u32::try_from(lost).unwrap_or(0));
        }
    }
    let player = player_mut(state, id)?;
    player.life = player.life.saturating_sub(lost);
    super::share_life(state, id);
    let poison = match form {
        DamageForm::Infect => amount.saturating_add(toxic),
        _ => toxic,
    };
    if combat {
        state.commanders.dealt(source, id, amount);
    }
    if poison > 0 {
        crate::counters::fold(
            state,
            &CountersChanged {
                on: Target::Player(id),
                counter: CounterKind::Poison,
                delta: i32::try_from(poison).map_err(|_| invalid("too many poison counters"))?,
            },
        )?;
    }
    Ok(())
}

/// Notes that the creature `source` dealt combat damage to a player, with its controller and creature types as they are now
/// and whether it is a commander (prowl, CR 702.76a; freerunning, CR 702.173a).
fn record_hit(state: &mut GameState, source: mtg_core::ids::ObjectId) {
    let Some(controller) = crate::characteristics::controller_of(state, source) else {
        return;
    };
    let (types, every_type) = crate::characteristics::creature_types(state, source);
    let commander = state.is_commander(source);
    state.tallies.hits.push(CombatHit {
        controller,
        types,
        every_type,
        commander,
    });
}

/// Counts one more event of the kind for the object `id` (as it is now) this turn.
fn tally(state: &mut GameState, id: mtg_core::ids::ObjectId, kind: Tally) {
    if let Some(reference) = state.object(id).map(GameObject::reference) {
        state.tally_object(reference, None, kind);
    }
}

/// A permanent loses the damage marked on it and the mark of deathtouch.
fn remove_damage(
    state: &mut GameState,
    object: mtg_core::ids::ObjectId,
) -> Result<&mut crate::object::PermanentState, EngineError> {
    let perm = state
        .objects
        .get_mut(&object)
        .and_then(|o| o.permanent.as_mut())
        .ok_or_else(|| invalid(format!("{object:?} is not a permanent")))?;
    perm.damage = 0;
    perm.damage_by.clear();
    perm.deathtouched = false;
    Ok(perm)
}

#[allow(clippy::too_many_lines)]
pub(super) fn apply(state: &mut GameState, event: &Event) -> Result<(), EngineError> {
    match event {
        Event::AttackersChosen {
            player,
            attackers,
            exert,
            bands,
            r114_enlist,
        } => {
            if state.combat.attackers_declared
                || state
                    .combat
                    .attack_picks
                    .iter()
                    .any(|pick| pick.player == *player)
            {
                return Err(invalid(format!("{player:?} already chose their attacks")));
            }
            state
                .combat
                .attack_picks
                .push(crate::party_attacks::AttackPick {
                    player: *player,
                    attackers: attackers.clone(),
                    exert: exert.clone(),
                    r114_enlist: r114_enlist.clone(),
                    bands: bands.clone(),
                });
        }
        Event::AttackChoicesRefused { reason } => {
            state.combat.attack_picks.clear();
            state.combat.attack_refusals.push(reason.clone());
        }
        Event::FocusShifted { .. } => {}
        Event::R5081AttackersChosen { attackers, .. } => {
            if state.combat.attackers_declared || state.combat.r5081_chosen.is_some() {
                return Err(invalid("the attackers were already chosen"));
            }
            state.combat.r5081_chosen = Some(attackers.clone());
        }
        Event::AttackersDeclared { attackers, .. } => {
            state.combat.attack_picks.clear();
            if state.combat.attackers_declared {
                return Err(invalid("attackers were already declared"));
            }
            if let Some((bad, _)) = attackers.iter().find(|(o, _)| !on_battlefield(state, *o)) {
                return Err(invalid(format!(
                    "attacker {bad:?} is not on the battlefield"
                )));
            }
            crate::r5522_history::r5522_note_could_attack(state);
            let declared: Vec<mtg_core::ids::ObjectId> =
                attackers.iter().map(|(object, _)| *object).collect();
            crate::combat::p158_note_had_to_attack(state, &declared);
            state.combat.attackers = attackers
                .iter()
                .map(|(object, target)| Attacker {
                    object: *object,
                    target: *target,
                    blocked: false,
                    blockers: Vec::new(),
                    assignment: None,
                    target_left: false,
                })
                .collect();
            crate::combat::rul5_note_attacked(state);
            for (attacker, at) in attackers {
                tally(state, *attacker, Tally::Attacked);
                let controller = crate::characteristics::controller_of(state, *attacker);
                if let Some(controller) = controller {
                    state.tally(controller, Tally::Attackers);
                    crate::combat::r115_note_attack_power(state, controller, *attacker);
                }
                let against = match at {
                    crate::combat::AttackTarget::Player(player) => Target::Player(*player),
                    crate::combat::AttackTarget::Planeswalker(object) => {
                        match state.object(*object).map(GameObject::reference) {
                            Some(object) => Target::Object(object),
                            None => continue,
                        }
                    }
                };
                state.record(
                    TallyEvent::Attacked,
                    controller,
                    (*attacker, Some(against)),
                    1,
                );
            }
            state.combat.attackers_declared = true;
        }
        Event::BlockersDeclared { player, blocks } => {
            if state.combat.blockers_declared.contains(player) {
                return Err(invalid(format!("{player:?} already declared blockers")));
            }
            for (blocker, attacker) in blocks {
                if !on_battlefield(state, *blocker) {
                    return Err(invalid(format!(
                        "blocker {blocker:?} is not on the battlefield"
                    )));
                }
                let target = state
                    .combat
                    .attackers
                    .iter_mut()
                    .find(|a| a.object == *attacker)
                    .ok_or_else(|| invalid(format!("{attacker:?} is not attacking")))?;
                target.blockers.push(*blocker);
                target.blocked = true;
                state.combat.r6400_blocked_by.push((*attacker, *blocker));
                let blocked = state.object(*attacker).map(GameObject::reference);
                state.record(
                    TallyEvent::Blocked,
                    Some(*player),
                    (*blocker, blocked.map(Target::Object)),
                    1,
                );
            }
            state.combat.blockers_declared.push(*player);
        }
        Event::BandFormed { attackers, .. } => {
            let attacking = |id: &mtg_core::ids::ObjectId| {
                state.combat.attackers.iter().any(|a| a.object == *id)
            };
            if attackers.len() < 2 || !attackers.iter().all(attacking) {
                return Err(invalid("a band of creatures that are not attacking"));
            }
            if attackers
                .iter()
                .any(|id| state.combat.band_of(*id).is_some())
            {
                return Err(invalid("a creature in two bands"));
            }
            state.combat.bands.push(attackers.clone());
        }
        Event::DamageAssigned {
            attacker,
            assignment,
        } => {
            // A blocker that blocks several attackers divides its damage among them (CR 510.1d, 702.22k).
            let blocks = state
                .combat
                .attackers
                .iter()
                .any(|a| a.blockers.contains(attacker));
            if blocks {
                state
                    .combat
                    .blocker_assignments
                    .retain(|(blocker, _)| blocker != attacker);
                state
                    .combat
                    .blocker_assignments
                    .push((*attacker, assignment.clone()));
                return Ok(());
            }
            let target = state
                .combat
                .attackers
                .iter_mut()
                .find(|a| a.object == *attacker)
                .ok_or_else(|| invalid(format!("{attacker:?} is not attacking")))?;
            target.assignment = Some(assignment.clone());
        }
        Event::DamageDealt {
            source,
            target,
            amount,
            deathtouch,
            form,
            toxic,
            ..
        } => {
            if *amount > 0 {
                let combat = crate::replace::in_combat_damage(state);
                if let Some(permanent) = state
                    .objects
                    .get_mut(source)
                    .and_then(|object| object.permanent.as_mut())
                {
                    permanent.designations.dealt[0] = true;
                    permanent.designations.dealt[1] |= combat;
                }
            }
            let hit = match target {
                DamageTarget::Player(id) => {
                    damage_player(state, *source, *id, (*amount, *form, *toxic))?;
                    Target::Player(*id)
                }
                DamageTarget::Object(id) => {
                    // The excess is read before the damage is marked (CR 120.10); damage dealt at once after it reads
                    // the damage this event marks.
                    let excess = crate::damage::lethal_for_excess(state, *id, *deathtouch)
                        .map_or(0, |lethal| amount.saturating_sub(lethal));
                    let controller = crate::characteristics::controller_of(state, *id);
                    state.record(TallyEvent::DealtExcess, controller, (*id, None), excess);
                    if let Some(resolving) = state.resolving.as_mut().filter(|_| excess > 0) {
                        resolving.clexc_excess.push((*id, excess));
                    }
                    damage_object(state, (*source, *id), *amount, *deathtouch, *form)?;
                    if *amount > 0 {
                        state.note_damaged_by(*id, *source);
                    }
                    match state.object(*id).map(GameObject::reference) {
                        Some(object) => Target::Object(object),
                        None => return Ok(()),
                    }
                }
            };
            if let Some(resolving) = state.resolving.as_mut() {
                resolving.g10c_dealt = resolving.g10c_dealt.saturating_add(*amount);
                resolving.ce6_dealt.push((hit, *amount));
            }
            let dealer = crate::characteristics::controller_of(state, *source);
            state.record(TallyEvent::Damaged, dealer, (*source, Some(hit)), *amount);
            if !crate::replace::in_combat_damage(state) {
                let event = TallyEvent::R6100NoncombatDamaged;
                state.record(event, dealer, (*source, Some(hit)), *amount);
            }
        }
        Event::CombatEnded => state.combat = CombatState::default(),
        Event::JoinedAttack { object, target } => join_attack(state, *object, *target)?,
        Event::AttackRedirected { object, target } => {
            let attacker = state
                .combat
                .attackers
                .iter_mut()
                .find(|a| a.object == *object)
                .ok_or_else(|| invalid(format!("{object:?} is not attacking")))?;
            attacker.target = *target;
            attacker.target_left = false;
            crate::combat::rul5_note_attacked(state);
        }
        Event::RemovedFromCombat { object } => state.combat.remove_object(*object),
        Event::R6400Unblocked { attacker } => {
            let target = state
                .combat
                .attackers
                .iter_mut()
                .find(|a| a.object == *attacker)
                .ok_or_else(|| invalid(format!("{attacker:?} is not attacking")))?;
            if !target.blockers.is_empty() {
                return Err(invalid(format!(
                    "{attacker:?} is still blocked by a creature"
                )));
            }
            target.blocked = false;
        }
        Event::R115BlockMoved { blocker, from, to } => {
            if !on_battlefield(state, *blocker) {
                return Err(invalid(format!(
                    "blocker {blocker:?} is not on the battlefield"
                )));
            }
            if !state.combat.attackers.iter().any(|a| a.object == *to) {
                return Err(invalid(format!("{to:?} is not attacking")));
            }
            if let Some(from) = from {
                let old = state
                    .combat
                    .attackers
                    .iter_mut()
                    .find(|a| a.object == *from)
                    .filter(|a| a.blockers.contains(blocker))
                    .ok_or_else(|| invalid(format!("{blocker:?} is not blocking {from:?}")))?;
                old.blockers.retain(|b| b != blocker);
                if let Some(assignment) = &mut old.assignment {
                    assignment.retain(|(b, _)| b != blocker);
                }
                for (by, shares) in &mut state.combat.blocker_assignments {
                    if by == blocker {
                        shares.retain(|(attacker, _)| attacker != from);
                    }
                }
            }
            if let Some(target) = state.combat.attackers.iter_mut().find(|a| a.object == *to) {
                if !target.blockers.contains(blocker) {
                    target.blockers.push(*blocker);
                }
                target.blocked = true;
            }
            state.combat.r6400_blocked_by.push((*to, *blocker));
        }
        Event::R6400Blocks { blocker, attacker } => {
            if !on_battlefield(state, *blocker) {
                return Err(invalid(format!(
                    "blocker {blocker:?} is not on the battlefield"
                )));
            }
            let player = crate::characteristics::controller_of(state, *blocker);
            let target = state
                .combat
                .attackers
                .iter_mut()
                .find(|a| a.object == *attacker)
                .ok_or_else(|| invalid(format!("{attacker:?} is not attacking")))?;
            if !target.blockers.contains(blocker) {
                target.blockers.push(*blocker);
            }
            target.blocked = true;
            state.combat.r6400_blocked_by.push((*attacker, *blocker));
            let blocked = state.object(*attacker).map(GameObject::reference);
            state.record(
                TallyEvent::Blocked,
                player,
                (*blocker, blocked.map(Target::Object)),
                1,
            );
        }
        Event::AttackersBlocked { attackers } => {
            for attacker in attackers {
                let target = state
                    .combat
                    .attackers
                    .iter_mut()
                    .find(|a| a.object == *attacker)
                    .ok_or_else(|| invalid(format!("{attacker:?} is not attacking")))?;
                target.blocked = true;
            }
        }
        Event::Regenerated { object, .. } => {
            if let Some(controller) = crate::characteristics::controller_of(state, *object) {
                state.log_event(
                    mtg_cards::value::TallyEvent::Regenerated,
                    controller,
                    *object,
                );
            }
            remove_damage(state, *object)?.tapped = true;
            state.combat.remove_object(*object);
        }
        Event::DamageRemoved { object } => {
            remove_damage(state, *object)?;
        }
        Event::DamageCleared => {
            for object in state.objects.values_mut() {
                if let Some(perm) = &mut object.permanent {
                    perm.damage = 0;
                    perm.damage_by.clear();
                    perm.deathtouched = false;
                }
            }
        }
        other => return Err(invalid(format!("not a combat event: {other:?}"))),
    }
    Ok(())
}
