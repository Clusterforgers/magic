//! Finding the triggered abilities that trigger on the events of a batch (CR 603.2).
//!
//! What happened is read off the events once, then every ability that waits for such a thing is tried against it.
//! A look-back event (an object leaves the battlefield, CR 603.10a) is judged against the state before the batch:
//! the abilities that worked, and the objects as they were. Every other event is judged against the state after.

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use mtg_cards::ability::{Ability, Limit};
use mtg_cards::did::Action;
use mtg_cards::mana_trigger::mp3_mana_trigger as mana_trigger;
use mtg_cards::refs::{Pred, Ref, Selector, ZoneKind};
use mtg_cards::trigger::TriggerPattern;
use mtg_cards::value::{CounterKind, DayNight, TallyEvent};
use mtg_core::ids::{EffectId, ObjectId, PlayerId};

mod by_hand;
mod ce7_token_dies;
mod clfrst_graved;
mod did;
mod l293_discards;
mod r111_on_trigger;
mod r288_final_chapter;
mod r403_excess;

pub(crate) use by_hand::waits_by_hand;
pub use by_hand::{ByHandDue, due};

use super::clj4b_left_graveyard as arrivals;
use super::heard::Heard;
use super::{DelayedId, Triggered, x_read};
use crate::abilities::{AbilityRef, AbilitySource, Cause};
use crate::ability_reader::{provided_here, rul5_kept_here};
use crate::characteristics::{controller_of, controller_of_object};
use crate::choose::{Choices, Target};
use crate::combat::{self, AttackTarget, DamageForm, DamageTarget};
use crate::counters::CountersChanged;
use crate::events::{Event, ResolutionOutcome, ZoneCause};
use crate::library::Surveilled;
use crate::object::{GameObject, ObjectKind, ObjectRef, PermanentState};
use crate::r60310_granter::r60310_kept;
use crate::replace::in_combat_damage;
use crate::resolve::{Scope, zone_kind};
use crate::rules::triggers_again;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::{GameState, Tally};
use crate::tokens::TokenCreated;
use crate::turn::Step;
use crate::zones::Zone;

/// One thing that happened, as the patterns of triggered abilities see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Happened {
    /// A triggered ability triggered on the event it keeps (CR 603.2).
    R111AbilityTriggered {
        /// The ability.
        ability: AbilityRef,
        /// What it triggered on.
        event: crate::abilities::R111CauseEvent,
    },
    /// A spell or ability was put onto the stack under the player's control.
    R5503Stacked { object: ObjectId, player: PlayerId },
    /// A player chose one or more targets for the spell or ability (CR 115.1); `changed` when they were new targets of
    /// one on the stack (CR 115.7).
    R115TargetsChosen {
        object: ObjectId,
        player: PlayerId,
        changed: bool,
    },
    /// A player lost the game (CR 104.3).
    R1043Lost { player: PlayerId },
    /// The card of a permanent that left the battlefield arrived in the zone it went to.
    Arrived { object: ObjectId, to: Zone },
    /// An object moved between zones.
    Moved {
        object: ObjectId,
        from: Zone,
        to: Zone,
        cause: Option<ZoneCause>,
    },
    /// A permanent left the game with the player who owns it, to no zone (CR 603.6c, 800.4a).
    Clj2LeftGame { object: ObjectId },
    /// A token was created, the `nth` of its controller's turn: it enters the battlefield from no zone.
    Created { object: ObjectId, nth: u32 },
    /// A creature an effect has just put onto the battlefield joined the attack in the step after its move: it entered
    /// attacking (CR 508.4).
    Clread25EnteredAttacking { object: ObjectId },
    /// A creature was declared as an attacker, the `nth` time this turn for it.
    Attacked {
        attacker: ObjectId,
        nth: u32,
        at: AttackTarget,
    },
    /// A creature was declared as the only attacker.
    AttackedAlone { attacker: ObjectId },
    /// A creature was declared as an attacker of a player, or of a planeswalker that player controls.
    AttackedPlayer {
        attacker: ObjectId,
        player: PlayerId,
        planeswalker: bool,
    },
    /// Creatures were declared as attackers of a player, once for the declaration (not for a planeswalker).
    PlayerAttacked { at: PlayerId },
    /// A player declared creatures as attackers of a player, once for each pair of players in the declaration.
    PlayerAttacks {
        by: PlayerId,
        at: PlayerId,
        /// How many of them.
        with: u32,
    },
    /// A player cast a spell, the `nth` of their turn, after `before` spells that every player cast this turn.
    Cast {
        player: PlayerId,
        spell: ObjectId,
        nth: u32,
        before: u32,
    },
    /// A player committed a crime (CR 700.13).
    W11cCrime { player: PlayerId },
    /// A player faced a dilemma: they chose the modes of a spell or ability (CR 700.2).
    R116Dilemma { player: PlayerId },
    /// A player did something at random: one instruction that discarded, selected targets or chose modes at random,
    /// flipped coins or rolled dice.
    R120RandomAction { player: PlayerId },
    /// A source dealt damage in the batch: at its first damage of the batch, the total each recipient took from it.
    R120SourceDamage { source: ObjectId, totals: Vec<u32> },
    /// A player cast a spell, the `nth` of their turn, that `helper` spent mana to cast (assist, CR 702.132a).
    R120Assisted {
        caster: PlayerId,
        helper: PlayerId,
        nth: u32,
    },
    /// A player's cast spent mana: the total of mana they spent to cast spells this turn went from `from` to `to`.
    Expended {
        player: PlayerId,
        from: u32,
        to: u32,
    },
    /// Something was chosen as a  of a spell or ability: the `nth` time this turn for it by what the same player
    /// controls, the `nth_any` time by what anyone controls.
    Targeted {
        target: Target,
        by: ObjectId,
        nth: u32,
        nth_any: u32,
    },
    /// A step began.
    Step { step: Step, active: PlayerId },
    /// A source dealt damage; `combat` is whether it was combat damage.
    Damaged {
        source: ObjectId,
        to: DamageTarget,
        combat: bool,
        amount: u32,
        nth: u32,
    },
    /// Damage that would have been dealt to a player was prevented.
    DamagePrevented { player: PlayerId, amount: u32 },
    /// A player gained life, the `nth` time of their turn.
    LifeGained {
        player: PlayerId,
        amount: u32,
        nth: u32,
    },
    /// A player lost life, the `nth` time of their turn: by an effect, by paying it or from damage (CR 120.3a).
    LifeLost {
        player: PlayerId,
        amount: u32,
        nth: u32,
        /// The loss is the one damage to the player makes (CR 120.3a).
        from_damage: bool,
    },
    /// A player drew `card`, the `nth` of their turn and the `in_draw_step`th of their own draw step (0 outside it).
    Drew {
        player: PlayerId,
        card: ObjectId,
        nth: u32,
        in_draw_step: u32,
    },
    /// A player revealed the first card they drew this turn through the reveal rules of these sources.
    FirstDrawRevealed {
        player: PlayerId,
        card: ObjectId,
        sources: Vec<ObjectId>,
    },
    /// A permanent became tapped: the `nth` time this turn, and whether as it was declared as an attacker.
    Tapped {
        object: ObjectId,
        nth: u32,
        declared: bool,
    },
    /// A permanent became untapped.
    Untapped {
        /// The permanent.
        object: ObjectId,
        /// It untapped in the untap step (CR 502.3).
        untap_step: bool,
    },
    /// A permanent phased out; judged as it was before (CR 702.26).
    PhasedOut { object: ObjectId },
    /// A permanent phased in.
    PhasedIn { object: ObjectId },
    /// A player tapped a permanent for mana: once for the tap, whatever mana it made.
    TappedForMana {
        object: ObjectId,
        player: PlayerId,
        made: Vec<mtg_core::mana::ManaType>,
    },
    /// Counters of a kind were put on a permanent (`delta` above 0) or removed from it (below 0), which held `before`
    /// of them until then; a put is the `nth` time this turn for the object.
    Counters {
        on: ObjectId,
        counter: CounterKind,
        delta: i32,
        before: u32,
        nth: u32,
        /// The time this turn counters of this kind were put on the object.
        nth_kind: u32,
    },
    /// A player got counters of a kind (`delta` above 0) or lost them.
    PlayerCounters {
        player: PlayerId,
        counter: CounterKind,
        delta: i32,
    },
    /// A creature was declared as a blocker of an attacker.
    Blocked {
        blocker: ObjectId,
        attacker: ObjectId,
    },
    /// An attacker became blocked, once however many creatures block it.
    BecameBlocked {
        attacker: ObjectId,
        blockers: Vec<ObjectId>,
    },
    /// A creature was declared as a blocker, once however many attackers it blocks.
    Blocking {
        blocker: ObjectId,
        attackers: Vec<ObjectId>,
    },
    /// An attacker of the player who declared blockers was not blocked (CR 509.1h).
    Unblocked { attacker: ObjectId },
    /// A player copied a spell: the copy, on the stack under their control.
    Copied { player: PlayerId, spell: ObjectId },
    /// Attackers were declared together.
    AttackedTogether { attackers: Vec<ObjectId> },
    /// Attackers were declared together at one player (not at a planeswalker or battle), once for each player.
    AttackedTogetherAt {
        attackers: Vec<ObjectId>,
        at: PlayerId,
    },
    /// Attackers were declared together at one player or a planeswalker that player controls, once for each player.
    R5502AttackedAtOrWalkers {
        attackers: Vec<ObjectId>,
        at: PlayerId,
    },
    /// Attackers were declared together at one planeswalker, once for each planeswalker.
    Clread17AttackedWalker {
        attackers: Vec<ObjectId>,
        controller: PlayerId,
    },
    /// An Aura, Equipment or Fortification became attached to a permanent.
    Attached { attachment: ObjectId, to: ObjectId },
    /// An Aura, Equipment or Fortification stopped being attached to the permanent `from`; `left` when it left the
    /// battlefield, which looks back (CR 603.10a).
    Unattached {
        attachment: ObjectId,
        from: ObjectId,
        left: bool,
    },
    /// A player cycled a card, the `nth` of their turn.
    Cycled {
        player: PlayerId,
        card: ObjectId,
        nth: u32,
        /// The X of the cycling cost.
        x: u32,
    },
    /// A player surveilled, the `nth` time of their turn.
    Surveilled { player: PlayerId, nth: u32 },
    /// A player investigated (CR 701.16a), the `nth` time this turn.
    Investigated { player: PlayerId, nth: u32 },
    /// The Ring tempted a player, who chose `bearer`.
    RingTempted {
        player: PlayerId,
        bearer: Option<ObjectId>,
    },
    /// A player became the monarch.
    BecameMonarch { player: PlayerId },
    /// A player took the initiative.
    TookInitiative { player: PlayerId },
    /// A player ventured into `room` of the dungeon `object`.
    Ventured {
        player: PlayerId,
        object: ObjectId,
        room: u8,
    },
    /// A player completed a dungeon.
    CompletedDungeon { player: PlayerId },
    /// A player unlocked `door` of the Room `object`; `fully` when it was the last locked door.
    DoorUnlocked {
        player: PlayerId,
        object: ObjectId,
        door: u8,
        fully: bool,
    },
    /// The game became day or night, which it was `from` (neither at the first change).
    DayNightChanged {
        from: Option<DayNight>,
        to: DayNight,
    },
    /// A player rolled to visit their Attractions.
    RolledToVisit { player: PlayerId, result: u32 },
    /// A player opened an Attraction.
    OpenedAttraction { player: PlayerId },
    /// A creature mentored a creature (`Event::R6401Mentored`).
    R6401Mentored {
        mentor: ObjectId,
        mentored: ObjectId,
    },
    /// A player visited an Attraction, once for each visited.
    VisitedAttraction {
        player: PlayerId,
        attraction: ObjectId,
    },
    /// A player cranked a Contraption, once for each cranked.
    P170bCranked {
        player: PlayerId,
        contraption: ObjectId,
    },
    /// A campaign phase of a player began, its emblem the new object.
    PhaseBegan { player: PlayerId, emblem: ObjectId },
    /// A player claimed the prize of an Attraction.
    PrizeClaimed {
        player: PlayerId,
        attraction: ObjectId,
    },
    /// A player proliferated.
    Proliferated { player: PlayerId },
    /// A player won a coin flip.
    CoinFlipWon { player: PlayerId },
    /// A player won a clash.
    W15cClashWon { player: PlayerId },
    /// A player rolled a die: `first` for the first die of a roll, `highest` when its natural result is its number of
    /// faces (CR 706.2), the result, the natural result, and the best result among the dice of its roll that this die
    /// and the ones after it in the batch show.
    DiceRolled {
        player: PlayerId,
        first: bool,
        highest: bool,
        result: u32,
        natural: u32,
        best: u32,
        nth: u32,
    },
    /// A creature explored.
    Explored { object: ObjectId, player: PlayerId },
    /// A creature connived.
    Connived { object: ObjectId, player: PlayerId },
    /// A creature was exerted by a player (CR 701.43).
    Exerted { object: ObjectId, player: PlayerId },
    /// A player amassed.
    Amassed { player: PlayerId },
    /// A creature became monstrous.
    Monstrous {
        object: ObjectId,
        player: PlayerId,
        x: u32,
    },
    /// A creature became renowned.
    Renowned { object: ObjectId, player: PlayerId },
    /// A creature exploited a creature; judged against the battlefield before the sacrifice.
    Exploited {
        object: ObjectId,
        player: PlayerId,
        sacrificed: ObjectId,
    },
    /// The final chapter ability of a Saga triggered or resolved.
    FinalChapter { saga: ObjectId, resolved: bool },
    /// A Vehicle became crewed by that many creatures, the `nth` time of the turn.
    Crewed {
        object: ObjectId,
        player: PlayerId,
        nth: u32,
        creatures: u32,
    },
    /// A creature was tapped to pay the cost of a crew (saddle) ability of `of` (CR 702.122b, 702.171c).
    Ce6Crews {
        creature: ObjectId,
        of: ObjectId,
        saddle: bool,
    },
    /// A Mount became saddled, the `nth` time of the turn.
    Saddled {
        object: ObjectId,
        player: PlayerId,
        nth: u32,
    },
    /// A Class became a higher level.
    ClassLevel {
        object: ObjectId,
        player: PlayerId,
        level: u32,
    },
    /// A permanent was turned face up.
    TurnedFaceUp {
        object: ObjectId,
        player: PlayerId,
        x: u32,
    },
    /// A mutating creature spell merged with a creature.
    Mutated { object: ObjectId, player: PlayerId },
    /// A creature adapted.
    Adapted { object: ObjectId, player: PlayerId },
    /// A player bolstered.
    Bolstered { player: PlayerId },
    /// A player or object took an action (`TriggerPattern::Did`); `ability` is the ability an activation put on the stack,
    /// as it is after the batch (the state the activation is judged in may be from before it was put there).
    Did {
        action: Action,
        player: Option<PlayerId>,
        object: Option<ObjectId>,
        ability: Option<ObjectRef>,
        /// How much it was: the cards a scry looked at; zero for the rest.
        amount: u32,
        /// The sources of the mana spent on a mana ability's cost (an ability on the stack keeps its own).
        r113_spent: Vec<mtg_cards::spend::SpentFrom>,
    },
    /// A permanent was dealt excess damage by the damage of the batch together (CR 120.10).
    DealtExcess {
        object: ObjectId,
        amount: u32,
        combat: bool,
    },
    /// Everything of one kind of state (before or after) that happened in the batch, for the patterns of events that
    /// happen together.
    Batch(Vec<Happened>),
}

impl Happened {
    /// Whether the abilities and objects it concerns are those of the state before it (CR 603.10a).
    const fn looks_back(&self) -> bool {
        matches!(
            self,
            Happened::Moved {
                from: Zone::Battlefield,
                ..
            } | Happened::Moved {
                from: Zone::Graveyard(_),
                to: Zone::Stack,
                ..
            } | Happened::Clj2LeftGame { .. }
                | Happened::Exploited { .. }
                | Happened::FinalChapter { resolved: true, .. }
                | Happened::PhasedOut { .. }
                | Happened::Unattached { left: true, .. }
        ) || matches!(self, Happened::Did { action, .. } if action.looks_back())
    }

    /// How much it was: the damage dealt, the life gained or lost, the counters put or removed, the X of a monstrosity or a
    /// cycling cost; zero for the rest.
    const fn amount(&self) -> u32 {
        match self {
            Happened::Damaged { amount, .. }
            | Happened::DamagePrevented { amount, .. }
            | Happened::DealtExcess { amount, .. }
            | Happened::LifeGained { amount, .. }
            | Happened::LifeLost { amount, .. }
            | Happened::Did { amount, .. } => *amount,
            Happened::Counters { delta, .. } | Happened::PlayerCounters { delta, .. } => {
                delta.unsigned_abs()
            }
            Happened::Monstrous { x, .. }
            | Happened::Cycled { x, .. }
            | Happened::TurnedFaceUp { x, .. } => *x,
            Happened::Cast { before, .. } => *before,
            Happened::Crewed { creatures, .. } => *creatures,
            _ => 0,
        }
    }

    /// Which time of its turn this was, for the events a turn counts; for a target, by what the same player controls.
    const fn nth(&self) -> Option<u32> {
        match self {
            Happened::Drew { nth, .. }
            | Happened::Cast { nth, .. }
            | Happened::Attacked { nth, .. }
            | Happened::Crewed { nth, .. }
            | Happened::Saddled { nth, .. }
            | Happened::Targeted { nth, .. }
            | Happened::Damaged { nth, .. }
            | Happened::LifeGained { nth, .. }
            | Happened::LifeLost { nth, .. }
            | Happened::Cycled { nth, .. }
            | Happened::Surveilled { nth, .. }
            | Happened::DiceRolled { nth, .. }
            | Happened::Tapped { nth, .. }
            | Happened::Created { nth, .. }
            | Happened::Counters { nth, .. }
            | Happened::R120Assisted { nth, .. } => Some(*nth),
            _ => None,
        }
    }

    /// The same for the event a pattern counts: a target counted by what anyone controls when the pattern names no one.
    fn nth_for(&self, event: &TriggerPattern) -> Option<u32> {
        match (self, event) {
            (Happened::Targeted { nth_any, .. }, TriggerPattern::BecomesTarget { by, .. })
                if by.is_empty() =>
            {
                Some(*nth_any)
            }
            (
                Happened::Did {
                    action: Action::Investigated,
                    amount,
                    ..
                },
                TriggerPattern::Did { .. },
            ) => Some(*amount),
            (
                Happened::Counters { nth_kind, .. },
                TriggerPattern::CountersPut {
                    counter: Some(_), ..
                },
            ) => Some(*nth_kind),
            _ => self.nth(),
        }
    }
}

/// The move between zones that `event` is, if it is one.
///
/// `pre` is the state before the batch and `post` the state after. A permanent spell that resolves enters the
/// battlefield and any other spell goes to a graveyard; a spell that does not resolve goes to its owner's graveyard
/// (an ability just ceases to exist).
/// A door of a Room unlocked (CR 709.5e): by `DoorUnlocked`, or as a Room cast as that door enters (CR 709.5d). It is
/// the last locked door when the other one was unlocked before the batch or earlier in it.
fn dk1c5_happened(
    pre: &GameState,
    post: &GameState,
    earlier: &[Event],
    event: &Event,
) -> Option<Happened> {
    match event {
        Event::DoorUnlocked {
            object,
            door,
            player,
        } => {
            let other = 1 - (*door).min(1);
            let was_open = pre
                .dk1c5_doors(*object)
                .is_some_and(|doors| doors[usize::from(other)])
                || earlier.iter().any(|before| {
                    matches!(before, Event::DoorUnlocked { object: same, door: opened, .. }
                        if same == object && *opened == other)
                });
            Some(Happened::DoorUnlocked {
                player: *player,
                object: *object,
                door: *door,
                fully: was_open,
            })
        }
        Event::SpellResolved { object }
        | Event::ZoneChanged {
            object,
            from: Zone::Stack,
            to: Zone::Battlefield,
            ..
        } => {
            let doors = post.dk1c5_doors(*object)?;
            let door = u8::from(doors[1]);
            (doors[0] != doors[1]).then_some(())?;
            Some(Happened::DoorUnlocked {
                player: controller_of(post, *object)?,
                object: *object,
                door,
                fully: false,
            })
        }
        _ => None,
    }
}

/// An attachment that stopped being attached to its host with `event`, judged by its host before the batch: it is
/// unattached, attached to another permanent, or leaves the battlefield.
fn dk26_unattached(pre: &GameState, event: &Event) -> Option<Happened> {
    let host = |id: ObjectId| {
        pre.object(id)
            .filter(|object| object.zone() == Zone::Battlefield)?
            .permanent()?
            .attached_to()
            .map(|host| host.id)
    };
    let (attachment, left, to) = match event {
        Event::Unattached { object } => (*object, false, None),
        Event::Attached { object, to } => (*object, false, Some(*to)),
        Event::CreatureDied { object, .. }
        | Event::ZoneChanged {
            object,
            from: Zone::Battlefield,
            ..
        } => (*object, true, None),
        _ => return None,
    };
    let from = host(attachment)?;
    (to != Some(from)).then_some(Happened::Unattached {
        attachment,
        from,
        left,
    })
}

fn moved(pre: &GameState, event: &Event, post: &GameState) -> Option<Happened> {
    let owner = |object: &ObjectId| pre.object(*object).map(GameObject::owner);
    let (object, from, to, cause) = match event {
        Event::LandPlayed { player, object, .. } => {
            let from = pre
                .object(*object)
                .map_or(Zone::Hand(*player), GameObject::zone);
            (*object, from, Zone::Battlefield, None)
        }
        // Casting a card is a move to the stack (CR 601.2a): one cast from a graveyard leaves it.
        Event::SpellCast { object, .. } => {
            (*object, pre.object(*object)?.zone(), Zone::Stack, None)
        }
        Event::SpellResolved { object } => {
            let landed = post.object(*object)?;
            (*object, Zone::Stack, landed.zone(), None)
        }
        Event::CreatureDied { object, .. } => (
            *object,
            Zone::Battlefield,
            Zone::Graveyard(owner(object)?),
            None,
        ),
        Event::CardDiscarded { player, object } => (
            *object,
            Zone::Hand(*player),
            Zone::Graveyard(owner(object)?),
            Some(ZoneCause::Discarded),
        ),
        Event::CardDrawn { player, object } => {
            (*object, Zone::Library(*player), Zone::Hand(*player), None)
        }
        // A card exiled again changes no zone (CR 406.7).
        Event::ZoneChanged {
            from: Zone::Exile,
            to: Zone::Exile,
            ..
        } => return None,
        Event::ZoneChanged {
            object,
            from,
            to,
            cause,
        } => (*object, *from, *to, Some(*cause)),
        Event::ResolutionEnded { object, outcome } if *outcome != ResolutionOutcome::Resolved => {
            let spell = pre
                .object(*object)
                .filter(|o| o.kind() != ObjectKind::Ability)?;
            // A spell a replacement effect sent elsewhere was moved by the event that did it; a copy ceased to exist.
            if post
                .object(*object)
                .is_some_and(|landed| !matches!(landed.zone(), Zone::Graveyard(_)))
            {
                return None;
            }
            (
                *object,
                Zone::Stack,
                Zone::Graveyard(spell.owner()),
                Some(outcome.move_cause()),
            )
        }
        _ => return None,
    };
    Some(Happened::Moved {
        object,
        from,
        to,
        cause,
    })
}

/// The card of a permanent that moved, as it arrives in the zone it went to: each card of a merged or melded one (CR
/// 713.8, 730.3).
fn arrived(pre: &GameState, post: &GameState, moved: &Happened) -> Vec<Happened> {
    let Happened::Moved {
        object,
        from: Zone::Battlefield,
        to,
        ..
    } = *moved
    else {
        return Vec::new();
    };
    if to == Zone::Battlefield {
        return Vec::new();
    }
    let others = pre
        .object(object)
        .map_or_else(Vec::new, crate::merged::cards_apart)
        .into_iter()
        .filter(|card| post.object(*card).is_some_and(|card| card.zone() == to));
    std::iter::once(object)
        .chain(others)
        .map(|object| Happened::Arrived { object, to })
        .collect()
}

/// Whether the pattern is of cards put into a zone from anywhere ("whenever a land card is put into your graveyard from
/// anywhere"): that is no ability of what leaves the battlefield (CR 603.6c), so the card is judged as it lies in that
/// zone, by the abilities there are once it does. A pattern that names an object ("~", "that creature") follows it from
/// where it was, but for the card's own ability of the graveyard (`rul5_own_arrival`).
fn of_arrivals(pattern: &TriggerPattern) -> bool {
    let TriggerPattern::ZoneChange {
        what,
        from: None,
        to: Some(to),
    } = pattern
    else {
        return false;
    };
    *to != ZoneKind::Battlefield
        && !(what.0.iter()).any(|pred| matches!(pred, Pred::This | Pred::Is(_)))
}

/// Whether the ability is of its own card put into a graveyard from anywhere and works from there ("When Vigor is put
/// into a graveyard from anywhere"): it is judged by what the card has in the graveyard and never looks back at the
/// battlefield (CR 603.6c).
fn rul5_own_arrival(when: &TriggerPattern, from: ZoneKind) -> bool {
    from == ZoneKind::Graveyard
        && matches!(when, TriggerPattern::ZoneChange { what, from: None, to: Some(ZoneKind::Graveyard) }
            if what.0.contains(&Pred::This))
}

/// What happened in `events`, in order. `pre` is the state before them and `post` the state after.
/// Each attacker with the player it attacks, or the controller of the planeswalker it attacks (CR 508.3a).
fn c10_pa_attacked_players(
    pre: &GameState,
    post: &GameState,
    attackers: &[(ObjectId, AttackTarget)],
) -> Vec<Happened> {
    attackers
        .iter()
        .filter_map(|(attacker, at)| match at {
            AttackTarget::Player(player) => Some(Happened::AttackedPlayer {
                attacker: *attacker,
                player: *player,
                planeswalker: false,
            }),
            // A battle is attacked, not its protector (CR 506.3).
            AttackTarget::Planeswalker(walker) if crate::battle::is_battle(pre, *walker) => None,
            AttackTarget::Planeswalker(walker) => Some(Happened::AttackedPlayer {
                attacker: *attacker,
                player: controller_of(pre, *walker).or_else(|| controller_of(post, *walker))?,
                planeswalker: true,
            }),
        })
        .collect()
}

#[allow(clippy::too_many_lines)]
fn happenings(pre: &GameState, events: &[Event], post: &GameState) -> Vec<Happened> {
    let mut found = r403_excess::r403_dealt_excess(pre, events, post);
    // Permanents tapped in this batch whose mana has not been added yet: tapping for mana is the tap that adds it.
    let mut tapped = Vec::new();
    for (at, event) in events.iter().enumerate() {
        let start = found.len();
        let look = Look::at(pre, post, events, at);
        let moved = moved(pre, event, post);
        if let Some(moved) = &moved {
            found.extend(arrived(pre, post, moved));
        }
        found.extend(moved.map(|moved| ce7_token_dies::as_the_token(pre, events, moved)));
        found.extend(dk1c5_happened(pre, post, look.earlier, event));
        found.extend(dk26_unattached(pre, event));
        found.extend(r288_final_chapter::r288_happened(pre, event, post));
        found.extend(r111_on_trigger::r111_happened(event));
        found.extend(
            super::r120_random::r120_random_actions(look.earlier, event)
                .into_iter()
                .map(|player| Happened::R120RandomAction { player }),
        );
        found.extend(
            super::r120_random::r120_source_damage(look.earlier, event, look.later)
                .map(|(source, totals)| Happened::R120SourceDamage { source, totals }),
        );
        match event {
            Event::ObjectLeftGame { object }
                if (pre.object(*object)).is_some_and(|gone| gone.zone() == Zone::Battlefield) =>
            {
                found.push(Happened::Clj2LeftGame { object: *object });
            }
            Event::TokenCreated(token) => found.push(Happened::Created {
                object: token.object,
                nth: ordinal(post, look.later, token.controller, Tally::Tokens),
            }),
            // One that entered in this very batch is seen in the attack by its move or its creation.
            Event::JoinedAttack { object, .. }
                if post.object(*object).is_some_and(|joined| {
                    post.object_tallied(joined.reference(), None, Tally::Entered) > 0
                        && !super::clread25_enters_attacking::entered(events, *object)
                }) =>
            {
                found.push(Happened::Clread25EnteredAttacking { object: *object });
            }
            Event::AttackersDeclared { attackers, .. } => {
                found.extend(attackers.iter().map(|(attacker, at)| Happened::Attacked {
                    attacker: *attacker,
                    at: *at,
                    nth: before(look, *attacker).map_or(0, |object| {
                        object_ordinal(look, object, None, Tally::Attacked)
                    }),
                }));
                if let [(attacker, _)] = attackers.as_slice() {
                    found.push(Happened::AttackedAlone {
                        attacker: *attacker,
                    });
                }
                found.extend(c10_pa_attacked_players(pre, post, attackers));
                let mut pairs: Vec<(PlayerId, PlayerId, u32)> = Vec::new();
                for (attacker, at) in attackers {
                    if let AttackTarget::Player(at) = at
                        && let Some(by) =
                            controller_of(post, *attacker).or_else(|| controller_of(pre, *attacker))
                    {
                        match pairs.iter_mut().find(|pair| (pair.0, pair.1) == (by, *at)) {
                            Some(pair) => pair.2 += 1,
                            None => pairs.push((by, *at, 1)),
                        }
                    }
                }
                for (_, at, _) in &pairs {
                    if !found.contains(&Happened::PlayerAttacked { at: *at }) {
                        found.push(Happened::PlayerAttacked { at: *at });
                    }
                }
                found.extend(
                    pairs
                        .into_iter()
                        .map(|(by, at, with)| Happened::PlayerAttacks { by, at, with }),
                );
                if !attackers.is_empty() {
                    found.push(Happened::AttackedTogether {
                        attackers: attackers.iter().map(|(attacker, _)| *attacker).collect(),
                    });
                }
                let mut at_players: Vec<PlayerId> = Vec::new();
                for (_, at) in attackers {
                    if let AttackTarget::Player(at) = at
                        && !at_players.contains(at)
                    {
                        at_players.push(*at);
                    }
                }
                for at in at_players {
                    found.push(Happened::AttackedTogetherAt {
                        attackers: attackers
                            .iter()
                            .filter(|(_, to)| *to == AttackTarget::Player(at))
                            .map(|(attacker, _)| *attacker)
                            .collect(),
                        at,
                    });
                }
                found.extend(r5502_at_or_walkers(post, attackers));
                found.extend(clread17_at_walkers(post, attackers));
            }
            Event::SpellCast {
                player,
                object,
                choices,
            } => {
                let nth = ordinal(post, look.later, *player, Tally::Cast);
                found.extend(super::r120_random::r120_helper(look.earlier, *player).map(
                    |helper| Happened::R120Assisted {
                        caster: *player,
                        helper,
                        nth,
                    },
                ));
                found.push(Happened::Cast {
                    player: *player,
                    spell: *object,
                    nth,
                    before: cast_before(post, look.later),
                });
                found.push(Happened::R5503Stacked {
                    object: *object,
                    player: *player,
                });
                found.extend(w9a_expended(post, look.later, *player, choices));
                found.extend(w11c_crime(post, *player, choices));
                found.extend(
                    super::r116_dilemma::r116_dilemma_of(*player, choices)
                        .map(|player| Happened::R116Dilemma { player }),
                );
                found.extend(targeted(look, choices, (*object, *player)));
                found.extend(r115_chosen(choices, *object, *player, false));
            }
            Event::AbilityPutOnStack(put) => {
                found.push(Happened::R5503Stacked {
                    object: put.object,
                    player: put.controller,
                });
                found.extend(w11c_crime(post, put.controller, &put.choices));
                found.extend(
                    super::r116_dilemma::r116_dilemma_of(put.controller, &put.choices)
                        .map(|player| Happened::R116Dilemma { player }),
                );
                found.extend(targeted(look, &put.choices, (put.object, put.controller)));
                found.extend(r115_chosen(&put.choices, put.object, put.controller, false));
            }
            Event::SpellCopied(copy) => {
                found.push(Happened::R5503Stacked {
                    object: copy.object,
                    player: copy.controller,
                });
                found.push(Happened::Copied {
                    player: copy.controller,
                    spell: copy.object,
                });
                found.extend(targeted(
                    look,
                    &copy.choices,
                    (copy.object, copy.controller),
                ));
                found.extend(r115_copy_chosen(
                    copy.chose_targets,
                    &copy.choices,
                    (copy.object, copy.controller),
                ));
            }
            Event::AbilityCopied(copy) => {
                found.push(Happened::R5503Stacked {
                    object: copy.object,
                    player: copy.controller,
                });
                found.extend(targeted(
                    look,
                    &copy.choices,
                    (copy.object, copy.controller),
                ));
                found.extend(r115_copy_chosen(
                    copy.chose_targets,
                    &copy.choices,
                    (copy.object, copy.controller),
                ));
            }
            Event::TargetsChanged(change) => {
                let new = Choices {
                    targets: vec![change.added.clone()],
                    ..Choices::default()
                };
                found.extend(targeted(look, &new, (change.object.id, change.controller)));
                found.extend(r115_chosen(
                    &change.choices,
                    change.object.id,
                    change.controller,
                    true,
                ));
            }
            Event::PlayerLost { player, .. } => found.push(Happened::R1043Lost { player: *player }),
            Event::StepBegan { step } => found.push(Happened::Step {
                step: *step,
                active: post.turn().active(),
            }),
            other => about_players_and_permanents(other, look, &mut tapped, &mut found),
        }
        let fresh = did::did_happened(pre, post, event, &found[start..]);
        found.extend(fresh);
    }
    found.extend(did::controller_changes(pre, post, events));
    found
}

/// The attackers of `defender` that no creature blocks once that player, of a Two-Headed Giant team the last of the
/// two, has declared blockers ("attacks and isn't blocked", CR 509.1h, 805.10d).
fn w2e_unblocked(post: &GameState, defender: PlayerId) -> Vec<Happened> {
    if !combat::clj3_side_declared(post, defender) {
        return Vec::new();
    }
    post.combat()
        .attackers()
        .iter()
        .filter(|attacker| !attacker.blocked())
        .filter(|attacker| {
            attacker
                .defender(post)
                .is_some_and(|attacked| combat::defends(post, attacked, defender))
        })
        .map(|attacker| Happened::Unblocked {
            attacker: attacker.object(),
        })
        .collect()
}

/// The attackers `player` blocks with `blocks`, each with its blockers; of a Two-Headed Giant team the last to
/// declare speaks for both, so that a creature both block becomes blocked once (CR 805.10d).
fn clj3_blocked(
    post: &GameState,
    player: PlayerId,
    blocks: &[(ObjectId, ObjectId)],
) -> Vec<Happened> {
    if !combat::clj3_side_declared(post, player) {
        return Vec::new();
    }
    let pairs: Vec<(ObjectId, ObjectId)> = if post.shares_life() {
        let attackers = post.combat().attackers().iter();
        attackers
            .flat_map(|attacker| {
                let by = attacker.blockers().iter();
                by.map(|blocker| (*blocker, attacker.object()))
            })
            .collect()
    } else {
        blocks.to_vec()
    };
    let mut blocked: Vec<(ObjectId, Vec<ObjectId>)> = Vec::new();
    for (blocker, attacker) in pairs {
        match blocked.iter_mut().find(|(of, _)| *of == attacker) {
            Some((_, blockers)) => blockers.push(blocker),
            None => blocked.push((attacker, vec![blocker])),
        }
    }
    blocked
        .into_iter()
        .map(|(attacker, blockers)| Happened::BecameBlocked { attacker, blockers })
        .collect()
}

/// How many spells every player cast this turn before the one the event casts: the count after the batch less that spell
/// and the casts that follow it in the batch (`later`).
fn cast_before(post: &GameState, later: &[Event]) -> u32 {
    let total: u32 = post
        .players()
        .iter()
        .map(|player| post.tallied(player.id(), Tally::Cast))
        .sum();
    let after = later
        .iter()
        .filter(|event| matches!(event, Event::SpellCast { .. }))
        .count();
    total.saturating_sub(u32::try_from(after).unwrap_or(u32::MAX).saturating_add(1))
}

/// The crime of a spell or ability `player` announced with `choices`, if it is one.
fn w11c_crime(post: &GameState, player: PlayerId, choices: &Choices) -> Option<Happened> {
    super::w11c_crime::w11c_is_crime(post, player, choices)
        .then_some(Happened::W11cCrime { player })
}

/// The mana a cast of `player` spent, as the move of their turn's total of mana spent on spells: the total after the
/// batch less what their casts later in the batch spent. A cast that spent no mana expends nothing.
fn w9a_expended(
    post: &GameState,
    later: &[Event],
    player: PlayerId,
    choices: &Choices,
) -> Option<Happened> {
    let len = |mana: &[mtg_core::mana::ManaType]| u32::try_from(mana.len()).unwrap_or(u32::MAX);
    let spent = len(choices.spent());
    let after: u32 = later
        .iter()
        .filter_map(|event| match event {
            Event::SpellCast {
                player: who,
                choices,
                ..
            } if *who == player => Some(len(choices.spent())),
            _ => None,
        })
        .fold(0, u32::saturating_add);
    let to = post
        .tallied(player, Tally::W9aSpellMana)
        .saturating_sub(after);
    (spent > 0).then(|| Happened::Expended {
        player,
        from: to.saturating_sub(spent),
        to,
    })
}

/// Which of the spells `player` cast this turn that `what` selects, as they were cast, the spell `spell` is ("your first
/// instant or sorcery spell each turn"); none when it is not in the turn's log.
fn nth_cast_of(
    scope: &Scope<'_>,
    player: PlayerId,
    spell: ObjectId,
    what: &Selector,
) -> Option<u32> {
    let logged = &scope.state.tallies.logged;
    let mut judge = scope.clone();
    judge
        .snapshots
        .extend(logged.iter().map(|(_, _, shot)| &**shot));
    let mut count = 0u32;
    for (kind, who, shot) in logged {
        if *kind != TallyEvent::SpellCast || *who != player {
            continue;
        }
        let reference = ObjectRef {
            id: shot.id,
            counter: shot.counter,
        };
        if judge.selects(what, reference).unwrap_or(false) {
            count = count.saturating_add(1);
        }
        if shot.id == spell {
            return Some(count);
        }
    }
    None
}

/// Which time of the turn the event of `player` and kind `kind` is: the count after the batch less the events of that kind
/// that follow it in the batch (`later`).
fn ordinal(post: &GameState, later: &[Event], player: PlayerId, kind: Tally) -> u32 {
    let same = |event: &Event| match (kind, event) {
        (Tally::Drawn | Tally::C6BlkDrawStepDrawn, Event::CardDrawn { player: who, .. })
        | (Tally::Cast, Event::SpellCast { player: who, .. })
        | (Tally::Gained, Event::LifeGained { player: who, .. })
        | (Tally::Cycled, Event::Cycled { player: who, .. })
        | (Tally::R5508DiceRolled, Event::DieRolled { player: who, .. })
        | (Tally::Surveilled, Event::Surveilled(Surveilled { player: who, .. }))
        | (Tally::L31aInvestigated, Event::Investigated { player: who })
        | (
            Tally::Tokens,
            Event::TokenCreated(TokenCreated {
                controller: who, ..
            }),
        ) => *who == player,
        (
            Tally::Losses,
            Event::LifeLost {
                player: who,
                amount,
            }
            | Event::LifePaid {
                player: who,
                amount,
                ..
            },
        ) => *who == player && *amount > 0,
        (
            Tally::Losses,
            Event::DamageDealt {
                target: DamageTarget::Player(who),
                amount,
                form,
                ..
            },
        ) => *who == player && form.life_lost(*amount) > 0,
        _ => false,
    };
    let after = post.tallied(player, kind);
    after
        .saturating_sub(u32::try_from(later.iter().filter(|e| same(e)).count()).unwrap_or(u32::MAX))
}

/// Which card of the draw step under way a draw by `player` is, when it is their own draw step (CR 504.1); 0 otherwise.
fn draw_step_ordinal(look: Look<'_>, player: PlayerId) -> u32 {
    if look.post.turn().step() != crate::turn::Step::Draw || !look.post.is_active(player) {
        return 0;
    }
    ordinal(look.post, look.later, player, Tally::C6BlkDrawStepDrawn)
}

/// Which time of the turn a loss of `amount` life is for `player`; none for a loss of nothing, which the turn does not count.
fn loss_ordinal(look: Look<'_>, player: PlayerId, amount: u32) -> u32 {
    if amount == 0 {
        return 0;
    }
    ordinal(look.post, look.later, player, Tally::Losses)
}

/// The best result among the die just rolled (`result`) and the dice the player rolls after it in the batch: what "if any of those
/// results was 10 or higher" reads for a roll of several dice (CR 706.2).
fn c11e_best_die(later: &[Event], player: PlayerId, result: u32) -> u32 {
    later
        .iter()
        .filter_map(|event| match event {
            Event::DieRolled {
                player: rolled,
                result,
                ..
            } if *rolled == player => Some(*result),
            _ => None,
        })
        .fold(result, u32::max)
}

/// Whether a die the player rolled is the first of its roll: no die of theirs since the step before it ended.
fn c11e_first_die(earlier: &[Event], player: PlayerId) -> bool {
    !earlier
        .iter()
        .rev()
        .take_while(|event| !matches!(event, Event::StepDone { .. }))
        .any(|event| matches!(event, Event::DieRolled { player: rolled, .. } if *rolled == player))
}

/// The step the game is in at the event: the last step begun earlier in its batch, else the step before the batch.
fn step_at(look: Look<'_>) -> crate::turn::Step {
    look.earlier
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::StepBegan { step } => Some(*step),
            _ => None,
        })
        .unwrap_or_else(|| look.pre.turn().step())
}

/// Where an event stands in its batch: the state before the batch, the state after it and the events that come before and after the event.
#[derive(Clone, Copy)]
struct Look<'a> {
    pre: &'a GameState,
    post: &'a GameState,
    earlier: &'a [Event],
    later: &'a [Event],
}

impl<'a> Look<'a> {
    /// The place of `events[at]` in its batch.
    fn at(pre: &'a GameState, post: &'a GameState, events: &'a [Event], at: usize) -> Self {
        Look {
            pre,
            post,
            earlier: &events[..at],
            later: &events[at + 1..],
        }
    }
}

/// The defense counters that the damage of a batch took off the battle `hit` (CR 120.3h), as one removal at the last
/// damage event of the batch to it, so a trigger on the counters sees what the whole batch did once. `amount` is the
/// damage of the event at hand; the counters it held are those it holds after the batch and the damage dealt to it.
fn defense_removed(look: Look<'_>, hit: ObjectId, amount: u32) -> Option<Happened> {
    let to_it = |event: &Event| match event {
        Event::DamageDealt {
            target: DamageTarget::Object(next),
            amount,
            ..
        } if *next == hit => Some(*amount),
        _ => None,
    };
    if look.later.iter().any(|event| to_it(event).is_some())
        || !crate::battle::is_battle(look.post, hit)
    {
        return None;
    }
    let dealt = amount.saturating_add(look.earlier.iter().filter_map(to_it).sum());
    let defense = CounterKind::defense();
    let held = look
        .post
        .object(hit)
        .and_then(GameObject::permanent)
        .map_or(0, |permanent| permanent.counters_of(&defense));
    let delta = -i32::try_from(dealt).ok()?;
    (dealt > 0).then_some(Happened::Counters {
        on: hit,
        counter: defense,
        delta,
        before: held.saturating_add(dealt),
        nth: 0,
        nth_kind: 0,
    })
}

/// How many counters of the kind `on` held before the change: those it holds after the batch, less this change and the
/// changes of the same counters that follow it in the batch.
fn counters_before(look: Look<'_>, changed: &CountersChanged, on: ObjectRef) -> u32 {
    let held = look
        .post
        .object(on.id)
        .filter(|object| object.counter() == on.counter)
        .and_then(GameObject::permanent)
        .map_or(0, |permanent| permanent.counters_of(&changed.counter));
    let later: i64 = look
        .later
        .iter()
        .filter_map(|event| match event {
            Event::CountersChanged(next)
                if next.on == changed.on && next.counter == changed.counter =>
            {
                Some(i64::from(next.delta))
            }
            _ => None,
        })
        .sum();
    let before = i64::from(held) - later - i64::from(changed.delta);
    u32::try_from(before.max(0)).unwrap_or(u32::MAX)
}

/// The object `id` as it was before the batch, which is how the turn's tallies name it.
fn before(look: Look<'_>, id: ObjectId) -> Option<ObjectRef> {
    let object = look.pre.object(id).or_else(|| look.post.object(id));
    object.map(GameObject::reference)
}

/// What a crew ability counts for its Vehicle, and a saddle ability for its Mount.
const fn crewed_tally(saddle: bool) -> Tally {
    if saddle {
        Tally::Saddled
    } else {
        Tally::Crewed
    }
}

/// A permanent becoming tapped: which time of the turn for it, and whether an earlier event of the batch declared it as an
/// attacker (the tap of attacking, CR 508.1f).
fn e16a_tapped(look: Look<'_>, object: ObjectId) -> Happened {
    let declared = look.earlier.iter().any(|event| {
        matches!(event, Event::AttackersDeclared { attackers, .. }
            if attackers.iter().any(|(attacker, _)| *attacker == object))
    });
    let nth = look.post.object(object).map_or(0, |held| {
        object_ordinal(look, held.reference(), None, Tally::E16aTapped)
    });
    Happened::Tapped {
        object,
        nth,
        declared,
    }
}

/// Which time of the turn the event of `kind` is for `object` (caused by what `by` controls, when it is given): the count
/// after the batch less the events of that kind for the object that follow it in the batch.
fn object_ordinal(look: Look<'_>, object: ObjectRef, by: Option<PlayerId>, kind: Tally) -> u32 {
    let by_them = |player: PlayerId| by.is_none_or(|by| by == player);
    let same = |event: &Event| match (kind, event) {
        (Tally::Attacked, Event::AttackersDeclared { attackers, .. }) => {
            attackers.iter().any(|(attacker, _)| *attacker == object.id)
        }
        (Tally::E16aTapped, Event::PermanentTapped { object: tapped }) => *tapped == object.id,
        (
            Tally::Damaged,
            Event::DamageDealt {
                target: DamageTarget::Object(hit),
                amount,
                ..
            },
        ) => *hit == object.id && *amount > 0,
        (
            Tally::R6018HitPlayer,
            Event::DamageDealt {
                source,
                target: DamageTarget::Player(_),
                amount,
                ..
            },
        ) => *source == object.id && *amount > 0 && in_combat_damage(look.post),
        (
            Tally::Targeted,
            Event::SpellCast {
                player, choices, ..
            },
        ) => by_them(*player) && choices.targeted_objects().contains(&object),
        (Tally::Targeted, Event::AbilityPutOnStack(put)) => {
            by_them(put.controller) && put.choices.targeted_objects().contains(&object)
        }
        (Tally::Countered, Event::CountersChanged(changed)) => {
            changed.delta > 0 && matches!(changed.on, Target::Object(on) if on.id == object.id)
        }
        (
            Tally::Crewed | Tally::Saddled,
            Event::Crewed {
                object: of, saddle, ..
            },
        ) => *of == object.id && crewed_tally(*saddle) == kind,
        (Tally::Targeted, Event::SpellCopied(copy)) => {
            by_them(copy.controller) && copy.choices.targeted_objects().contains(&object)
        }
        (Tally::Targeted, Event::AbilityCopied(copy)) => {
            by_them(copy.controller) && copy.choices.targeted_objects().contains(&object)
        }
        (Tally::Targeted, Event::TargetsChanged(change)) => {
            by_them(change.controller) && change.added.contains(&Target::Object(object))
        }
        _ => false,
    };
    let later = look.later.iter().filter(|event| same(event)).count();
    let after = look.post.object_tallied(object, by, kind);
    after.saturating_sub(u32::try_from(later).unwrap_or(u32::MAX))
}

/// Which time this turn counters of the changed kind were put on `on`: the turn's count after the batch, less the puts
/// of that kind on it that follow in the batch.
fn r120_kind_ordinal(look: Look<'_>, changed: &CountersChanged, on: ObjectRef) -> u32 {
    let later = look
        .later
        .iter()
        .filter(|event| {
            matches!(event, Event::CountersChanged(other)
                if other.delta > 0
                    && other.counter == changed.counter
                    && matches!(other.on, Target::Object(at) if at.id == on.id))
        })
        .count();
    let after = look
        .post
        .tallies
        .r120_counter_kinds
        .get(&(on, changed.counter.clone()))
        .copied()
        .unwrap_or(0);
    after.saturating_sub(u32::try_from(later).unwrap_or(u32::MAX))
}

/// The targets chosen for the spell or ability `by`, which `controller` controls, each once.
fn targeted(
    look: Look<'_>,
    choices: &Choices,
    (by, controller): (ObjectId, PlayerId),
) -> Vec<Happened> {
    let mut chosen: Vec<Target> = Vec::new();
    for target in choices.targets.iter().flatten() {
        if !chosen.contains(target) {
            chosen.push(*target);
        }
    }
    let ordinals = |object: ObjectRef| {
        let of = |by| object_ordinal(look, object, by, Tally::Targeted);
        (of(Some(controller)), of(None))
    };
    chosen
        .into_iter()
        .map(|target| {
            let (nth, nth_any) = target.object().map_or((0, 0), ordinals);
            Happened::Targeted {
                target,
                by,
                nth,
                nth_any,
            }
        })
        .collect()
}

/// What `event` is, when it is about blocks, damage, life, cards drawn or cycled, taps, counters or attachments.
/// `tapped` holds the permanents of the batch tapped so far whose mana has not been added.
#[allow(clippy::too_many_lines)]
fn about_players_and_permanents(
    event: &Event,
    look: Look<'_>,
    tapped: &mut Vec<ObjectId>,
    found: &mut Vec<Happened>,
) {
    match event {
        Event::AttackersBlocked { attackers } => {
            found.extend(attackers.iter().map(|attacker| Happened::BecameBlocked {
                attacker: *attacker,
                blockers: Vec::new(),
            }));
        }
        // A creature that begins to block without a declaration blocks; its attacker becomes blocked only if it was not
        // blocked before.
        Event::R6400Blocks { blocker, attacker } => {
            found.push(Happened::Blocked {
                blocker: *blocker,
                attacker: *attacker,
            });
            found.push(Happened::Blocking {
                blocker: *blocker,
                attackers: vec![*attacker],
            });
            let was_blocked = look
                .pre
                .combat()
                .attackers()
                .iter()
                .any(|attack| attack.object() == *attacker && attack.blocked());
            if !was_blocked {
                found.push(Happened::BecameBlocked {
                    attacker: *attacker,
                    blockers: vec![*blocker],
                });
            }
        }
        Event::BlockersDeclared { blocks, player } => {
            found.extend(blocks.iter().map(|(blocker, attacker)| Happened::Blocked {
                blocker: *blocker,
                attacker: *attacker,
            }));
            let mut blocking = Vec::new();
            for (blocker, _) in blocks {
                if !blocking.contains(blocker) {
                    blocking.push(*blocker);
                    found.push(Happened::Blocking {
                        blocker: *blocker,
                        attackers: blocks
                            .iter()
                            .filter(|(by, _)| by == blocker)
                            .map(|(_, of)| *of)
                            .collect(),
                    });
                }
            }
            found.extend(clj3_blocked(look.post, *player, blocks));
            found.extend(w2e_unblocked(look.post, *player));
        }
        Event::DamageDealt {
            source,
            target,
            amount,
            form,
            ..
        } => {
            found.push(Happened::Damaged {
                source: *source,
                to: *target,
                combat: in_combat_damage(look.post),
                nth: match target {
                    DamageTarget::Object(hit) if *amount > 0 => before(look, *hit)
                        .map_or(0, |object| {
                            object_ordinal(look, object, None, Tally::Damaged)
                        }),
                    // The times the source dealt combat damage to a player this turn ("for the first time each turn").
                    DamageTarget::Player(_) if *amount > 0 && in_combat_damage(look.post) => {
                        before(look, *source).map_or(0, |object| {
                            object_ordinal(look, object, None, Tally::R6018HitPlayer)
                        })
                    }
                    _ => 0,
                },
                amount: *amount,
            });
            if let DamageTarget::Object(hit) = target {
                found.extend(defense_removed(look, *hit, *amount));
            }
            // Damage to a player makes them lose that much life (CR 120.3a), unless it is infect (poison counters, CR 120.3b)
            // or a rule says it causes none.
            if let DamageTarget::Player(player) = target
                && !matches!(
                    form,
                    DamageForm::Infect | DamageForm::NoLifeLoss | DamageForm::CountersApart
                )
            {
                // A life floor lets damage take less life than it deals (CR 614.1): the trigger sees the life lost.
                let lost = super::life_floor::damage_lost(
                    look.pre,
                    look.earlier,
                    *player,
                    form.life_lost(*amount),
                );
                if lost > 0 || *amount == 0 {
                    found.push(Happened::LifeLost {
                        player: *player,
                        amount: lost,
                        nth: loss_ordinal(look, *player, lost),
                        from_damage: true,
                    });
                }
            }
        }
        Event::DamagePrevented {
            target: DamageTarget::Player(player),
            amount,
            ..
        } => found.push(Happened::DamagePrevented {
            player: *player,
            amount: *amount,
        }),
        Event::LifeGained { player, amount } => found.push(Happened::LifeGained {
            player: *player,
            amount: *amount,
            nth: ordinal(look.post, look.later, *player, Tally::Gained),
        }),
        Event::LifePaid {
            player,
            amount,
            beyond,
        } => found.push(Happened::LifeLost {
            player: *player,
            amount: amount.saturating_add(*beyond),
            nth: loss_ordinal(look, *player, *amount),
            from_damage: false,
        }),
        Event::LifeLost { player, amount } => found.push(Happened::LifeLost {
            player: *player,
            amount: *amount,
            nth: loss_ordinal(look, *player, *amount),
            from_damage: false,
        }),
        Event::FirstDrawRevealed {
            player,
            card,
            sources,
        } => found.push(Happened::FirstDrawRevealed {
            player: *player,
            card: *card,
            sources: sources.clone(),
        }),
        Event::CardDrawn { player, object } => found.push(Happened::Drew {
            player: *player,
            card: *object,
            nth: ordinal(look.post, look.later, *player, Tally::Drawn),
            in_draw_step: draw_step_ordinal(look, *player),
        }),
        Event::PermanentTapped { object } => {
            tapped.push(*object);
            found.push(e16a_tapped(look, *object));
        }
        Event::PermanentUntapped { object } => found.push(Happened::Untapped {
            object: *object,
            untap_step: step_at(look) == crate::turn::Step::Untap,
        }),
        Event::PermanentPhasedOut { object, .. } => {
            found.push(Happened::PhasedOut { object: *object });
        }
        Event::PermanentPhasedIn { object } => found.push(Happened::PhasedIn { object: *object }),
        Event::ManaAdded {
            player,
            mana,
            source: Some(source),
            ..
        } => {
            if let Some(at) = tapped.iter().position(|object| object == source) {
                tapped.remove(at);
                found.push(Happened::TappedForMana {
                    object: *source,
                    player: *player,
                    made: vec![*mana],
                });
            } else if let Some(Happened::TappedForMana { made, .. }) =
                found.iter_mut().rev().find(|happened| {
                    matches!(happened, Happened::TappedForMana { object, player: by, .. }
                        if object == source && by == player)
                })
            {
                // The rest of the mana of the same tap ("for {C}{C}").
                made.push(*mana);
            } else if crate::r281_mana_at_priority::taps_for_it(look.pre, *source) {
                // The tap paid for a mana ability that asked something first (Springleaf Drum, CR 106.12).
                found.push(Happened::TappedForMana {
                    object: *source,
                    player: *player,
                    made: vec![*mana],
                });
            }
        }
        Event::CountersChanged(changed) => match changed.on {
            Target::Object(on) => found.push(Happened::Counters {
                on: on.id,
                counter: changed.counter.clone(),
                delta: changed.delta,
                before: counters_before(look, changed, on),
                nth: if changed.delta > 0 {
                    object_ordinal(look, on, None, Tally::Countered)
                } else {
                    0
                },
                nth_kind: if changed.delta > 0 {
                    r120_kind_ordinal(look, changed, on)
                } else {
                    0
                },
            }),
            Target::Player(player) => found.push(Happened::PlayerCounters {
                player,
                counter: changed.counter.clone(),
                delta: changed.delta,
            }),
        },
        Event::Attached { object, to } => found.push(Happened::Attached {
            attachment: *object,
            to: *to,
        }),
        Event::Cycled { player, object, x } => found.push(Happened::Cycled {
            player: *player,
            card: *object,
            x: *x,
            nth: ordinal(look.post, look.later, *player, Tally::Cycled),
        }),
        Event::Surveilled(surveilled) => found.push(Happened::Surveilled {
            player: surveilled.player,
            nth: ordinal(look.post, look.later, surveilled.player, Tally::Surveilled),
        }),
        Event::Investigated { player } => found.push(Happened::Investigated {
            player: *player,
            nth: ordinal(look.post, look.later, *player, Tally::L31aInvestigated),
        }),
        Event::RingTempted { player, bearer, .. } => found.push(Happened::RingTempted {
            player: *player,
            bearer: *bearer,
        }),
        Event::MonarchChanged { player, .. } => {
            found.push(Happened::BecameMonarch { player: *player });
        }
        Event::InitiativeTaken { player, .. } => {
            found.push(Happened::TookInitiative { player: *player });
        }
        Event::Ventured(ventured) => found.push(Happened::Ventured {
            player: ventured.player,
            object: ventured.object,
            room: ventured.room,
        }),
        Event::DungeonCompleted { player, .. } => {
            found.push(Happened::CompletedDungeon { player: *player });
        }
        Event::DayNightChanged { to } => found.push(Happened::DayNightChanged {
            from: look
                .earlier
                .iter()
                .rev()
                .find_map(|earlier| match earlier {
                    Event::DayNightChanged { to } => Some(Some(*to)),
                    _ => None,
                })
                .unwrap_or_else(|| look.pre.day_night()),
            to: *to,
        }),
        Event::Proliferated { player } => found.push(Happened::Proliferated { player: *player }),
        Event::RolledToVisit {
            player,
            result,
            visited,
        } => {
            found.push(Happened::RolledToVisit {
                player: *player,
                result: *result,
            });
            found.extend(
                visited
                    .iter()
                    .map(|attraction| Happened::VisitedAttraction {
                        player: *player,
                        attraction: *attraction,
                    }),
            );
        }
        Event::PhaseBegan { player, emblem } => found.push(Happened::PhaseBegan {
            player: *player,
            emblem: *emblem,
        }),
        Event::P170bCranked {
            player,
            contraptions,
            ..
        } => found.extend(
            contraptions
                .iter()
                .map(|contraption| Happened::P170bCranked {
                    player: *player,
                    contraption: *contraption,
                }),
        ),
        Event::PrizeClaimed { player, attraction } => found.push(Happened::PrizeClaimed {
            player: *player,
            attraction: *attraction,
        }),
        // Opening an Attraction moves the top card of the deck onto the battlefield (CR 701.51c).
        Event::ZoneChanged {
            object,
            from: Zone::Command(player),
            to: Zone::Battlefield,
            ..
        } if look.pre.in_attraction_deck(*object) => {
            found.push(Happened::OpenedAttraction { player: *player });
        }
        Event::R6401Mentored {
            mentor, mentored, ..
        } => found.push(Happened::R6401Mentored {
            mentor: *mentor,
            mentored: *mentored,
        }),
        Event::DieRolled {
            player,
            sides,
            result,
            natural,
        } => found.push(Happened::DiceRolled {
            player: *player,
            first: c11e_first_die(look.earlier, *player),
            highest: natural.unwrap_or(*result) == *sides,
            result: *result,
            natural: natural.unwrap_or(*result),
            best: c11e_best_die(look.later, *player, *result),
            nth: ordinal(look.post, look.later, *player, Tally::R5508DiceRolled),
        }),
        Event::Clashed {
            player, won: true, ..
        } => {
            found.push(Happened::W15cClashWon { player: *player });
        }
        Event::CoinFlipped {
            player,
            won: true,
            uncalled: false,
            ..
        } => {
            found.push(Happened::CoinFlipWon { player: *player });
        }
        Event::Amassed { player, .. } => found.push(Happened::Amassed { player: *player }),
        Event::Bolstered { player, .. } => found.push(Happened::Bolstered { player: *player }),
        Event::Monstrous { object, player, x } => found.push(Happened::Monstrous {
            object: *object,
            player: *player,
            x: *x,
        }),
        Event::Renowned { object, player } => found.push(Happened::Renowned {
            object: *object,
            player: *player,
        }),
        Event::Exploited {
            object,
            player,
            sacrificed,
        } => found.push(Happened::Exploited {
            object: *object,
            sacrificed: *sacrificed,
            player: *player,
        }),
        Event::Crewed {
            object,
            player,
            saddle,
            creatures,
        } => {
            let nth = before(look, *object).map_or(0, |named| {
                object_ordinal(look, named, None, crewed_tally(*saddle))
            });
            let (object, player) = (*object, *player);
            found.push(if *saddle {
                Happened::Saddled {
                    object,
                    player,
                    nth,
                }
            } else {
                Happened::Crewed {
                    object,
                    player,
                    nth,
                    creatures: u32::try_from(creatures.len()).unwrap_or(u32::MAX),
                }
            });
        }
        Event::ClassLevelGained {
            object,
            player,
            level,
        } => found.push(Happened::ClassLevel {
            object: *object,
            player: *player,
            level: *level,
        }),
        Event::TurnedFaceUp { object, player, x } => found.push(Happened::TurnedFaceUp {
            object: *object,
            player: *player,
            x: *x,
        }),
        Event::Mutated { object, player, .. } => found.push(Happened::Mutated {
            object: *object,
            player: *player,
        }),
        Event::Adapted { object, player } => found.push(Happened::Adapted {
            object: *object,
            player: *player,
        }),
        Event::Explored { object, player, .. } => found.push(Happened::Explored {
            object: *object,
            player: *player,
        }),
        Event::Exerted { object, player } => found.push(Happened::Exerted {
            object: *object,
            player: *player,
        }),
        Event::Connived { object, player } => found.push(Happened::Connived {
            object: *object,
            player: *player,
        }),
        _ => {}
    }
}

/// What the batch has used up so far, so that two events of one batch cannot use an ability up twice.
#[derive(Debug, Default)]
struct Used<'a> {
    limits: BTreeSet<(ObjectRef, AbilitySource, usize)>,
    /// The abilities that triggered on a sacrifice and on nothing that comes of it, in the event at hand.
    acts: BTreeSet<(ObjectRef, AbilitySource, usize)>,
    delayed: BTreeSet<DelayedId>,
    /// The regeneration shields the batch used up.
    shields: BTreeSet<EffectId>,
    /// The spell or ability that caused the batch, for `TriggerPattern::Caused`.
    caused: Option<super::CausedBy>,
    /// The state after the batch, in which the "if" of a trigger on an activation is judged.
    after: Option<&'a GameState>,
    /// The permanents that came with the batch while a card left a graveyard.
    arrived: Vec<ObjectId>,
}

/// The cause of a trigger about `subjects`, with the objects among them as they are in `state`.
fn cause(state: &GameState, subjects: Vec<Target>) -> Cause {
    counted(state, subjects, 0)
}

/// `cause` with `other`, an object the event is not about, as it is in `state`: its controller is known once it is gone.
fn seen_too(mut cause: Cause, state: &GameState, other: ObjectRef) -> Cause {
    cause.snapshots.extend(snapshot(state, other.id));
    cause
}

/// The cause of a trigger on `entered` entering the battlefield from the zone `from`: that of an Aura or an Equipment goes
/// against what it entered attached to, whatever it is moved to later. It names the player who put it there when that is
/// not its controller.
fn entered_by(
    mut cause: Cause,
    scope: &Scope<'_>,
    what: &Selector,
    entered: ObjectRef,
    from: Zone,
) -> Cause {
    let state = scope.state;
    let Some(object) = state.object(entered.id) else {
        return cause;
    };
    let host = (object.permanent().and_then(PermanentState::attached_to))
        .filter(|_| mtg_cards::binds::enters_attached(what));
    let host = host.and_then(|host| state.object(host.id));
    if let Some(host) = host {
        cause.against = Some(Target::Object(host.reference()));
        cause.snapshots.extend(snapshot(state, host.id()));
    }
    let controller = controller_of_object(state, object);
    let causer = scope.caused.map(|caused| caused.player);
    let putter = crate::replace::putter(causer, from, controller);
    cause.r115_causer = Some(putter).filter(|putter| *putter != controller);
    cause
}

/// The cause of a trigger about a permanent described by what is attached to it ("whenever an enchanted creature dies"),
/// with what was attached to it as it was in `state`: "each Aura you controlled that was attached to it" counts tokens
/// and Auras of other owners too, which have left by the time the trigger resolves (CR 608.2h).
fn cle2_with_attached(mut cause: Cause, state: &GameState, what: &Selector) -> Cause {
    if what
        .0
        .iter()
        .any(|pred| matches!(pred, Pred::HasAttached(_)))
    {
        let attached: Vec<ObjectId> = cause
            .snapshots
            .iter()
            .filter(|shot| shot.zone == Zone::Battlefield)
            .flat_map(|shot| shot.attachments.iter().copied())
            .collect();
        cause
            .snapshots
            .extend(attached.into_iter().filter_map(|id| snapshot(state, id)));
    }
    cause
}

/// The cause of a trigger on casting a spell with a single target ("a spell that targets only a single creature"): the
/// spell goes against that target, as the object it is as the spell is cast, whatever becomes of either (CR 608.2h).
fn cle2_against_its_target(
    mut cause: Cause,
    state: &GameState,
    what: &Selector,
    spell: ObjectRef,
) -> Cause {
    let one = |pred: &Pred| matches!(pred, Pred::SingleTarget | Pred::R114TargetsOnlyOne(_));
    if !what.0.iter().any(one) {
        return cause;
    }
    cause.against = state
        .object(spell.id)
        .and_then(|spell| spell.choices().targets.iter().flatten().next().copied());
    if let Some(target) = cause.against.and_then(Target::object) {
        cause.snapshots.extend(snapshot(state, target.id));
    }
    cause
}

/// What an attacker attacks, as what its event goes against.
fn attacked(state: &GameState, at: AttackTarget) -> Option<Target> {
    match at {
        AttackTarget::Player(player) => Some(Target::Player(player)),
        AttackTarget::Planeswalker(walker) => state
            .object(walker)
            .map(|walker| Target::Object(walker.reference())),
    }
}

/// The same for an event of the given amount (`Amount::Triggering`).
fn counted(state: &GameState, subjects: Vec<Target>, amount: u32) -> Cause {
    let snapshots = subjects
        .iter()
        .filter_map(|subject| subject.object())
        .filter_map(|object| snapshot(state, object.id))
        .collect();
    Cause {
        r115_causer: None,
        r121_made: Vec::new(),
        dealers: Vec::new(),
        subjects,
        snapshots,
        amount,
        source: None,
        against: None,
        counters: Vec::new(),
        r111_paid: Vec::new(),
        bound: Vec::new(),
        r113_spent_from: Vec::new(),
        event: None,
        ability: None,
    }
}

/// How the source of the ability that resolves was, when that source dealt damage after it left the battlefield ("sacrifice
/// this creature: it deals 1 damage"): its last known information is what the damage came from (CR 608.2h, 113.7a).
fn dealt_as_it_was(state: &GameState, dealer: ObjectId) -> Option<&Snapshot> {
    let item = state.object(state.resolving()?.object)?;
    let shot = item.ability()?.snapshot();
    let gone = (state.object(dealer)).is_none_or(|object| object.counter() != shot.counter);
    (shot.id == dealer && gone).then_some(shot)
}

/// What `pattern` finds in `happened`, judged in the state of `scope`, as the cause of the trigger.
// One arm for each pair of a pattern and an event; they share the state and the closures above them.
#[allow(clippy::too_many_lines)]
fn matching(pattern: &TriggerPattern, happened: &Happened, scope: &Scope<'_>) -> Option<Cause> {
    let state = scope.state;
    let object = |id: ObjectId| state.object(id).map(GameObject::reference);
    match (pattern, happened) {
        (TriggerPattern::AnyOf(patterns), _) => patterns
            .iter()
            // Cycling a card is discarding it, so "whenever you cycle or discard a card" triggers on the discard and not
            // on the cycling once more (the Archfiend of Ifnir ruling, CR 702.29d).
            .filter(|inner| {
                !matches!(inner, TriggerPattern::Cycled { .. })
                    || !patterns
                        .iter()
                        .any(|other| matches!(other, TriggerPattern::Discarded { .. }))
            })
            .find_map(|inner| matching(inner, happened, scope)),
        (
            TriggerPattern::ZoneChange {
                what,
                from: left,
                to: entered,
            },
            Happened::Moved {
                object: moved,
                from,
                to,
                ..
            },
        ) => {
            let named = |kind: &Option<ZoneKind>, zone: Zone| {
                kind.is_none_or(|kind| zone_kind(zone) == kind)
            };
            // `Happened::Arrived` tells the ability of the cards a permanent becomes.
            if *from == Zone::Battlefield && of_arrivals(pattern) {
                return None;
            }
            let reference = object(*moved)?;
            (named(left, *from) && named(entered, *to) && scope.selects(what, reference).ok()?)
                .then(|| {
                    let cause = cause(state, vec![Target::Object(reference)]);
                    let cause = cle2_with_attached(cause, state, what);
                    if *to == Zone::Battlefield {
                        entered_by(cause, scope, what, reference, *from)
                    } else {
                        cause
                    }
                })
        }
        (
            TriggerPattern::ZoneChange { what, to, .. },
            Happened::Arrived {
                object: card,
                to: zone,
            },
        ) => {
            let reference = object(*card)?;
            (of_arrivals(pattern)
                && *to == Some(zone_kind(*zone))
                && scope.selects(what, reference).ok()?)
            .then(|| cause(state, vec![Target::Object(reference)]))
        }
        // A resolved spell moves with no cause; a countered one with `Countered`.
        (
            TriggerPattern::ResolvedToGraveyard { what },
            Happened::Moved {
                object: moved,
                from: Zone::Stack,
                to: Zone::Graveyard(_),
                cause: None,
            },
        ) => {
            let reference = object(*moved)?;
            scope
                .selects(what, reference)
                .ok()?
                .then(|| cause(state, vec![Target::Object(reference)]))
        }
        (
            TriggerPattern::ZoneChangeExcept {
                what,
                except,
                owner,
                nor,
                to: entered,
            },
            Happened::Moved {
                object: moved,
                from,
                to,
                ..
            },
        ) => {
            let reference = object(*moved)?;
            // "Other than your hand" spares only that player's hand: an opponent's hand is another zone.
            let owners = owner
                .as_ref()
                .map(|who| scope.players(who))
                .transpose()
                .ok()?;
            let barred = zone_kind(*from) == *except
                && owners
                    .is_none_or(|owners| from.owner().is_some_and(|seat| owners.contains(&seat)));
            (!barred
                && nor.is_none_or(|kind| zone_kind(*from) != kind)
                && entered.is_none_or(|kind| zone_kind(*to) == kind)
                && scope.selects(what, reference).ok()?)
            .then(|| cause(state, vec![Target::Object(reference)]))
        }
        // A permanent that leaves the game with its owner leaves the battlefield and enters no zone (CR 603.6c): a pattern
        // names that as the move out of the game.
        (
            TriggerPattern::ZoneChange {
                what,
                from: Some(ZoneKind::Battlefield),
                to: None | Some(ZoneKind::Outside),
            },
            Happened::Clj2LeftGame { object: gone },
        ) => {
            let reference = object(*gone)?;
            scope.selects(what, reference).ok()?.then(|| {
                let cause = cause(state, vec![Target::Object(reference)]);
                cle2_with_attached(cause, state, what)
            })
        }
        (
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to: entered,
            },
            Happened::Created { object: made, .. },
        ) => {
            let reference = object(*made)?;
            (entered.is_none_or(|kind| kind == ZoneKind::Battlefield)
                && scope.selects(what, reference).ok()?)
            .then(|| cause(state, vec![Target::Object(reference)]))
        }
        (
            TriggerPattern::ZoneChange {
                what,
                from: None,
                to: Some(ZoneKind::Battlefield),
            },
            Happened::Clread25EnteredAttacking { object: joined },
        ) if super::clread25_enters_attacking::asks(what) => {
            let reference = object(*joined)?;
            (scope.selects(what, reference).ok()?)
                .then(|| cause(state, vec![Target::Object(reference)]))
        }
        (TriggerPattern::Attacks { what }, Happened::Attacked { attacker, at, .. }) => {
            let reference = object(*attacker)?;
            scope.selects(what, reference).ok()?.then(|| Cause {
                against: attacked(state, *at),
                ..cause(state, vec![Target::Object(reference)])
            })
        }
        (TriggerPattern::AttacksAlone { what }, Happened::AttackedAlone { attacker }) => {
            let reference = object(*attacker)?;
            scope
                .selects(what, reference)
                .ok()?
                .then(|| cause(state, vec![Target::Object(reference)]))
        }
        (
            TriggerPattern::AttacksPlayer { what, at },
            Happened::AttackedPlayer {
                attacker,
                player,
                planeswalker: false,
            },
        )
        | (
            TriggerPattern::AttacksPlayerOrPlaneswalker { what, at },
            Happened::AttackedPlayer {
                attacker, player, ..
            },
        ) => {
            let reference = object(*attacker)?;
            (scope.players(at).ok()?.contains(player) && scope.selects(what, reference).ok()?).then(
                || Cause {
                    against: Some(Target::Player(*player)),
                    ..cause(state, vec![Target::Object(reference)])
                },
            )
        }
        (TriggerPattern::PlayerAttacked { who }, Happened::PlayerAttacked { at }) => scope
            .players(who)
            .ok()?
            .contains(at)
            .then(|| cause(state, vec![Target::Player(*at)])),
        (
            TriggerPattern::PlayerAttacks { by, at },
            Happened::PlayerAttacks {
                by: attacking,
                at: defending,
                with,
            },
        ) => (scope.players(by).ok()?.contains(attacking)
            && scope.players(at).ok()?.contains(defending))
        .then(|| Cause {
            against: Some(Target::Player(*defending)),
            ..counted(state, vec![Target::Player(*attacking)], *with)
        }),
        (
            TriggerPattern::PutOnStack { what },
            Happened::R5503Stacked {
                object: put,
                player,
            },
        ) => {
            let reference = object(*put)?;
            let subjects = vec![Target::Object(reference), Target::Player(*player)];
            scope
                .selects(what, reference)
                .ok()?
                .then(|| cause(state, subjects))
        }
        (TriggerPattern::SpellCopied { what, by }, Happened::Copied { player, spell }) => {
            let reference = object(*spell)?;
            let subjects = vec![Target::Player(*player), Target::Object(reference)];
            (scope.players(by).ok()?.contains(player) && scope.selects(what, reference).ok()?)
                .then(|| cause(state, subjects))
        }
        (TriggerPattern::SpellCast { what, by }, Happened::Cast { player, spell, .. }) => {
            let reference = object(*spell)?;
            let subjects = vec![Target::Player(*player), Target::Object(reference)];
            (scope.players(by).ok()?.contains(player) && scope.selects(what, reference).ok()?).then(
                || {
                    let mut cause = counted(state, subjects, happened.amount());
                    // "If mana from a Treasure was spent to cast it" stays readable after the spell resolves.
                    cause.r113_spent_from = state
                        .object(reference.id)
                        .map_or_default(|spell| spell.mana_spent_from().to_vec());
                    cle2_against_its_target(cause, state, what, reference)
                },
            )
        }
        (
            TriggerPattern::Sacrificed { what, by },
            Happened::Moved {
                object: moved,
                from: Zone::Battlefield,
                cause: Some(ZoneCause::Sacrificed),
                ..
            },
        ) => {
            let reference = object(*moved)?;
            let sacrificer = controller_of(state, *moved)?;
            let subjects = vec![Target::Object(reference), Target::Player(sacrificer)];
            (scope.players(by).ok()?.contains(&sacrificer)
                && scope.selects(what, reference).ok()?)
            .then(|| cause(state, subjects))
        }
        (
            TriggerPattern::Milled {
                what,
                by,
                per_player,
            },
            Happened::Moved {
                object: milled,
                from: Zone::Library(owner),
                to: Zone::Graveyard(_),
                cause: Some(ZoneCause::Milled),
            },
        ) => {
            let reference = object(*milled)?;
            let mut subjects = vec![Target::Object(reference)];
            if *per_player {
                subjects.push(Target::Player(*owner));
            }
            (scope.players(by).ok()?.contains(owner) && scope.selects(what, reference).ok()?)
                .then(|| cause(state, subjects))
        }
        (
            TriggerPattern::R110ThatCombatBegins(mark),
            Happened::Step {
                step: Step::BeginCombat,
                active,
            },
        ) => (*mark != 0 && state.turn().r109_combat_mark() == *mark)
            .then(|| cause(state, vec![Target::Player(*active)])),
        (
            TriggerPattern::StepBegins { step, whose },
            Happened::Step {
                step: began,
                active,
            },
        ) => {
            if !step_begun(state, *step, *began) {
                None
            } else if scope.players(whose).ok()?.contains(active) {
                Some(cause(state, vec![Target::Player(*active)]))
            } else if let Some(mate) = scope
                .players(whose)
                .ok()?
                .into_iter()
                .find(|player| state.is_alive(*player) && state.is_active(*player))
            {
                // A teammate who shares the turn has the step too (CR 805.3).
                Some(cause(state, vec![Target::Player(mate)]))
            } else if whose.is_each_player() && !state.is_alive(*active) {
                // The steps of a turn without an active player still begin (CR 800.4) but name no player.
                Some(cause(state, Vec::new()))
            } else {
                None
            }
        }
        (
            TriggerPattern::BecomesTarget { what, by },
            Happened::Targeted {
                target, by: caster, ..
            },
        ) => becomes_target((what, by), (target, *caster), scope),
        (
            TriggerPattern::PlayerBecomesTarget { who, by },
            Happened::Targeted {
                target: Target::Player(targeted),
                by: caster,
                ..
            },
        ) => player_targeted((who, by), (*targeted, *caster), scope),
        (
            TriggerPattern::R115ChoosesTargets { quiet_own_name },
            Happened::R115TargetsChosen {
                object,
                player,
                changed,
            },
        ) => r115_targets_chosen(*quiet_own_name, (*object, *player, *changed), scope),
        (TriggerPattern::R1043Loses { who, controlled }, Happened::R1043Lost { player }) => {
            r1043_lost((who, controlled), *player, scope)
        }
        _ => matching_event(pattern, happened, scope),
    }
}

/// An object (`target`) chosen as a target of the spell or ability `caster`, judged against what the pattern (`what`
/// is targeted, `by` what) names. The subjects of the cause are the object, what targets it and its controller.
fn becomes_target(
    (what, by): (&Selector, &Selector),
    (target, caster): (&Target, ObjectId),
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    let Target::Object(targeted) = target else {
        return None;
    };
    let targeting = state.object(caster).map(GameObject::reference)?;
    let subjects = vec![
        Target::Object(*targeted),
        Target::Object(targeting),
        Target::Player(controller_of(state, caster)?),
    ];
    (scope.targeted_as(what, *targeted).ok()? && scope.selects(by, targeting).ok()?).then(|| {
        Cause {
            source: Some(targeting),
            ..cause(state, subjects)
        }
    })
}

/// Whether `cause` is the cause [`becomes_target`] makes: its subjects are an object, then the spell or ability that targets
/// it (the cause's source) and that one's controller. `Ref::Triggering` names the first alone ("that creature"), and the
/// others only where a player or a spell or ability on the stack is meant (`Scope::r603_parties`).
pub(crate) fn r603_targeting(cause: &Cause) -> bool {
    cause.ability.is_none()
        && matches!(
            cause.subjects.as_slice(),
            [Target::Object(_), Target::Object(by), Target::Player(_)] if cause.source == Some(*by)
        )
}

/// A player (`targeted`) chosen as a target of the spell or ability `caster`, judged against the players the pattern
/// names (`who`) and what it says targets them (`by`). The subjects of the cause are what targets the player and its
/// controller, so "that spell or ability" and "its controller" name them.
fn player_targeted(
    (who, by): (&Ref, &Selector),
    (targeted, caster): (PlayerId, ObjectId),
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    let targeting = state.object(caster).map(GameObject::reference)?;
    let subjects = vec![
        Target::Object(targeting),
        Target::Player(controller_of(state, caster)?),
    ];
    (scope.players(who).ok()?.contains(&targeted) && scope.selects(by, targeting).ok()?).then(
        || Cause {
            source: Some(targeting),
            ..cause(state, subjects)
        },
    )
}

/// What `pattern` finds in the player actions of a game: a venture, a die roll, a crime and the mana spent in a turn.
/// A visit of `attraction` by `player` against "whenever `who` visit(s) `what`" (any Attraction when `what` is empty).
fn p170_visited(
    who: &Ref,
    what: &mtg_cards::refs::Selector,
    player: PlayerId,
    attraction: ObjectId,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    let visited = state.object(attraction).map(GameObject::reference)?;
    let by = scope.players(who).is_ok_and(|p| p.contains(&player));
    (by && (what.is_empty() || scope.selects(what, visited).ok()?))
        .then(|| counted(state, vec![Target::Player(player)], 0))
}

// One arm for each player action a trigger waits for.
#[allow(clippy::too_many_lines)]
fn matching_player_action(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    let by = |who: &Ref, player: &PlayerId| scope.players(who).is_ok_and(|p| p.contains(player));
    match (pattern, happened) {
        (
            TriggerPattern::Ventured { who, room },
            Happened::Ventured {
                player,
                object,
                room: entered,
            },
        ) => (by(who, player)
            && room.is_none_or(|room| room == *entered && scope.source.id == *object))
        .then(|| counted(state, vec![Target::Player(*player)], 0)),
        (
            TriggerPattern::DoorUnlocked { who, door, fully },
            Happened::DoorUnlocked {
                player,
                object,
                door: unlocked,
                fully: last,
            },
        ) => (by(who, player)
            && door.is_none_or(|door| door == *unlocked && scope.source.id == *object)
            && (!*fully || *last))
            .then(|| counted(state, vec![Target::Player(*player)], 0)),
        // A pattern of results, a threshold or a highest result judges each die (CR 706.2), and so does "a die"; "one or
        // more dice" triggers once for each roll. The amount is the die's result, or for a roll the best of its dice.
        (
            TriggerPattern::DiceRolled {
                who,
                highest,
                results,
                at_least,
                natural: natural_only,
                each,
                ..
            },
            Happened::DiceRolled {
                player,
                first,
                highest: rolled_highest,
                result,
                natural,
                best,
                ..
            },
        ) => {
            // "a natural 20" reads the number the die showed, any other result the changed one (CR 706.2).
            let read = if *natural_only { natural } else { result };
            let each_die = *each || *highest || *at_least > 0 || !results.is_empty();
            (by(who, player)
                && (*first || each_die)
                && (!*highest || *rolled_highest)
                && (results.is_empty() || results.contains(read))
                && read >= at_least)
                .then(|| {
                    counted(
                        state,
                        vec![Target::Player(*player)],
                        if each_die { *read } else { *best },
                    )
                })
        }
        // A visit ability triggers for the Attraction its controller's roll lit up (CR 702.159a).
        (TriggerPattern::Visit {}, Happened::RolledToVisit { player, result }) => {
            (crate::characteristics::controller_of(state, scope.source.id) == Some(*player)
                && state
                    .lights(scope.source.id)
                    .is_some_and(|lights| lights.lit(*result)))
            .then(|| counted(state, vec![Target::Player(*player)], 0))
        }
        // A crank ability triggers for the Contraption its controller cranks.
        (
            TriggerPattern::P170bCranked {},
            Happened::P170bCranked {
                player,
                contraption,
            },
        ) => (scope.source.id == *contraption
            && crate::characteristics::controller_of(state, scope.source.id) == Some(*player))
        .then(|| counted(state, vec![Target::Player(*player)], 0)),
        // A prize ability triggers for the Attraction whose prize its controller claims.
        (TriggerPattern::Prize {}, Happened::PrizeClaimed { player, attraction }) => {
            (scope.source.id == *attraction
                && crate::characteristics::controller_of(state, scope.source.id) == Some(*player))
            .then(|| counted(state, vec![Target::Player(*player)], 0))
        }
        // The number rolled is the amount ("if you roll a 6").
        (TriggerPattern::RolledToVisit { who }, Happened::RolledToVisit { player, result }) => {
            by(who, player).then(|| counted(state, vec![Target::Player(*player)], *result))
        }
        (
            TriggerPattern::VisitedAttraction { who, what },
            Happened::VisitedAttraction { player, attraction },
        ) => p170_visited(who, what, *player, *attraction, scope),
        (TriggerPattern::OpenedAttraction { who }, Happened::OpenedAttraction { player })
        | (TriggerPattern::ClaimedPrize { who }, Happened::PrizeClaimed { player, .. }) => {
            by(who, player).then(|| counted(state, vec![Target::Player(*player)], 0))
        }
        (TriggerPattern::R6401Mentors { what }, Happened::R6401Mentored { mentor, mentored }) => {
            let mentored = state.object(*mentored).map(GameObject::reference)?;
            let mentor = state.object(*mentor).map(GameObject::reference)?;
            scope
                .selects(what, mentor)
                .ok()?
                .then(|| counted(state, vec![Target::Object(mentored)], 1))
        }
        (
            TriggerPattern::Ce6Crews { what, saddle },
            Happened::Ce6Crews {
                creature,
                of,
                saddle: saddled,
            },
        ) => {
            let of = state.object(*of).map(GameObject::reference)?;
            let creature = state.object(*creature).map(GameObject::reference)?;
            (saddle == saddled && scope.selects(what, creature).ok()?)
                .then(|| counted(state, vec![Target::Object(of)], 1))
        }
        (TriggerPattern::W11cCrime { who }, Happened::W11cCrime { player }) => {
            by(who, player).then(|| counted(state, vec![Target::Player(*player)], 0))
        }
        (TriggerPattern::Expend { who, n }, Happened::Expended { player, from, to }) => {
            (by(who, player) && *from < *n && *n <= *to)
                .then(|| counted(state, vec![Target::Player(*player)], 0))
        }
        (TriggerPattern::Did { .. }, Happened::Did { .. }) => {
            did::matching_did(pattern, happened, scope)
        }
        _ => None,
    }
}

/// What `pattern` finds in the events about a player or a permanent: damage, life, cards drawn, discarded and cycled,
/// taps, counters, blocks and attachments. The subjects of the cause (`Ref::Triggering`) are the recipient of damage and
/// the player who tapped for mana alone, so that damage to "that player" hits no creature that dealt it or land that was
/// tapped; the player and the card of a discard and of a cycling; the blocker alone, which goes against the attacker; what an
/// attachment is attached to, the attachment being the doer.
#[allow(clippy::too_many_lines)]
fn matching_event(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    let object = |id: ObjectId| state.object(id).map(GameObject::reference);
    let by = |who: &Ref, player: &PlayerId| scope.players(who).is_ok_and(|p| p.contains(player));
    let picks = |what: &Selector, reference: ObjectRef| scope.selects(what, reference).ok();
    match (pattern, happened) {
        (
            TriggerPattern::Nth { event, nth },
            Happened::Cast {
                player: caster,
                spell,
                ..
            },
        ) if matches!(&**event, TriggerPattern::SpellCast { what, .. } if !what.is_empty()) => {
            let TriggerPattern::SpellCast { what, .. } = &**event else {
                return None;
            };
            (nth_cast_of(scope, *caster, *spell, what) == Some(*nth))
                .then(|| matching(event, happened, scope))
                .flatten()
        }
        (TriggerPattern::Nth { event, nth }, happened) => (happened.nth_for(event) == Some(*nth))
            .then(|| matching(event, happened, scope))
            .flatten(),
        (TriggerPattern::Caused { inner, by, source }, happened) => {
            caused_by(scope, by.as_ref(), source)
                .then(|| matching(inner, happened, scope))
                .flatten()
                .map(|cause| r115_with_causer(cause, scope))
        }
        (TriggerPattern::R603Exactly { event, amount }, happened) => {
            // The life damage takes is that damage's own event, which a `DealsDamage` names (one event, one trigger).
            let damage_loss = matches!(
                happened,
                Happened::LifeLost {
                    from_damage: true,
                    ..
                }
            );
            (happened.amount() == *amount
                && !damage_loss
                && !matches!(happened, Happened::Batch(_)))
            .then(|| matching(event, happened, scope))
            .flatten()
        }
        (TriggerPattern::R111AbilityTriggered { .. }, happened) => {
            r111_on_trigger::r111_matching(pattern, happened, scope)
        }
        (TriggerPattern::R6701WhileActivating { inner, kind }, happened) => {
            r6701_activating(scope, *kind)
                .then(|| matching(inner, happened, scope))
                .flatten()
        }
        (TriggerPattern::R109WhileCasting { inner, way }, happened) => r109_casting(scope, *way)
            .then(|| matching(inner, happened, scope))
            .flatten(),
        (
            TriggerPattern::DealsDamage { source, to, combat },
            Happened::Damaged {
                source: dealer,
                to: hit,
                combat: was,
                amount,
                ..
            },
        ) => {
            let left = dealt_as_it_was(state, *dealer);
            let dealer = match left {
                Some(shot) => ObjectRef {
                    id: shot.id,
                    counter: shot.counter,
                },
                None => object(*dealer)?,
            };
            let recipient = match hit {
                DamageTarget::Player(player) => Target::Player(*player),
                DamageTarget::Object(hit) => Target::Object(object(*hit)?),
            };
            let named = to.as_ref().is_none_or(|to| {
                // "Defending" is the player the damage dealer attacks, whatever the ability's own source is (an Aura).
                if matches!(to, Ref::Defending) {
                    scope.defending_of(dealer.id).map(Target::Player) == Some(recipient)
                } else if matches!(to, Ref::OwnerOf(of) if **of == Ref::Dealer) {
                    // "its owner": the owner of the creature that deals the damage.
                    state
                        .object(dealer.id)
                        .map(|object| Target::Player(object.owner()))
                        == Some(recipient)
                } else {
                    scope.refs(to).is_ok_and(|named| named.contains(&recipient))
                }
            });
            let fits = match left {
                Some(shot) => {
                    let mut then = scope.clone();
                    then.snapshots.push(shot);
                    then.selects(source, dealer).ok()?
                }
                None => picks(source, dealer)?,
            };
            (combat.is_none_or(|wanted| wanted == *was) && named && fits).then(|| {
                let mut cause = counted(state, vec![recipient], *amount);
                // The source as it dealt the damage, so "that source's controller" is known once a spell that dealt
                // it has left the stack (CR 608.2h).
                cause
                    .snapshots
                    .extend(left.cloned().or_else(|| snapshot(state, dealer.id)));
                Cause {
                    source: Some(dealer),
                    ..cause
                }
            })
        }
        (
            TriggerPattern::DealsToughnessDamage { source, combat },
            Happened::Damaged {
                source: dealer,
                to: DamageTarget::Object(hit),
                combat: was,
                amount,
                ..
            },
        ) => {
            let dealer = object(*dealer)?;
            let hit = object(*hit)?;
            let toughness = crate::characteristics::characteristics(state, hit.id)
                .filter(crate::characteristics::Characteristics::is_creature)
                .and_then(|chars| chars.toughness)?;
            let equal = i64::from(*amount) == i64::from(toughness);
            (combat.is_none_or(|wanted| wanted == *was) && equal && picks(source, dealer)?).then(
                || {
                    let mut cause = counted(state, vec![Target::Object(hit)], *amount);
                    cause.snapshots.extend(snapshot(state, dealer.id));
                    Cause {
                        source: Some(dealer),
                        ..cause
                    }
                },
            )
        }
        (
            TriggerPattern::DealtExcess { what, combat },
            Happened::DealtExcess {
                object: hit,
                amount,
                combat: was,
            },
        ) => {
            let hit = object(*hit)?;
            (combat.is_none_or(|wanted| wanted == *was) && picks(what, hit)?)
                .then(|| counted(state, vec![Target::Object(hit)], *amount))
        }
        (
            TriggerPattern::RingTempts {
                who,
                bearer: wanted,
            },
            Happened::RingTempted { player, bearer },
        ) => {
            let chosen = (*bearer).and_then(object);
            let named = !wanted.is_empty();
            let fits = by(who, player)
                && (!named || chosen.is_some_and(|c| picks(wanted, c) == Some(true)));
            let mut subjects = vec![Target::Player(*player)];
            subjects.extend(chosen.filter(|_| named).map(Target::Object));
            fits.then(|| counted(state, subjects, happened.amount()))
        }
        (TriggerPattern::LifeGained { who }, Happened::LifeGained { player, .. })
        | (TriggerPattern::DamagePrevented { who }, Happened::DamagePrevented { player, .. })
        | (TriggerPattern::LifeLost { who }, Happened::LifeLost { player, .. })
        | (TriggerPattern::BecomesMonarch { who }, Happened::BecameMonarch { player })
        | (TriggerPattern::TakesInitiative { who }, Happened::TookInitiative { player })
        | (TriggerPattern::CompletedDungeon { who }, Happened::CompletedDungeon { player })
        | (TriggerPattern::Proliferated { who }, Happened::Proliferated { player })
        | (TriggerPattern::CoinFlipWon { who }, Happened::CoinFlipWon { player })
        | (TriggerPattern::W15cClashWon { who }, Happened::W15cClashWon { player })
        | (TriggerPattern::Amassed { who }, Happened::Amassed { player })
        | (TriggerPattern::Surveilled { who }, Happened::Surveilled { player, .. })
        | (TriggerPattern::Bolstered { who }, Happened::Bolstered { player }) => by(who, player)
            .then(|| counted(state, vec![Target::Player(*player)], happened.amount())),
        (
            TriggerPattern::PlayerCountersPut { who, counter },
            Happened::PlayerCounters {
                player,
                counter: kind,
                delta,
            },
        ) => {
            (*delta > 0 && counter.as_ref().is_none_or(|wanted| wanted == kind) && by(who, player))
                .then(|| counted(state, vec![Target::Player(*player)], happened.amount()))
        }
        (
            TriggerPattern::Drew {
                who,
                what,
                first_in_draw_step,
            },
            Happened::Drew {
                player,
                card,
                in_draw_step,
                ..
            },
        ) => {
            // The card is read where the batch left it: in the hand it was drawn into, or wherever an effect sent it since.
            let drawn = object(*card)?;
            let step = first_in_draw_step.is_none_or(|first| first == (*in_draw_step == 1));
            (step && by(who, player) && picks(what, drawn)?)
                .then(|| counted(state, vec![Target::Player(*player)], happened.amount()))
        }
        (
            TriggerPattern::FirstDrawRevealed { what },
            Happened::FirstDrawRevealed {
                player,
                card,
                sources,
            },
        ) => {
            // Only the reveal of this permanent's own rule triggers it ("this way"), for its controller.
            let revealed = object(*card)?;
            (sources.contains(&scope.source.id)
                && crate::characteristics::controller_of(state, scope.source.id) == Some(*player)
                && picks(what, revealed)?)
            .then(|| counted(state, vec![Target::Object(revealed)], 1))
        }
        (
            TriggerPattern::Discarded { what, by: who },
            Happened::Moved {
                object: card,
                from: Zone::Hand(player),
                cause: Some(ZoneCause::Discarded),
                ..
            },
        )
        | (TriggerPattern::Cycled { what, by: who }, Happened::Cycled { player, card, .. }) => {
            let card = object(*card)?;
            // A cycling carries the X of its cost as the amount (`Happened::amount`); a discard has none.
            let subjects = vec![Target::Player(*player), Target::Object(card)];
            (by(who, player) && picks(what, card)?)
                .then(|| counted(state, subjects, happened.amount()))
        }
        (
            TriggerPattern::DayNightChanges { to: wanted },
            Happened::DayNightChanged {
                from: Some(from),
                to,
            },
        ) => (from != to && wanted.is_none_or(|wanted| wanted == *to))
            .then(|| cause(state, Vec::new())),
        _ => matching_player_action(pattern, happened, scope)
            .or_else(|| matching_permanents(pattern, happened, scope))
            .or_else(|| r288_final_chapter::r288_matching(pattern, happened, scope))
            .or_else(|| phase_began(pattern, happened, scope))
            .or_else(|| r116_dilemma_matching(pattern, happened, scope))
            .or_else(|| r120_random_matching(pattern, happened, scope)),
    }
}

/// A phase's "when this phase begins" ability triggers for the emblem the phase just made.
fn phase_began(pattern: &TriggerPattern, happened: &Happened, scope: &Scope<'_>) -> Option<Cause> {
    match (pattern, happened) {
        (TriggerPattern::PhaseBegins {}, Happened::PhaseBegan { player, emblem }) => {
            (scope.source.id == *emblem)
                .then(|| counted(scope.state, vec![Target::Player(*player)], 0))
        }
        _ => None,
    }
}

/// What `pattern` finds in the events about permanents: taps, counters, blocks, attackers and attachments.
#[allow(clippy::too_many_lines)]
fn matching_permanents(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    // "Becomes untapped during your untap step": the untap step of the turn of the ability's controller.
    if let (
        TriggerPattern::Untapped {
            what,
            untap_step: true,
        },
        Happened::Untapped {
            object,
            untap_step: during,
        },
    ) = (pattern, happened)
    {
        let state = scope.state;
        let mine = state.active_players().contains(&scope.controller);
        let reference = state.object(*object).map(GameObject::reference)?;
        let picked = scope.selects(what, reference).ok()?;
        return (*during && mine && picked).then(|| cause(state, vec![Target::Object(reference)]));
    }
    let state = scope.state;
    let object = |id: ObjectId| state.object(id).map(GameObject::reference);
    let by = |who: &Ref, player: &PlayerId| scope.players(who).is_ok_and(|p| p.contains(player));
    let picks = |what: &Selector, reference: ObjectRef| scope.selects(what, reference).ok();
    let of_kind = |wanted: &Option<CounterKind>, kind: &CounterKind| {
        wanted.as_ref().is_none_or(|wanted| wanted == kind)
    };
    match (pattern, happened) {
        (
            TriggerPattern::Exploits { what },
            Happened::Exploited {
                object: actor,
                player,
                sacrificed,
            },
        ) => {
            let (actor, exploited) = (object(*actor)?, object(*sacrificed)?);
            picks(what, actor)?.then(|| {
                let found = cause(state, vec![Target::Player(*player), Target::Object(actor)]);
                Cause {
                    against: Some(Target::Object(exploited)),
                    ..seen_too(found, state, exploited)
                }
            })
        }
        (
            TriggerPattern::Explored { what },
            Happened::Explored {
                object: actor,
                player,
            },
        )
        | (
            TriggerPattern::Connived { what },
            Happened::Connived {
                object: actor,
                player,
            },
        )
        | (
            TriggerPattern::Exerted { what },
            Happened::Exerted {
                object: actor,
                player,
            },
        )
        | (
            TriggerPattern::BecomesMonstrous { what },
            Happened::Monstrous {
                object: actor,
                player,
                ..
            },
        )
        | (
            TriggerPattern::BecomesRenowned { what },
            Happened::Renowned {
                object: actor,
                player,
            },
        )
        | (
            TriggerPattern::BecomesCrewed { what },
            Happened::Crewed {
                object: actor,
                player,
                ..
            },
        )
        | (
            TriggerPattern::BecomesSaddled { what },
            Happened::Saddled {
                object: actor,
                player,
                ..
            },
        )
        | (
            TriggerPattern::TurnedFaceUp { what },
            Happened::TurnedFaceUp {
                object: actor,
                player,
                ..
            },
        )
        | (
            TriggerPattern::Mutates { what },
            Happened::Mutated {
                object: actor,
                player,
            },
        )
        | (
            TriggerPattern::Adapted { what },
            Happened::Adapted {
                object: actor,
                player,
            },
        ) => {
            let actor = object(*actor)?;
            picks(what, actor)?.then(|| {
                counted(
                    state,
                    vec![Target::Player(*player), Target::Object(actor)],
                    happened.amount(),
                )
            })
        }
        (
            TriggerPattern::BecomesLevel { what, level },
            Happened::ClassLevel {
                object: actor,
                player,
                level: reached,
            },
        ) => {
            let actor = object(*actor)?;
            (level == reached && picks(what, actor)?)
                .then(|| cause(state, vec![Target::Player(*player), Target::Object(actor)]))
        }
        (TriggerPattern::Tapped { what }, Happened::Tapped { object: tapped, .. })
        | (
            TriggerPattern::TappedNotAttacking { what },
            Happened::Tapped {
                object: tapped,
                declared: false,
                ..
            },
        )
        | (
            TriggerPattern::Untapped {
                what,
                untap_step: false,
            },
            Happened::Untapped { object: tapped, .. },
        )
        | (TriggerPattern::PhasedOut { what }, Happened::PhasedOut { object: tapped })
        | (TriggerPattern::PhasedIn { what }, Happened::PhasedIn { object: tapped }) => {
            let tapped = object(*tapped)?;
            picks(what, tapped)?.then(|| cause(state, vec![Target::Object(tapped)]))
        }
        (
            TriggerPattern::TappedForMana {
                what,
                by: who,
                produced,
                chosen_color,
            },
            Happened::TappedForMana {
                object: tapped,
                player,
                made,
            },
        ) => {
            let tapped = object(*tapped)?;
            // The event holds the permanent ("that land doesn't untap") and the player who tapped it ("that player").
            (by(who, player)
                && produced.is_none_or(|kind| made.contains(&kind))
                && (!chosen_color || crate::mana_bonus::makes_chosen(state, scope.source, made))
                && picks(what, tapped)?)
            .then(|| Cause {
                r121_made: made.clone(),
                ..cause(state, vec![Target::Object(tapped), Target::Player(*player)])
            })
        }
        (
            TriggerPattern::CountersPut { what, counter, .. }
            | TriggerPattern::CountersRemoved { what, counter },
            Happened::Counters {
                on,
                counter: kind,
                delta,
                ..
            },
        ) => {
            let putting = matches!(pattern, TriggerPattern::CountersPut { .. });
            let on = object(*on)?;
            ((*delta > 0) == putting && of_kind(counter, kind) && picks(what, on)?).then(|| {
                let mut found = counted(state, vec![Target::Object(on)], happened.amount());
                if putting {
                    found.counters = vec![(kind.clone(), delta.unsigned_abs())];
                }
                found
            })
        }
        // A chapter ability triggers when lore counters take the Saga from below its number to its number or more
        // (CR 714.2b), so several chapters trigger on one change that passes them.
        (
            TriggerPattern::Chapter { number },
            Happened::Counters {
                on,
                counter: kind,
                delta,
                before,
                ..
            },
        ) => {
            let on = object(*on)?;
            let after = before.saturating_add(delta.unsigned_abs());
            (*delta > 0
                && *kind == CounterKind::lore()
                && before < number
                && *number <= after
                && !crate::saga::mp6_read_past(state, on, *number, after)
                && picks(&Selector::this(), on)?)
            .then(|| counted(state, vec![Target::Object(on)], happened.amount()))
        }
        // "When the fourth plan counter is put on ~" triggers when counters of its kind take the permanent from below the
        // number to the number or more, as a chapter does.
        (
            TriggerPattern::NthCounterPut { counter, number },
            Happened::Counters {
                on,
                counter: kind,
                delta,
                before,
                ..
            },
        ) => {
            let on = object(*on)?;
            let after = before.saturating_add(delta.unsigned_abs());
            (*delta > 0
                && kind == counter
                && before < number
                && *number <= after
                && picks(&Selector::this(), on)?)
            .then(|| counted(state, vec![Target::Object(on)], happened.amount()))
        }
        // Once for each blocker, however many attackers it blocks (CR 509.3a).
        (TriggerPattern::Blocks { what, blocking }, Happened::Blocking { blocker, attackers }) => {
            let blocker = object(*blocker)?;
            if !picks(what, blocker)? {
                return None;
            }
            let mut first = None;
            for attacker in attackers {
                if let Some(attacker) = object(*attacker)
                    && picks(blocking, attacker)?
                {
                    first = Some(attacker);
                    break;
                }
            }
            let attacker = first?;
            Some(Cause {
                source: Some(blocker),
                against: Some(Target::Object(attacker)),
                ..seen_too(cause(state, vec![Target::Object(blocker)]), state, attacker)
            })
        }
        (
            TriggerPattern::BecomesBlocked {
                what,
                by,
                once: false,
            },
            Happened::Blocked { blocker, attacker },
        ) if !by.is_empty() => {
            let (blocker, attacker) = (object(*blocker)?, object(*attacker)?);
            (picks(what, attacker)? && picks(by, blocker)?).then(|| Cause {
                source: Some(blocker),
                against: Some(Target::Object(blocker)),
                ..seen_too(cause(state, vec![Target::Object(attacker)]), state, blocker)
            })
        }
        (
            TriggerPattern::BecomesBlocked { what, by, once },
            Happened::BecameBlocked { attacker, blockers },
        ) if by.is_empty() || *once => {
            let attacker = object(*attacker)?;
            if !picks(what, attacker)? {
                return None;
            }
            let mut matched = by.is_empty();
            for blocker in blockers {
                if !matched && let Some(blocker) = object(*blocker) {
                    matched = picks(by, blocker)?;
                }
            }
            let attacking = (state.combat().attackers().iter())
                .find(|attacking| attacking.object() == attacker.id)
                .map(crate::combat::Attacker::target);
            matched.then(|| Cause {
                against: attacking.and_then(|at| attacked(state, at)),
                ..cause(state, vec![Target::Object(attacker)])
            })
        }
        (TriggerPattern::Unblocked { what }, Happened::Unblocked { attacker }) => {
            let attacker = object(*attacker)?;
            picks(what, attacker)?.then(|| cause(state, vec![Target::Object(attacker)]))
        }
        (
            TriggerPattern::GroupAttacks { what, at_least, .. },
            Happened::AttackedTogether { attackers },
        ) => {
            let mut picked = Vec::new();
            for attacker in attackers {
                if let Some(attacker) = object(*attacker)
                    && picks(what, attacker)?
                {
                    picked.push(Target::Object(attacker));
                }
            }
            (picked.len() >= usize::try_from(*at_least).unwrap_or(usize::MAX)).then(|| {
                let count = u32::try_from(picked.len()).unwrap_or(u32::MAX);
                counted(state, picked, count)
            })
        }
        (
            TriggerPattern::Clread17GroupAttacksWalker { what, of },
            Happened::Clread17AttackedWalker {
                attackers,
                controller,
            },
        ) => {
            if !scope.players(of).ok()?.contains(controller) {
                return None;
            }
            let mut picked = Vec::new();
            for attacker in attackers {
                if let Some(attacker) = object(*attacker)
                    && picks(what, attacker)?
                {
                    picked.push(Target::Object(attacker));
                }
            }
            let count = u32::try_from(picked.len()).unwrap_or(u32::MAX);
            (!picked.is_empty()).then(|| Cause {
                against: Some(Target::Player(*controller)),
                ..counted(state, picked, count)
            })
        }
        (
            TriggerPattern::GroupAttacksAt {
                what,
                at,
                at_least,
                walkers: false,
                ..
            },
            Happened::AttackedTogetherAt {
                attackers,
                at: attacked,
            },
        )
        | (
            TriggerPattern::GroupAttacksAt {
                what,
                at,
                at_least,
                walkers: true,
                ..
            },
            Happened::R5502AttackedAtOrWalkers {
                attackers,
                at: attacked,
            },
        ) => {
            if !scope.players(at).ok()?.contains(attacked) {
                return None;
            }
            let mut picked = Vec::new();
            for attacker in attackers {
                if let Some(attacker) = object(*attacker)
                    && picks(what, attacker)?
                {
                    picked.push(Target::Object(attacker));
                }
            }
            (picked.len() >= usize::try_from(*at_least).unwrap_or(usize::MAX)).then(|| {
                let count = u32::try_from(picked.len()).unwrap_or(u32::MAX);
                Cause {
                    against: Some(Target::Player(*attacked)),
                    ..counted(state, picked, count)
                }
            })
        }
        (
            TriggerPattern::Attached { what, to },
            Happened::Attached {
                attachment,
                to: host,
            },
        ) => {
            let (attachment, host) = (object(*attachment)?, object(*host)?);
            let found = Cause {
                source: Some(attachment),
                ..seen_too(cause(state, vec![Target::Object(host)]), state, attachment)
            };
            // The permanent is judged with the attachment known, so "with mana value less than or equal to that
            // Aura's mana value" reads the Aura as `Dealer`.
            let judged = Scope {
                cause: Some(&found),
                ..scope.clone()
            };
            let to_ok = judged.selects(to, host).ok()?;
            (picks(what, attachment)? && to_ok).then_some(found)
        }
        // The permanent it left is the triggering object, while it is still one ("sacrifice that permanent").
        (
            TriggerPattern::Unattached { what, from },
            Happened::Unattached {
                attachment,
                from: host,
                ..
            },
        ) => {
            let attachment = object(*attachment)?;
            let host = object(*host).filter(|host| {
                state
                    .object(host.id)
                    .is_some_and(|found| found.zone() == Zone::Battlefield)
            });
            let host_fits = match host {
                Some(host) => picks(from, host)?,
                None => from.is_empty(),
            };
            (picks(what, attachment)? && host_fits)
                .then(|| cause(state, host.map(Target::Object).into_iter().collect()))
        }
        _ => None,
    }
}

/// Whether the step a pattern names is of the kind that began; which main phase it is (`SecondMain`) is asked with
/// [`step_begun`].
pub(crate) fn step_matches(named: mtg_cards::trigger::Step, began: Step) -> bool {
    use mtg_cards::trigger::Step as Named;
    matches!(
        (named, began),
        (Named::Untap, Step::Untap)
            | (Named::Upkeep, Step::Upkeep)
            | (Named::Draw, Step::Draw)
            | (Named::Main1, Step::Main1)
            | (Named::BeginCombat, Step::BeginCombat)
            | (Named::DeclareAttackers, Step::DeclareAttackers)
            | (Named::DeclareBlockers, Step::DeclareBlockers)
            | (Named::FirstStrikeDamage, Step::FirstStrikeDamage)
            | (Named::CombatDamage, Step::CombatDamage)
            | (Named::EndCombat, Step::EndCombat)
            | (Named::Main2 | Named::SecondMain, Step::Main2)
            | (Named::End, Step::End)
            | (Named::Cleanup, Step::Cleanup)
    )
}

/// Whether the step a pattern names is the one that just began: the second main phase is the first postcombat one.
fn step_begun(state: &GameState, named: mtg_cards::trigger::Step, began: Step) -> bool {
    step_matches(named, began)
        && (named != mtg_cards::trigger::Step::SecondMain || !state.turn().step_began_again())
}

/// Whether the events were caused by the trigger's controller casting a spell for the alternative cost `way`, its costs
/// paid with the cast.
fn r109_casting(scope: &Scope<'_>, way: mtg_cards::value::CastWay) -> bool {
    scope
        .caused
        .is_some_and(|caused| caused.player == scope.controller && caused.r109_casting == Some(way))
}

/// Whether the events were caused by the trigger's controller activating an ability of the kind `kind`.
fn r6701_activating(scope: &Scope<'_>, kind: mtg_cards::ability::ActivationKind) -> bool {
    scope
        .caused
        .is_some_and(|caused| caused.player == scope.controller && caused.activating == Some(kind))
}

/// Whether the spell or ability that caused the events is controlled by one of the players `by` names and is one of the
/// objects `source` selects; no cause is no match.
/// The cause with the player of the spell or ability that caused it kept (`Ref::R115Causer` as the trigger resolves).
fn r115_with_causer(cause: Cause, scope: &Scope<'_>) -> Cause {
    Cause {
        r115_causer: scope.caused.map(|caused| caused.player),
        r121_made: Vec::new(),
        ..cause
    }
}

fn caused_by(scope: &Scope<'_>, by: Option<&Ref>, source: &Selector) -> bool {
    let Some(caused) = scope.caused else {
        return false;
    };
    if let Some(who) = by
        && !scope
            .players(who)
            .is_ok_and(|players| players.contains(&caused.player))
    {
        return false;
    }
    source.is_empty()
        || caused
            .object
            .is_some_and(|object| scope.selects(source, object).unwrap_or(false))
}

/// What `pattern` finds in `happened`, held in debug builds to what the card DSL says the event binds (`mtg_cards::binds`),
/// which the checker of rules files trusts.
fn causes(pattern: &TriggerPattern, happened: &Happened, scope: &Scope<'_>) -> Vec<Cause> {
    let found = found_causes(pattern, happened, scope);
    debug_assert!(
        found.iter().all(|cause| as_bound(pattern, cause)),
        "{pattern:?} binds other things than `mtg_cards::binds` says: {found:?}"
    );
    found
}

/// Whether a cause names only what an event of the pattern binds.
fn as_bound(pattern: &TriggerPattern, cause: &Cause) -> bool {
    let player = |subject: &Target| matches!(subject, Target::Player(_));
    let about_player = cause.subjects.iter().any(player);
    let about_object = !cause.subjects.iter().all(player);
    mtg_cards::binds::binds(pattern).iter().any(|event| {
        (!about_player || event.player)
            && (!about_object || event.objects != mtg_cards::binds::Objects::Nothing)
            && (cause
                .subjects
                .first()
                .is_none_or(|first| player(first) == event.player_first)
                || (event.dealer && event.player && !event.player_first))
            && (cause.source.is_none() || event.dealer)
            && (cause.against.is_none() || event.against)
    })
}

/// What `pattern` finds in `happened`: one cause for an event, and for the events of a batch one for each player they
/// are about (or one in all when they are about none).
fn found_causes(pattern: &TriggerPattern, happened: &Happened, scope: &Scope<'_>) -> Vec<Cause> {
    match (pattern, happened) {
        // A batch among the patterns waits for the events together, the others for each event alone.
        (TriggerPattern::AnyOf(inner), _)
            if inner.iter().any(|member| {
                matches!(member, TriggerPattern::Batch(_)) || of_each_source(member)
            }) =>
        {
            inner
                .iter()
                .flat_map(|member| causes(member, happened, scope))
                .collect()
        }
        (TriggerPattern::Caused { inner, by, source }, happened) => {
            if caused_by(scope, by.as_ref(), source) {
                causes(inner, happened, scope)
                    .into_iter()
                    .map(|cause| r115_with_causer(cause, scope))
                    .collect()
            } else {
                Vec::new()
            }
        }
        (TriggerPattern::Batch(inner), Happened::Batch(members)) => {
            batch_causes(inner, members.iter(), scope)
        }
        (one, Happened::Batch(members)) if of_each_source(one) => {
            source_causes(one, members, scope)
        }
        (one, Happened::Damaged { .. }) if of_each_source(one) => Vec::new(),
        // The first damage of a turn to an object is the batch that holds the first event to it.
        (TriggerPattern::Nth { event, nth: 1 }, Happened::Batch(members))
            if matches!(&**event, TriggerPattern::Batch(inner)
                if matches!(**inner, TriggerPattern::DealsDamage { .. })) =>
        {
            let TriggerPattern::Batch(inner) = &**event else {
                return Vec::new();
            };
            let first: Vec<ObjectId> = members
                .iter()
                .filter_map(|member| match member {
                    Happened::Damaged {
                        to: DamageTarget::Object(hit),
                        nth: 1,
                        ..
                    } => Some(*hit),
                    _ => None,
                })
                .collect();
            let firsts = members.iter().filter(|member| {
                matches!(member, Happened::Damaged { to: DamageTarget::Object(hit), .. }
                    if first.contains(hit))
            });
            batch_causes(inner, firsts, scope)
        }
        // "Whenever you discard one or more cards for the first time each turn": the batch that holds the player's first
        // discards of the turn, any card; of a kind ("nonland cards"), the first discards of that kind.
        (TriggerPattern::Nth { event, nth: 1 }, Happened::Batch(members))
            if matches!(&**event, TriggerPattern::Batch(inner)
                if matches!(&**inner, TriggerPattern::Discarded { .. })) =>
        {
            let TriggerPattern::Batch(inner) = &**event else {
                return Vec::new();
            };
            let TriggerPattern::Discarded { what, .. } = &**inner else {
                return Vec::new();
            };
            if !what.is_empty() {
                let firsts = l293_discards::l293_first_discards_of(scope, members, what);
                return batch_causes(inner, firsts.into_iter(), scope);
            }
            let firsts = members
                .iter()
                .filter(|member| e16a_first_discards(scope.state, members, member));
            batch_causes(inner, firsts, scope)
        }
        // "Whenever one or more land cards are put into your graveyard from anywhere for the first time each turn".
        (TriggerPattern::Nth { event, nth: 1 }, Happened::Batch(members)) if matches!(&**event, TriggerPattern::Batch(inner) if inner.clfrst_kind().is_some()) =>
        {
            let TriggerPattern::Batch(inner) = &**event else {
                return Vec::new();
            };
            let mut found = batch_causes(inner, members.iter(), scope);
            found.retain(|_| clfrst_graved::first(scope, members, inner));
            found
        }
        (TriggerPattern::Batch(_), _) | (_, Happened::Batch(_)) => Vec::new(),
        // "Whenever a +1/+1 counter is put on ~" and "is removed from ~" trigger once for each counter (CR 603.2c), each
        // with an amount of one; "one or more counters" is a `Batch`.
        (one, Happened::Counters { delta, .. }) if mp6_each_counter(one) => {
            matching(pattern, happened, scope).map_or_default(|cause| {
                let counters = cause.counters.iter().map(|(kind, _)| (kind.clone(), 1));
                let one = Cause {
                    amount: 1,
                    counters: counters.collect(),
                    ..cause
                };
                (0..delta.unsigned_abs()).map(|_| one.clone()).collect()
            })
        }
        _ => matching(pattern, happened, scope).into_iter().collect(),
    }
}

/// Whether `member` is a discard of a player whose discards this turn are all in this batch: the turn's count after the
/// batch (`post`) equals the player's discards in it.
fn e16a_first_discards(post: &GameState, members: &[Happened], member: &Happened) -> bool {
    let discarder = |happened: &Happened| match happened {
        Happened::Moved {
            from: Zone::Hand(player),
            cause: Some(ZoneCause::Discarded),
            ..
        } => Some(*player),
        _ => None,
    };
    let Some(player) = discarder(member) else {
        return false;
    };
    let here = members
        .iter()
        .filter(|other| discarder(other) == Some(player))
        .count();
    usize::try_from(post.tallied(player, Tally::Discarded)).is_ok_and(|turn| turn == here)
}

/// Whether a damage pattern's recipient names players, so that its batch triggers once for each player dealt damage.
const fn names_players(to: Option<&Ref>) -> bool {
    matches!(
        to,
        Some(
            Ref::EachPlayer
                | Ref::Opponents
                | Ref::OtherPlayers
                | Ref::You
                | Ref::Defending
                | Ref::Chosen
        )
    )
}

/// Whether the events of a batch are grouped by the object they happen to: counters put on "a creature", and damage
/// dealt to "a creature" by whatever deals it.
fn clread12_of_each_object(pattern: &TriggerPattern) -> bool {
    match pattern {
        TriggerPattern::CountersPut { each, .. } => *each,
        TriggerPattern::DealsDamage { source, to, .. } => {
            source.is_empty() && matches!(to, Some(Ref::Each(_)))
        }
        _ => false,
    }
}

/// Whether what `pattern` describes is what triggered an ability with `cause`: the event itself, or for a batch a
/// member that happened to something the trigger is about ("one or more creatures you control enter").
fn clread12_caused(
    pattern: &TriggerPattern,
    happened: &Happened,
    cause: &Cause,
    scope: &Scope<'_>,
) -> bool {
    let Happened::Batch(members) = happened else {
        return matching(pattern, happened, scope).is_some();
    };
    members.iter().any(|member| {
        matching(pattern, member, scope).is_some_and(|found| {
            found
                .subjects
                .iter()
                .any(|subject| cause.subjects.contains(subject))
        })
    })
}

/// Whether a ban on triggering from `pattern` ("creatures entering don't cause abilities to trigger") covers an ability
/// with `cause`: the event itself, or for a batch everything the trigger is about.
fn clread12_banned(
    pattern: &TriggerPattern,
    happened: &Happened,
    cause: &Cause,
    scope: &Scope<'_>,
) -> bool {
    let Happened::Batch(members) = happened else {
        return matching(pattern, happened, scope).is_some();
    };
    let banned: Vec<Target> = members
        .iter()
        .filter_map(|member| matching(pattern, member, scope))
        .flat_map(|found| found.subjects)
        .collect();
    !cause.subjects.is_empty() && cause.subjects.iter().all(|about| banned.contains(about))
}

/// Whether the pattern is about spells and abilities that target, whatever they target.
fn about_targets(pattern: &TriggerPattern) -> bool {
    match pattern {
        TriggerPattern::BecomesTarget { .. } | TriggerPattern::PlayerBecomesTarget { .. } => true,
        TriggerPattern::AnyOf(patterns) => patterns.iter().all(about_targets),
        _ => false,
    }
}

/// Whether the pattern is of a source that deals damage, whatever it deals it to: the damage one source deals at once is
/// one event, however many players and permanents it is dealt to (CR 603.2c; the Blaze Commando and Tamanoa rulings). A
/// pattern that names what is dealt the damage is an event of each of those.
const fn of_each_source(pattern: &TriggerPattern) -> bool {
    matches!(pattern, TriggerPattern::DealsDamage { to: None, .. })
}

/// The causes of a pattern `of_each_source` in the events of a batch: one for each source, its amount the damage in all.
fn source_causes(pattern: &TriggerPattern, members: &[Happened], scope: &Scope<'_>) -> Vec<Cause> {
    let mut sources: Vec<ObjectId> = Vec::new();
    for member in members {
        if let Happened::Damaged { source, .. } = member
            && !sources.contains(source)
        {
            sources.push(*source);
        }
    }
    let of = |one: ObjectId| {
        let dealt = members.iter().filter(
            move |member| matches!(member, Happened::Damaged { source, .. } if *source == one),
        );
        batch_causes(pattern, dealt, scope)
    };
    let mut found: Vec<Cause> = sources.into_iter().flat_map(of).collect();
    for cause in &mut found {
        cause.source = cause.dealers.first().copied();
    }
    found
}

/// The causes of the `members` of a batch that `inner` finds: one for each spell or ability that targets, else one for each
/// player they are about (or one in all when they are about none). Damage is grouped by player only when `inner` names players as its recipients: damage to a
/// blocker and to a player at once is one batch for "Whenever ~ deals combat damage" (CR 603.2c). "Whenever a creature is
/// dealt damage" names no source: it is one event of each creature, whatever the number of sources.
fn batch_causes<'a>(
    inner: &TriggerPattern,
    members: impl Iterator<Item = &'a Happened>,
    scope: &Scope<'_>,
) -> Vec<Cause> {
    // "To one or more players": all the players of the batch are one group.
    let (inner, together) = match inner {
        TriggerPattern::AllPlayers(event) => (&**event, true),
        _ => (inner, false),
    };
    if let (true, TriggerPattern::R603Exactly { event, amount }) = (together, inner)
        && matches!(**event, TriggerPattern::LifeLost { .. })
    {
        return rk2_exact_losses(event, *amount, members, scope)
            .into_iter()
            .collect();
    }
    let damage = match inner {
        TriggerPattern::DealsDamage { to, .. } => Some(names_players(to.as_ref())),
        _ => None,
    };
    let counters = matches!(
        inner,
        TriggerPattern::CountersPut { .. }
            | TriggerPattern::CountersRemoved { .. }
            | TriggerPattern::PlayerCountersPut { .. }
    );
    let targeting = about_targets(inner);
    let mut groups: Vec<(Vec<Target>, Cause)> = Vec::new();
    for member in members {
        let Some(found) = matching(inner, member, scope) else {
            continue;
        };
        let on_objects = clread12_of_each_object(inner);
        let players: Vec<Target> = if targeting {
            // The targets of one spell or ability are one event, whoever controls another that targets with it.
            found.source.map(Target::Object).into_iter().collect()
        } else if on_objects {
            // "One or more counters are put on a creature" and "a creature is dealt damage" are events of each creature
            // (CR 603.2c); "on one or more creatures" is one event.
            found
                .subjects
                .iter()
                .filter(|subject| matches!(subject, Target::Object(_)))
                .copied()
                .collect()
        } else if together || damage == Some(false) {
            Vec::new()
        } else {
            found
                .subjects
                .iter()
                .filter(|subject| matches!(subject, Target::Player(_)))
                .copied()
                .collect()
        };
        // The damage dealt together is one amount ("that damage") and the counters put together one number ("that many");
        // any other batch counts its events.
        let weight = if damage.is_some() || counters {
            found.amount
        } else {
            1
        };
        let at = groups.iter().position(|(key, _)| *key == players);
        let at = at.unwrap_or_else(|| {
            groups.push((players, Cause::default()));
            groups.len() - 1
        });
        let group = &mut groups[at].1;
        if targeting {
            group.source = found.source;
        }
        if let Some(dealer) = found.source.filter(|_| damage.is_some())
            && !group.dealers.contains(&dealer)
        {
            group.dealers.push(dealer);
        }
        for subject in found.subjects {
            if !group.subjects.contains(&subject) {
                group.subjects.push(subject);
            }
        }
        for shot in found.snapshots {
            if !group.snapshots.contains(&shot) {
                group.snapshots.push(shot);
            }
        }
        group.amount = group.amount.saturating_add(weight);
        for (kind, count) in found.counters {
            match group.counters.iter_mut().find(|(had, _)| *had == kind) {
                Some((_, sum)) => *sum = sum.saturating_add(count),
                None => group.counters.push((kind, count)),
            }
        }
    }
    groups.into_iter().map(|(_, cause)| cause).collect()
}

/// Whether the pattern speaks of a single counter put or removed, by anyone or by a cause it names.
fn mp6_each_counter(pattern: &TriggerPattern) -> bool {
    match pattern {
        TriggerPattern::CountersPut { .. } | TriggerPattern::CountersRemoved { .. } => true,
        TriggerPattern::Caused { inner, .. } => mp6_each_counter(inner),
        _ => false,
    }
}

/// "One or more opponents each lose exactly 1 life": the players `event` names who lose this much in all in the batch,
/// damage included (CR 120.3a), as one cause; none when nobody does.
fn rk2_exact_losses<'a>(
    event: &TriggerPattern,
    amount: u32,
    members: impl Iterator<Item = &'a Happened>,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let mut lost: Vec<(Target, u32)> = Vec::new();
    for found in members.filter_map(|member| matching(event, member, scope)) {
        for player in found.subjects {
            match lost.iter_mut().find(|(who, _)| *who == player) {
                Some((_, sum)) => *sum = sum.saturating_add(found.amount),
                None => lost.push((player, found.amount)),
            }
        }
    }
    let subjects: Vec<Target> = lost
        .into_iter()
        .filter_map(|(who, sum)| (sum == amount).then_some(who))
        .collect();
    (!subjects.is_empty()).then(|| Cause {
        subjects,
        amount,
        ..Cause::default()
    })
}

/// Who controls the triggered abilities of `object`: its controller, except that a card in exile encoded on a creature
/// gives the creature the ability of cipher, which the creature's controller controls (CR 702.99a).
fn trigger_controller(state: &GameState, object: &GameObject) -> PlayerId {
    state
        .encoded_creature(object.id())
        .and_then(|creature| controller_of(state, creature))
        .unwrap_or_else(|| controller_of_object(state, object))
}

/// The state an intervening "if" is judged in: an ability is activated once its costs are paid and it is on the stack
/// (CR 602.2i), so the "if" of a trigger on an activation reads the state after it ("if life was paid to activate it")
/// while the watcher `source` is still there; any other event reads `state`.
fn r6104_judged<'s>(
    state: &'s GameState,
    after: Option<&'s GameState>,
    happened: &Happened,
    source: ObjectRef,
) -> &'s GameState {
    match happened {
        Happened::Did {
            ability: Some(_), ..
        } => after
            .filter(|after| {
                after
                    .object(source.id)
                    .is_some_and(|now| now.reference() == source)
            })
            .unwrap_or(state),
        _ => state,
    }
}

/// Whether the trigger never waits for the stack: a triggered mana ability adds its mana with the tap that triggered it
/// (CR 605.4a), and the delayed trigger of warp came with the spell that resolved.
fn mp5_done_elsewhere(rules: &Ability) -> bool {
    mana_trigger(rules).is_some() || crate::cle_resolution_riders::cle_done_by_the_spell(rules)
}

/// Whether the token `object` is put into a graveyard: it is there until the next state-based actions (CR 111.7), so an
/// ability of its own arrival triggers for its owner, though the game keeps no token in a graveyard to look at.
fn clw_token_arrives(
    (when, from): (&TriggerPattern, ZoneKind),
    zone: ZoneKind,
    object: &GameObject,
    happened: &Happened,
) -> bool {
    object.is_token()
        && zone.is_battlefield()
        && rul5_own_arrival(when, from)
        && matches!(happened, Happened::Moved { object: moved, to: Zone::Graveyard(_), .. }
            if *moved == object.id())
}

/// The events of a trigger of `rules` that function in `zone` (CR 113.6j): "When you cast this spell and whenever it
/// attacks" on the stack for its cast, on the battlefield for its attacks.
fn clw_works_in<'a>(
    rules: &Ability,
    (when, from, token): (&'a TriggerPattern, ZoneKind, bool),
    zone: ZoneKind,
) -> Option<std::borrow::Cow<'a, TriggerPattern>> {
    if token || crate::l292_haunt::works_here_too(rules, zone) {
        return Some(std::borrow::Cow::Borrowed(when));
    }
    crate::r1136j_zones::r1136j_working(when, from, zone)
}

/// What `happened` causes for a trigger of `scope`'s source in `zone`: the card's own arrival in a graveyard is judged
/// there and nowhere else (CR 603.6c), but a token's (`clw_token_arrives`).
fn rul5_causes(
    (when, from, token): (&TriggerPattern, ZoneKind, bool),
    happened: &Happened,
    scope: &Scope<'_>,
    zone: ZoneKind,
) -> Vec<Cause> {
    if token || !rul5_own_arrival(when, from) {
        return causes(when, happened, scope);
    }
    match happened {
        Happened::Arrived { object, .. } => (!zone.is_battlefield() && *object == scope.source.id)
            .then(|| cause(scope.state, vec![Target::Object(scope.source)]))
            .into_iter()
            .collect(),
        _ if zone.is_battlefield() => Vec::new(),
        _ => causes(when, happened, scope),
    }
}

/// The triggered abilities of `object`, which is in the zone `zone`, that trigger on `happened`: `abilities` are those
/// that work there. A permanent's abilities may trigger again (`repeats`); a card elsewhere's do not.
fn object_triggers(
    state: &GameState,
    object: &GameObject,
    zone: ZoneKind,
    abilities: impl IntoIterator<Item = (AbilityRef, Arc<Ability>)>,
    happened: &Happened,
    found: &mut Vec<Triggered>,
    used: &mut Used,
) {
    // Most objects have no triggered ability, and a snapshot costs the layers, so it is only taken for a trigger.
    let mut shot = None;
    let (source, controller) = (object.reference(), trigger_controller(state, object));
    if !state.is_alive(controller) {
        return;
    }
    for (address, rules) in abilities {
        let Ability::Triggered {
            when,
            intervening_if,
            limit,
            from,
            ..
        } = &*rules
        else {
            continue;
        };
        if mp5_done_elsewhere(&rules) {
            continue;
        }
        let there = clw_token_arrives((when, *from), zone, object, happened);
        let controller = if there { object.owner() } else { controller };
        let Some(when) = clw_works_in(&rules, (when, *from, there), zone) else {
            continue;
        };
        let Some(when) = arrivals::kept(when, zone, source.id, &used.arrived) else {
            continue;
        };
        let when = &*when;
        let mut scope = Scope::announcing(state, controller, source).with_caused(used.caused);
        scope.granter_player = crate::abilities::effect_controller(state, address.source);
        let causes = rul5_causes((when, *from, there), happened, &scope, zone);
        let causes = super::team_steps::for_each_player(causes, (when, &rules), &scope);
        let condition = intervening_if.as_ref();
        for cause in super::mp5_last_counter::one_for_the_last(causes, when, condition) {
            // CR 603.4: an "if" in the trigger is checked as the event happens.
            if let Some(condition) = condition {
                if shot.is_none() {
                    shot = snapshot(state, object.id());
                }
                let Some(held) = &shot else {
                    continue;
                };
                // The "if" reads the X the trigger will remember as it goes on the stack.
                let announced = Choices {
                    x: x_read(when, false, held, &cause),
                    ..Choices::default()
                };
                let judged = r6104_judged(state, used.after, happened, source);
                let judged =
                    super::mp5_enters_attacking::judged(judged, happened, source, condition);
                let mut scope = Scope::triggered(&judged, controller, source, &cause);
                scope.choices = &announced;
                if !scope.holds(condition).unwrap_or(false) {
                    continue;
                }
            }
            if ce6_spent(state, *limit, source, address, used) {
                continue;
            }
            if shot.is_none() {
                shot = snapshot(state, object.id());
            }
            let Some(shot) = &shot else {
                continue;
            };
            let mut cause = cause;
            if cause.event.is_none() {
                cause.event = r111_on_trigger::r111_event(happened, source.id, &cause.subjects);
            }
            let granter = r60310_kept(state, used.after, address, &cause.snapshots);
            cause.snapshots.extend(granter);
            let trigger = Triggered {
                source,
                ability: address.ability,
                origin: address.source,
                controller,
                cause,
                snapshot: shot.clone(),
                delayed: None,
            };
            let by_the_act = ce6_by_the_act(when, happened, &scope);
            if by_the_act {
                used.acts.insert((source, address.source, address.ability));
            }
            // An ability that triggers only once each turn does so once, whatever else is said of it; one that works
            // from another zone than the battlefield triggers again only when the rule names its zone (`again_watches`). The
            // Ring's abilities are an emblem's, and no permanent's (CR 701.54c).
            if limit.is_none() && address.source.ring().is_none() {
                for _ in 0..repeats(
                    state,
                    happened,
                    &trigger.cause,
                    controller,
                    source,
                    by_the_act,
                ) {
                    found.push(trigger.clone());
                }
            }
            found.push(trigger);
        }
    }
}

/// The objects of a state that have a triggered ability where they are, with those abilities: only these can trigger on
/// any event. Listed once for as long as the layers are kept (`GameState::watching_permanents`), since an object's abilities change
/// only with them.
#[derive(Debug)]
pub(crate) struct Watchers(Box<[(ObjectId, Watched)]>, OnceLock<Heard>);

impl PartialEq for Watchers {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

/// The triggered abilities of an object with their addresses.
pub(super) type Watched = Arc<[(AbilityRef, Arc<Ability>)]>;

impl Watchers {
    fn new(all: Box<[(ObjectId, Watched)]>) -> Self {
        Watchers(all, OnceLock::new())
    }

    /// The places of the watchers `happened` can set off (`heard`); few are all asked, which costs less than to sort them.
    fn hearing(&self, happened: &Happened) -> impl Iterator<Item = usize> + '_ {
        let few = self.0.len() <= super::heard::FEW;
        let sorted = (!few).then(|| self.1.get_or_init(|| Heard::of(&self.0)).by(happened));
        let all = if few { 0..self.0.len() } else { 0..0 };
        all.chain(sorted.into_iter().flatten())
    }

    /// The permanents, in battlefield order.
    pub(crate) fn permanents(state: &GameState) -> Watchers {
        let here = state.zone(Zone::Battlefield).iter();
        Watchers::new(here.filter_map(|id| Self::permanent(state, *id)).collect())
    }

    /// The permanent `id` with its triggered abilities, if it has one.
    fn permanent(state: &GameState, id: ObjectId) -> Option<(ObjectId, Watched)> {
        let mut found = Vec::new();
        crate::ability_reader::each_ability_of(state, state.object(id)?, |address, rules| {
            if matches!(**rules, Ability::Triggered { .. }) {
                found.push((address, Arc::clone(rules)));
            }
        });
        (!found.is_empty()).then(|| (id, found.into()))
    }

    /// [`Watchers::permanents`], made from these, listed before some events that changed the objects `changed` alone (in
    /// id order).
    pub(crate) fn permanents_but_for(&self, state: &GameState, changed: &[ObjectId]) -> Watchers {
        let here = state.zone(Zone::Battlefield);
        let there = |id: &ObjectId| {
            (state.object(*id)).is_some_and(|object| object.zone() == Zone::Battlefield)
        };
        let fresh: Vec<(ObjectId, Watched)> = changed
            .iter()
            .filter(|id| there(id))
            .filter_map(|id| Self::permanent(state, *id))
            .collect();
        let mut kept = self
            .0
            .iter()
            .filter(|(id, _)| changed.binary_search(id).is_err())
            .cloned()
            .peekable();
        if fresh.is_empty() {
            return Watchers::new(kept.collect());
        }
        // In battlefield order, as a new list is.
        let mut all = Vec::with_capacity(self.0.len() + fresh.len());
        let mut left = fresh.len();
        for id in here {
            if let Some(watcher) = kept.next_if(|(kept, _)| kept == id) {
                all.push(watcher);
            } else if left > 0
                && let Ok(at) = fresh.binary_search_by_key(id, |(id, _)| *id)
            {
                left -= 1;
                all.push(fresh[at].clone());
            }
        }
        Watchers::new(all.into())
    }

    /// Each object with its triggered abilities.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (ObjectId, &[(AbilityRef, Arc<Ability>)])> {
        self.0.iter().map(|(id, abilities)| (*id, &**abilities))
    }

    /// The cards that are not on the battlefield and work from the zone they are in (a graveyard, a hand, exile, the
    /// command zone, a library, the stack), in id order.
    pub(crate) fn elsewhere(state: &GameState) -> Watchers {
        if !state.possible.elsewhere {
            return Watchers::new(Box::default());
        }
        let working = state.working_objects();
        Self::among(
            working
                .iter()
                .filter_map(|id| state.object(*id))
                .filter(|object| object.zone() != Zone::Battlefield)
                .map(|object| {
                    let here = rul5_kept_here(state, object)
                        .map(|(address, rules)| (address, Arc::clone(rules)))
                        .chain(provided_here(state, object));
                    (object.id(), here.collect())
                }),
        )
    }

    fn among(objects: impl Iterator<Item = (ObjectId, Vec<(AbilityRef, Arc<Ability>)>)>) -> Self {
        Watchers::new(
            objects
                .filter_map(|(id, mut abilities)| {
                    abilities.retain(|(_, rules)| matches!(**rules, Ability::Triggered { .. }));
                    (!abilities.is_empty()).then(|| (id, abilities.into()))
                })
                .collect(),
        )
    }
}

/// The triggered abilities of the permanents of `state` that trigger on `happened`.
fn permanents(state: &GameState, happened: &Happened, found: &mut Vec<Triggered>, used: &mut Used) {
    let watching = state.watching_permanents();
    triggered_among(state, watching, happened, found, used);
}

/// The triggered abilities of the cards of `state` that are not on the battlefield and work from the zone they are in
/// that trigger on `happened`. They are judged against the same state as the permanents, so a card in the graveyard
/// before a creature dies is there when that death is looked back at (CR 603.10a).
fn elsewhere(state: &GameState, happened: &Happened, found: &mut Vec<Triggered>, used: &mut Used) {
    if state.possible.elsewhere {
        let watching = state.watching_elsewhere();
        triggered_among(state, watching, happened, found, used);
    }
}

/// The triggered abilities of `watchers` that trigger on `happened`.
fn triggered_among(
    state: &GameState,
    watchers: &Watchers,
    happened: &Happened,
    found: &mut Vec<Triggered>,
    used: &mut Used,
) {
    let mut ask = |at: usize| {
        let Some((id, abilities)) = watchers.0.get(at) else {
            return 0;
        };
        let Some(object) = state.object(*id) else {
            return 0;
        };
        let before = found.len();
        object_triggers(
            state,
            object,
            zone_kind(object.zone()),
            abilities.iter().cloned(),
            happened,
            found,
            used,
        );
        found.len() - before
    };
    if cfg!(debug_assertions) {
        let mut hearing = watchers.hearing(happened).peekable();
        for at in 0..watchers.0.len() {
            let (triggered, heard) = (ask(at), hearing.next_if_eq(&at).is_some());
            debug_assert!(
                triggered == 0 || heard,
                "{:?} hears {happened:?}",
                watchers.0[at]
            );
        }
        return;
    }
    for at in watchers.hearing(happened) {
        ask(at);
    }
}

/// Whether the ability triggered as often as its limit allows; one that triggers only once is marked as it does.
fn ce6_spent(
    state: &GameState,
    limit: Option<Limit>,
    source: ObjectRef,
    address: AbilityRef,
    used: &mut Used,
) -> bool {
    let spent = |limit| state.limit_spent(limit, source, address.source, address.ability);
    match limit {
        // "Do this only once each turn" triggers each time until it was done; one done this turn would do nothing.
        Some(Limit::OncePerTurnDone) => spent(Limit::OncePerTurnDone),
        Some(once @ (Limit::OncePerTurn | Limit::OncePerGame)) => {
            spent(once)
                || !used
                    .limits
                    .insert((source, address.source, address.ability))
        }
        _ => false,
    }
}

/// Whether an ability triggers on a sacrifice and on nothing that comes of it: "whenever you sacrifice a creature" is not
/// caused by the creature dying (the Teysa Karlov and Drivnod rulings on CR 603.2d).
fn ce6_by_the_act(pattern: &TriggerPattern, happened: &Happened, scope: &Scope<'_>) -> bool {
    match pattern {
        TriggerPattern::Sacrificed { .. } => true,
        TriggerPattern::Batch(inner) | TriggerPattern::AllPlayers(inner) => {
            ce6_by_the_act(inner, happened, scope)
        }
        TriggerPattern::Nth { event: inner, .. }
        | TriggerPattern::R6701WhileActivating { inner, .. }
        | TriggerPattern::R109WhileCasting { inner, .. }
        | TriggerPattern::Caused { inner, .. } => ce6_by_the_act(inner, happened, scope),
        TriggerPattern::AnyOf(patterns) => patterns
            .iter()
            .filter(|inner| matching(inner, happened, scope).is_some())
            .all(|inner| matches!(inner, TriggerPattern::Sacrificed { .. })),
        _ => false,
    }
}

/// How many additional times a triggered ability of a permanent `controller` controls triggers on `happened`: once for
/// each rule in force that says so and whose event this is, whoever controls the rule when it names the permanents.
fn repeats(
    state: &GameState,
    happened: &Happened,
    triggered: &Cause,
    controller: PlayerId,
    watcher: ObjectRef,
    by_the_act: bool,
) -> usize {
    triggers_again(state)
        .iter()
        // A rule that names the permanents says itself whose they are ("equipped creature").
        .filter(|again| again.from.is_some() || again.controller == controller)
        .filter(|again| {
            !by_the_act || matches!(again.cause, None | Some(TriggerPattern::Sacrificed { .. }))
        })
        .filter(|again| again_watches(state, again.from.as_ref(), watcher))
        .filter(|again| {
            again.from.as_ref().is_none_or(|from| {
                Scope::announcing(state, again.controller, again.source)
                    .selects(from, watcher)
                    .unwrap_or(false)
            })
        })
        .filter(|again| {
            let scope = Scope::announcing(state, again.controller, again.source);
            again.cause.as_ref().is_none_or(|cause| {
                clread12_caused(cause, happened, triggered, &scope)
                    || clp_attacking_caused(state, cause, happened, &scope)
            })
        })
        .count()
}

/// Whether a creature `cause` names by its attack ("a creature attacking causes") is one of those whose attack `happened`
/// tells in another form: alone, together, or of a player ("whenever you attack", "whenever a creature attacks alone").
fn clp_attacking_caused(
    state: &GameState,
    cause: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> bool {
    let TriggerPattern::Attacks { what } = cause else {
        return false;
    };
    let at_player = |player: PlayerId| -> Vec<ObjectId> {
        let attackers = state.combat.attackers().iter();
        attackers
            .filter(|attacker| attacker.target == AttackTarget::Player(player))
            .map(|attacker| attacker.object)
            .collect()
    };
    let attackers = match happened {
        Happened::AttackedAlone { attacker } | Happened::AttackedPlayer { attacker, .. } => {
            vec![*attacker]
        }
        Happened::AttackedTogether { attackers }
        | Happened::AttackedTogetherAt { attackers, .. }
        | Happened::R5502AttackedAtOrWalkers { attackers, .. }
        | Happened::Clread17AttackedWalker { attackers, .. } => attackers.clone(),
        Happened::PlayerAttacked { at } => at_player(*at),
        Happened::PlayerAttacks { by, at, .. } => {
            let mut theirs = at_player(*at);
            theirs.retain(|attacker| controller_of(state, *attacker) == Some(*by));
            theirs
        }
        _ => return false,
    };
    attackers.into_iter().any(|attacker| {
        state
            .object(attacker)
            .is_some_and(|object| scope.selects(what, object.reference()).unwrap_or(false))
    })
}

/// Whether a rule that makes triggered abilities trigger again covers the abilities of `watcher` by where it is: a
/// permanent, or a spell or card elsewhere when the rule's selector names spells or a zone ("of a colorless spell you
/// control or another colorless permanent you control").
fn again_watches(state: &GameState, from: Option<&Selector>, watcher: ObjectRef) -> bool {
    fn names_elsewhere(preds: &[Pred]) -> bool {
        preds.iter().any(|pred| match pred {
            Pred::Spell | Pred::In(_) | Pred::Emblem => true,
            Pred::AnyOf(inner) => names_elsewhere(inner),
            _ => false,
        })
    }
    state
        .object(watcher.id)
        .is_some_and(|object| object.zone() == Zone::Battlefield)
        || from.is_some_and(|from| names_elsewhere(&from.0))
}

/// Drops the abilities from `first` on that a prohibition keeps from triggering on `happened` (`GameRule::Cant` with a
/// trigger): its subjects are the players who control the abilities and the objects that have them. An ability that
/// triggers on a sacrifice (`Used::acts`) does not trigger on the death that comes of it (CR 603.2). `deaths` are the moves
/// from the battlefield among the events, with the state before them.
fn forbid_triggers(
    state: &GameState,
    happened: &Happened,
    (found, first): (&mut Vec<Triggered>, usize),
    used: &mut Used,
    deaths: (&GameState, &[Happened]),
) {
    let acts = std::mem::take(&mut used.acts);
    if crate::prohibit::clp_silences_keywords(state) {
        let tail = found.split_off(first.min(found.len()));
        found.extend(tail.into_iter().filter(|ability| {
            let address = AbilityRef {
                object: ability.source.id,
                ability: ability.ability,
                source: ability.origin,
            };
            crate::ability_reader::keyword_adding(state, address).is_none_or(|keyword| {
                !crate::prohibit::clp_keyword_silenced(state, ability.source.id, &keyword)
            })
        }));
    }
    for (ban, pattern) in crate::prohibit::trigger_bans(state) {
        let mut index = first;
        while index < found.len() {
            let ability = &found[index];
            let scope =
                Scope::announcing(state, ban.controller, ban.source.unwrap_or(ability.source));
            if crate::prohibit::covers(&ban.who, Some(ability.controller), Some(ability.source.id))
                && (ability.delayed.is_some()
                    || !acts.contains(&(ability.source, ability.origin, ability.ability)))
                && (clread12_banned(pattern, happened, &ability.cause, &scope)
                    || rf1a_died((ban, pattern), happened, ability, deaths))
            {
                found.remove(index);
            } else {
                index += 1;
            }
        }
    }
}

/// Whether `ability` triggered on cards put into a graveyard from anywhere that `ban` keeps from causing it, for each of
/// them died: the arrival is judged as the move from the battlefield it was. The ability of the card itself, which looks at
/// the graveyard alone, still triggers.
fn rf1a_died(
    (ban, pattern): (&crate::prohibit::Banned, &TriggerPattern),
    happened: &Happened,
    ability: &Triggered,
    (pre, moves): (&GameState, &[Happened]),
) -> bool {
    let members = match happened {
        Happened::Batch(members) => members.as_slice(),
        one => std::slice::from_ref(one),
    };
    let arrived: Vec<ObjectId> = members
        .iter()
        .filter_map(|member| match member {
            Happened::Arrived { object, .. } => Some(*object),
            _ => None,
        })
        .collect();
    if arrived.is_empty() || ability.cause.subjects.is_empty() {
        return false;
    }
    let scope = Scope::announcing(pre, ban.controller, ban.source.unwrap_or(ability.source));
    let banned = |id: ObjectId| {
        moves.iter().any(|moved| {
            matches!(moved, Happened::Moved { object, from: Zone::Battlefield, .. } if *object == id)
                && matching(pattern, moved, &scope).is_some()
        })
    };
    ability.cause.subjects.iter().all(|about| {
        about.object().is_some_and(|about| {
            about.id != ability.source.id && arrived.contains(&about.id) && banned(about.id)
        })
    })
}

/// The delayed triggered abilities of `post` that trigger on `happened`, judged in `state`.
fn delayed(
    state: &GameState,
    post: &GameState,
    happened: &Happened,
    found: &mut Vec<Triggered>,
    used: &mut Used,
) {
    for waiting in post.delayed() {
        if used.delayed.contains(&waiting.id())
            || waiting.lapsed(post)
            || waiting.waits_for_a_later_turn(post)
            || waiting
                .shield
                .is_some_and(|shield| !used.shields.contains(&shield))
            || crate::mana_bonus::mp3_delayed_mana(waiting)
        {
            continue;
        }
        let Some(pattern) = waiting.pattern() else {
            continue;
        };
        let (source, controller) = (waiting.source(), waiting.controller());
        // The event it waits for may name what the resolution bound ("whenever that creature deals combat damage").
        let mut scope = Scope::announcing(state, controller, source).with_caused(used.caused);
        scope.bindings = &waiting.bindings;
        // The source as it is now, taken only once the ability triggers: most waiting abilities wait on other events.
        let live = || {
            snapshot(state, source.id)
                .filter(|shot| shot.counter == source.counter)
                .map(|shot| Snapshot {
                    x: waiting.snapshot.x,
                    // A permanent turned over since is not turned again (CR 701.27f, `clj3_face`).
                    face: waiting.snapshot.face,
                    ..shot
                })
        };
        // A batch pattern finds one cause for each group of the events together ("whenever that creature deals damage").
        for cause in causes(pattern, happened, &scope) {
            // CR 603.4: its "if" is checked as the event happens.
            if let Some(condition) = waiting.intervening_if() {
                let mut judged = Scope::triggered(state, controller, source, &cause);
                judged.bindings = &waiting.bindings;
                if !judged.holds(condition).unwrap_or(false) {
                    continue;
                }
            }
            if waiting.once {
                if used.delayed.contains(&waiting.id()) {
                    break;
                }
                used.delayed.insert(waiting.id());
            }
            found.push(Triggered {
                source,
                ability: waiting.ability,
                origin: waiting.origin(),
                controller,
                cause,
                snapshot: live().unwrap_or_else(|| waiting.snapshot.clone()),
                delayed: Some(waiting.id()),
            });
        }
    }
}

/// Whether [`detect`] reads the state before `events`: only a move out of the battlefield, a death, a discard, a change
/// of day or night (which was something else before), damage (a life floor cuts the life it takes, the excess to a
/// permanent is over what was lethal before), an arrival on the battlefield, a land played and a
/// spell or ability that ends without resolving look back at it. Any other batch is judged by the state after it
/// alone, which saves copying the whole state for it.
pub(crate) fn needs_before(events: &[Event]) -> bool {
    events.iter().any(|event| match event {
        // "When this land enters from a graveyard": a land is played from where it was.
        Event::LandPlayed { .. }
        // A spell is cast from where its card was, and a card that leaves a graveyard is seen as it was there.
        | Event::SpellCast { .. }
        // Damage to a permanent: its excess is what goes beyond the damage that was lethal before (CR 120.10).
        | Event::DamageDealt { .. }
        | Event::CreatureDied { .. }
        | Event::CardDiscarded { .. }
        | Event::DayNightChanged { .. }
        | Event::PermanentPhasedOut { .. }
        | Event::PlayerLost { .. }
        | Event::EffectCreated { .. }
        | Event::EffectExpired { .. }
        | Event::Attached { .. }
        | Event::Unattached { .. }
        // "Becomes untapped during your untap step" reads the step the untap happened in.
        | Event::PermanentUntapped { .. }
        // A permanent spell that enters with its back face up does not transform.
        | Event::Transformed { .. }
        | Event::ObjectLeftGame { .. } => true,
        // An arrival can change who controls a permanent already there, as a departure can (`did::controller_changes`).
        Event::ZoneChanged { from, to, .. } => {
            *from == Zone::Battlefield || *to == Zone::Battlefield
        }
        Event::ResolutionEnded { outcome, .. } => *outcome != ResolutionOutcome::Resolved,
        _ => false,
    })
}

/// The triggered abilities that trigger on `events`, in the order they triggered: event by event, a permanent's
/// abilities in the order of the battlefield, then the delayed ones.
///
/// `pre` is the state before the events and `post` the state after. A look-back pattern (leaves the battlefield,
/// dies, is sacrificed) is judged against `pre`, every other against `post`. An intervening "if" is judged with the
/// same state as the pattern, and an ability limited to once each turn does not trigger again.
pub fn detect(pre: &GameState, events: &[Event], post: &GameState) -> Vec<Triggered> {
    if !post.watches() {
        return Vec::new();
    }
    // The steps of one instruction are one batch, so a source that deals damage in two of them gains its controller life
    // once (CR 119.9).
    let joined = (events.iter())
        .filter(|event| matches!(event, Event::LifeGained { .. }))
        .nth(1)
        .map(|_| crate::damage::one_gain_a_source(events.to_vec()));
    let events = joined.as_deref().unwrap_or(events);
    let mut found = Vec::new();
    let mut used = Used {
        caused: super::cause_of(pre, events, post),
        after: Some(post),
        arrived: arrivals::arrived(events),
        shields: events
            .iter()
            .filter_map(|event| match event {
                Event::Regenerated { shield, .. } => *shield,
                _ => None,
            })
            .collect(),
        ..Used::default()
    };
    match super::counter_putters::by_putter(used.caused, events, post) {
        None => detect_caused(pre, events, post, &mut found, &mut used),
        Some((rest, others)) => {
            detect_caused(pre, &rest, post, &mut found, &mut used);
            for (caused, counters) in others {
                used.caused = Some(caused);
                detect_caused(pre, &counters, post, &mut found, &mut used);
            }
        }
    }
    // A player who lost with the same events triggers nothing, though the state looked back at has them alive (CR 800.4a).
    found.retain(|triggered| post.is_alive(triggered.controller));
    found
}

/// Whether the event is the tapping of a permanent that has left the battlefield since: the cost that tapped a Treasure
/// also sacrificed it. It became tapped while it was there, so it is judged as it was then (CR 603.2, 602.2b).
fn rf1a_tapped_and_gone(happened: &Happened, pre: &GameState, post: &GameState) -> bool {
    let Happened::Tapped { object, .. } = happened else {
        return false;
    };
    let there = |state: &GameState| {
        state
            .object(*object)
            .is_some_and(|object| object.zone() == Zone::Battlefield)
    };
    there(pre) && !there(post)
}

/// Adds the triggered abilities that trigger on `events`, which the one cause in `used` caused.
fn detect_caused(
    pre: &GameState,
    events: &[Event],
    post: &GameState,
    found: &mut Vec<Triggered>,
    used: &mut Used,
) {
    let all = happenings(pre, events, post);
    for happened in &all {
        mtg_core::halt::check();
        let state = if happened.looks_back() || rf1a_tapped_and_gone(happened, pre, post) {
            pre
        } else {
            post
        };
        let first = found.len();
        permanents(state, happened, found, used);
        elsewhere(state, happened, found, used);
        delayed(state, post, happened, found, used);
        // What was activated is looked up as it was, for its cost may have taken it; what watches must be there once the
        // cost is paid, when the ability counts as activated (CR 602.2b, 603.10).
        if matches!(happened, Happened::Did { action, .. } if action.is_activation()) {
            let same = |source: ObjectRef| {
                post.object(source.id)
                    .is_some_and(|object| object.reference() == source)
            };
            // What was attached to a source that the cost took is attached to nothing (Illusionist's Bracers).
            let host_lost = |source: ObjectRef| {
                (pre.object(source.id))
                    .and_then(|object| object.permanent()?.attached_to())
                    .is_some_and(|host| {
                        !same(host)
                            && matches!(happened, Happened::Did { object, .. } if *object == Some(host.id))
                    })
            };
            let there = |source: ObjectRef| same(source) && !host_lost(source);
            let judged = found.split_off(first);
            found.extend(
                judged
                    .into_iter()
                    .filter(|new| new.delayed.is_some() || there(new.source)),
            );
        }
        forbid_triggers(state, happened, (found, first), used, (pre, &all));
    }
    // The events of the batch together, after each of them: what looks back is judged against `pre`, the rest `post`.
    let died: Vec<Happened> = all
        .iter()
        .filter(|happened| {
            matches!(
                happened,
                Happened::Moved {
                    from: Zone::Battlefield,
                    ..
                }
            )
        })
        .cloned()
        .collect();
    let (back, forward): (Vec<Happened>, Vec<Happened>) =
        all.into_iter().partition(Happened::looks_back);
    let mut starts = Vec::new();
    for (state, members) in [(pre, back), (post, forward)] {
        if !members.is_empty() {
            starts.push(found.len());
            let together = Happened::Batch(members);
            let first = found.len();
            permanents(state, &together, found, used);
            elsewhere(state, &together, found, used);
            // A delayed trigger waits for a batch as a printed one does ("whenever that creature deals damage this turn").
            delayed(state, post, &together, found, used);
            forbid_triggers(state, &together, (found, first), used, (pre, &died));
        }
    }
    if let [back, forward] = starts[..] {
        super::w15b_join::w15b_join_passes(found, back, forward);
    }
}

/// The attackers of each player and of the planeswalkers that player controls, grouped by that player in the order they
/// are first attacked (CR 508.1b): what "attack one of your opponents or a planeswalker they control" reads.
fn r5502_at_or_walkers(post: &GameState, attackers: &[(ObjectId, AttackTarget)]) -> Vec<Happened> {
    let mut groups: Vec<(PlayerId, Vec<ObjectId>)> = Vec::new();
    for (attacker, to) in attackers {
        if let AttackTarget::Planeswalker(id) = to
            && crate::battle::is_battle(post, *id)
        {
            continue;
        }
        let Some(player) = crate::combat::defending_player(post, *to) else {
            continue;
        };
        match groups.iter_mut().find(|(held, _)| *held == player) {
            Some((_, group)) => group.push(*attacker),
            None => groups.push((player, vec![*attacker])),
        }
    }
    groups
        .into_iter()
        .map(|(at, attackers)| Happened::R5502AttackedAtOrWalkers { attackers, at })
        .collect()
}

/// The attackers of each planeswalker, in the order the planeswalkers are first attacked (CR 508.1b); a battle is none.
fn clread17_at_walkers(post: &GameState, attackers: &[(ObjectId, AttackTarget)]) -> Vec<Happened> {
    let mut groups: Vec<(ObjectId, Vec<ObjectId>)> = Vec::new();
    for (attacker, to) in attackers {
        let AttackTarget::Planeswalker(walker) = to else {
            continue;
        };
        if crate::battle::is_battle(post, *walker) {
            continue;
        }
        match groups.iter_mut().find(|(held, _)| held == walker) {
            Some((_, group)) => group.push(*attacker),
            None => groups.push((*walker, vec![*attacker])),
        }
    }
    groups
        .into_iter()
        .filter_map(|(walker, attackers)| {
            let controller =
                crate::combat::defending_player(post, AttackTarget::Planeswalker(walker))?;
            Some(Happened::Clread17AttackedWalker {
                attackers,
                controller,
            })
        })
        .collect()
}

/// "Whenever you face a dilemma": the dilemma of a player the pattern names.
fn r116_dilemma_matching(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let (TriggerPattern::R116Dilemma { who }, Happened::R116Dilemma { player }) =
        (pattern, happened)
    else {
        return None;
    };
    scope
        .players(who)
        .is_ok_and(|named| named.contains(player))
        .then(|| counted(scope.state, vec![Target::Player(*player)], 0))
}

/// "Whenever you discard one or more cards at random, ..., or roll one or more dice": a random action of a player the
/// pattern names.
fn r120_random_matching(
    pattern: &TriggerPattern,
    happened: &Happened,
    scope: &Scope<'_>,
) -> Option<Cause> {
    if let (
        TriggerPattern::R120DealsExactly { source, amount },
        Happened::R120SourceDamage {
            source: dealer,
            totals,
        },
    ) = (pattern, happened)
    {
        let dealer = scope.state.object(*dealer).map(GameObject::reference)?;
        return (totals.contains(amount) && scope.selects(source, dealer).ok()?).then(|| {
            let mut cause = counted(scope.state, Vec::new(), *amount);
            cause.snapshots.extend(snapshot(scope.state, dealer.id));
            Cause {
                source: Some(dealer),
                ..cause
            }
        });
    }
    let (player, subject) = match (pattern, happened) {
        (TriggerPattern::R120RandomAction { who }, Happened::R120RandomAction { player }) => {
            (who, (*player, *player))
        }
        (
            TriggerPattern::R120AssistedCast { who },
            Happened::R120Assisted { caster, helper, .. },
        ) => (who, (*caster, *helper)),
        _ => return None,
    };
    let (by, subject) = subject;
    scope
        .players(player)
        .is_ok_and(|named| named.contains(&by))
        .then(|| counted(scope.state, vec![Target::Player(subject)], 0))
}

/// That `player` chose targets for `object` (CR 115.1): nothing when its choices name none.
fn r115_chosen(
    choices: &Choices,
    object: ObjectId,
    player: PlayerId,
    changed: bool,
) -> Option<Happened> {
    choices
        .targets
        .iter()
        .any(|chosen| !chosen.is_empty())
        .then_some(Happened::R115TargetsChosen {
            object,
            player,
            changed,
        })
}

/// The controller of a copy chose new targets for it (CR 707.10c): choosing targets as `r115_chosen` (CR 115.1). A copy
/// that kept the targets of the original chose none.
fn r115_copy_chosen(
    chose: bool,
    choices: &Choices,
    (object, player): (ObjectId, PlayerId),
) -> Option<Happened> {
    chose
        .then(|| r115_chosen(choices, object, player, false))
        .flatten()
}

/// A player who lost the game, with the permanents they controlled as they lost that `controlled` matches (CR 800.4a):
/// the player first, then each permanent, as the subjects of the cause.
fn r1043_lost(
    (who, controlled): (&Ref, &Selector),
    player: PlayerId,
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    if !scope.players(who).ok()?.contains(&player) {
        return None;
    }
    let mut subjects = vec![Target::Player(player)];
    for id in state.zone(Zone::Battlefield) {
        let Some(permanent) = state.object(*id) else {
            continue;
        };
        if crate::characteristics::controller_of_object(state, permanent) == player
            && scope.selects(controlled, permanent.reference()).ok()?
        {
            subjects.push(Target::Object(permanent.reference()));
        }
    }
    Some(cause(state, subjects))
}

/// The spell or ability whose targets a player chose, unless `quiet_own_name` and the change was made by an ability of a
/// permanent with the name of the source (Psychic Battle). The subjects are the spell or ability and its controller.
fn r115_targets_chosen(
    quiet_own_name: bool,
    (object, player, changed): (ObjectId, PlayerId, bool),
    scope: &Scope<'_>,
) -> Option<Cause> {
    let state = scope.state;
    if quiet_own_name && changed {
        let name = |id: ObjectId| {
            state
                .object(id)
                .or_else(|| state.ceased.get(&id))
                .map(|o| o.card().name.clone())
        };
        let own = name(scope.source.id);
        let by_ability = state
            .resolving()
            .and_then(|resolving| state.object(resolving.object()))
            .filter(|resolving| resolving.kind() == crate::object::ObjectKind::Ability)
            .and_then(|resolving| resolving.ability())
            .and_then(|ability| name(ability.source().id));
        if own.is_some() && own == by_ability {
            return None;
        }
    }
    let reference = state.object(object)?.reference();
    Some(cause(
        state,
        vec![Target::Object(reference), Target::Player(player)],
    ))
}
#[cfg(test)]
mod tests {
    //! Goal: each pattern of the card DSL triggers on the event it names and on nothing else, judged against the state the rules say (before the event for what leaves the battlefield, after it for the rest), with the right controller, cause and snapshot; one event triggers an ability once however many of its patterns it fits, several events trigger it several times, a limit and an intervening "if" hold it back, and a delayed trigger fires on the next event it names.
    use std::sync::Arc;

    use mtg_cards::CardDefinition;
    use mtg_cards::cost::Cost;
    use mtg_cards::effect::Effect;
    use mtg_cards::refs::{Bounds, Ref, TargetSpec, Targetable};
    use mtg_cards::value::{Amount, Cmp, Condition};
    use mtg_core::card::CardType;
    use rstest::rstest;

    use super::*;
    use crate::abilities::PutOnStack;
    use crate::combat::AttackTarget;
    use crate::events::DeathCause;
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::triggers::{DelayedCreated, DelayedId};

    const ME: PlayerId = PlayerId(0);
    const FOE: PlayerId = PlayerId(1);

    fn pattern(json: &str) -> TriggerPattern {
        serde_json::from_str(json).unwrap()
    }

    fn gain() -> Vec<Effect> {
        vec![Effect::GainLife {
            who: Ref::You,
            amount: Amount::Fixed(1),
        }]
    }

    /// "When ...: gain 1 life", with the event given as the JSON of a pattern.
    fn triggered(when: &str) -> Ability {
        Ability::Triggered {
            when: pattern(when),
            intervening_if: None,
            limit: None,
            from: ZoneKind::Battlefield,
            targets: Vec::new(),
            effects: gain(),
        }
    }

    fn with(name: &str, rules: Vec<Ability>) -> Arc<CardDefinition> {
        let mut card = CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_power_toughness(1, 1);
        for rule in rules {
            card = card.with_rules(rule);
        }
        Arc::new(card)
    }

    fn instant(name: &str) -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new(name).with_type(CardType::Instant))
    }

    fn land(name: &str) -> Arc<CardDefinition> {
        Arc::new(CardDefinition::new(name).with_type(CardType::Land))
    }

    /// Seat 0 holds a Spell and a Field and controls the `watcher` and a Bear; seat 1 holds a Their Spell and a Their
    /// Field and controls an Ogre.
    fn board(watcher: Arc<CardDefinition>) -> GameState {
        state(
            vec![
                vec![instant("Spell"), land("Field")],
                vec![instant("Their Spell"), land("Their Field")],
            ],
            vec![
                vec![watcher, creature("Bear", 2, 2)],
                vec![creature("Ogre", 3, 4)],
            ],
        )
    }

    fn id(state: &GameState, name: &str) -> ObjectId {
        state
            .objects()
            .find(|o| o.card().name == name)
            .map(GameObject::id)
            .unwrap()
    }

    fn reference(state: &GameState, name: &str) -> ObjectRef {
        state.object(id(state, name)).unwrap().reference()
    }

    fn fold(state: &GameState, events: &[Event]) -> GameState {
        let mut next = state.clone();
        for event in events {
            apply_event(&mut next, event).unwrap();
        }
        next
    }

    /// What `events` set off on top of `pre`, and the state after them.
    fn fire(pre: &GameState, events: &[Event]) -> (GameState, Vec<Triggered>) {
        let post = fold(pre, events);
        let found = detect(pre, events, &post);
        (post, found)
    }

    /// The sources and abilities that triggered, by name.
    fn who(state: &GameState, found: &[Triggered]) -> Vec<(String, usize)> {
        found
            .iter()
            .map(|t| {
                let name = state.object(t.source.id).unwrap().card().name.clone();
                (name, t.ability)
            })
            .collect()
    }

    fn died(state: &GameState, name: &str) -> Event {
        Event::CreatureDied {
            object: id(state, name),
            cause: DeathCause::LethalDamage,
        }
    }

    fn cast(state: &GameState, player: PlayerId, name: &str, targets: Vec<Target>) -> Event {
        Event::SpellCast {
            player,
            object: id(state, name),
            choices: Choices {
                targets: vec![targets],
                ..Choices::default()
            },
        }
    }

    #[rstest]
    #[case::damage(r#"{"DealsDamage":{"source":[]}}"#)]
    #[case::life_gained(r#"{"LifeGained":{}}"#)]
    #[case::life_lost(r#"{"LifeLost":{}}"#)]
    #[case::drawing(r#"{"Drew":{}}"#)]
    #[case::discarding(r#"{"Discarded":{}}"#)]
    #[case::becoming_tapped(r#"{"Tapped":{"what":[]}}"#)]
    #[case::becoming_untapped(r#"{"Untapped":{"what":[]}}"#)]
    #[case::exploring(r#"{"Explored":{"what":[]}}"#)]
    #[case::conniving(r#"{"Connived":{"what":[]}}"#)]
    #[case::exerting(r#"{"Exerted":{"what":[]}}"#)]
    #[case::tapping_for_mana(r#"{"TappedForMana":{"what":[]}}"#)]
    #[case::blocking(r#"{"Blocks":{"what":[]}}"#)]
    #[case::becoming_blocked(r#"{"BecomesBlocked":{"what":[]}}"#)]
    #[case::attacking_together(r#"{"GroupAttacks":{"what":[]}}"#)]
    #[case::counters_put(r#"{"CountersPut":{}}"#)]
    #[case::counters_removed(r#"{"CountersRemoved":{}}"#)]
    #[case::attaching(r#"{"Attached":{}}"#)]
    #[case::cycling(r#"{"Cycled":{}}"#)]
    #[case::becoming_the_monarch(r#"{"BecomesMonarch":{}}"#)]
    #[case::proliferating(r#"{"Proliferated":{}}"#)]
    #[case::amassing(r#"{"Amassed":{}}"#)]
    #[case::bolstering(r#"{"Bolstered":{}}"#)]
    #[case::becoming_monstrous(r#"{"BecomesMonstrous":{"what":[]}}"#)]
    #[case::becoming_crewed(r#"{"BecomesCrewed":{"what":[]}}"#)]
    #[case::becoming_saddled(r#"{"BecomesSaddled":{"what":[]}}"#)]
    #[case::being_turned_face_up(r#"{"TurnedFaceUp":{"what":[]}}"#)]
    #[case::adapting(r#"{"Adapted":{"what":[]}}"#)]
    #[case::mutating(r#"{"Mutates":{"what":[]}}"#)]
    fn the_patterns_of_events_about_players_and_permanents_trigger_on_no_other_event(
        #[case] when: &str,
    ) {
        let pre = board(with("Watcher", vec![triggered(when)]));
        let events = [
            Event::StepBegan { step: Step::Upkeep },
            Event::ManaPoolEmptied {
                player: ME,
                through: mtg_cards::spend::ManaLasts::Step,
                kept: Vec::new(),
                becomes: None,
            },
            died(&pre, "Bear"),
        ];
        let (_, found) = fire(&pre, &events);
        assert_eq!(found, []);
    }

    #[test]
    fn a_game_without_triggered_abilities_finds_nothing() {
        let pre = state(
            vec![vec![], vec![]],
            vec![vec![creature("Bear", 2, 2)], vec![]],
        );
        let (_, found) = fire(&pre, &[died(&pre, "Bear")]);
        assert!(!pre.watches());
        assert_eq!(found, []);
    }

    #[test]
    fn an_enters_ability_triggers_after_the_spell_resolves_and_not_before() {
        let watcher = with(
            "Watcher",
            vec![triggered(
                r#"{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#,
            )],
        );
        let pre = state(vec![vec![watcher], vec![]], vec![vec![], vec![]]);
        let spell = id(&pre, "Watcher");
        let cast = Event::SpellCast {
            player: ME,
            object: spell,
            choices: Choices::default(),
        };
        let (on_the_stack, found) = fire(&pre, std::slice::from_ref(&cast));
        assert_eq!(found, [], "casting it is not entering the battlefield");
        let (after, found) = fire(&on_the_stack, &[Event::SpellResolved { object: spell }]);
        assert_eq!(who(&after, &found), [("Watcher".to_owned(), 0)]);
        let entered = reference(&after, "Watcher");
        assert_eq!(
            found[0].source, entered,
            "the new object, on the battlefield"
        );
        assert_eq!(found[0].controller, ME);
        assert_eq!(found[0].cause.subjects, [Target::Object(entered)]);
        assert_eq!(found[0].snapshot.zone, Zone::Battlefield);
    }

    #[test]
    fn a_dies_ability_looks_back_at_the_creature_as_it_was() {
        let watcher = with(
            "Watcher",
            vec![triggered(
                r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#,
            )],
        );
        let pre = board(watcher);
        let before = reference(&pre, "Watcher");
        let (post, found) = fire(&pre, &[died(&pre, "Watcher")]);
        assert_eq!(who(&post, &found), [("Watcher".to_owned(), 0)]);
        assert_eq!(
            found[0].source, before,
            "the object that was on the battlefield"
        );
        assert_eq!(found[0].snapshot.zone, Zone::Battlefield);
        assert_eq!(found[0].snapshot.counter, before.counter);
        assert_eq!(found[0].controller, ME);
        assert_eq!(found[0].cause.subjects, [Target::Object(before)]);
        assert_eq!(found[0].cause.snapshots[0].zone, Zone::Battlefield);
        assert_ne!(
            reference(&post, "Watcher").counter,
            before.counter,
            "it is a new object in the graveyard now"
        );
    }

    #[rstest]
    #[case::of_the_graveyard(
        r#","from":"Graveyard""#,
        r#""to":"Graveyard""#,
        Some(Zone::Graveyard(ME))
    )]
    #[case::of_the_battlefield("", r#""to":"Graveyard""#, Some(Zone::Battlefield))]
    #[case::dies(
        "",
        r#""from":"Battlefield","to":"Graveyard""#,
        Some(Zone::Battlefield)
    )]
    #[case::to_another_zone(r#","from":"Graveyard""#, r#""to":"Exile""#, None)]
    fn a_card_put_into_a_graveyard_from_anywhere_is_judged_there(
        #[case] from: &str,
        #[case] zones: &str,
        #[case] judged: Option<Zone>,
    ) {
        let own = serde_json::from_str(&format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":["This"],{zones}}}}}{from},"effects":[{{"Draw":{{}}}}]}}}}"#
        ));
        let pre = board(with("Watcher", vec![own.unwrap()]));
        let (post, found) = fire(&pre, &[died(&pre, "Watcher")]);
        let seen: Vec<Zone> = found.iter().map(|new| new.snapshot.zone).collect();
        assert_eq!(seen, judged.into_iter().collect::<Vec<_>>());
        for new in &found {
            let now = reference(&post, "Watcher") == new.source;
            assert_eq!(now, judged != Some(Zone::Battlefield));
        }
    }

    #[rstest]
    #[case::the_watcher_s_controller_lost(ME, 0)]
    #[case::another_player_lost(FOE, 1)]
    fn w11b_a_player_who_loses_with_the_deaths_triggers_nothing(
        #[case] loser: PlayerId,
        #[case] want: usize,
    ) {
        let observer = with(
            "Observer",
            vec![triggered(
                r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}}"#,
            )],
        );
        let pre = board(observer);
        let lost = Event::PlayerLost {
            player: loser,
            reason: crate::player::LossReason::ZeroLife,
        };
        let (post, found) = fire(&pre, &[lost, died(&pre, "Ogre")]);
        assert_eq!(found.len(), want, "{:?}", who(&post, &found));
    }

    #[test]
    fn creatures_that_die_together_see_each_other_die() {
        let observer = with(
            "Observer",
            vec![triggered(
                r#"{"ZoneChange":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"from":"Battlefield","to":"Graveyard"}}"#,
            )],
        );
        let pre = board(observer);
        // The Ogre is not the observer's; the Bear is, and so is the observer itself.
        let (post, found) = fire(&pre, &[died(&pre, "Ogre")]);
        assert_eq!(found, [], "{:?}", who(&post, &found));
        let (post, found) = fire(&pre, &[died(&pre, "Bear")]);
        assert_eq!(who(&post, &found), [("Observer".to_owned(), 0)]);
        let together = [
            died(&pre, "Observer"),
            died(&pre, "Bear"),
            died(&pre, "Ogre"),
        ];
        let (post, found) = fire(&pre, &together);
        assert_eq!(
            who(&post, &found),
            [("Observer".to_owned(), 0), ("Observer".to_owned(), 0)],
            "once for itself and once for the Bear, though it left the battlefield with them"
        );
    }

    #[rstest]
    #[case::my_land(ME, "Field", 1)]
    #[case::their_land(FOE, "Their Field", 0)]
    fn a_land_entering_triggers_the_abilities_that_watch_for_lands_of_their_controller(
        #[case] player: PlayerId,
        #[case] field: &str,
        #[case] expected: usize,
    ) {
        let landfall = with(
            "Landfall",
            vec![triggered(
                r#"{"ZoneChange":{"what":[{"Type":"Land"},{"ControlledBy":"You"}],"to":"Battlefield"}}"#,
            )],
        );
        let pre = board(landfall);
        let played = Event::LandPlayed {
            player,
            object: id(&pre, field),
            face: None,
            through: None,
        };
        let (post, found) = fire(&pre, &[played]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
    }

    #[rstest]
    #[case::my_card(ME, "Spell", 1)]
    #[case::their_card(FOE, "Their Spell", 0)]
    fn a_discard_triggers_what_watches_for_cards_of_its_player(
        #[case] player: PlayerId,
        #[case] card: &str,
        #[case] expected: usize,
    ) {
        let pre = board(with(
            "Madness",
            vec![triggered(
                r#"{"ZoneChange":{"what":[{"OwnedBy":"You"}],"from":"Hand","to":"Graveyard"}}"#,
            )],
        ));
        let discard = Event::CardDiscarded {
            player,
            object: id(&pre, card),
        };
        assert_eq!(fire(&pre, &[discard]).1.len(), expected);
    }

    #[test]
    fn a_draw_triggers_what_watches_for_cards_leaving_a_library_for_a_hand() {
        let pre = board(with(
            "Tithe",
            vec![triggered(
                r#"{"ZoneChange":{"what":[],"from":"Library","to":"Hand"}}"#,
            )],
        ));
        let top = *pre.zone(Zone::Library(FOE)).last().unwrap();
        let draw = Event::CardDrawn {
            player: FOE,
            object: top,
        };
        let (post, found) = fire(&pre, &[draw]);
        assert_eq!(who(&post, &found), [("Tithe".to_owned(), 0)]);
        assert_eq!(
            found[0].cause.snapshots[0].zone,
            Zone::Hand(FOE),
            "the card is in a hand when the ability is photographed"
        );
    }

    /// A defender of the table below: a player, or a planeswalker (the Watcher stands in for one).
    type Defender = Option<PlayerId>;

    #[rstest]
    #[case::a_player_is_attacked(r#"{"PlayerAttacked":{"who":"EachPlayer"}}"#, &[("Bear", Some(FOE))], &[Target::Player(FOE)])]
    #[case::two_attackers_trigger_it_once(r#"{"PlayerAttacked":{"who":"EachPlayer"}}"#, &[("Bear", Some(FOE)), ("Watcher", Some(FOE))], &[Target::Player(FOE)])]
    #[case::another_player_is_attacked(r#"{"PlayerAttacked":{"who":"You"}}"#, &[("Bear", Some(FOE))], &[])]
    #[case::the_controller_is_attacked(r#"{"PlayerAttacked":{"who":"You"}}"#, &[("Ogre", Some(ME))], &[Target::Player(ME)])]
    #[case::only_a_planeswalker_is_attacked(r#"{"PlayerAttacked":{"who":"EachPlayer"}}"#, &[("Bear", None)], &[])]
    #[case::a_player_and_a_planeswalker(r#"{"PlayerAttacked":{"who":"EachPlayer"}}"#, &[("Bear", Some(FOE)), ("Watcher", None)], &[Target::Player(FOE)])]
    #[case::a_player_attacks_an_opponent_once(r#"{"PlayerAttacks":{"at":"Opponents"}}"#, &[("Bear", Some(FOE)), ("Watcher", Some(FOE))], &[Target::Player(ME)])]
    #[case::a_player_attacks_another(r#"{"PlayerAttacks":{"at":"You"}}"#, &[("Bear", Some(FOE))], &[])]
    #[case::an_opponent_attacks_the_controller(r#"{"PlayerAttacks":{"by":"Opponents","at":"You"}}"#, &[("Ogre", Some(ME))], &[Target::Player(FOE)])]
    #[case::the_controller_attacks_a_planeswalker(r#"{"PlayerAttacks":{"at":"Opponents"}}"#, &[("Bear", None)], &[])]
    fn an_attack_at_a_player_triggers_once_for_the_player_or_for_the_attacker(
        #[case] when: &str,
        #[case] attacks: &[(&str, Defender)],
        #[case] subjects: &[Target],
    ) {
        let pre = board(with("Watcher", vec![triggered(when)]));
        let by = if attacks[0].0 == "Ogre" { FOE } else { ME };
        let event = Event::AttackersDeclared {
            player: by,
            attackers: attacks
                .iter()
                .map(|(name, defender)| {
                    let at = match defender {
                        Some(player) => AttackTarget::Player(*player),
                        None => AttackTarget::Planeswalker(id(&pre, "Ogre")),
                    };
                    (id(&pre, name), at)
                })
                .collect(),
        };
        let (_, found) = fire(&pre, &[event]);
        let seen: Vec<Vec<Target>> = found.iter().map(|t| t.cause.subjects.clone()).collect();
        let expected: Vec<Vec<Target>> = if subjects.is_empty() {
            Vec::new()
        } else {
            vec![subjects.to_vec()]
        };
        assert_eq!(seen, expected);
    }

    #[test]
    fn each_attacker_triggers_what_watches_for_it() {
        let alone = with("Alone", vec![triggered(r#"{"Attacks":{"what":["This"]}}"#)]);
        let pre = board(alone);
        let attack = |names: &[&str]| Event::AttackersDeclared {
            player: ME,
            attackers: names
                .iter()
                .map(|n| (id(&pre, n), AttackTarget::Player(FOE)))
                .collect(),
        };
        let (post, found) = fire(&pre, &[attack(&["Alone", "Bear"])]);
        assert_eq!(who(&post, &found), [("Alone".to_owned(), 0)]);
        assert_eq!(
            found[0].cause.subjects,
            [Target::Object(reference(&pre, "Alone"))]
        );
        assert_eq!(fire(&pre, &[attack(&["Bear"])]).1, []);

        let all = with(
            "All",
            vec![triggered(r#"{"Attacks":{"what":[{"Type":"Creature"}]}}"#)],
        );
        let pre = board(all);
        let both = Event::AttackersDeclared {
            player: ME,
            attackers: vec![
                (id(&pre, "All"), AttackTarget::Player(FOE)),
                (id(&pre, "Bear"), AttackTarget::Player(FOE)),
            ],
        };
        let (post, found) = fire(&pre, &[both]);
        assert_eq!(
            found.len(),
            2,
            "one for each creature: {:?}",
            who(&post, &found)
        );
    }

    #[rstest]
    #[case::an_opponent_casts_and_it_watches_opponents(
        r#"{"SpellCast":{"by":"Opponents"}}"#,
        FOE,
        "Their Spell",
        1
    )]
    #[case::i_cast_and_it_watches_opponents(r#"{"SpellCast":{"by":"Opponents"}}"#, ME, "Spell", 0)]
    #[case::i_cast_and_it_watches_me(r#"{"SpellCast":{"by":"You"}}"#, ME, "Spell", 1)]
    #[case::an_opponent_casts_and_it_watches_me(
        r#"{"SpellCast":{"by":"You"}}"#,
        FOE,
        "Their Spell",
        0
    )]
    #[case::anyone_casts(r#"{"SpellCast":{}}"#, FOE, "Their Spell", 1)]
    #[case::it_watches_creatures_and_an_instant_is_cast(
        r#"{"SpellCast":{"what":[{"Type":"Creature"}]}}"#,
        ME,
        "Spell",
        0
    )]
    #[case::it_watches_instants_and_one_is_cast(
        r#"{"SpellCast":{"what":[{"Type":"Instant"}]}}"#,
        ME,
        "Spell",
        1
    )]
    fn a_spell_cast_triggers_what_watches_for_that_caster_and_that_spell(
        #[case] when: &str,
        #[case] caster: PlayerId,
        #[case] spell: &str,
        #[case] expected: usize,
    ) {
        let pre = board(with("Study", vec![triggered(when)]));
        let event = cast(&pre, caster, spell, Vec::new());
        let (post, found) = fire(&pre, &[event]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
        if let Some(found) = found.first() {
            assert_eq!(
                found.cause.subjects,
                [
                    Target::Player(caster),
                    Target::Object(reference(&post, spell))
                ],
                "the caster and the spell, which is on the stack now"
            );
            assert_eq!(found.snapshot.zone, Zone::Battlefield);
        }
    }

    #[rstest]
    #[case::my_sacrifice(ZoneCause::Sacrificed, "Bear", 1)]
    #[case::a_destruction(ZoneCause::Destroyed, "Bear", 0)]
    #[case::their_sacrifice(ZoneCause::Sacrificed, "Ogre", 0)]
    fn only_a_sacrifice_by_the_right_player_triggers_a_sacrifice_ability(
        #[case] cause: ZoneCause,
        #[case] victim: &str,
        #[case] expected: usize,
    ) {
        let pre = board(with(
            "Altar",
            vec![triggered(r#"{"Sacrificed":{"what":[],"by":"You"}}"#)],
        ));
        let owner = pre.object(id(&pre, victim)).unwrap().owner();
        let moved = Event::ZoneChanged {
            object: id(&pre, victim),
            from: Zone::Battlefield,
            to: Zone::Graveyard(owner),
            cause,
        };
        let (post, found) = fire(&pre, &[moved]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
        if let Some(found) = found.first() {
            assert_eq!(
                found.cause.subjects,
                [Target::Object(reference(&pre, victim)), Target::Player(ME)],
                "the permanent as it was and who sacrificed it"
            );
        }
    }

    #[rstest]
    #[case::my_upkeep_for_me(r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#, Step::Upkeep, 1)]
    #[case::the_wrong_step(r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#, Step::Draw, 0)]
    #[case::their_upkeep_is_not_mine(
        r#"{"StepBegins":{"step":"Upkeep","whose":"Opponents"}}"#,
        Step::Upkeep,
        0
    )]
    #[case::each_upkeep(r#"{"StepBegins":{"step":"Upkeep"}}"#, Step::Upkeep, 1)]
    #[case::the_end_step(r#"{"StepBegins":{"step":"End","whose":"You"}}"#, Step::End, 1)]
    fn a_step_beginning_triggers_what_waits_for_that_step_of_that_player(
        #[case] when: &str,
        #[case] step: Step,
        #[case] expected: usize,
    ) {
        // Turn 1 is seat 0's.
        let pre = board(with("Clock", vec![triggered(when)]));
        let (post, found) = fire(&pre, &[Event::StepBegan { step }]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
        if let Some(found) = found.first() {
            assert_eq!(found.cause.subjects, [Target::Player(ME)]);
        }
    }

    #[rstest]
    #[case::every_players_step_still_begins(r#"{"StepBegins":{"step":"End"}}"#, 1)]
    #[case::my_step_is_not_theirs(r#"{"StepBegins":{"step":"End","whose":"You"}}"#, 0)]
    #[case::an_opponents_step_has_no_opponent(
        r#"{"StepBegins":{"step":"End","whose":"Opponents"}}"#,
        0
    )]
    fn a_step_of_a_turn_without_an_active_player_triggers_only_what_names_no_player(
        #[case] when: &str,
        #[case] expected: usize,
    ) {
        let mut pre = board(with("Clock", vec![triggered(when)]));
        let turn = Event::TurnBegan {
            number: 2,
            active: FOE,
            extra: false,
        };
        let lost = Event::PlayerLost {
            player: FOE,
            reason: crate::player::LossReason::Conceded,
        };
        apply_event(&mut pre, &turn).unwrap();
        apply_event(&mut pre, &lost).unwrap();
        let (post, found) = fire(&pre, &[Event::StepBegan { step: Step::End }]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
        if let Some(found) = found.first() {
            assert_eq!(found.cause.subjects, [], "no player's step");
        }
    }

    #[test]
    fn a_step_of_another_players_turn_triggers_the_abilities_that_watch_every_players() {
        let each = with(
            "Each",
            vec![triggered(r#"{"StepBegins":{"step":"Upkeep"}}"#)],
        );
        let mut pre = board(each);
        let turn = Event::TurnBegan {
            number: 2,
            active: FOE,
            extra: false,
        };
        apply_event(&mut pre, &turn).unwrap();
        let (post, found) = fire(&pre, &[Event::StepBegan { step: Step::Upkeep }]);
        assert_eq!(who(&post, &found), [("Each".to_owned(), 0)]);
        assert_eq!(
            found[0].cause.subjects,
            [Target::Player(FOE)],
            "that player's upkeep"
        );
    }

    #[test]
    fn becoming_the_target_of_a_spell_triggers_the_object_and_names_what_targets_it_and_who_controls_that()
     {
        let guarded = with(
            "Guarded",
            vec![triggered(r#"{"BecomesTarget":{"what":["This"]}}"#)],
        );
        let pre = board(guarded);
        let at = |name: &str| Target::Object(reference(&pre, name));
        let (post, found) = fire(&pre, &[cast(&pre, ME, "Spell", vec![at("Guarded")])]);
        assert_eq!(who(&post, &found), [("Guarded".to_owned(), 0)]);
        assert_eq!(
            found[0].cause.subjects,
            [
                at("Guarded"),
                Target::Object(reference(&post, "Spell")),
                Target::Player(ME)
            ],
            "what was targeted, what targets it and who controls that"
        );
        assert_eq!(
            found[0].cause.source.map(|source| source.id),
            Some(reference(&post, "Spell").id),
            "the dealer is what targets it"
        );
        assert_eq!(
            fire(&pre, &[cast(&pre, ME, "Spell", vec![at("Ogre")])]).1,
            []
        );
        let at_a_player = cast(&pre, ME, "Spell", vec![Target::Player(FOE)]);
        assert_eq!(
            fire(&pre, &[at_a_player]).1,
            [],
            "a player is not an object"
        );
    }

    #[test]
    fn becoming_the_target_of_an_ability_triggers_it_too() {
        let pinger = Arc::new(
            CardDefinition::new("Pinger")
                .with_type(CardType::Creature)
                .with_power_toughness(1, 1)
                .with_rules(Ability::Activated {
                    cost: Cost(Vec::new()),
                    timing: mtg_cards::ability::Timing::Instant,
                    condition: None,
                    limit: None,
                    by: mtg_cards::ability::Activators::Controller,
                    from: ZoneKind::Battlefield,
                    uncopiable: false,
                    targets: vec![TargetSpec {
                        what: Targetable::AnyTarget,
                        bounds: Bounds::default(),
                        divide: None,
                    }],
                    effects: vec![Effect::DealDamage {
                        excess: None,
                        unpreventable: false,
                        source: None,
                        to: Ref::Target(0),
                        amount: Amount::Fixed(1),
                    }],
                }),
        );
        let guarded = with(
            "Guarded",
            vec![triggered(
                r#"{"BecomesTarget":{"what":["This"],"by":[{"Not":"Spell"}]}}"#,
            )],
        );
        let pre = state(vec![vec![], vec![]], vec![vec![pinger, guarded], vec![]]);
        let put = Event::AbilityPutOnStack(Box::new(PutOnStack {
            origin: crate::abilities::AbilitySource::default(),
            object: pre.next_object(),
            source: reference(&pre, "Pinger"),
            snapshot: snapshot(&pre, id(&pre, "Pinger")).unwrap(),
            ability: 0,
            controller: ME,
            choices: Choices {
                targets: vec![vec![Target::Object(reference(&pre, "Guarded"))]],
                ..Choices::default()
            },
            cause: None,
            delayed: None,
        }));
        let (post, found) = fire(&pre, &[put]);
        assert_eq!(who(&post, &found), [("Guarded".to_owned(), 0)]);
    }

    #[test]
    fn an_event_that_fits_two_patterns_of_an_ability_triggers_it_once() {
        let either = with(
            "Either",
            vec![triggered(
                r#"{"AnyOf":[{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}},{"ZoneChange":{"what":["This"],"from":"Battlefield"}}]}"#,
            )],
        );
        let pre = board(either);
        let (post, found) = fire(&pre, &[died(&pre, "Either")]);
        assert_eq!(who(&post, &found), [("Either".to_owned(), 0)]);
    }

    #[test]
    fn several_abilities_and_several_events_each_trigger_in_the_order_they_happened() {
        let on_death = r#"{"ZoneChange":{"what":[{"Type":"Creature"}],"from":"Battlefield","to":"Graveyard"}}"#;
        let two = with("Two", vec![triggered(on_death), triggered(on_death)]);
        let pre = board(two);
        let (post, found) = fire(&pre, &[died(&pre, "Bear"), died(&pre, "Ogre")]);
        assert_eq!(
            who(&post, &found),
            [
                ("Two".to_owned(), 0),
                ("Two".to_owned(), 1),
                ("Two".to_owned(), 0),
                ("Two".to_owned(), 1),
            ],
            "the Bear's death first, ability by ability, then the Ogre's"
        );
    }

    #[test]
    fn what_is_limited_to_once_a_turn_triggers_once_in_a_batch_and_not_again_until_the_turn_ends() {
        let mut limited =
            triggered(r#"{"ZoneChange":{"what":[{"Type":"Land"}],"to":"Battlefield"}}"#);
        if let Ability::Triggered { limit, .. } = &mut limited {
            *limit = Some(Limit::OncePerTurn);
        }
        let pre = board(with("Once", vec![limited]));
        let lands = [
            Event::LandPlayed {
                player: ME,
                object: id(&pre, "Field"),
                face: None,
                through: None,
            },
            Event::LandPlayed {
                player: FOE,
                object: id(&pre, "Their Field"),
                face: None,
                through: None,
            },
        ];
        let (post, found) = fire(&pre, &lands);
        assert_eq!(found.len(), 1, "two lands in one batch, one trigger");
        // Once the trigger is in the state, the limit is spent for the turn.
        let spent = fold(
            &post,
            &[Event::AbilityTriggered(Box::new(found[0].clone()))],
        );
        assert!(spent.limit_spent(
            Limit::OncePerTurn,
            found[0].source,
            found[0].origin,
            found[0].ability
        ));
        let next = fold(
            &spent,
            &[Event::TurnBegan {
                number: 2,
                active: FOE,
                extra: false,
            }],
        );
        assert!(
            !next.limit_spent(
                Limit::OncePerTurn,
                found[0].source,
                found[0].origin,
                found[0].ability
            ),
            "the new turn gives it back"
        );
    }

    #[rstest]
    #[case::the_condition_holds(20, 1)]
    #[case::the_condition_does_not_hold(5, 0)]
    fn an_intervening_if_is_checked_as_the_event_happens(
        #[case] life: i32,
        #[case] expected: usize,
    ) {
        let mut conditional = triggered(r#"{"StepBegins":{"step":"Upkeep","whose":"You"}}"#);
        if let Ability::Triggered { intervening_if, .. } = &mut conditional {
            *intervening_if = Some(Condition::Compare {
                left: Amount::Life(Ref::You),
                op: Cmp::Ge,
                right: Amount::Fixed(10),
            });
        }
        let mut pre = board(with("Felidar", vec![conditional]));
        if life != 20 {
            let lose = Event::LifeLost {
                player: ME,
                amount: u32::try_from(20 - life).unwrap(),
            };
            apply_event(&mut pre, &lose).unwrap();
        }
        let (post, found) = fire(&pre, &[Event::StepBegan { step: Step::Upkeep }]);
        assert_eq!(found.len(), expected, "{:?}", who(&post, &found));
    }

    fn delayed_end_step(once: bool, state: &GameState) -> Event {
        Event::DelayedTriggerCreated(Box::new(DelayedCreated {
            id: DelayedId(0),
            source: reference(state, "Bear"),
            snapshot: snapshot(state, id(state, "Bear")).unwrap(),
            controller: ME,
            ability: 3,
            when: pattern(r#"{"StepBegins":{"step":"End"}}"#),
            once,
            this_turn: false,
            later_turn: false,
            until: None,
            effects: gain(),
            targets: Vec::new(),
            bindings: vec![("kept".to_owned(), vec![Target::Player(FOE)])],
            intervening_if: None,
            kept: None,
            origin: AbilitySource::default(),
            shield: None,
        }))
    }

    #[test]
    fn a_delayed_trigger_fires_on_the_next_event_it_names_and_once_only() {
        let pre = board(with("Quiet", Vec::new()));
        let waiting = fold(&pre, &[delayed_end_step(true, &pre)]);
        assert_eq!(waiting.delayed().len(), 1);
        let (_, found) = fire(&waiting, &[Event::StepBegan { step: Step::Draw }]);
        assert_eq!(found, [], "not the step it waits for");
        let (post, found) = fire(&waiting, &[Event::StepBegan { step: Step::End }]);
        assert_eq!(found.len(), 1);
        let t = &found[0];
        assert_eq!(
            (t.delayed, t.ability, t.controller),
            (Some(DelayedId(0)), 3, ME)
        );
        assert_eq!(t.source, reference(&post, "Bear"));
        let fired = fold(&post, &[Event::AbilityTriggered(Box::new(t.clone()))]);
        assert_eq!(fired.delayed().len(), 0, "one that fires once is gone");
        let queued = &fired.pending_triggers()[0];
        assert_eq!(
            queued.bindings.get("kept"),
            Some(&vec![Target::Player(FOE)]),
            "it took the names the resolution had bound"
        );
        // Two end steps in one batch fire it once.
        let both = [
            Event::StepBegan { step: Step::End },
            Event::StepBegan { step: Step::End },
        ];
        assert_eq!(fire(&waiting, &both).1.len(), 1);
    }

    #[rstest]
    #[case::the_next_one(false, 1, 0)]
    #[case::one_of_the_next_turn(true, 0, 1)]
    fn a_delayed_trigger_waits_for_a_step_of_a_later_turn_where_it_says_so(
        #[case] later_turn: bool,
        #[case] this: usize,
        #[case] next: usize,
    ) {
        let pre = board(with("Quiet", Vec::new()));
        let mut created = delayed_end_step(true, &pre);
        if let Event::DelayedTriggerCreated(created) = &mut created {
            created.later_turn = later_turn;
        }
        let waiting = fold(&pre, &[created]);
        let end = Event::StepBegan { step: Step::End };
        let (post, found) = fire(&waiting, std::slice::from_ref(&end));
        assert_eq!(found.len(), this, "a step of the same turn");
        let fired: Vec<Event> = (found.into_iter())
            .map(|found| Event::AbilityTriggered(Box::new(found)))
            .chain([Event::TurnBegan {
                number: 2,
                active: FOE,
                extra: false,
            }])
            .collect();
        let later = fold(&post, &fired);
        assert_eq!(
            fire(&later, std::slice::from_ref(&end)).1.len(),
            next,
            "a step of the next turn"
        );
    }

    #[test]
    fn a_delayed_trigger_that_is_not_once_lasts_the_turn() {
        let pre = board(with("Quiet", Vec::new()));
        let waiting = fold(&pre, &[delayed_end_step(false, &pre)]);
        let end = Event::StepBegan { step: Step::End };
        let (post, found) = fire(&waiting, std::slice::from_ref(&end));
        assert_eq!(found.len(), 1);
        let fired = fold(
            &post,
            &[Event::AbilityTriggered(Box::new(found[0].clone()))],
        );
        assert_eq!(
            fired.delayed().len(),
            1,
            "it stays for the rest of the turn"
        );
        let later = fold(
            &fired,
            &[Event::TurnBegan {
                number: 2,
                active: FOE,
                extra: false,
            }],
        );
        assert!(
            later.delayed()[0].lapsed(&later),
            "and runs out when the turn does"
        );
        assert_eq!(
            fire(&later, std::slice::from_ref(&end)).1,
            [],
            "so it no longer fires"
        );
    }

    #[test]
    fn a_delayed_trigger_triggers_with_the_origin_of_the_ability_that_set_it_up() {
        let pre = board(with("Quiet", Vec::new()));
        let Event::DelayedTriggerCreated(mut created) = delayed_end_step(true, &pre) else {
            unreachable!("a delayed trigger is set up")
        };
        let ring = AbilitySource::Granted(crate::abilities::Grant::Ring {
            player: ME,
            level: 3,
        });
        created.origin = ring;
        let waiting = fold(&pre, &[Event::DelayedTriggerCreated(created)]);
        let (_, found) = fire(&waiting, &[Event::StepBegan { step: Step::End }]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].origin, ring);
        // One that no ability granted keeps the printed origin it always had.
        let plain = fold(&pre, &[delayed_end_step(true, &pre)]);
        let (_, found) = fire(&plain, &[Event::StepBegan { step: Step::End }]);
        assert_eq!(found[0].origin, AbilitySource::Printed);
    }

    #[rstest]
    #[case::a_death(vec![Event::CreatureDied { object: ObjectId(1), cause: DeathCause::LethalDamage }], true)]
    #[case::a_discard(vec![Event::CardDiscarded { player: ME, object: ObjectId(1) }], true)]
    #[case::a_move_out_of_the_battlefield(vec![Event::ZoneChanged {
        object: ObjectId(1),
        from: Zone::Battlefield,
        to: Zone::Exile,
        cause: ZoneCause::Exiled,
    }], true)]
    #[case::a_spell_that_fizzles(vec![Event::ResolutionEnded { object: ObjectId(1), outcome: ResolutionOutcome::Fizzled }], true)]
    #[case::a_spell_that_is_countered(vec![Event::ResolutionEnded { object: ObjectId(1), outcome: ResolutionOutcome::Countered }], true)]
    #[case::an_ability_whose_condition_lapsed(vec![Event::ResolutionEnded { object: ObjectId(1), outcome: ResolutionOutcome::Lapsed }], true)]
    #[case::one_of_several(vec![
        Event::StepBegan { step: Step::End },
        Event::CreatureDied { object: ObjectId(1), cause: DeathCause::LethalDamage },
    ], true)]
    #[case::a_spell_that_resolves(vec![Event::ResolutionEnded { object: ObjectId(1), outcome: ResolutionOutcome::Resolved }], false)]
    #[case::a_move_into_the_battlefield(vec![Event::ZoneChanged {
        object: ObjectId(1),
        from: Zone::Hand(ME),
        to: Zone::Battlefield,
        cause: ZoneCause::Moved,
    }], true)]
    #[case::an_object_that_left_the_game(vec![Event::ObjectLeftGame { object: ObjectId(1) }], true)]
    #[case::a_move_between_hidden_zones(vec![Event::ZoneChanged {
        object: ObjectId(1),
        from: Zone::Hand(ME),
        to: Zone::Graveyard(ME),
        cause: ZoneCause::Moved,
    }], false)]
    #[case::a_land_played(vec![Event::LandPlayed { player: ME, object: ObjectId(1), face: None, through: None, }], true)]
    #[case::a_draw(vec![Event::CardDrawn { player: ME, object: ObjectId(1) }], false)]
    #[case::a_spell_cast(vec![Event::SpellCast { player: ME, object: ObjectId(1), choices: Choices::default() }], true)]
    #[case::a_step(vec![Event::StepBegan { step: Step::Upkeep }], false)]
    #[case::a_card_turned_over(vec![Event::Transformed { object: ObjectId(1), face: Some(1) }], true)]
    #[case::nothing(Vec::new(), false)]
    fn only_a_batch_that_looks_back_needs_the_state_before_it(
        #[case] events: Vec<Event>,
        #[case] needed: bool,
    ) {
        assert_eq!(needs_before(&events), needed);
    }

    #[test]
    fn a_batch_that_does_not_look_back_finds_the_same_in_the_state_after_it_alone() {
        let everything = with(
            "Everything",
            [
                r#"{"ZoneChange":{"what":[]}}"#,
                r#"{"Attacks":{"what":[]}}"#,
                r#"{"StepBegins":{"step":"Upkeep"}}"#,
            ]
            .map(triggered)
            .to_vec(),
        );
        let pre = board(everything);
        let batches = [
            vec![Event::CardDrawn {
                player: FOE,
                object: *pre.zone(Zone::Library(FOE)).last().unwrap(),
            }],
            vec![Event::AttackersDeclared {
                player: ME,
                attackers: vec![(id(&pre, "Bear"), AttackTarget::Player(FOE))],
            }],
            vec![Event::StepBegan { step: Step::Upkeep }],
            vec![Event::ZoneChanged {
                object: id(&pre, "Spell"),
                from: Zone::Hand(ME),
                to: Zone::Exile,
                cause: ZoneCause::Exiled,
            }],
        ];
        for events in batches {
            assert!(!needs_before(&events), "{events:?}");
            let (post, found) = fire(&pre, &events);
            assert!(!found.is_empty(), "the watcher sees {events:?}");
            assert_eq!(detect(&post, &events, &post), found, "{events:?}");
        }
    }

    #[test]
    fn a_death_judged_by_the_state_after_it_alone_would_be_missed() {
        let watcher = with(
            "Watcher",
            vec![triggered(
                r#"{"ZoneChange":{"what":["This"],"from":"Battlefield","to":"Graveyard"}}"#,
            )],
        );
        let pre = board(watcher);
        let events = [died(&pre, "Watcher")];
        assert!(needs_before(&events));
        let (post, found) = fire(&pre, &events);
        assert_eq!(found.len(), 1);
        assert_eq!(detect(&post, &events, &post), [], "it is gone by then");
    }
}
