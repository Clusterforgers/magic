//! The faces of a card that has more than one (CR 708 to 715): which of them a player may cast or play, and the
//! state in which a face is tried.
//!
//! A card in a hand is its front face (both halves of a split card); the face is chosen as the card is cast or played
//! and the object is that face on the stack and the battlefield (`GameObject::face`). The options and the
//! announcement read a card as it will be once cast, so they run against [`GameState::with_face`]: the same state with
//! the card already in use as the face.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::marker::PhantomData;
use std::ops::Deref;
use std::rc::Rc;

use mtg_cards::definition::Layout;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaCost;

use crate::ability_reader::definition_fuses;
use crate::announce::Granted;
use crate::characteristics::Characteristics;
use crate::events::Event;
use crate::keywords::disturb;
use crate::mana::{ManaOption, ManaPool};
use crate::state::GameState;
use crate::ways;
use crate::zones::Zone;

impl GameState {
    /// This state with the card `id` in use as `face` (CR 601.2a): what the announcement of a cast and the options
    /// read, since the rules move the card to the stack before they ask anything. A card with one face, or the front
    /// face of an adventure or modal double-faced card (`None`), is the state itself. Inside a [`FaceViews`] scope of
    /// this state a view is made once and shared.
    pub(crate) fn with_face(&self, id: ObjectId, face: Option<u8>) -> Faced<'_> {
        if face.is_none() {
            return Faced::Same(self);
        }
        let key = (id, face);
        let shared = VIEWS.with_borrow(|views| {
            views
                .as_ref()
                .filter(|views| views.base == std::ptr::from_ref(self) as usize)
                .and_then(|views| views.made.get(&key).cloned())
        });
        if let Some(view) = shared {
            return Faced::Shared(view);
        }
        let mut view = self.clone();
        if let Some(object) = view.objects.get_mut(&id) {
            object.choices.face = face;
        }
        self.layers.share_with_face(&mut view.layers, id, face);
        let view = Rc::new(view);
        VIEWS.with_borrow_mut(|views| {
            if let Some(views) = views
                .as_mut()
                .filter(|views| views.base == std::ptr::from_ref(self) as usize)
            {
                views.made.insert(key, Rc::clone(&view));
            }
        });
        Faced::Shared(view)
    }
}

/// A state read as [`GameState::with_face`] gives it: the state itself, or a view with the card turned to a face.
pub(crate) enum Faced<'a> {
    /// The state itself.
    Same(&'a GameState),
    /// A view of the state with one card as a face.
    Shared(Rc<GameState>),
}

impl Deref for Faced<'_> {
    type Target = GameState;

    fn deref(&self) -> &GameState {
        match self {
            Faced::Same(state) => state,
            Faced::Shared(view) => view,
        }
    }
}

/// The face views made of one state while a [`FaceViews`] scope is open on this thread, and the readings kept of them.
pub(crate) struct Views {
    /// The address of the state the views are of.
    base: usize,
    made: BTreeMap<(ObjectId, Option<u8>), Rc<GameState>>,
    /// The ways of casting a card, by the address of the state read (the base or one of its views), player and card.
    ways: BTreeMap<(usize, (PlayerId, ObjectId)), Vec<ways::Way>>,
    /// The mana abilities a player can activate, by the address of the state read and the player.
    mana: BTreeMap<(usize, PlayerId), Vec<ManaOption>>,
    /// What the mana restrictions read of an object, by the address of the state read and the object.
    traits: BTreeMap<(usize, ObjectId), mtg_cards::spend::SpendTraits>,
    /// The payment of a spell, by the address of the state read, the spell, its caster and whether its cost has {X}.
    spend: BTreeMap<(usize, (ObjectId, PlayerId, bool)), crate::spend::Spend>,
    /// What an object on the stack would count, by the address of the state read and the object.
    amounts: BTreeMap<(usize, ObjectId), Vec<crate::events::Counted>>,
    /// How much mana a player can make, by the address of the state read and the player.
    tally: BTreeMap<(usize, PlayerId), crate::mana_tally::ManaNow>,
    /// The triggered mana abilities in force, by the address of the state read.
    bonus: BTreeMap<(usize, ()), Rc<crate::mana_bonus::Bonuses>>,
    /// A card as the spell a player casts, by the address of the state read, the player and the card.
    spells: BTreeMap<(usize, (PlayerId, ObjectId)), Option<Characteristics>>,
}

impl Views {
    /// Whether `state` is the base of the scope or one of its views: a state that lives as long as the scope and does not
    /// change under it.
    fn holds(&self, state: usize) -> bool {
        state == self.base
            || self
                .made
                .values()
                .any(|view| std::ptr::from_ref::<GameState>(view) as usize == state)
    }
}

/// The table of [`Views`] a [`remembered`] reading keeps its answers in.
pub(crate) type Table<K, V> = fn(&mut Views) -> &mut BTreeMap<(usize, K), V>;

/// The ways of casting kept by a scope.
pub(crate) fn ways_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, (PlayerId, ObjectId)), Vec<ways::Way>> {
    &mut views.ways
}

/// The mana abilities kept by a scope.
pub(crate) fn mana_table(views: &mut Views) -> &mut BTreeMap<(usize, PlayerId), Vec<ManaOption>> {
    &mut views.mana
}

/// The spend traits kept by a scope.
pub(crate) fn traits_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, ObjectId), mtg_cards::spend::SpendTraits> {
    &mut views.traits
}

/// The payments of spells kept by a scope.
pub(crate) fn spend_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, (ObjectId, PlayerId, bool)), crate::spend::Spend> {
    &mut views.spend
}

/// The amounts of the objects on the stack kept by a scope.
pub(crate) fn amounts_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, ObjectId), Vec<crate::events::Counted>> {
    &mut views.amounts
}

/// The mana counts of the players kept by a scope.
pub(crate) fn tally_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, PlayerId), crate::mana_tally::ManaNow> {
    &mut views.tally
}

/// The triggered mana abilities kept by a scope.
pub(crate) fn bonus_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, ()), Rc<crate::mana_bonus::Bonuses>> {
    &mut views.bonus
}

/// The cards as the spells they would be, kept by a scope.
pub(crate) fn spells_table(
    views: &mut Views,
) -> &mut BTreeMap<(usize, (PlayerId, ObjectId)), Option<Characteristics>> {
    &mut views.spells
}

/// `work`, a reading of `state` that depends on nothing else, worked out once per [`FaceViews`] scope: while one is open
/// over `state` or a view of it, and no pass of the layers or the rules is under way (which reads objects only partly).
pub(crate) fn remembered<K: Ord, V: Clone>(
    state: &GameState,
    table: Table<K, V>,
    key: K,
    work: impl FnOnce() -> V,
) -> V {
    let address = std::ptr::from_ref(state) as usize;
    let open = crate::layers::settled()
        && !crate::rules::gathering()
        && VIEWS.with_borrow(|views| views.as_ref().is_some_and(|views| views.holds(address)));
    if !open {
        return work();
    }
    let key = (address, key);
    let kept = VIEWS.with_borrow_mut(|views| {
        views
            .as_mut()
            .and_then(|views| table(views).get(&key).cloned())
    });
    if let Some(kept) = kept {
        return kept;
    }
    let value = work();
    VIEWS.with_borrow_mut(|views| {
        if let Some(views) = views.as_mut() {
            table(views).insert(key, value.clone());
        }
    });
    value
}

thread_local! {
    static VIEWS: RefCell<Option<Views>> = const { RefCell::new(None) };
}

/// While alive, [`GameState::with_face`] of `state` makes each view once (with its layers) and shares it: the options
/// of a priority decision ask several questions of the same face of a card (can it be cast, has it a way, why not).
/// The state is borrowed for the scope, so it cannot change under the views; a scope opened inside another keeps the
/// outer one.
pub(crate) struct FaceViews<'a> {
    /// Whether this scope opened the views, and so closes them.
    opened: bool,
    state: PhantomData<&'a GameState>,
}

impl<'a> FaceViews<'a> {
    /// Opens a scope over `state`, unless one is open already.
    pub(crate) fn open(state: &'a GameState) -> FaceViews<'a> {
        let opened = VIEWS.with_borrow_mut(|views| {
            if views.is_some() {
                return false;
            }
            *views = Some(Views {
                base: std::ptr::from_ref(state) as usize,
                made: BTreeMap::new(),
                ways: BTreeMap::new(),
                mana: BTreeMap::new(),
                traits: BTreeMap::new(),
                spend: BTreeMap::new(),
                amounts: BTreeMap::new(),
                tally: BTreeMap::new(),
                bonus: BTreeMap::new(),
                spells: BTreeMap::new(),
            });
            true
        });
        FaceViews {
            opened,
            state: PhantomData,
        }
    }
}

/// While alive, what is worked out of a state for one viewer is kept for the next: which mana a player has at hand, what
/// a spell on the stack would count. The state is borrowed, so it cannot change meanwhile.
#[must_use]
pub struct KeptReadings<'a> {
    _views: FaceViews<'a>,
}

impl GameState {
    /// Keeps the costly readings of this state for as long as the result lives.
    pub fn keep_readings(&self) -> KeptReadings<'_> {
        KeptReadings {
            _views: FaceViews::open(self),
        }
    }
}

impl Drop for FaceViews<'_> {
    fn drop(&mut self) {
        if self.opened {
            let made = VIEWS.with_borrow_mut(Option::take);
            drop(made);
        }
    }
}

/// The state the replacement step reads a batch against: the cards that enter as one of their faces (a land played as
/// its back face, a card put onto the battlefield transformed or flipped) are already that face (CR 614.12, 712.14a).
pub(crate) fn entering_as<'a>(state: &'a GameState, proposed: &[Event]) -> Cow<'a, GameState> {
    let faces: Vec<(ObjectId, u8)> = proposed
        .iter()
        .filter_map(|event| match event {
            Event::LandPlayed {
                object,
                face: Some(face),
                ..
            } => Some((*object, *face)),
            // A permanent turned over is the same object with its face set; only a card that is not on the battlefield
            // is entering.
            Event::Transformed {
                object,
                face: Some(face),
            } if state
                .object(*object)
                .is_some_and(|card| card.permanent().is_none()) =>
            {
                Some((*object, *face))
            }
            Event::Flipped { object }
                if state
                    .object(*object)
                    .is_some_and(|card| card.permanent().is_none()) =>
            {
                Some((*object, 1))
            }
            _ => None,
        })
        .collect();
    if faces.is_empty() {
        return Cow::Borrowed(state);
    }
    let mut view = state.clone();
    for (id, face) in faces {
        if let Some(object) = view.objects.get_mut(&id) {
            object.choices.face = Some(face);
        }
    }
    Cow::Owned(view)
}

/// The faces of the card `id` that can be cast or played, front first: `None` is the card itself, and a split card has
/// its two halves instead. A card with one face is `[None]`.
pub(crate) fn candidates(state: &GameState, id: ObjectId) -> Vec<Option<u8>> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    let whole = object.whole_card();
    match whole.layout {
        // A transforming double-faced card is cast as its front face (CR 712.14); the back face is only turned up, and cast
        // from a graveyard with disturb (CR 702.146a).
        Layout::Transform
            if disturb::offers_back_face(state, id)
                || crate::keywords::r282_more_than_meets::offers_back_face(state, id) =>
        {
            vec![None, Some(1)]
        }
        // A flip card is its top half in every zone but the battlefield (CR 710.2).
        Layout::Normal | Layout::Transform | Layout::Flip | Layout::Prepare => vec![None],
        Layout::Split => {
            let halves = u8::try_from(whole.faces.len()).unwrap_or(u8::MAX);
            // A position past the last half is the card cast as all of them, from a hand only (CR 702.102a).
            let fused = matches!(object.zone(), Zone::Hand(_)) && definition_fuses(whole);
            (0..halves)
                .chain(fused.then_some(halves))
                .map(Some)
                .collect()
        }
        // The permanent card of an Adventure in exile is cast as that card alone (CR 715.4).
        Layout::Adventure if object.on_adventure().is_some() => vec![None],
        Layout::Adventure | Layout::ModalDfc => vec![None, Some(1)],
    }
}

/// Whether the card `id` is one of several faces.
pub(crate) fn is_multi_face(state: &GameState, id: ObjectId) -> bool {
    state
        .object(id)
        .is_some_and(|object| object.whole_card().is_multi_face())
}

/// The faces of the card `id` that `player` can cast now, with the mana that floats and the sources they control.
pub(crate) fn castable_faces(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    pool: &ManaPool,
    sources: &[ManaOption],
    life: i32,
) -> Vec<Option<u8>> {
    candidates(state, id)
        .into_iter()
        .filter(|face| {
            let view = state.with_face(id, *face);
            ways::castable_as_is(&view, player, id, pool, sources, life)
        })
        .collect()
}

/// The faces of the card `id` that a resolution can have `player` cast.
pub(crate) fn grantable_faces(
    state: &GameState,
    player: PlayerId,
    id: ObjectId,
    granted: &Granted,
) -> Vec<Option<u8>> {
    // Cast transformed, a transforming card is its back face as the spell (CR 712.4).
    let faces = if granted.transformed {
        let transforms = state
            .object(id)
            .is_some_and(|object| object.whole_card().layout == Layout::Transform);
        if transforms {
            vec![Some(1)]
        } else {
            Vec::new()
        }
    } else if state
        .object(id)
        .is_some_and(|object| object.whole_card().layout == Layout::Transform)
    {
        // The back face is cast only for the cost of its keyword, which a resolution does not pay (CR 712.8a).
        vec![None]
    } else {
        candidates(state, id)
    };
    faces
        .into_iter()
        .filter(|face| granted.allows(*face))
        .filter(|face| {
            let view = state.with_face(id, *face);
            ways::grantable_as_is(&view, player, id, granted)
        })
        .collect()
}

/// The faces of the card `id` that are lands (`None` is the card itself), for a card that may be played as one.
pub(crate) fn land_faces(state: &GameState, id: ObjectId) -> Vec<Option<u8>> {
    let Some(object) = state.object(id) else {
        return Vec::new();
    };
    if object.whole_card().layout != Layout::ModalDfc {
        return Vec::new();
    }
    candidates(state, id)
        .into_iter()
        .filter(|face| {
            object
                .whole_card()
                .face(face.unwrap_or(0))
                .is_type(CardType::Land)
        })
        .collect()
}

/// A face as the options list it: its name and what it costs.
pub(crate) fn describe(
    state: &GameState,
    id: ObjectId,
    face: Option<u8>,
) -> (String, Option<ManaCost>) {
    state.object(id).map_or_else(
        || (String::new(), None),
        |object| {
            let card = object.whole_card().face(face.unwrap_or(0));
            (card.name.clone(), card.mana_cost.clone())
        },
    )
}

#[cfg(test)]
mod tests {
    //! Goal: a reading kept by a face-view scope is worked out once for each state the scope holds (its base and its face views) and afresh for any other state or with no scope open, and the layers a face view keeps with its state go when the state changes.
    use std::cell::Cell;

    use mtg_core::ids::PlayerId;

    use super::{FaceViews, mana_table, remembered};
    use crate::fixtures::{creature, state};

    /// Reads `state` through the scope's mana table, counting each time the reading is worked out.
    fn read(state: &crate::state::GameState, worked: &Cell<u32>) {
        remembered(state, mana_table, PlayerId(0), || {
            worked.set(worked.get() + 1);
            Vec::new()
        });
    }

    #[test]
    fn a_reading_is_kept_only_for_the_states_the_scope_holds() {
        let game = state(
            vec![vec![creature("Bear", 2, 2)], vec![]],
            vec![vec![], vec![]],
        );
        let other = game.clone();
        let worked = Cell::new(0);
        read(&game, &worked);
        read(&game, &worked);
        assert_eq!(
            worked.get(),
            2,
            "with no scope open every reading is worked out"
        );
        {
            let _scope = FaceViews::open(&game);
            read(&game, &worked);
            read(&game, &worked);
            assert_eq!(worked.get(), 3, "the base is read once");
            let id = game.zone(crate::zones::Zone::Hand(PlayerId(0)))[0];
            let view = game.with_face(id, Some(1));
            read(&view, &worked);
            read(&view, &worked);
            assert_eq!(worked.get(), 4, "a view of the scope is read once");
            read(&other, &worked);
            read(&other, &worked);
            assert_eq!(
                worked.get(),
                6,
                "a state the scope does not hold is read afresh"
            );
        }
        read(&game, &worked);
        assert_eq!(worked.get(), 7, "the readings go with the scope");
    }

    #[test]
    fn the_layers_of_a_face_view_go_when_its_state_changes() {
        let mut game = state(
            vec![vec![creature("Bear", 2, 2)], vec![]],
            vec![vec![], vec![]],
        );
        let id = game.zone(crate::zones::Zone::Hand(PlayerId(0)))[0];
        // A state with something to derive works out its layers rather than reading the empty ones.
        game.statics_possible = true;
        let mut view = game.clone();
        game.layers.share_with_face(&mut view.layers, id, Some(1));
        let mut again = game.clone();
        game.layers.share_with_face(&mut again.layers, id, Some(1));
        let _ = view.layers();
        assert!(
            std::ptr::eq(view.layers(), again.layers()),
            "a second view shares the first's layers"
        );
        game.layers.reset();
        let mut fresh = game.clone();
        game.layers.share_with_face(&mut fresh.layers, id, Some(1));
        assert!(
            !std::ptr::eq(view.layers(), fresh.layers()),
            "a changed state shares nothing old"
        );
    }
}
