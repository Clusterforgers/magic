//! Who looks at a game: a seat, the table without a seat, or a spectator on a player's side. Every view and every event
//! asks a [`Viewer`] what it may know, so a hand somebody keeps to themselves is judged in one place.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::object::GameObject;
use mtg_engine::state::GameState;
use mtg_engine::zones::Zone;

/// A set of seats that is copied with its viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct SeatSet(u128);

impl SeatSet {
    fn of(seats: impl IntoIterator<Item = PlayerId>) -> SeatSet {
        // A seat past the set would be forgotten, so it stands for every seat: too much is hidden, never too little.
        SeatSet(seats.into_iter().fold(0, |set, seat| {
            set | u32::try_from(seat.index())
                .ok()
                .and_then(|at| 1_u128.checked_shl(at))
                .unwrap_or(u128::MAX)
        }))
    }

    fn holds(self, seat: PlayerId) -> bool {
        u32::try_from(seat.index())
            .ok()
            .and_then(|at| 1_u128.checked_shl(at))
            .map_or(self.0 != 0, |bit| self.0 & bit != 0)
    }
}

/// Who looks at a game. A [`PlayerId`] is the viewer of that seat, or of the table for the number past the last seat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Viewer {
    /// The seat whose knowledge it has, or the number of seats for one that knows what the table shows.
    eyes: PlayerId,
    /// The seat the table is turned to, or the number of seats.
    side: PlayerId,
    /// Whether it watches without a seat of its own.
    watching: bool,
    /// Whether it watches from a player's side.
    beside: bool,
    /// The seats that keep their cards from spectators; always empty for a seat.
    keeping: SeatSet,
}

impl From<PlayerId> for Viewer {
    fn from(seat: PlayerId) -> Viewer {
        Viewer {
            eyes: seat,
            side: seat,
            watching: false,
            beside: false,
            keeping: SeatSet::default(),
        }
    }
}

impl Viewer {
    /// A spectator of a table of `seats` who sits on `side` (`None` for the table's own side) while the players
    /// `keeping` keep their cards from spectators.
    ///
    /// On the side of a player who shows their hand it knows what that player knows, less every card of a player who
    /// hides; on the side of one who hides, and on the table's, it knows what the table shows.
    pub fn spectator(
        seats: usize,
        side: Option<PlayerId>,
        keeping: impl IntoIterator<Item = PlayerId>,
    ) -> Viewer {
        let table = PlayerId::from_index(seats);
        let keeping = SeatSet::of(keeping);
        let side = side.filter(|side| side.index() < seats).unwrap_or(table);
        Viewer {
            eyes: if keeping.holds(side) { table } else { side },
            side,
            watching: true,
            beside: side != table,
            keeping,
        }
    }

    /// The seat the table is turned to; the number of seats for a viewer on no side.
    pub fn side(self) -> PlayerId {
        self.side
    }

    /// Whether it watches from a player's side, whether or not that player shows their hand.
    pub fn on_a_side(self) -> bool {
        self.beside
    }

    /// Whether it holds no seat of the game `state`.
    pub fn is_spectator(self, state: &GameState) -> bool {
        self.watching || self.eyes.index() >= state.players().len()
    }

    /// The seat whose rights it has, for the rules of the engine; what they allow is still less the kept cards.
    pub(crate) fn eyes(self) -> PlayerId {
        self.eyes
    }

    /// Whether it watches through [`Viewer::spectator`].
    pub(crate) fn watches(self) -> bool {
        self.watching
    }

    /// Whether it knows what `seat` alone knows of its own.
    pub(crate) fn is(self, seat: PlayerId) -> bool {
        self.eyes == seat
    }

    /// Whether `seat` keeps its cards from it.
    pub(crate) fn kept_by(self, seat: PlayerId) -> bool {
        self.keeping.holds(seat)
    }

    /// The seats of the game `state` that keep their cards from it, in seat order.
    pub(crate) fn keeping(self, state: &GameState) -> Vec<PlayerId> {
        (0..state.players().len())
            .map(PlayerId::from_index)
            .filter(|seat| self.kept_by(*seat))
            .collect()
    }

    /// Whether it sees the cards of `player` as that player does.
    pub(crate) fn sees_for(self, state: &GameState, player: PlayerId) -> bool {
        state.sees_for(self.eyes, player) && !self.kept_by(player)
    }

    /// Whether the hand of `owner` is open to it by the table's rules: its own, every hand with open hands, a teammate's
    /// while the table shows hands within a team.
    pub(crate) fn shares_hand(self, state: &GameState, owner: PlayerId) -> bool {
        state.ruleset().open_hands()
            || (!self.kept_by(owner) && (self.is(owner) || state.sees_team_hand(self.eyes, owner)))
    }

    /// Whether it sees which cards are in `zone`; a face-down card there is judged by [`Viewer::may_look_at`].
    pub(crate) fn sees_into(self, state: &GameState, zone: Zone) -> bool {
        match zone {
            Zone::Library(_) => false,
            Zone::Hand(owner) => self.shares_hand(state, owner) || self.sees_for(state, owner),
            Zone::Battlefield
            | Zone::PhasedOut
            | Zone::Graveyard(_)
            | Zone::Stack
            | Zone::Exile
            | Zone::Command(_) => true,
        }
    }

    /// Whether `object` is a card of a player who hides: one they own or control.
    pub(crate) fn keeps(self, state: &GameState, object: &GameObject) -> bool {
        self.keeping != SeatSet::default()
            && (self.kept_by(object.owner())
                || self.kept_by(object.controller())
                || mtg_engine::characteristics::controller_of(state, object.id())
                    .is_some_and(|by| self.kept_by(by)))
    }

    /// Whether the object `id` is a card of a player who hides that the table does not show.
    pub(crate) fn kept_secret(self, state: &GameState, id: ObjectId) -> bool {
        state
            .object(id)
            .is_some_and(|object| self.keeps(state, object) && !Self::table_knows(state, object))
    }

    /// Whether everybody at the table may identify `object`.
    fn table_knows(state: &GameState, object: &GameObject) -> bool {
        let table = Viewer::from(PlayerId::from_index(state.players().len()));
        (table.sees_into(state, object.zone()) && state.may_look_at(table.eyes, object.id()))
            || state.is_shown_to(table.eyes, object.id())
    }

    /// Whether it may look at what the object is if that lies face down; a face-up one is open to all.
    pub(crate) fn may_look_at(self, state: &GameState, id: ObjectId) -> bool {
        let Some(object) = state.object(id) else {
            return false;
        };
        let Some(how) = object.face_down() else {
            return true;
        };
        if self.keeping == SeatSet::default() {
            return state.may_look_at(self.eyes, id);
        }
        if self.keeps(state, object) {
            return false;
        }
        // A look had only through the player it controls (CR 722.3) is that player's, who may hide.
        let borrowed = state
            .sees_as(self.eyes)
            .iter()
            .any(|as_seat| self.kept_by(*as_seat));
        if borrowed {
            return state.may_look_as(how, object.owner(), object.controller(), self.eyes);
        }
        state.may_look_at(self.eyes, id)
    }

    /// Whether a card of `owner` lying face down as `how` under `controller` is open to it.
    pub(crate) fn may_look_as(
        self,
        state: &GameState,
        how: mtg_engine::object::FaceDown,
        owner: PlayerId,
        controller: PlayerId,
    ) -> bool {
        !self.kept_by(owner)
            && !self.kept_by(controller)
            && state.may_look_as(how, owner, controller, self.eyes)
    }

    /// Whether the object was shown to it beyond what its zone shows (a reveal, a look, the known top of a library).
    pub(crate) fn is_shown(self, state: &GameState, id: ObjectId) -> bool {
        state.is_shown_to(self.eyes, id) && !self.kept_secret(state, id)
    }
}
