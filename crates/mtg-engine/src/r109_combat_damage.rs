//! Combat damage beyond the usual recipients and assigner (CR 510.1): trample over planeswalkers (CR 702.19c), a division
//! among the defending player and their creatures, an unblocked attacker's damage to one of their creatures, the defending
//! player assigning it, and lethal damage that counts only when one source dealt it (CR 704.5g).

use mtg_cards::modify::CombatQuirk;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::{characteristics, controller_of, controller_of_object};
use crate::combat::{AttackTarget, Attacker, DamageTarget, defending_player};
use crate::damage::{
    DamagePass, Division, default_shares, defender_of, has_choice, lethal_for_excess, lethal_left,
    strike_power, usual_division,
};
use crate::decision::DamageOptions;
use crate::keywords::{self, DamageRules};
use crate::state::GameState;
use crate::zones::Zone;

/// Whether a combat rule of r109 is on the creature.
fn has(state: &GameState, id: ObjectId, quirk: &CombatQuirk) -> bool {
    state.rules().quirks.has(id, |q| q == quirk)
}

/// The creatures `player` controls now, in the order of the battlefield.
fn creatures_of(state: &GameState, player: PlayerId) -> Vec<ObjectId> {
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .filter(|object| controller_of_object(state, object) == player)
        .filter(|object| characteristics(state, object.id()).is_some_and(|c| c.is_creature()))
        .map(crate::object::GameObject::id)
        .collect()
}

/// The division the attacker's damage offers when a rule or keyword widens its recipients; `None` under the usual rules.
///
/// - Unblocked with "may assign its combat damage to a creature defending player controls": all of it to one of those
///   creatures, or all of it as usual.
/// - "Divided as you choose among defending player and/or any number of creatures they control": any division among them,
///   blocked or not; the planeswalker it attacks takes all of it or none, as it would unblocked.
/// - Trample over planeswalkers attacking a planeswalker: lethal damage to each blocker and to the planeswalker, and the
///   rest to that planeswalker's controller; what other attackers assign to it counts (CR 702.19c).
pub(crate) fn r109_options(
    state: &GameState,
    attacker: &Attacker,
    power: u32,
    rules: DamageRules,
    pass: DamagePass,
) -> Option<DamageOptions> {
    let id = attacker.object();
    if power == 0 {
        return None;
    }
    let defending = defending_player(state, attacker.target())?;
    let walker_attacked = match attacker.target() {
        AttackTarget::Planeswalker(walker) if !attacker.attacks_nothing() => Some(walker),
        _ => None,
    };
    let options = |blockers: Vec<ObjectId>, lethal: Vec<u32>, excess, whole| DamageOptions {
        attacker: id,
        power,
        blockers,
        excess,
        lethal,
        unblocked: false,
        whole,
    };
    if !attacker.blocked() && has(state, id, &CombatQuirk::R109UnblockedToCreature) {
        let creatures = creatures_of(state, defending);
        if !creatures.is_empty() {
            let excess = defender_of(attacker);
            return Some(DamageOptions {
                // With nothing left to attack, giving no creature damage deals none.
                unblocked: excess.is_none(),
                ..options(
                    creatures.clone(),
                    vec![0; creatures.len()],
                    excess,
                    creatures,
                )
            });
        }
    }
    if has(state, id, &CombatQuirk::R109AssignsAmongDefenders) {
        let mut recipients: Vec<ObjectId> = attacker.blockers().to_vec();
        for creature in creatures_of(state, defending) {
            if !recipients.contains(&creature) {
                recipients.push(creature);
            }
        }
        let mut whole = Vec::new();
        if let Some(walker) = walker_attacked
            && !recipients.contains(&walker)
        {
            recipients.push(walker);
            whole.push(walker);
        }
        let lethal = vec![0; recipients.len()];
        return Some(options(
            recipients,
            lethal,
            Some(DamageTarget::Player(defending)),
            whole,
        ));
    }
    // With its planeswalker gone the damage goes past the blockers to the player, all of it with none left (CR 702.19e).
    if rules.over_planeswalkers
        && let Some(player) = past_the_departed(state, attacker)
    {
        let blockers = attacker.blockers().to_vec();
        let lethal = blockers
            .iter()
            .map(|blocker| lethal_left(state, attacker, *blocker, rules.deathtouch, pass))
            .collect();
        return Some(options(
            blockers,
            lethal,
            Some(DamageTarget::Player(player)),
            Vec::new(),
        ));
    }
    if rules.over_planeswalkers
        && let Some(walker) = walker_attacked
        && !crate::battle::is_battle(state, walker)
    {
        let controller = controller_of(state, walker)?;
        let mut recipients: Vec<ObjectId> = if attacker.blocked() {
            attacker.blockers().to_vec()
        } else {
            Vec::new()
        };
        let mut lethal: Vec<u32> = recipients
            .iter()
            .map(|blocker| lethal_left(state, attacker, *blocker, rules.deathtouch, pass))
            .collect();
        recipients.push(walker);
        lethal.push(
            lethal_for_excess(state, walker, rules.deathtouch)
                .unwrap_or(0)
                .saturating_sub(others_assign(state, attacker, walker, pass)),
        );
        return Some(options(
            recipients,
            lethal,
            Some(DamageTarget::Player(controller)),
            Vec::new(),
        ));
    }
    None
}

/// The player the damage of `attacker` may go on to once the planeswalker it attacked has left; `None` while it attacks a
/// player, a battle or a planeswalker that is still there.
fn past_the_departed(state: &GameState, attacker: &Attacker) -> Option<PlayerId> {
    let AttackTarget::Planeswalker(left) = attacker.target() else {
        return None;
    };
    let battle = state
        .source_object(left)
        .is_some_and(|object| object.card().types.contains(&CardType::Battle));
    if battle || !attacker.attacks_nothing() {
        return None;
    }
    attacker.defender(state)
}

/// The damage the other attackers assign in the same step to the planeswalker `walker` that `attacker` attacks (CR
/// 702.19c). One with trample over planeswalkers that divides its damage later does not count: this division comes first.
fn others_assign(
    state: &GameState,
    attacker: &Attacker,
    walker: ObjectId,
    pass: DamagePass,
) -> u32 {
    let mut earlier = true;
    let mut sum = 0u32;
    for other in state.combat().attackers() {
        if other.object() == attacker.object() {
            earlier = false;
            continue;
        }
        if other.target() != AttackTarget::Planeswalker(walker) {
            continue;
        }
        let Some(power) = strike_power(state, other.object(), pass) else {
            continue;
        };
        let rules = keywords::damage_rules(state, other.object());
        let share = match &other.assignment {
            Some(recorded) if rules.over_planeswalkers => recorded
                .iter()
                .filter(|(given, _)| *given == walker)
                .fold(0u32, |sum, (_, n)| sum.saturating_add(*n)),
            None if rules.over_planeswalkers && !earlier => 0,
            _ => match usual_division(state, other, power, rules, pass) {
                Division::Fixed(shares) => shares
                    .iter()
                    .filter(|(to, _)| *to == DamageTarget::Object(walker))
                    .fold(0u32, |sum, (_, n)| sum.saturating_add(*n)),
                Division::Choose(_) => 0,
            },
        };
        sum = sum.saturating_add(share);
    }
    sum
}

/// The division of widened `options`: as recorded once divided, else a choice, or the only way when there is none.
pub(crate) fn r109_division(attacker: &Attacker, options: DamageOptions) -> Division {
    let Some(recorded) = &attacker.assignment else {
        return if has_choice(&options) {
            Division::Choose(options)
        } else {
            Division::Fixed(default_shares(&options))
        };
    };
    let mut shares: Vec<(DamageTarget, u32)> = options
        .blockers
        .iter()
        .map(|to| {
            let share = recorded
                .iter()
                .filter(|(given, _)| given == to)
                .fold(0u32, |sum, (_, n)| sum.saturating_add(*n));
            (DamageTarget::Object(*to), share)
        })
        .filter(|(_, share)| *share > 0)
        .collect();
    let assigned = shares
        .iter()
        .fold(0u32, |sum, (_, n)| sum.saturating_add(*n));
    if let Some(excess) = options.excess
        && options.power > assigned
    {
        shares.push((excess, options.power - assigned));
    }
    Division::Fixed(shares)
}

/// The player who assigns the attacker's combat damage in place of its controller: the one it attacks, under "Rather than
/// the attacking player, you assign the combat damage of each creature attacking you" (CR 510.1).
pub(crate) fn r109_divider(state: &GameState, attacker: &Attacker) -> Option<PlayerId> {
    if !has(state, attacker.object(), &CombatQuirk::R109DefenderAssigns) {
        return None;
    }
    defending_player(state, attacker.target())
}

/// The damage marked on `id` that counts as lethal: the most one source dealt when lethal damage destroys it only from a
/// single source, else all of it (`marked`).
pub fn r109_lethal_marked(state: &GameState, id: ObjectId, marked: u32) -> u32 {
    if !has(state, id, &CombatQuirk::R109LethalFromOneSource) {
        return marked;
    }
    state
        .object(id)
        .and_then(crate::object::GameObject::permanent)
        .map_or(0, crate::object::PermanentState::r109_most_from_one_source)
}
