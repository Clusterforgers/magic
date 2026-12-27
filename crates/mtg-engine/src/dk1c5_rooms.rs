//! Rooms (CR 709.5): a Room permanent has two doors, each locked or unlocked (`Doors`, state of the permanent). A Room
//! cast as one door enters with that door unlocked; one put onto the battlefield in any other way enters with both
//! locked. Its characteristics are those of its unlocked doors: one door is that face, both are the whole card, none is
//! an Enchantment — Room with nothing else (`mtg_cards::dk1c5_rooms`). Unlocking a locked door is a special action at
//! sorcery timing for that door's mana cost (`Event::DoorUnlocked`); a door also unlocks by an effect. The door state is
//! public.

use std::hash::{Hash, Hasher};

use mtg_cards::definition::CardDefinition;
use mtg_cards::dk1c5_rooms::DK1C5_LOCKED;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::controller_of;
use crate::decision::FaceOption;
use crate::error::EngineError;
use crate::events::Event;
use crate::fold::invalid;
use crate::mana::{ManaOption, ManaPool, can_afford};
use crate::mana_takes::for_card;
use crate::object::{GameObject, PermanentState};
use crate::priority::sorcery_timing;
use crate::spend::Spend;
use crate::state::GameState;
use crate::zones::Zone;

/// The doors of a permanent: which are unlocked. That a door is unlocked is no copiable value (CR 707.2, 709.5a): a copy
/// of a Room has the doors of the Room, each locked until it is unlocked on that copy. A permanent that is not a Room has
/// none and adds nothing to the hash of the game.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Doors(pub(crate) u8);

/// The bit that marks a Room; the low bits are its unlocked doors.
const ROOM: u8 = 0x80;
/// Both doors of a Room.
const BOTH: u8 = 0b11;

impl Hash for Doors {
    fn hash<H: Hasher>(&self, state: &mut H) {
        if self.0 != 0 {
            self.0.hash(state);
        }
    }
}

impl Doors {
    /// The doors of a permanent of `card` entering the battlefield: the door it was cast as unlocked (CR 709.5d), none
    /// for a Room that was not cast, and no doors at all for any other card.
    pub(crate) fn entering(card: &CardDefinition, face: Option<u8>) -> Doors {
        if !card.is_room() {
            return Doors::default();
        }
        Doors(ROOM | face.filter(|door| *door < 2).map_or(0, |door| 1 << door))
    }

    /// Whether `door` is unlocked.
    pub const fn unlocked(self, door: u8) -> bool {
        door < 2 && self.0 & (1 << door) != 0
    }

    /// Whether both doors are unlocked.
    pub const fn fully_unlocked(self) -> bool {
        self.0 & BOTH == BOTH
    }

    /// The face the permanent is in use as: the one unlocked door, or none for both or neither.
    pub(crate) const fn face(self) -> Option<u8> {
        match self.0 & BOTH {
            0b01 => Some(0),
            0b10 => Some(1),
            _ => None,
        }
    }

    /// The characteristics of a Room with these doors (CR 709.5c): the whole card when both are unlocked, the bare
    /// Room when none is, the face of the one unlocked door otherwise; `None` for a card that is not a Room.
    pub(crate) fn card(self, def: &CardDefinition) -> Option<&CardDefinition> {
        if !def.is_room() {
            return None;
        }
        Some(match self.0 & BOTH {
            BOTH => def,
            0 => &DK1C5_LOCKED,
            _ => def.face(self.face().unwrap_or(0)),
        })
    }
}

impl GameObject {
    /// The whole Room the permanent is, by its card or as a copy of one, with every door; `None` for anything else.
    pub(crate) fn cle_room(&self) -> Option<&CardDefinition> {
        self.permanent.as_ref()?;
        let hidden = self.copy_effect().is_none() && self.face_down().is_some();
        Some(self.whole_card()).filter(|whole| !hidden && whole.is_room())
    }
}

impl GameState {
    /// Which doors of the Room permanent `id` are unlocked, `None` for anything else: public information.
    pub fn dk1c5_doors(&self, id: ObjectId) -> Option<[bool; 2]> {
        let object = self.object(id)?;
        let doors = object.permanent()?.doors;
        object
            .cle_room()
            .map(|_| [doors.unlocked(0), doors.unlocked(1)])
    }
}

/// The permanent, whether it is a Room with that door, and whether it is one as a copy, whose own card has no such face.
fn cle_door_of(
    state: &mut GameState,
    object: ObjectId,
    door: u8,
) -> Result<(&mut PermanentState, bool, bool), EngineError> {
    let found = state
        .objects
        .get_mut(&object)
        .filter(|o| o.zone() == Zone::Battlefield);
    let missing = || invalid(format!("{object:?} is not a permanent"));
    let found = found.ok_or_else(missing)?;
    let has_door = found
        .cle_room()
        .is_some_and(|room| usize::from(door) < room.faces.len().min(2));
    let copied = found.copy_effect().is_some();
    let permanent = found.permanent.as_mut().ok_or_else(missing)?;
    Ok((permanent, has_door, copied))
}

/// Unlocks `door` of the Room `object` (CR 709.5e): the door must be locked.
pub(crate) fn dk1c5_fold_unlocked(
    state: &mut GameState,
    object: ObjectId,
    door: u8,
) -> Result<(), EngineError> {
    let (permanent, has_door, copied) = cle_door_of(state, object, door)?;
    let doors = permanent.doors;
    if !has_door || doors.unlocked(door) {
        return Err(invalid(format!(
            "{object:?} has no locked door {door} to unlock"
        )));
    }
    permanent.doors = Doors(doors.0 | ROOM | 1 << door);
    if !copied {
        permanent.face = permanent.doors.face();
    }
    Ok(())
}

/// Locks `door` of the Room `object` (CR 709.5): the door must be unlocked.
pub(crate) fn r281_fold_locked(
    state: &mut GameState,
    object: ObjectId,
    door: u8,
) -> Result<(), EngineError> {
    let (permanent, has_door, copied) = cle_door_of(state, object, door)?;
    let doors = permanent.doors;
    if !has_door || !doors.unlocked(door) {
        return Err(invalid(format!(
            "{object:?} has no unlocked door {door} to lock"
        )));
    }
    permanent.doors = Doors(doors.0 & !(1 << door));
    if !copied {
        permanent.face = permanent.doors.face();
    }
    Ok(())
}

/// The locked doors of the Room permanents `player` controls, as (permanent, door).
pub(crate) fn dk1c5_locked(state: &GameState, player: PlayerId) -> Vec<(ObjectId, u8)> {
    state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| controller_of(state, *id) == Some(player))
        .flat_map(|id| {
            let doors = state.dk1c5_doors(id).unwrap_or([true, true]);
            (0..2u8)
                .filter(move |door| {
                    !doors[usize::from(*door)] && dk1c5_door(state, id, *door).is_some()
                })
                .map(move |door| (id, door))
        })
        .collect()
}

/// The name and mana cost of `door` of the Room `id`.
pub(crate) fn dk1c5_door(state: &GameState, id: ObjectId, door: u8) -> Option<&CardDefinition> {
    state.object(id)?.cle_room()?.faces.get(usize::from(door))
}

/// The locked doors `player` may unlock now as a special action (CR 116.2m): any time they could cast a sorcery, for
/// the door's mana cost.
pub(crate) fn dk1c5_unlockable(
    state: &GameState,
    player: PlayerId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Vec<FaceOption> {
    if !sorcery_timing(state, player) {
        return Vec::new();
    }
    dk1c5_locked(state, player)
        .into_iter()
        .filter_map(|(id, door)| {
            let face = dk1c5_door(state, id, door)?;
            let cost = crate::activation_kind::r402_unlock_modified(
                state,
                id,
                face.mana_cost.clone().unwrap_or_default(),
            );
            can_afford(
                &crate::rules::ep24_life_for_mana(state, player, cost.clone()),
                pool,
                &for_card(state, sources, id),
                life,
                &Spend::special(mtg_cards::spend::SpecialAction::Unlock).r111_by(state, player),
            )
            .then(|| FaceOption {
                card: id,
                face: door,
                name: face.name.clone(),
                cost: Some(cost),
                land: false,
                prepared: false,
            })
        })
        .collect()
}

/// The event of `player` unlocking `door` of `id`, while that door is locked and the Room theirs.
pub(crate) fn dk1c5_events(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    door: u8,
) -> Option<Vec<Event>> {
    dk1c5_locked(state, player).contains(&(id, door)).then(|| {
        vec![Event::DoorUnlocked {
            object: id,
            door,
            player,
        }]
    })
}
