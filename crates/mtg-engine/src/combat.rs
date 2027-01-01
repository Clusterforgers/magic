//! Combat state and the legality of attacks and blocks.

use std::collections::{BTreeMap, BTreeSet};

use mtg_cards::modify::Blocking;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use serde::{Deserialize, Serialize};

use crate::attack_tax;
use crate::characteristics::{
    BlockSide, blocker_limits, cant_attack, cant_attack_at, cant_be_blocked_between, cant_block,
    cant_block_between, characteristics, controller_of, goaded_by,
};
use crate::choose::Target;
pub use crate::combat_quirks::attacks_despite_defender;
use crate::combat_quirks::{
    blocks_while_tapped, cant_attack_alone, cant_block_alone, must_be_blocked, provoked_attackers,
};
use crate::decision::{AttackOptions, AttackerOption, BlockOptions, BlockerOption};
use crate::error::IllegalAnswer;
use crate::events::Event;
use crate::keywords;
use crate::object::{GameObject, ObjectRef};
use crate::rules::{
    attack_limit, block_limit, must_attack, must_attack_players, must_block, w10a_attack_limits_at,
};
use crate::state::GameState;
use crate::w8a_declaration_limits::w8a_check_limit;
use crate::w10a_attack_limits_at::w10a_check_limits_at;
use crate::w14c_block_capacity::{w14c_check_pairs, w14c_distinct_blockers, w14c_extra_blocks};
use crate::zones::Zone;

/// What an attacking creature is attacking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum AttackTarget {
    /// A player.
    Player(PlayerId),
    /// A planeswalker, or a battle its protector defends (CR 506.2): the permanent attacked, told apart by its type.
    Planeswalker(ObjectId),
}

impl AttackTarget {
    /// The player attacked; nobody when a planeswalker or a battle is (CR 508.6).
    pub(crate) const fn player(self) -> Option<PlayerId> {
        match self {
            AttackTarget::Player(player) => Some(player),
            AttackTarget::Planeswalker(_) => None,
        }
    }

    /// The player or permanent attacked as what an answer names.
    pub(crate) fn named(self, state: &GameState) -> Target {
        match self {
            AttackTarget::Player(seat) => Target::Player(seat),
            AttackTarget::Planeswalker(id) => Target::Object(
                state
                    .object(id)
                    .map_or(ObjectRef { id, counter: 0 }, GameObject::reference),
            ),
        }
    }
}

/// Who or what receives damage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DamageTarget {
    /// A player's life total.
    Player(PlayerId),
    /// A permanent on the battlefield.
    Object(ObjectId),
}

/// What a damage source's keywords make of the damage it deals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum DamageForm {
    /// Damage marked on a creature, life lost by a player.
    #[default]
    Normal,
    /// Wither (CR 702.80): -1/-1 counters on a creature; a player loses life as usual.
    Wither,
    /// Infect (CR 702.90): -1/-1 counters on a creature, poison counters for a player.
    Infect,
    /// Damage to a player who loses no life from damage (Archon of Coronation): dealt, but no life is lost.
    NoLifeLoss,
    /// Damage to a player who loses this many times as much life as the damage dealt (Bloodletter of Aclazotz).
    LossTimes(u32),
    /// Damage whose whole result is counters, put by the event after it in the batch (`Event::CountersChanged`): infect,
    /// and wither on a creature.
    CountersApart,
}

impl DamageForm {
    /// Whether the damage is plain damage (serialization leaves it out).
    #[must_use]
    pub const fn is_normal(&self) -> bool {
        matches!(self, DamageForm::Normal)
    }

    /// Whether a creature it hurts gets -1/-1 counters and no marked damage.
    #[must_use]
    pub const fn makes_counters(self) -> bool {
        matches!(self, DamageForm::Wither | DamageForm::Infect)
    }

    /// The life a player dealt `amount` damage of this form loses (CR 120.3a, 120.3b).
    #[must_use]
    pub const fn life_lost(self, amount: u32) -> u32 {
        match self {
            DamageForm::Infect | DamageForm::NoLifeLoss | DamageForm::CountersApart => 0,
            DamageForm::LossTimes(times) => amount.saturating_mul(times),
            DamageForm::Normal | DamageForm::Wither => amount,
        }
    }
}

/// What an attack declaration names besides the attackers: the creatures exerted (CR 701.43) and the bands (CR 702.22c).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct AttackExtras {
    /// The attackers exerted.
    pub(crate) exert: Vec<ObjectId>,
    /// The bands, each of two or more attackers.
    pub(crate) bands: Vec<Vec<ObjectId>>,
    /// The creatures attackers enlist, each (attacker, creature tapped).
    pub(crate) r114_enlist: Vec<(ObjectId, ObjectId)>,
}

/// An attacking creature and its blockers.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Attacker {
    pub(crate) object: ObjectId,
    pub(crate) target: AttackTarget,
    pub(crate) blocked: bool,
    pub(crate) blockers: Vec<ObjectId>,
    pub(crate) assignment: Option<Vec<(ObjectId, u32)>>,
    /// What it attacks is gone, a planeswalker or a player who left the game: it goes on attacking, aimed at nothing
    /// (CR 506.4c, 800.4e).
    pub(crate) target_left: bool,
}

impl Attacker {
    /// Whether what it attacks is gone: it is still an attacking creature, deals no combat damage to that player or
    /// planeswalker and is not redirected (CR 506.4c).
    pub const fn attacks_nothing(&self) -> bool {
        self.target_left
    }

    /// The player who may block it: whoever it attacks, or controls the planeswalker it attacks. Once that planeswalker
    /// has left, the one opponent of a two-player game still may (CR 506.4c); with more players each blocks only what
    /// attacks them or theirs (CR 802.4a), so nobody does.
    pub fn defender(&self, state: &GameState) -> Option<PlayerId> {
        if self.target_left {
            let own = controller_of(state, self.object)?;
            match state.players() {
                [one, other] => Some(if one.id() == own {
                    other.id()
                } else {
                    one.id()
                }),
                _ => None,
            }
        } else {
            defending_player(state, self.target)
        }
    }

    /// The attacking creature.
    pub const fn object(&self) -> ObjectId {
        self.object
    }

    /// What it attacks.
    pub const fn target(&self) -> AttackTarget {
        self.target
    }

    /// Whether it was blocked (it stays blocked even if every blocker leaves).
    pub const fn blocked(&self) -> bool {
        self.blocked
    }

    /// The planeswalker or battle it attacks, while that is there to be attacked.
    fn rul5_permanent_attacked(&self) -> Option<ObjectId> {
        match self.target {
            AttackTarget::Planeswalker(id) if !self.target_left => Some(id),
            _ => None,
        }
    }

    /// Creatures currently blocking it.
    pub fn blockers(&self) -> &[ObjectId] {
        &self.blockers
    }
}

/// The combat in progress this turn.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct CombatState {
    pub(crate) attackers: Vec<Attacker>,
    pub(crate) attackers_declared: bool,
    pub(crate) blockers_declared: Vec<PlayerId>,
    /// The creatures that left combat this turn and what each was attacking, for an ability that takes the place of one.
    pub(crate) left: Vec<(ObjectId, AttackTarget)>,
    /// The bands of attackers (CR 702.22c), each of the members still attacking.
    pub(crate) bands: Vec<Vec<ObjectId>>,
    /// How the blockers that block several attackers divided their combat damage, each (blocker, damage per attacker).
    pub(crate) blocker_assignments: Vec<(ObjectId, Vec<(ObjectId, u32)>)>,
    /// The attacks each player of a team sharing its turn chose so far, in the order they chose.
    pub(crate) attack_picks: Vec<crate::party_attacks::AttackPick>,
    /// Why the team's chosen attacks were refused, each time they were this combat.
    pub(crate) attack_refusals: Vec<String>,
    /// The creatures another player chose to attack this combat (`Event::R5081AttackersChosen`), which the active player
    /// then declares; none until that player has chosen.
    pub(crate) r5081_chosen: Option<Vec<ObjectId>>,
    /// Every (attacker, blocker) pair that blocked this combat, those that left combat included.
    pub(crate) r6400_blocked_by: Vec<(ObjectId, ObjectId)>,
    /// Every (attacker, blocker) pair one of whom left the battlefield while it blocked the other: what the one that left
    /// was blocking or blocked by is read as it last was (CR 608.2h).
    pub(crate) clread24_parted: Vec<(ObjectId, ObjectId)>,
    /// Every (creature, creature it enlisted) of this combat (CR 702.154a), which "it enlisted a creature this combat" reads.
    pub(crate) r114_enlisted: Vec<(ObjectId, ObjectId)>,
    /// The total power each player attacked with this combat, each attacker as it was declared (CR 508.1; pack tactics).
    pub(crate) r115_attack_power: Vec<(PlayerId, u32)>,
    /// The attackers a requirement made attack as they were declared (goad, "attacks each combat if able", one paired
    /// with a player or planeswalker), which "if that creature had to attack this combat" reads.
    pub(crate) p158_had_to_attack: Vec<ObjectId>,
    /// The attackers and blockers that had first strike or double strike as the first combat damage step began, which is
    /// what decides who strikes in the second (CR 510.4).
    pub(crate) first_strikers: Vec<ObjectId>,
    /// Who controlled each planeswalker and battle attacked when it was first attacked this combat: under another
    /// controller it leaves combat (CR 506.4).
    pub(crate) rul5_attacked_under: Vec<(ObjectId, PlayerId)>,
}

/// Notes who strikes in the first combat damage step as it begins.
pub(crate) fn note_first_strikers(state: &mut GameState) {
    let first: Vec<ObjectId> = state
        .combat
        .attackers
        .iter()
        .flat_map(|attacker| {
            std::iter::once(attacker.object).chain(attacker.blockers.iter().copied())
        })
        .filter(|id| crate::keywords::damage_rules(state, *id).strikes_first())
        .collect();
    state.combat.first_strikers = first;
}

/// Notes each of `attackers` that a requirement made attack as it is declared (CR 508.1d): it was goaded, must attack
/// each combat, or must attack a player or planeswalker.
pub(crate) fn p158_note_had_to_attack(state: &mut GameState, attackers: &[ObjectId]) {
    let had: Vec<ObjectId> = attackers
        .iter()
        .copied()
        .filter(|object| {
            must_attack(state, *object)
                || !goaded_by(state, *object).is_empty()
                || !must_attack_players(state, *object).is_empty()
                || !crate::rules::must_attack_at(state, *object).is_empty()
        })
        .collect();
    state.combat.p158_had_to_attack = had;
}

impl CombatState {
    /// Whether a requirement made `object` attack this combat as attackers were declared.
    pub fn p158_had_to_attack(&self, object: ObjectId) -> bool {
        self.p158_had_to_attack.contains(&object)
    }
}

/// Adds the power `attacker` has as it is declared to the total `player` attacked with this combat; a negative power adds
/// nothing.
pub(crate) fn r115_note_attack_power(state: &mut GameState, player: PlayerId, attacker: ObjectId) {
    let power = characteristics(state, attacker)
        .and_then(|found| found.power)
        .map_or(0, |power| u32::try_from(power).unwrap_or(0));
    let totals = &mut state.combat.r115_attack_power;
    match totals.iter_mut().find(|(who, _)| *who == player) {
        Some((_, total)) => *total = total.saturating_add(power),
        None => totals.push((player, power)),
    }
}

impl CombatState {
    /// Declared attackers.
    pub fn attackers(&self) -> &[Attacker] {
        &self.attackers
    }

    /// The total power `player` attacked with this combat, each attacker as it was declared.
    pub fn r115_attack_power(&self, player: PlayerId) -> u32 {
        self.r115_attack_power
            .iter()
            .find(|(who, _)| *who == player)
            .map_or(0, |(_, total)| *total)
    }

    /// The attacker `id`. They mostly stand in id order, where it is found without a look at each.
    pub(crate) fn attacker(&self, id: ObjectId) -> Option<&Attacker> {
        let at = self.place_of(id)?;
        self.attackers.get(at)
    }

    /// The attacker `id`, to be changed.
    pub(crate) fn attacker_mut(&mut self, id: ObjectId) -> Option<&mut Attacker> {
        let at = self.place_of(id)?;
        self.attackers.get_mut(at)
    }

    fn place_of(&self, id: ObjectId) -> Option<usize> {
        // A creature attacks once, so what the search finds is the attacker even where the order does not hold.
        let found = self.attackers.binary_search_by_key(&id, |a| a.object);
        (found.ok()).or_else(|| self.attackers.iter().position(|a| a.object == id))
    }

    /// Whether the declare-attackers choice has been made this turn.
    pub const fn attackers_declared(&self) -> bool {
        self.attackers_declared
    }

    /// Defending players who have already declared blockers.
    pub fn blockers_declared(&self) -> &[PlayerId] {
        &self.blockers_declared
    }

    /// Whether every creature that blocked `attacker` this combat is `blocker`, and it did.
    pub(crate) fn r6400_blocked_only_by(&self, attacker: ObjectId, blocker: ObjectId) -> bool {
        let mut by = self
            .r6400_blocked_by
            .iter()
            .filter(|(blocked, _)| *blocked == attacker)
            .peekable();
        by.peek().is_some() && by.all(|(_, who)| *who == blocker)
    }

    /// What the creature `id` was attacking when it left combat this turn.
    pub(crate) fn left_attacking(&self, id: ObjectId) -> Option<AttackTarget> {
        self.left
            .iter()
            .rev()
            .find_map(|(object, target)| (*object == id).then_some(*target))
    }

    /// Whether `id` is an attacking creature no creature was declared to block, once its defending player, with a team
    /// that shares its turns the whole team, has declared blockers (CR 509.1h, 805.10d).
    pub(crate) fn is_unblocked(&self, state: &GameState, id: ObjectId) -> bool {
        self.attacker(id).is_some_and(|a| {
            !a.blocked
                && a.defender(state)
                    .map_or(!self.blockers_declared.is_empty(), |defender| {
                        self.blockers_declared.contains(&defender)
                            && clj3_side_declared(state, defender)
                    })
        })
    }

    /// Whether `id` is an attacking creature that is blocked (CR 509.1h), whether or not its blockers are still there.
    pub(crate) fn is_blocked(&self, id: ObjectId) -> bool {
        self.attacker(id).is_some_and(|a| a.blocked)
    }

    /// Whether `id` is a blocking creature.
    pub(crate) fn is_blocking(&self, id: ObjectId) -> bool {
        // Every block there was is kept, so most creatures are known by that alone.
        let blocked = self.r6400_blocked_by.iter().any(|(_, by)| *by == id);
        let holds = || self.attackers.iter().any(|a| a.blockers.contains(&id));
        debug_assert!(blocked || !holds(), "a block of {id:?} was not noted");
        blocked && holds()
    }

    /// Whether `id` attacks and no other creature does (CR 506.5).
    pub(crate) fn is_attacking_alone(&self, id: ObjectId) -> bool {
        matches!(self.attackers.as_slice(), [only] if only.object == id)
    }

    /// Whether `id` blocks and no other creature does (CR 506.5), whichever attackers it blocks.
    pub(crate) fn is_blocking_alone(&self, id: ObjectId) -> bool {
        let mut blocking = self.attackers.iter().flat_map(|a| &a.blockers);
        self.is_blocking(id) && blocking.all(|blocker| *blocker == id)
    }

    /// The band the attacker `id` is in (CR 702.22c).
    pub fn band_of(&self, id: ObjectId) -> Option<&[ObjectId]> {
        self.bands
            .iter()
            .find(|band| band.contains(&id))
            .map(Vec::as_slice)
    }

    /// How the blocker `id` divided its combat damage among the attackers it blocks, once it has.
    pub(crate) fn blocker_assignment(&self, id: ObjectId) -> Option<&[(ObjectId, u32)]> {
        self.blocker_assignments
            .iter()
            .find(|(blocker, _)| *blocker == id)
            .map(|(_, shares)| shares.as_slice())
    }

    /// Whether `id` is an attacker or one of the creatures blocking an attacker.
    pub(crate) fn contains(&self, id: ObjectId) -> bool {
        self.attackers
            .iter()
            .any(|a| a.object == id || a.blockers.contains(&id))
    }

    /// Keeps whom a creature blocks or is blocked by as it leaves the battlefield (CR 608.2h).
    pub(crate) fn clread24_part(&mut self, id: ObjectId) {
        let parted = self.attackers.iter().flat_map(|attacker| {
            let of = attacker.object;
            (attacker.blockers.iter())
                .filter(move |by| of == id || **by == id)
                .map(move |by| (of, *by))
        });
        self.clread24_parted.extend(parted);
    }

    /// Removes a creature that left the battlefield from combat (CR 506.4), and what attacked it goes on attacking nothing
    /// if it was a planeswalker or a battle (CR 506.4c).
    pub(crate) fn remove_object(&mut self, id: ObjectId) {
        self.permanent_left(id);
        if let Some(attacker) = self.attacker(id) {
            let target = attacker.target;
            self.left.push((id, target));
        }
        self.attackers.retain(|a| a.object != id);
        for attacker in &mut self.attackers {
            attacker.blockers.retain(|b| *b != id);
            if let Some(assignment) = &mut attacker.assignment {
                assignment.retain(|(b, _)| *b != id);
            }
        }
        // A creature removed from combat leaves its band (CR 702.22f).
        for band in &mut self.bands {
            band.retain(|member| *member != id);
        }
        self.bands.retain(|band| band.len() > 1);
        self.blocker_assignments
            .retain(|(blocker, _)| *blocker != id);
        for (_, shares) in &mut self.blocker_assignments {
            shares.retain(|(attacker, _)| *attacker != id);
        }
    }

    /// Notes who controls each planeswalker and battle that is newly attacked.
    fn rul5_attacked_now(&self, state: &GameState) -> Vec<(ObjectId, PlayerId)> {
        let mut noted: Vec<(ObjectId, PlayerId)> = Vec::new();
        for id in self
            .attackers
            .iter()
            .filter_map(Attacker::rul5_permanent_attacked)
        {
            let known = self.rul5_attacked_under.iter().chain(&noted);
            if !known.into_iter().any(|(other, _)| *other == id)
                && let Some(controller) = controller_of(state, id)
            {
                noted.push((id, controller));
            }
        }
        noted
    }

    /// The planeswalkers and battles attacked that another player controls now (CR 506.4).
    fn rul5_changed_hands(&self, state: &GameState) -> impl Iterator<Item = ObjectId> {
        self.attackers
            .iter()
            .filter_map(Attacker::rul5_permanent_attacked)
            .filter(|id| {
                self.rul5_attacked_under
                    .iter()
                    .any(|(other, under)| other == id && controller_of(state, *id) != Some(*under))
            })
    }

    /// The attackers and blockers whose controller changed sides since they were declared (CR 506.4): an attacker no
    /// longer controlled by a player whose turn it is (any teammate under shared team turns, CR 805.3), a blocker no
    /// longer controlled by a player defending against its attacker (either head of an attacked Two-Headed Giant team).
    fn w7d_changed_sides(&self, state: &GameState) -> Vec<ObjectId> {
        let mut changed: Vec<ObjectId> = self.rul5_changed_hands(state).collect();
        for attacker in &self.attackers {
            if !controller_of(state, attacker.object).is_some_and(|c| state.is_active(c)) {
                changed.push(attacker.object);
            }
            let Some(defender) = attacker.defender(state) else {
                continue;
            };
            changed.extend(attacker.blockers.iter().filter(|blocker| {
                !controller_of(state, **blocker).is_some_and(|c| defends(state, defender, c))
            }));
        }
        changed
    }

    /// The attackers and blockers that are no creatures any more leave combat (CR 506.4): a God whose devotion fell, an
    /// attacker that became a copy of a land, one that became a battle too; so does what is attacked and is neither a planeswalker nor a battle now. Asked with the state-based actions, not after each event.
    pub(crate) fn ce6_no_creatures(&self, state: &GameState) -> Vec<Event> {
        self.attackers
            .iter()
            .flat_map(|attacker| std::iter::once(&attacker.object).chain(&attacker.blockers))
            .filter(|id| {
                state
                    .object(**id)
                    .is_some_and(|object| object.zone() == Zone::Battlefield)
                    && !characteristics(state, **id).is_some_and(|c| ce8_fights(&c))
            })
            .copied()
            .chain(self.rul5_no_defenders(state))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|id| Event::RemovedFromCombat { object: id })
            .collect()
    }

    /// The permanents attacked that are neither a planeswalker nor a battle now.
    fn rul5_no_defenders(&self, state: &GameState) -> impl Iterator<Item = ObjectId> {
        self.attackers
            .iter()
            .filter_map(Attacker::rul5_permanent_attacked)
            .filter(|id| {
                characteristics(state, *id).is_some_and(|c| {
                    !c.types.contains(CardType::Planeswalker) && !c.types.contains(CardType::Battle)
                })
            })
    }

    /// The player `id` left the game: the creatures attacking them go on attacking nothing, and deal no combat damage
    /// to a player (CR 506.4, 800.4e).
    pub(crate) fn player_left(&mut self, id: PlayerId) {
        for attacker in &mut self.attackers {
            if attacker.target == AttackTarget::Player(id) {
                attacker.target_left = true;
            }
        }
    }

    /// The planeswalker or battle `id` left the battlefield: the creatures attacking it go on attacking nothing (CR 506.4c).
    pub(crate) fn permanent_left(&mut self, id: ObjectId) {
        for attacker in &mut self.attackers {
            if attacker.target == AttackTarget::Planeswalker(id) {
                attacker.target_left = true;
            }
        }
    }

    /// Forgets how attackers divided their damage: each damage step starts with every attacker undivided.
    pub(crate) fn clear_assignments(&mut self) {
        for attacker in &mut self.attackers {
            attacker.assignment = None;
        }
        self.blocker_assignments.clear();
    }
}

/// The player an attack is aimed at, i.e. who may block it.
pub fn defending_player(state: &GameState, target: AttackTarget) -> Option<PlayerId> {
    match target {
        AttackTarget::Player(p) => Some(p),
        AttackTarget::Planeswalker(id) if crate::battle::is_battle(state, id) => {
            crate::battle::protector(state, id)
        }
        AttackTarget::Planeswalker(id) => controller_of(state, id),
    }
}

/// Whether what has these characteristics can attack and block: a creature that isn't also a battle (CR 508.1a, 509.1a).
fn ce8_fights(characteristics: &crate::characteristics::Characteristics) -> bool {
    characteristics.is_creature() && !characteristics.types.contains(CardType::Battle)
}

/// Whether `id` is a creature that may block now: untapped, or allowed to block while tapped.
fn may_block_body(state: &GameState, id: ObjectId) -> bool {
    let Some(object) = state.object(id) else {
        return false;
    };
    object.zone() == Zone::Battlefield
        && object
            .permanent()
            .is_some_and(|p| !p.tapped() || blocks_while_tapped(state, id))
        && characteristics(state, id).is_some_and(|c| ce8_fights(&c))
}

fn is_untapped_creature(state: &GameState, id: ObjectId) -> bool {
    let Some(object) = state.object(id) else {
        return false;
    };
    object.zone() == Zone::Battlefield
        && object.permanent().is_some_and(|p| !p.tapped())
        && characteristics(state, id).is_some_and(|c| ce8_fights(&c))
}

/// Whether `id` may be declared as an attacker by `player` now.
pub(crate) fn can_attack(state: &GameState, id: ObjectId, player: PlayerId) -> bool {
    // A team that shares its turn attacks as one: the active player declares the attacks of the team (CR 805).
    controller_of(state, id)
        .is_some_and(|c| c == player || (state.shares_turns() && state.are_teammates(c, player)))
        && !crate::spotlight::lull(state, player)
        && !cant_attack(state, id)
        && (!keywords::summoning_sick(state, id)
            || crate::combat_quirks::attacks_as_though_haste(state, id)
            || crate::r303b_haste_at::r303b_attacks_sick(state, id))
        && (!keywords::forbids_attacking(state, id)
            || attacks_despite_defender(state, id)
            || crate::r5523_sentinels::r5523_attacks_some_despite_defender(state, id))
        && is_untapped_creature(state, id)
}

/// Notes who controls each planeswalker and battle attacked, as an attack is declared, joined or turned to it.
pub(crate) fn rul5_note_attacked(state: &mut GameState) {
    let attacked = state.combat.rul5_attacked_now(state);
    state.combat.rul5_attacked_under.extend(attacked);
}

/// Removes from combat each creature that changed controller since it was declared an attacker or a blocker, and each
/// planeswalker and battle that did since it was attacked (CR 506.4); the fold calls it after every event that can change
/// control, while an effect sets a controller or a card of the game has a static ability that does.
pub(crate) fn w7d_leave_on_control_change(state: &mut GameState) {
    if state.combat.attackers.is_empty() {
        state.possible.controls_quiet = false;
        return;
    }
    if state.possible.controls {
        let quiet = !crate::control_watch::may_change(state);
        if std::mem::replace(&mut state.possible.controls_quiet, quiet) && quiet {
            debug_assert!(
                state.combat.w7d_changed_sides(state).is_empty(),
                "a creature in combat changed sides with nothing in play to change it"
            );
            return;
        }
    }
    let controls = state.possible.controls
        || state.effects.iter().any(|effect| {
            matches!(
                effect.modification,
                crate::effects::Modification::SetController(_)
            )
        });
    if !controls {
        return;
    }
    for id in state.combat.w7d_changed_sides(state) {
        state.combat.remove_object(id);
    }
}

/// What `player` may attack: the players the table's attack range allows, the planeswalkers they control and the battles
/// they protect (CR 508.1b).
pub(crate) fn defenders_for(state: &GameState, player: PlayerId) -> Vec<AttackTarget> {
    let mut seats = state.ruleset().defending_seats(state, player);
    seats.retain(|seat| crate::spirits::attackable(state, *seat));
    // "Each player may attack only the nearest opponent in the chosen direction and planeswalkers controlled by that
    // opponent": every such rule keeps one seat, and battles are no such planeswalker.
    let sides = crate::rules::r376_nearest_sides(state);
    for side in &sides {
        let nearest = state
            .r376_seats_from(player, *side)
            .into_iter()
            .find(|seat| state.is_opponent(player, *seat));
        seats.retain(|seat| Some(*seat) == nearest);
    }
    let mut targets: Vec<AttackTarget> = seats.iter().copied().map(AttackTarget::Player).collect();
    for &id in state.zone(Zone::Battlefield) {
        let is_walker =
            characteristics(state, id).is_some_and(|c| c.types.contains(CardType::Planeswalker));
        let hostile = controller_of(state, id).is_some_and(|c| seats.contains(&c));
        if is_walker && hostile {
            targets.push(AttackTarget::Planeswalker(id));
        }
        if sides.is_empty()
            && crate::battle::is_battle(state, id)
            && crate::battle::protector(state, id).is_some_and(|p| seats.contains(&p))
        {
            targets.push(AttackTarget::Planeswalker(id));
        }
    }
    targets
}

/// The players and planeswalkers rules pair the creature `object` with (Encore, CR 702.141; "attacks an opponent with the
/// most life", any one of several) that are among the `defenders`: the creature attacks one of them if able, so it may
/// attack no one else. A rule that pairs it with a player who cannot be attacked asks nothing of it.
fn paired_defenders(
    state: &GameState,
    object: ObjectId,
    defenders: &[AttackTarget],
) -> Vec<AttackTarget> {
    let mut paired: Vec<AttackTarget> = Vec::new();
    for target in must_attack_players(state, object)
        .into_iter()
        .map(AttackTarget::Player)
        .chain(
            crate::rules::must_attack_at(state, object)
                .into_iter()
                .map(AttackTarget::Planeswalker),
        )
    {
        if defenders.contains(&target) && !paired.contains(&target) {
            paired.push(target);
        }
    }
    paired
}

/// What a goaded creature may attack (CR 701.15): a player other than its goaders when it can attack one, else any of the
/// `defenders`. `None` for a creature no one goads.
fn goaded_defenders(
    state: &GameState,
    object: ObjectId,
    defenders: &[AttackTarget],
) -> Option<Vec<AttackTarget>> {
    let goaders = goaded_by(state, object);
    if goaders.is_empty() {
        return None;
    }
    let others: Vec<AttackTarget> = defenders
        .iter()
        .copied()
        .filter(
            |target| matches!(target, AttackTarget::Player(player) if !goaders.contains(player)),
        )
        .collect();
    Some(if others.is_empty() {
        defenders.to_vec()
    } else {
        others
    })
}

/// The `defenders` the creature `object` is not kept from attacking by "can't attack you or planeswalkers you control".
fn allowed_defenders(
    state: &GameState,
    object: ObjectId,
    defenders: &[AttackTarget],
) -> Vec<AttackTarget> {
    defenders
        .iter()
        .copied()
        .filter(|target| {
            let permanent = match target {
                AttackTarget::Planeswalker(permanent) => Some(*permanent),
                AttackTarget::Player(_) => None,
            };
            defending_player(state, *target).is_none_or(|defender| {
                !cant_attack_at(state, object, defender, permanent)
                    && !crate::prohibit::attack_forbidden(state, object, defender, permanent)
            })
        })
        .collect()
}

/// Every creature `player` may attack with and what each may attack.
pub(crate) fn attack_options(state: &GameState, player: PlayerId) -> AttackOptions {
    let defenders = defenders_for(state, player);
    let attackers = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| can_attack(state, *id, player))
        .filter_map(|object| {
            // "Can't attack you" takes the defender away before the requirements choose among the rest (CR 508.1c-d);
            // a creature it leaves nothing to attack is not offered.
            let mut allowed = allowed_defenders(state, object, &defenders);
            crate::r303b_haste_at::r303b_sick_defenders(state, object, &mut allowed);
            crate::r5523_sentinels::r5523_defender_targets(state, object, &mut allowed);
            if allowed.is_empty() && !defenders.is_empty() {
                return None;
            }
            let paired = paired_defenders(state, object, &allowed);
            let asked = (!paired.is_empty())
                .then_some(paired)
                .or_else(|| goaded_defenders(state, object, &allowed));
            // A requirement never makes a player pay (CR 508.1d): while each defender it asks for costs something, the
            // creature may attack any other as well.
            let defenders = asked
                .filter(|asked| {
                    asked
                        .iter()
                        .any(|target| attack_tax::is_free(state, object, *target))
                })
                .unwrap_or(allowed);
            Some(AttackerOption {
                exert: crate::w11a_exert::w11a_may_exert(state, object),
                banding: crate::keywords::banding::may_band(state, object),
                r114_enlist: crate::r114_enlist::r114_may_enlist(state, player, object),
                ..AttackerOption::free(object, defenders)
            })
        })
        .collect::<Vec<_>>();
    let mut options = AttackOptions {
        attackers,
        required: Vec::new(),
        mana: 0,
        most: attack_limit(state),
        most_at: w10a_attack_limits_at(state)
            .into_iter()
            .filter(|(target, _)| defenders.contains(target))
            .collect(),
        cant_alone: Vec::new(),
        joins: Vec::new(),
        at_least_one: None,
        party: None,
    };
    attack_tax::describe(state, player, &mut options);
    options.cant_alone = options
        .attackers
        .iter()
        .map(|option| option.object)
        .filter(|object| cant_attack_alone(state, *object))
        .collect();
    let offered: Vec<ObjectId> = options
        .attackers
        .iter()
        .map(|option| option.object)
        .collect();
    let free: Vec<ObjectId> = options
        .attackers
        .iter()
        .filter(|option| option.free_defender().is_some())
        .map(|option| option.object)
        .collect();
    options.joins = crate::r286_joins::r286_joins(state, &offered, &free, true);
    // A creature that can't attack any defender is not required to (it is "able" only with one to attack), nor is one
    // that can attack only by paying a cost: a requirement never makes a player pay (CR 508.1d).
    options.required = options
        .attackers
        .iter()
        .filter(|option| {
            option.free_defender().is_some()
                && !cant_attack_alone(state, option.object)
                && !crate::r286_joins::r286_bound(&options.joins, option.object)
                && (must_attack(state, option.object)
                    || !goaded_by(state, option.object).is_empty()
                    || paired_defenders(state, option.object, &defenders)
                        .into_iter()
                        .any(|target| attack_tax::is_free(state, option.object, target)))
        })
        .map(|option| option.object)
        .collect();
    // A follower joins only where two creatures may attack: under a limit of one, obeying it would break the limit,
    // and a requirement never breaks a restriction (CR 508.1d).
    if options.most.is_none_or(|most| most > 1) {
        options
            .joins
            .extend(crate::r400_attack_follow::r400_follow_joins(
                state, &offered, &free,
            ));
    }
    let groups = crate::r5502_attack_with_one::r5502_groups(state, player, &options);
    options.at_least_one = (!groups.is_empty()).then(|| Box::new(groups));
    options
}

/// What declaring `attackers` costs in mana (CR 508.1h): the taxes in force added up, each attacker for what it attacks.
pub fn attack_cost(
    state: &GameState,
    attackers: &[(ObjectId, AttackTarget)],
) -> mtg_core::mana::ManaCost {
    attack_tax::total(state, attackers)
}

/// Whether `player` defends against attacks on `attacked`: they are that player, or a teammate when the team is
/// attacked as one (Two-Headed Giant), so either of its players blocks any creature attacking it. Players who share
/// their turns but not their life defend only themselves.
pub(crate) fn defends(state: &GameState, attacked: PlayerId, player: PlayerId) -> bool {
    attacked == player || (state.shares_life() && state.are_teammates(attacked, player))
}

/// Players being attacked, in turn order after the active player; both players of an attacked Two-Headed Giant team.
pub(crate) fn defending_players(state: &GameState) -> Vec<PlayerId> {
    let active = state.turn().active();
    state
        .turn_order_from(active)
        .into_iter()
        .filter(|p| state.is_opponent(active, *p))
        .filter(|p| {
            state
                .combat()
                .attackers()
                .iter()
                .any(|a| a.defender(state).is_some_and(|d| defends(state, d, *p)))
        })
        .collect()
}

/// Whether every player who defends with `defender` has declared blockers: a Two-Headed Giant team blocks as one
/// (CR 805.10d), though the engine asks each player for theirs.
pub(crate) fn clj3_side_declared(state: &GameState, defender: PlayerId) -> bool {
    !state.shares_life()
        || defending_players(state)
            .into_iter()
            .filter(|player| defends(state, defender, *player))
            .all(|player| state.combat().blockers_declared().contains(&player))
}

/// The attacking creatures for whom `player` is the defending player, in the order they attack.
pub(crate) fn r509_attackers_of(state: &GameState, player: PlayerId) -> Vec<ObjectId> {
    state
        .combat()
        .attackers()
        .iter()
        .filter(|a| a.defender(state).is_some_and(|d| defends(state, d, player)))
        .map(Attacker::object)
        .collect()
}

/// Every creature `player` may block with and what each may block.
///
/// An attacker that needs several blockers (menace) is offered only while enough of `player`'s creatures could
/// block it, so a creature that could only join a block that cannot be made is not offered for it.
#[allow(clippy::too_many_lines)]
pub(crate) fn block_options(state: &GameState, player: PlayerId) -> BlockOptions {
    let blockable = r509_attackers_of(state, player);
    let (candidates, able) = block_pairs(state, player, &blockable);
    let most = block_limit(state, player);
    // Whether each attacker can be blocked at all, by index into `blockable`.
    let together: Vec<bool> = blockable
        .iter()
        .zip(&able)
        .map(|(attacker, able)| {
            let needed = keywords::min_blockers(state, *attacker);
            // An attacker that must have more blockers than it may have can't be blocked at all.
            *able >= needed
                && blocker_limits(state, *attacker)
                    .1
                    .is_none_or(|most| needed <= most)
                && most.is_none_or(|most| needed <= most)
        })
        .collect();
    let blockable_together = || {
        blockable
            .iter()
            .zip(&together)
            .filter(|(_, together)| **together)
            .map(|(attacker, _)| *attacker)
    };
    let mut blockers: Vec<BlockerOption> = candidates
        .into_iter()
        .filter_map(|(object, can_block)| {
            let can_block: Vec<ObjectId> = can_block
                .into_iter()
                .filter(|index| together[*index])
                .map(|index| blockable[index])
                .collect();
            let extra = w14c_extra_blocks(state, object).min(can_block.len().saturating_sub(1));
            (!can_block.is_empty()).then_some(BlockerOption {
                object,
                can_block,
                extra,
                named: Vec::new(),
            })
        })
        .collect();
    // Every attacker that can be blocked at all is offered to some blocker: `together` asks for at least one.
    let offered: BTreeSet<ObjectId> = blockable_together().collect();
    let min_blockers = blockable_together()
        .map(|attacker| (attacker, keywords::min_blockers(state, attacker)))
        .filter(|(_, needed)| *needed > 1)
        .collect();
    let max_blockers = blockable_together()
        .filter_map(|attacker| Some((attacker, blocker_limits(state, attacker).1?)))
        .collect();
    let (mut must_be_blocked, forced) = name_requirements(state, &offered, &mut blockers);
    let cant_alone = cant_block_alone_of(state, &blockers);
    let offered: Vec<ObjectId> = blockers.iter().map(|option| option.object).collect();
    let joins = crate::r286_joins::r286_joins(state, &offered, &[], false);
    crate::r6001_blocked_by_many::r6001_list_several(state, &blockers, &mut must_be_blocked);
    crate::block_tax::unbind_attackers(state, &blockers, &mut must_be_blocked);
    let required = blockers
        .iter()
        .filter(|option| !crate::block_tax::costs_to_block(state, option))
        .map(|option| option.object)
        .filter(|object| !crate::r286_joins::r286_bound(&joins, *object))
        .flat_map(|object| {
            let named = forced.iter().filter(|held| **held == object).count();
            let any = must_block(state, object) && !cant_block_alone(state, object);
            std::iter::repeat_n(object, named.max(usize::from(any)))
        })
        .collect();
    let by_kind = crate::r5502_blocked_by_one::r5502_blocked_by_one(state, &blockers);
    let must_be_blocked_by = (!by_kind.is_empty()).then(|| Box::new(by_kind));
    BlockOptions {
        blockers,
        min_blockers,
        max_blockers,
        required,
        must_be_blocked,
        must_be_blocked_by,
        most,
        cant_alone,
        joins,
    }
}

/// The creatures `player` may block with, each with the attackers of `blockable` it could block as indices into it,
/// and how many of them could block each attacker. Each attacker and each blocker is read once; a pair only compares
/// what was read, so counting takes no map.
fn block_pairs(
    state: &GameState,
    player: PlayerId,
    blockable: &[ObjectId],
) -> (Vec<(ObjectId, Vec<usize>)>, Vec<usize>) {
    let attackers: Vec<(keywords::Combatant<'_>, BlockSide<'_>)> = blockable
        .iter()
        .map(|id| {
            (
                keywords::Combatant::of(state, *id),
                BlockSide::of(state, *id),
            )
        })
        .collect();
    let mut able = vec![0usize; blockable.len()];
    let candidates: Vec<(ObjectId, Vec<usize>)> = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| {
            controller_of(state, *id) == Some(player)
                && may_block_body(state, *id)
                && !cant_block(state, *id)
        })
        .map(|object| {
            let (fighter, side) = (
                keywords::Combatant::of(state, object),
                BlockSide::of(state, object),
            );
            mtg_core::halt::spend_on(attackers.len());
            let can_block: Vec<usize> = attackers
                .iter()
                .enumerate()
                .filter(|(index, (attacker, attacker_side))| {
                    !keywords::stops_block_between(state, attacker, &fighter)
                        && !cant_be_blocked_between(state, attacker_side, &side)
                        && !cant_block_between(state, &side, attacker_side)
                        && !crate::p170a_sectors::p170a_blocks_apart(
                            state,
                            blockable[*index],
                            object,
                        )
                })
                .map(|(index, _)| index)
                .collect();
            for index in &can_block {
                able[*index] += 1;
            }
            (object, can_block)
        })
        .collect();
    (candidates, able)
}

/// Whether the rules on the pair let `blocker` block `attacker` (evasion, protection, "can't be blocked by"), as both
/// are now, attacking or not: neither is asked whether it is tapped or how many blockers the attacker needs.
pub fn pair_may_block(state: &GameState, attacker: ObjectId, blocker: ObjectId) -> bool {
    mtg_core::halt::spend(1);
    let (sent, wall) = (
        keywords::Combatant::of(state, attacker),
        keywords::Combatant::of(state, blocker),
    );
    let (sent_side, wall_side) = (
        BlockSide::of(state, attacker),
        BlockSide::of(state, blocker),
    );
    !keywords::stops_block_between(state, &sent, &wall)
        && !cant_be_blocked_between(state, &sent_side, &wall_side)
        && !cant_block_between(state, &wall_side, &sent_side)
        && !cant_block(state, blocker)
}

/// How many creatures must block `attacker` together if any do (menace), read before it attacks.
pub fn blockers_needed(state: &GameState, attacker: ObjectId) -> usize {
    keywords::min_blockers(state, attacker)
}

/// The attacking creatures `blocker` could block now, as its controller's blocks are judged one by one (CR 509.1b-c
/// restrictions on the pair, evasion and protection): those attacking that player, their team or what they protect, and
/// that it is not blocking already. None for a creature that may not block.
pub(crate) fn r6400_could_block(state: &GameState, blocker: ObjectId) -> Vec<ObjectId> {
    let Some(player) = controller_of(state, blocker) else {
        return Vec::new();
    };
    let blockable: Vec<ObjectId> = state
        .combat()
        .attackers()
        .iter()
        .filter(|a| a.defender(state).is_some_and(|d| defends(state, d, player)))
        .filter(|a| !a.blockers.contains(&blocker))
        .map(Attacker::object)
        .collect();
    let (candidates, _) = block_pairs(state, player, &blockable);
    candidates
        .into_iter()
        .find(|(object, _)| *object == blocker)
        .map_or_default(|(_, indices)| indices.into_iter().map(|index| blockable[index]).collect())
}

/// The blockers among `blockers` that can't block alone.
fn cant_block_alone_of(state: &GameState, blockers: &[BlockerOption]) -> Vec<ObjectId> {
    let alone = blockers.iter().map(|option| option.object);
    alone
        .filter(|object| cant_block_alone(state, *object))
        .collect()
}

/// Applies the requirements that name attackers to the blockers (`offered` holds every attacker some blocker is offered): a creature that must block an attacker it could block
/// is offered that attacker (or those) only, or has them named when it may block several, and the attackers that must be
/// blocked by some creature are listed.
/// Returns those attackers and the creatures so bound, each once for every attacker it must block. A creature that
/// can't block alone is bound by nothing.
fn name_requirements(
    state: &GameState,
    offered: &BTreeSet<ObjectId>,
    blockers: &mut [BlockerOption],
) -> (Vec<ObjectId>, Vec<ObjectId>) {
    let (mut some, mut every) = (Vec::new(), Vec::new());
    for attacker in offered.iter().copied() {
        match must_be_blocked(state, attacker) {
            Some(Blocking::Every) => every.push(attacker),
            Some(Blocking::AtLeastOne) => some.push(attacker),
            None => {}
        }
    }
    let mut forced = Vec::new();
    for option in blockers.iter_mut() {
        if cant_block_alone(state, option.object) {
            continue;
        }
        let mut named = provoked_attackers(state, option.object);
        named.extend(every.iter().copied());
        named.extend(option.can_block.iter().copied().filter(|attacker| {
            crate::r303b_blocked_by::r303b_must_block(state, *attacker, option.object)
        }));
        named.retain(|attacker| option.can_block.contains(attacker));
        if named.is_empty() {
            continue;
        }
        // It blocks as many of them as it may, so it is listed once for each (CR 509.1c).
        named.sort_unstable();
        named.dedup();
        let owed = named.len().min(option.extra + 1);
        forced.extend(std::iter::repeat_n(option.object, owed));
        if option.extra == 0 || named.len() == option.can_block.len() {
            option.can_block.retain(|attacker| named.contains(attacker));
            continue;
        }
        // One that may block others beside them is offered those too.
        option.named = named;
    }
    let could: BTreeSet<ObjectId> = (blockers.iter())
        .flat_map(|option| option.can_block.iter().copied())
        .collect();
    some.retain(|attacker| could.contains(attacker));
    (some, forced)
}

/// Checks a declared attack against the options.
pub(crate) fn check_attackers(
    options: &AttackOptions,
    answer: &[(ObjectId, AttackTarget)],
) -> Result<(), IllegalAnswer> {
    let offered: BTreeMap<ObjectId, &AttackerOption> =
        (options.attackers.iter().rev().map(|a| (a.object, a))).collect();
    let mut named = BTreeSet::new();
    for (object, target) in answer {
        if !named.insert(*object) {
            return Err(IllegalAnswer::Duplicate("attacker"));
        }
        let allowed = offered
            .get(object)
            .ok_or(IllegalAnswer::NotOffered("attacker"))?;
        if !allowed.defenders.contains(target) {
            return Err(IllegalAnswer::NotOffered("defender"));
        }
    }
    let declared: Vec<ObjectId> = answer.iter().map(|(object, _)| *object).collect();
    let excused = w8a_check_limit(options.most, &options.required, &declared)?;
    w10a_check_limits_at(&options.most_at, answer)?;
    options.check_attack_alone(&declared)?;
    crate::r286_joins::r286_check(&options.joins, &declared, "attacker")?;
    // CR 508.1d: every requirement that can be obeyed is; a creature that is able to attack must, unless the limit on
    // the declaration or those at each defender it may attack for nothing are filled with creatures that must.
    if !excused
        && options.required.iter().any(|required| {
            !named.contains(required) && !options.w10a_excused_at(*required, answer)
        })
    {
        return Err(IllegalAnswer::Required("attacker"));
    }
    if !excused && options.r5502_unmet(answer) {
        return Err(IllegalAnswer::Required("attacker"));
    }
    Ok(())
}

/// Checks the restrictions on declared blocks (CR 509.1b): each block offered, no creature alone that can't block
/// alone, the creatures that block only beside others, each attacker's fewest and most blockers and the most creatures
/// that block together. Says whether that most excuses a creature that must block and is left out.
pub(crate) fn r509_check_restrictions(
    options: &BlockOptions,
    answer: &[(ObjectId, ObjectId)],
) -> Result<bool, IllegalAnswer> {
    w14c_check_pairs(options, answer)?;
    options.check_block_alone(answer)?;
    crate::r286_joins::r286_check(&options.joins, &w14c_distinct_blockers(answer), "blocker")?;
    for (_, attacker) in answer {
        let got = answer.iter().filter(|(_, a)| a == attacker).count();
        let needed = options.needed_for(*attacker);
        if got < needed {
            return Err(IllegalAnswer::TooFewBlockers { needed, got });
        }
        let allowed = options.limit_for(*attacker);
        if got > allowed {
            return Err(IllegalAnswer::TooManyBlockers { allowed, got });
        }
    }
    w8a_check_limit(
        options.most,
        &options.required,
        &w14c_distinct_blockers(answer),
    )
}

/// Checks declared blocks against the options: the restrictions, then the requirements as far as the restrictions
/// let them be obeyed (CR 509.1c).
pub(crate) fn check_blockers(
    options: &BlockOptions,
    answer: &[(ObjectId, ObjectId)],
) -> Result<(), IllegalAnswer> {
    let excused = r509_check_restrictions(options, answer)?;
    // CR 509.1c: every requirement that can be obeyed is; a creature that must block does, unless every block it could
    // make would break a restriction (menace, a full declaration) that no creature free to join could mend.
    if !excused
        && options.required.iter().any(|required| {
            !answer.iter().any(|(blocker, _)| blocker == required)
                && options.could_join(*required, answer)
        })
    {
        return Err(IllegalAnswer::Required("blocker"));
    }
    if options.clread22_next_block(answer).is_some() {
        return Err(IllegalAnswer::Required("blocker"));
    }
    if options.unmet_must_be_blocked(answer)
        || options.r5502_unmet(answer)
        || options.r6001_unmet(answer)
    {
        return Err(IllegalAnswer::Required("blocked attacker"));
    }
    Ok(())
}

/// Events for a validated attack declaration: the declaration and tapping the attackers that tap to attack.
pub(crate) fn attack_events(
    state: &GameState,
    player: PlayerId,
    attackers: &[(ObjectId, AttackTarget)],
) -> Vec<Event> {
    let mut events = vec![Event::AttackersDeclared {
        player,
        attackers: attackers.to_vec(),
    }];
    events.extend(
        attackers
            .iter()
            .filter(|(object, _)| !keywords::attacks_untapped(state, *object))
            .map(|(object, _)| Event::PermanentTapped { object: *object }),
    );
    events
}

#[cfg(test)]
mod tests {
    //! Goal: a creature a rule requires to attack or block is named by the options only while it is able to, a creature a rule pairs with a player attacks that player only and must while one paired with a player who cannot be attacked is free, a declaration that leaves it out is refused by name and one that names it is accepted, a creature that cannot attack or block is not required, a blocker is required only while it could still be added to the declaration (menace included), and a game with no such rule offers no requirement.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::ability::Ability;
    use mtg_cards::keyword::Keyword;
    use mtg_core::card::CardType;
    use mtg_core::ids::EffectId;
    use rstest::rstest;

    use super::*;
    use crate::effects::Duration;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::rules::{Rule, RuleEffect};
    use crate::turn::Step;

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn menacing(name: &str) -> Arc<CardDefinition> {
        Arc::new(
            CardDefinition::new(name)
                .with_type(CardType::Creature)
                .with_power_toughness(2, 2)
                .with_rules(Ability::Keyword(Keyword::Menace)),
        )
    }

    /// Seat 0 controls a Wolf and a Fox, seat 1 a Bear, a Cub and a menacing Brute; it is seat 0's declare attackers step.
    fn game() -> GameState {
        let mut game = state(
            vec![vec![], vec![]],
            vec![
                vec![creature("Wolf", 2, 2), creature("Fox", 1, 1)],
                vec![
                    creature("Bear", 2, 2),
                    creature("Cub", 1, 1),
                    menacing("Brute"),
                ],
            ],
        );
        game.turn.step = Step::DeclareAttackers;
        game
    }

    fn id(game: &GameState, name: &str) -> ObjectId {
        game.objects()
            .find(|o| o.card().name == name)
            .map(crate::object::GameObject::id)
            .unwrap()
    }

    fn require(
        game: &mut GameState,
        rule: fn(Vec<crate::object::ObjectRef>) -> Rule,
        cards: &[&str],
    ) {
        let refs = cards
            .iter()
            .map(|name| game.object(id(game, name)).unwrap().reference())
            .collect();
        let effect = RuleEffect {
            id: EffectId(game.next_effect),
            rule: rule(refs),
            duration: Duration::Forever,
            source: None,
            controller: ME,
            turn: 1,
        };
        apply_event(
            game,
            &Event::RuleCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
    }

    fn attacks(game: &GameState, names: &[&str]) -> Vec<(ObjectId, AttackTarget)> {
        names
            .iter()
            .map(|name| (id(game, name), AttackTarget::Player(FOE)))
            .collect()
    }

    #[rstest]
    #[case::the_one_named(&["Wolf"], &["Wolf"])]
    #[case::both(&["Wolf", "Fox"], &["Wolf", "Fox"])]
    #[case::one_that_is_not_ours(&["Bear"], &[])]
    fn attackers_that_must_attack_are_named_and_the_declaration_names_them(
        #[case] ruled: &[&str],
        #[case] required: &[&str],
    ) {
        let mut game = game();
        require(&mut game, Rule::MustAttack, ruled);
        let options = attack_options(&game, ME);
        let mut named: Vec<ObjectId> = options.required.clone();
        named.sort();
        let mut expected: Vec<ObjectId> = required.iter().map(|name| id(&game, name)).collect();
        expected.sort();
        assert_eq!(named, expected);
        if !required.is_empty() {
            assert_eq!(
                check_attackers(&options, &[]),
                Err(IllegalAnswer::Required("attacker"))
            );
            assert_eq!(check_attackers(&options, &attacks(&game, required)), Ok(()));
            assert_eq!(
                check_attackers(&options, &attacks(&game, &["Wolf", "Fox"])),
                Ok(())
            );
        }
    }

    #[test]
    fn a_creature_that_cannot_attack_is_not_required_to() {
        let mut game = game();
        require(&mut game, Rule::MustAttack, &["Wolf", "Fox"]);
        let fox = id(&game, "Fox");
        apply_event(&mut game, &Event::PermanentTapped { object: fox }).unwrap();
        let options = attack_options(&game, ME);
        assert_eq!(options.required, [id(&game, "Wolf")]);
        assert_eq!(
            check_attackers(&options, &attacks(&game, &["Fox"])),
            Err(IllegalAnswer::NotOffered("attacker"))
        );
    }

    /// `seats` players: seat 0 controls a Wolf and a Fox, every other seat a Bear; it is seat 0's declare attackers step.
    fn table(seats: usize) -> GameState {
        let mut fields = vec![vec![creature("Wolf", 2, 2), creature("Fox", 1, 1)]];
        fields.extend((1..seats).map(|seat| vec![creature(&format!("Bear {seat}"), 2, 2)]));
        let mut game = state(vec![vec![]; seats], fields);
        game.turn.step = Step::DeclareAttackers;
        game
    }

    /// A rule that pairs each creature with the seat after it (Encore, CR 702.141).
    fn pair(game: &mut GameState, pairs: &[(&str, usize)]) {
        let named = pairs
            .iter()
            .map(|(name, seat)| {
                let object = game.object(id(game, name)).unwrap().reference();
                (object, PlayerId::from_index(*seat))
            })
            .collect();
        let effect = RuleEffect {
            id: EffectId(game.next_effect),
            rule: Rule::MustAttackPlayers(named),
            duration: Duration::UntilEndOfTurn,
            source: None,
            controller: ME,
            turn: 1,
        };
        apply_event(
            game,
            &Event::RuleCreated {
                effect: effect.into(),
            },
        )
        .unwrap();
    }

    fn defenders_of(options: &AttackOptions, game: &GameState, name: &str) -> Vec<AttackTarget> {
        let wanted = id(game, name);
        options
            .attackers
            .iter()
            .find(|a| a.object == wanted)
            .map(|a| a.defenders.clone())
            .unwrap()
    }

    #[rstest]
    #[case::two_seats(2)]
    #[case::three_seats(3)]
    #[case::four_seats(4)]
    fn a_creature_paired_with_a_player_attacks_that_player_only_and_must(#[case] seats: usize) {
        let mut game = table(seats);
        let last = seats - 1;
        pair(&mut game, &[("Wolf", 1), ("Fox", last)]);
        let options = attack_options(&game, ME);
        let player = |seat: usize| vec![AttackTarget::Player(PlayerId::from_index(seat))];
        assert_eq!(defenders_of(&options, &game, "Wolf"), player(1));
        assert_eq!(defenders_of(&options, &game, "Fox"), player(last));
        let mut named = options.required.clone();
        named.sort();
        let mut expected = vec![id(&game, "Wolf"), id(&game, "Fox")];
        expected.sort();
        assert_eq!(named, expected);
        let attack = |wolf: usize, fox: usize| {
            vec![
                (
                    id(&game, "Wolf"),
                    AttackTarget::Player(PlayerId::from_index(wolf)),
                ),
                (
                    id(&game, "Fox"),
                    AttackTarget::Player(PlayerId::from_index(fox)),
                ),
            ]
        };
        assert_eq!(check_attackers(&options, &attack(1, last)), Ok(()));
        assert_eq!(
            check_attackers(&options, &attack(1, last)[..1]),
            Err(IllegalAnswer::Required("attacker"))
        );
        if seats > 2 {
            assert_eq!(
                check_attackers(&options, &attack(last, last)),
                Err(IllegalAnswer::NotOffered("defender"))
            );
        }
        assert_eq!(options.required_attack(), attack(1, last));
    }

    #[rstest]
    #[case::one_that_left(3, &[2], &[1])]
    #[case::the_only_one(2, &[1], &[])]
    #[case::one_of_three_left(4, &[3], &[1, 2])]
    fn a_creature_paired_with_a_player_who_cannot_be_attacked_is_free(
        #[case] seats: usize,
        #[case] gone: &[usize],
        #[case] left: &[usize],
    ) {
        let mut game = table(seats);
        pair(&mut game, &[("Wolf", seats - 1)]);
        for seat in gone {
            let event = Event::PlayerLost {
                player: PlayerId::from_index(*seat),
                reason: crate::player::LossReason::Conceded,
            };
            apply_event(&mut game, &event).unwrap();
        }
        let options = attack_options(&game, ME);
        assert_eq!(options.required, []);
        let defenders = defenders_of(&options, &game, "Wolf");
        assert_eq!(defenders_of(&options, &game, "Fox"), defenders);
        let seats_left: Vec<AttackTarget> = left
            .iter()
            .map(|seat| AttackTarget::Player(PlayerId::from_index(*seat)))
            .collect();
        assert_eq!(defenders, seats_left);
    }

    #[test]
    fn a_creature_that_must_attack_with_no_player_to_attack_is_not_forced() {
        let mut game = game();
        require(&mut game, Rule::MustAttack, &["Wolf", "Fox"]);
        apply_event(
            &mut game,
            &Event::PlayerLost {
                player: FOE,
                reason: crate::player::LossReason::Conceded,
            },
        )
        .unwrap();
        let options = attack_options(&game, ME);
        assert!(options.attackers.iter().all(|a| a.defenders.is_empty()));
        assert_eq!(options.required, []);
        assert_eq!(check_attackers(&options, &[]), Ok(()));
    }

    #[test]
    fn a_game_without_the_rule_requires_nothing() {
        let game = game();
        let options = attack_options(&game, ME);
        assert_eq!(options.required, []);
        assert_eq!(check_attackers(&options, &[]), Ok(()));
    }

    /// The Wolf and the Fox attack seat 1; seat 1 may block with the Bear, the Cub and the Brute.
    fn attacked() -> GameState {
        let mut game = game();
        let attackers = attacks(&game, &["Wolf", "Fox"]);
        apply_event(
            &mut game,
            &Event::AttackersDeclared {
                player: ME,
                attackers,
            },
        )
        .unwrap();
        game.turn.step = Step::DeclareBlockers;
        game
    }

    fn blocks(game: &GameState, pairs: &[(&str, &str)]) -> Vec<(ObjectId, ObjectId)> {
        pairs
            .iter()
            .map(|(blocker, attacker)| (id(game, blocker), id(game, attacker)))
            .collect()
    }

    #[rstest]
    #[case::nothing(&[], false)]
    #[case::the_wrong_creature(&[("Cub", "Fox")], false)]
    #[case::the_creature(&[("Bear", "Wolf")], true)]
    #[case::the_creature_at_the_other_attacker(&[("Bear", "Fox")], true)]
    #[case::with_others(&[("Bear", "Wolf"), ("Cub", "Fox")], true)]
    fn a_blocker_that_must_block_is_in_every_declaration(
        #[case] declared: &[(&str, &str)],
        #[case] legal: bool,
    ) {
        let mut game = attacked();
        require(&mut game, Rule::MustBlock, &["Bear"]);
        let options = block_options(&game, FOE);
        assert_eq!(options.required, [id(&game, "Bear")]);
        let result = check_blockers(&options, &blocks(&game, declared));
        assert_eq!(result.is_ok(), legal, "{result:?}");
        if !legal {
            assert!(matches!(
                result,
                Err(IllegalAnswer::Required("blocker") | IllegalAnswer::NotOffered(_))
            ));
        }
    }

    #[test]
    fn a_blocker_that_cannot_block_what_attacks_is_not_required_to() {
        let mut game = attacked();
        require(&mut game, Rule::MustBlock, &["Bear"]);
        let wolf = id(&game, "Wolf");
        let fox = id(&game, "Fox");
        // Nothing attacks them any more: the declaration is made against an empty attack.
        game.combat.remove_object(wolf);
        game.combat.remove_object(fox);
        let options = block_options(&game, FOE);
        assert_eq!(options.required, []);
        assert_eq!(check_blockers(&options, &[]), Ok(()));
    }

    /// Seat 1's Brute (menace) attacks seat 0, whose Wolf must block and whose Fox is tapped or not.
    fn brute_attacks(fox_tapped: bool) -> GameState {
        let mut game = game();
        if fox_tapped {
            let fox = id(&game, "Fox");
            apply_event(&mut game, &Event::PermanentTapped { object: fox }).unwrap();
        }
        game.turn.active = FOE;
        let declared = vec![(id(&game, "Brute"), AttackTarget::Player(ME))];
        let event = Event::AttackersDeclared {
            player: FOE,
            attackers: declared,
        };
        apply_event(&mut game, &event).unwrap();
        game.turn.step = Step::DeclareBlockers;
        require(&mut game, Rule::MustBlock, &["Wolf"]);
        game
    }

    #[test]
    fn a_creature_that_must_block_is_not_required_to_break_a_restriction() {
        // The Wolf alone may not block a menace attacker, so nothing is required of it.
        let game = brute_attacks(true);
        let options = block_options(&game, ME);
        assert_eq!(options.required, []);
        assert_eq!(check_blockers(&options, &[]), Ok(()));
    }

    #[test]
    fn a_creature_that_must_block_a_menace_attacker_is_joined_by_a_free_creature() {
        let game = brute_attacks(false);
        let options = block_options(&game, ME);
        assert_eq!(options.required, [id(&game, "Wolf")]);
        assert_eq!(
            check_blockers(&options, &[]),
            Err(IllegalAnswer::Required("blocker"))
        );
        assert_eq!(
            check_blockers(&options, &blocks(&game, &[("Wolf", "Brute")])),
            Err(IllegalAnswer::TooFewBlockers { needed: 2, got: 1 })
        );
        let pair = blocks(&game, &[("Wolf", "Brute"), ("Fox", "Brute")]);
        assert_eq!(check_blockers(&options, &pair), Ok(()));
        assert_eq!(
            options.required_blocks().len(),
            2,
            "the least the rules ask is the pair"
        );
    }
}
