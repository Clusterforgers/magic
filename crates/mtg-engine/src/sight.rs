//! What a seat may identify beyond what the zone of a card shows: the cards a resolution showed to it, and the cards it
//! is asked to choose among or to put in an order (`docs/protocol.md`, Visibility).
//!
//! Both are facts about the state alone. What a resolution showed is a fold of its `LibraryLooked`, `CardsFound`,
//! `Scried` and `Revealed` events and ends with the resolution; what a seat is asked is what the step that waits
//! puts to it, which only that step can say.

use std::sync::OnceLock;

use mtg_core::ids::{ObjectId, PlayerId};

use crate::decision::{Decision, DecisionKind};
use crate::object::{FaceDown, GameObject, ObjectRef};
use crate::resolve::{Progress, Shown, step};
use crate::state::{GameState, Stage};
use crate::zones::Zone;

/// The cards the pending question offers and the seat asked ([`offered_cards`]), worked out when first asked for and
/// dropped by every event: a seat that looks at a hundred cards one by one has the waiting step run once.
#[derive(Debug, Default)]
pub(crate) struct Offered(OnceLock<Option<(PlayerId, Vec<ObjectId>)>>);

// A clone may be changed by hand, so it asks anew.
impl Clone for Offered {
    fn clone(&self) -> Self {
        Offered::default()
    }
}

impl Offered {
    /// Forgets the question: the state has changed.
    pub(crate) fn reset(&mut self) {
        self.0.take();
    }
}

impl GameState {
    /// Whether `viewer` may look at what the object is: anyone may unless it lies face down (CR 708), and then only
    /// the player its kind of face-down names (CR 702.143a: the owner of a foretold card; CR 708.3: the controller of a face-down spell or permanent), or a rule that grants a look at a face-down card in exile
    /// (CR 406.3). This is the one rule the
    /// views, the log and the snapshots read for a face-down object.
    pub fn may_look_at(&self, viewer: PlayerId, id: ObjectId) -> bool {
        let Some(object) = self.object(id) else {
            return false;
        };
        object.face_down().is_none_or(|how| {
            let controller = crate::characteristics::controller_of_object(self, object);
            // A player who controls another sees what that player sees (CR 722.3).
            self.sees_as(viewer)
                .into_iter()
                .any(|seen| self.may_look_as(how, object.owner(), controller, seen))
                || crate::rules::grants_look(self, viewer, object)
                || self
                    .looked_face_down
                    .iter()
                    .any(|(seat, card)| *card == object.reference() && self.sees_for(viewer, *seat))
        })
    }

    /// Whether `viewer` may look at a card of `owner` that lies face down as `how` under the control of `controller`. A
    /// hidden card (hideaway, CR 702.75a) is also looked at by the controller of the permanent that hid it while that
    /// permanent is still the one that did; `r406_keep_looks` keeps the look of those who controlled it before.
    pub fn may_look_as(
        &self,
        how: FaceDown,
        owner: PlayerId,
        controller: PlayerId,
        viewer: PlayerId,
    ) -> bool {
        if how.may_look(owner, controller, viewer) {
            return true;
        }
        let FaceDown::Hideaway { by } = how else {
            return false;
        };
        self.object(by.id).is_some_and(|hider| {
            hider.counter() == by.counter
                && hider.zone() == Zone::Battlefield
                && crate::characteristics::controller_of_object(self, hider) == viewer
        })
    }

    /// Whether a card rule lets `viewer`, or a player whose cards `viewer` sees while controlling them (CR 723.4), look at
    /// the top card of the library of `owner`.
    fn sees_top_of(&self, viewer: PlayerId, owner: PlayerId) -> bool {
        (self.players().iter().map(crate::player::Player::id)).any(|seat| {
            self.sees_for(viewer, seat) && crate::rules::cle3_looks_at_top_of(self, seat, owner)
        })
    }

    /// Whether `viewer` may identify the object beyond what its zone shows: the top card of a library that a rule
    /// reveals is shown to every seat and the top card of one its owner may look at to that owner, and the resolution in progress may have shown it to them, which holds while it is
    /// still the card it was shown: a new zone makes a new object (CR 400.7), and that one is judged by its zone alone.
    pub fn is_shown_to(&self, viewer: PlayerId, id: ObjectId) -> bool {
        let Some(object) = self.object(id) else {
            return false;
        };
        // A card the table showed by hand stays shown in the place it was shown in.
        if matches!(object.zone(), Zone::Hand(_) | Zone::Library(_))
            && self.revealed_by_hand.contains(&object.reference())
        {
            return true;
        }
        // A hand a rule has its owner play with revealed is shown to every seat, and so is a card a rule keeps revealed.
        if let Zone::Hand(owner) = object.zone()
            && (self.hand_revealed(owner) || self.r119_card_revealed(object.reference()))
        {
            return true;
        }
        if let Zone::Library(owner) = object.zone() {
            if self.revealed_top(owner) == Some(id) {
                return true;
            }
            if self.looked_by_hand.contains(&(viewer, object.reference())) {
                return true;
            }
            // A card rule, never the house rule, lets the viewer look at the top card any time.
            if self.zone(Zone::Library(owner)).last() == Some(&id)
                && self.sees_top_of(viewer, owner)
            {
                return true;
            }
        }
        let resolving = self.resolving().map_or(&[][..], |now| now.shown());
        self.r5504_looked.iter().chain(resolving).any(|shown| {
            shown.card == object.reference()
                && shown.to.is_none_or(|seat| self.sees_for(viewer, seat))
        })
    }
}

/// The top cards of `seat`'s library that it may identify, top first, up to the first it may not.
pub fn known_top(state: &GameState, seat: PlayerId) -> Vec<ObjectId> {
    state
        .zone(Zone::Library(seat))
        .iter()
        .rev()
        .take_while(|id| state.is_shown_to(seat, **id))
        .copied()
        .collect()
}

/// The top card of `owner`'s library while a rule lets another seat, `viewer`, look at it any time.
pub fn cle3_top_seen_by(state: &GameState, viewer: PlayerId, owner: PlayerId) -> Option<ObjectId> {
    let top = state.zone(Zone::Library(owner)).last().copied()?;
    (viewer != owner && state.sees_top_of(viewer, owner)).then_some(top)
}

/// Records that `seat` looked at the face-down permanent `object`, and forgets the looks at objects that are gone.
pub(crate) fn look_face_down(state: &mut GameState, seat: PlayerId, object: ObjectId) {
    let still = |state: &GameState, card: &ObjectRef| {
        state
            .object(card.id)
            .is_some_and(|found| found.reference() == *card)
    };
    let mut kept: Vec<_> = state
        .looked_face_down
        .iter()
        .filter(|(_, card)| still(state, card))
        .copied()
        .collect();
    if let Some(card) = state.object(object).map(GameObject::reference)
        && !kept.contains(&(seat, card))
    {
        kept.push((seat, card));
    }
    state.looked_face_down = kept;
}

/// Keeps each look a rule grants now at a face-down card in exile, so the player goes on looking at that card while it
/// stays in exile after the rule ends (Grimoire Thief leaves or changes control), and the look of each player who
/// controls the permanent that hid a card (CR 702.75a). Runs before each event that can end either.
pub(crate) fn r406_keep_looks(state: &mut GameState) {
    let face_down: Vec<ObjectId> = state
        .zone(Zone::Exile)
        .iter()
        .copied()
        .filter(|id| {
            state
                .object(*id)
                .is_some_and(|card| card.face_down().is_some())
        })
        .collect();
    let hides = |id: &ObjectId| {
        let how = state.object(*id).and_then(GameObject::face_down);
        matches!(how, Some(FaceDown::Hideaway { .. }))
    };
    if face_down.is_empty()
        || !(crate::rules::r406_exile_looks(state) || face_down.iter().any(hides))
    {
        return;
    }
    let players: Vec<PlayerId> = state.alive_players().collect();
    let mut granted = Vec::new();
    for id in face_down {
        let Some(card) = state.object(id) else {
            continue;
        };
        for viewer in &players {
            let kept = (*viewer, card.reference());
            if !state.looked_face_down.contains(&kept)
                && (crate::rules::grants_look(state, *viewer, card)
                    || ce9a_hid(state, *viewer, card))
            {
                granted.push(kept);
            }
        }
    }
    if granted.is_empty() {
        return;
    }
    let still = |state: &GameState, card: &ObjectRef| {
        state
            .object(card.id)
            .is_some_and(|found| found.reference() == *card)
    };
    let mut kept: Vec<_> = state
        .looked_face_down
        .iter()
        .filter(|(_, card)| still(state, card))
        .copied()
        .collect();
    kept.extend(granted);
    state.looked_face_down = kept;
}

/// Whether `player` controls the permanent that hid `card`.
fn ce9a_hid(state: &GameState, player: PlayerId, card: &GameObject) -> bool {
    card.face_down().is_some_and(|how| {
        matches!(how, FaceDown::Hideaway { .. })
            && state.may_look_as(how, card.owner(), card.owner(), player)
            && player != card.owner()
    })
}

/// Records that `seat` looked at the top `count` cards of its library by hand, and forgets what it looked at before
/// that is no longer the object it was or no longer in the library.
pub(crate) fn look_by_hand(state: &mut GameState, seat: PlayerId, count: u32) {
    let library = Zone::Library(seat);
    let still = |state: &GameState, card: &ObjectRef| {
        state
            .object(card.id)
            .is_some_and(|object| object.reference() == *card && object.zone() == library)
    };
    let kept: Vec<_> = state
        .looked_by_hand
        .iter()
        .filter(|(who, card)| *who != seat || still(state, card))
        .copied()
        .collect();
    let looked: Vec<_> =
        crate::library::top_cards(state, seat, usize::try_from(count).unwrap_or(0))
            .into_iter()
            .filter_map(|id| state.object(id).map(GameObject::reference))
            .filter(|card| !kept.contains(&(seat, *card)))
            .map(|card| (seat, card))
            .collect();
    state.looked_by_hand = kept.into_iter().chain(looked).collect();
}

/// Whether `card` is still the object it was, in a hand or a library.
fn still_there(state: &GameState, card: &ObjectRef) -> bool {
    state.object(card.id).is_some_and(|object| {
        object.reference() == *card && matches!(object.zone(), Zone::Hand(_) | Zone::Library(_))
    })
}

/// Records that `card` was shown to every seat by hand, and forgets the cards shown before that have left their place.
pub(crate) fn reveal_by_hand(state: &mut GameState, card: ObjectId) {
    let Some(shown) = state.object(card).map(GameObject::reference) else {
        return;
    };
    let mut kept: Vec<_> = state
        .revealed_by_hand
        .iter()
        .filter(|held| **held != shown && still_there(state, held))
        .copied()
        .collect();
    kept.push(shown);
    state.revealed_by_hand = kept;
}

/// Forgets the cards of `seat`'s library that were shown by hand: a shuffled library hides them again.
pub(crate) fn forget_revealed(state: &mut GameState, seat: PlayerId) {
    let kept: Vec<_> = state
        .revealed_by_hand
        .iter()
        .filter(|card| {
            state
                .object(card.id)
                .is_some_and(|object| object.zone() != Zone::Library(seat))
        })
        .copied()
        .collect();
    state.revealed_by_hand = kept;
}

/// The cards of `seat`'s hand that it showed to every seat by hand and that are still there, or the whole hand while a
/// rule has it played revealed, with the cards a rule keeps revealed (`Rule::R119PlaysRevealed`), in the hand's order.
pub fn revealed_hand(state: &GameState, seat: PlayerId) -> Vec<ObjectId> {
    let whole = state.hand_revealed(seat);
    state
        .zone(Zone::Hand(seat))
        .iter()
        .filter(|id| {
            whole
                || state.object(**id).is_some_and(|object| {
                    state.revealed_by_hand.contains(&object.reference())
                        || state.r119_card_revealed(object.reference())
                })
        })
        .copied()
        .collect()
}

/// The top card of `seat`'s library when it showed it to every seat by hand and no card has covered it since.
pub fn revealed_top_by_hand(state: &GameState, seat: PlayerId) -> Option<ObjectId> {
    let top = state.zone(Zone::Library(seat)).last().copied()?;
    let held = state.object(top)?.reference();
    state.revealed_by_hand.contains(&held).then_some(top)
}

/// Puts `text` as the note of `card`, replacing its note and dropping the notes of cards that are other objects now;
/// an empty text takes the note away.
pub(crate) fn note_by_hand(state: &mut GameState, card: ObjectId, text: &str) {
    let Some(on) = state.object(card).map(GameObject::reference) else {
        return;
    };
    let mut kept: Vec<_> = state
        .notes
        .iter()
        .filter(|(held, _)| {
            held.id != card
                && state
                    .object(held.id)
                    .is_some_and(|o| o.reference() == *held)
        })
        .cloned()
        .collect();
    if !text.is_empty() {
        kept.push((on, text.to_owned()));
    }
    state.notes = kept;
}

/// The note on `card`, while it is still the object the note was put on.
pub fn note_of(state: &GameState, card: ObjectId) -> Option<&str> {
    let held = state.object(card)?.reference();
    state
        .notes
        .iter()
        .find(|(on, _)| *on == held)
        .map(|(_, text)| text.as_str())
}

/// Records that the resolution in progress showed `cards` to `to`, or to every seat when it is `None`. Nothing is
/// recorded outside a resolution.
pub(crate) fn show(state: &mut GameState, to: Option<PlayerId>, cards: &[ObjectId]) {
    let shown: Vec<Shown> = cards
        .iter()
        .filter_map(|id| state.object(*id).map(GameObject::reference))
        .map(|card| Shown { to, card })
        .collect();
    if let Some(resolving) = state.resolving.as_mut() {
        for each in shown {
            if !resolving.shown.contains(&each) {
                resolving.shown.push(each);
            }
        }
    }
}

/// The seat the resolution in progress waits on and the cards of its question when it asks to choose cards or to put
/// cards in an order: that seat may identify them wherever they are. It is read from the step itself, which asks
/// the same question until it is answered, so it holds for a state rebuilt from the log as for the live one.
pub fn offered_cards(state: &GameState) -> Option<(PlayerId, Vec<ObjectId>)> {
    let kept = state.offered.0.get_or_init(|| offered_now(state));
    debug_assert!(
        *kept == offered_now(state),
        "the question changed without an event: {kept:?}"
    );
    kept.clone()
}

/// [`offered_cards`], worked out afresh.
fn offered_now(state: &GameState) -> Option<(PlayerId, Vec<ObjectId>)> {
    if state.stage() == Stage::Mulligan {
        // The first seat that scries after keeping its hand is asked about the top card of its library.
        return state
            .turn_order_from(state.first_player())
            .into_iter()
            .find_map(|seat| opening_scry(state, seat));
    }
    state.resolving()?;
    match step(state) {
        Ok(Progress::Ask(Decision { player, kind })) => match kind {
            DecisionKind::ChooseCards(options) => Some((player, options.from)),
            DecisionKind::OrderCards(options) => Some((player, options.cards)),
            DecisionKind::Scry(options) => Some((player, options.cards)),
            _ => None,
        },
        _ => None,
    }
}

/// The cards `viewer` is asked to choose among or to put in an order now ([`offered_cards`]); in the opening every seat
/// that scries after keeping its hand is asked at once, each about the top card of its own library.
pub fn offered_to(state: &GameState, viewer: PlayerId) -> Vec<ObjectId> {
    if state.stage() == Stage::Mulligan {
        return opening_scry(state, viewer).map_or_else(Vec::new, |(_, cards)| cards);
    }
    offered_cards(state)
        .filter(|(seat, _)| {
            state.sees_for(viewer, *seat) || state.search_controller(*seat) == Some(viewer)
        })
        .map_or_else(Vec::new, |(_, cards)| cards)
}

/// The card `seat` scries in the opening, if it is scrying.
fn opening_scry(state: &GameState, seat: PlayerId) -> Option<(PlayerId, Vec<ObjectId>)> {
    match crate::mulligan::seat_decision(state, seat)? {
        Decision {
            player,
            kind: DecisionKind::ChooseCards(options),
        } => Some((player, options.from)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    //! Goal: what a resolution shows is known to exactly the seats it was shown to: the cards looked at, found or scried to that seat alone, the cards revealed to every seat, nothing outside a resolution, nothing once the resolution has ended or the card has become another object by changing zones; a foretold card is looked at by its owner alone until it changes zones.
    use rstest::rstest;

    use super::*;
    use crate::events::{Event, ZoneCause};
    use crate::fixtures::{creature, state};
    use crate::fold::apply_event;
    use crate::library::{CardsFound, LibraryLooked, Revealed, Scried};
    use crate::object::FaceDown;
    use crate::resolve::Resolving;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    /// Three seats; a resolution of the Source on seat 0's battlefield is under way.
    fn game() -> GameState {
        let mut game = state(
            vec![vec![], vec![], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![], vec![]],
        );
        let source = game.zone(Zone::Battlefield)[0];
        game.resolving = Some(Resolving::begin(source));
        game
    }

    fn top(game: &GameState, seat: usize, n: usize) -> Vec<ObjectId> {
        let mut cards = game
            .zone(Zone::Library(PlayerId::from_index(seat)))
            .to_vec();
        cards.reverse();
        cards.truncate(n);
        cards
    }

    fn who_sees(game: &GameState, card: ObjectId) -> Vec<usize> {
        (0..3)
            .filter(|seat| game.is_shown_to(PlayerId::from_index(*seat), card))
            .collect()
    }

    #[rstest]
    #[case::looked_at(0)]
    #[case::found(1)]
    #[case::scried(2)]
    #[case::revealed(3)]
    fn a_card_is_known_to_those_it_was_shown_to(#[case] how: usize) {
        let mut game = game();
        let cards = top(&game, 1, 2);
        // A scry puts back the top of its own library; the others look at or find in the library of seat 1.
        let seat = if how == 2 { PlayerId(1) } else { PlayerId(2) };
        let event = match how {
            0 => Event::LibraryLooked(LibraryLooked {
                player: seat,
                cards: cards.clone(),
            }),
            1 => Event::CardsFound(CardsFound {
                player: seat,
                zone: Zone::Library(PlayerId(1)),
                cards: cards.clone(),
                goes_on: false,
            }),
            2 => Event::Scried(Scried {
                player: seat,
                top: vec![cards[0]],
                bottom: vec![cards[1]],
            }),
            _ => Event::Revealed(Revealed {
                player: seat,
                cards: cards.clone(),
            }),
        };
        apply_event(&mut game, &event).unwrap();
        let expected = if how == 3 {
            vec![0, 1, 2]
        } else {
            vec![seat.index()]
        };
        for card in &cards {
            assert_eq!(who_sees(&game, *card), expected);
        }
        let unseen = top(&game, 0, 1)[0];
        assert_eq!(who_sees(&game, unseen), Vec::<usize>::new());
    }

    #[test]
    fn a_hand_looked_at_is_known_to_the_looker_alone() {
        let mut game = state(
            vec![
                vec![],
                vec![creature("A", 1, 1), creature("B", 2, 2)],
                vec![],
            ],
            vec![vec![creature("Source", 1, 1)], vec![], vec![]],
        );
        let source = game.zone(Zone::Battlefield)[0];
        game.resolving = Some(Resolving::begin(source));
        let cards = game.zone(Zone::Hand(PlayerId(1))).to_vec();
        let looked = Event::HandLooked(crate::library::HandLooked {
            player: PlayerId(2),
            of: PlayerId(1),
            cards: cards.clone(),
        });
        apply_event(&mut game, &looked).unwrap();
        for card in &cards {
            assert_eq!(who_sees(&game, *card), [2]);
        }
        game.resolving = None;
        assert_eq!(who_sees(&game, cards[0]), Vec::<usize>::new());
    }

    #[test]
    fn a_card_that_changed_zones_is_another_object_and_not_known() {
        let mut game = game();
        let card = top(&game, 1, 1)[0];
        let event = Event::Revealed(Revealed {
            player: ME,
            cards: vec![card],
        });
        apply_event(&mut game, &event).unwrap();
        assert_eq!(who_sees(&game, card), [0, 1, 2]);
        let moved = Event::ZoneChanged {
            object: card,
            from: Zone::Library(PlayerId(1)),
            to: Zone::Hand(PlayerId(1)),
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &moved).unwrap();
        assert_eq!(who_sees(&game, card), Vec::<usize>::new());
    }

    #[test]
    fn nothing_is_shown_outside_a_resolution_and_nothing_outlasts_one() {
        let mut game = game();
        let card = top(&game, 1, 1)[0];
        let reveal = Event::Revealed(Revealed {
            player: ME,
            cards: vec![card],
        });
        apply_event(&mut game, &reveal).unwrap();
        game.resolving = None;
        assert_eq!(who_sees(&game, card), Vec::<usize>::new());
        apply_event(&mut game, &reveal).unwrap();
        assert_eq!(
            who_sees(&game, card),
            Vec::<usize>::new(),
            "a reveal outside a resolution shows nothing"
        );
    }

    #[test]
    fn the_same_card_shown_twice_is_listed_once() {
        let mut game = game();
        let card = top(&game, 1, 1)[0];
        let reveal = Event::Revealed(Revealed {
            player: ME,
            cards: vec![card],
        });
        apply_event(&mut game, &reveal).unwrap();
        apply_event(&mut game, &reveal).unwrap();
        assert_eq!(game.resolving().unwrap().shown().len(), 1);
    }

    #[rstest]
    #[case::the_owner(0, true)]
    #[case::an_opponent(1, false)]
    #[case::the_other_opponent(2, false)]
    #[case::a_spectator(3, false)]
    fn only_the_owner_may_look_at_a_foretold_card(#[case] viewer: usize, #[case] looks: bool) {
        let mut game = state(
            vec![vec![creature("Card", 1, 1)], vec![], vec![]],
            vec![vec![], vec![], vec![]],
        );
        let viewer = PlayerId::from_index(viewer);
        let card = game
            .objects()
            .find(|o| o.card().name == "Card")
            .map(GameObject::id)
            .unwrap();
        let from = game.object(card).unwrap().zone();
        assert!(game.may_look_at(viewer, card), "a face-up card is open");
        let foretell = Event::ZoneChanged {
            object: card,
            from,
            to: Zone::Exile,
            cause: ZoneCause::Foretold,
        };
        apply_event(&mut game, &foretell).unwrap();
        let object = game.object(card).unwrap();
        assert_eq!(
            object.face_down(),
            Some(FaceDown::Foretold {
                turn: game.turn().number()
            })
        );
        assert_eq!(game.may_look_at(viewer, card), looks);
        // A new zone makes a new object that lies face up (CR 400.7).
        let leave = Event::ZoneChanged {
            object: card,
            from: Zone::Exile,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Moved,
        };
        apply_event(&mut game, &leave).unwrap();
        assert_eq!(game.object(card).unwrap().face_down(), None);
        assert!(game.may_look_at(viewer, card));
    }

    /// Seat 0 owns the hidden card; the Hider on the battlefield of seat 0 hid it. `controllers` then control the Hider
    /// one after another; whoever did goes on looking at the card, also once the Hider left.
    #[rstest]
    #[case::the_owner_who_controls_it(0, &[0], true)]
    #[case::the_owner_after_it_changed_hands(0, &[1], true)]
    #[case::the_new_controller(1, &[1], true)]
    #[case::a_seat_that_never_controlled_it(2, &[1], false)]
    #[case::an_earlier_controller(2, &[2, 1], true)]
    #[case::an_earlier_controller_after_its_owner_took_it_back(1, &[1, 0], true)]
    fn a_hidden_card_is_looked_at_by_its_owner_and_the_controller_of_the_permanent(
        #[case] viewer: usize,
        #[case] controllers: &[usize],
        #[case] looks: bool,
    ) {
        let mut game = state(
            vec![vec![creature("Card", 1, 1)], vec![], vec![]],
            vec![vec![creature("Hider", 1, 1)], vec![], vec![]],
        );
        let find = |game: &GameState, name: &str| {
            game.objects()
                .find(|o| o.card().name == name)
                .map(GameObject::id)
                .unwrap()
        };
        let (card, hider) = (find(&game, "Card"), find(&game, "Hider"));
        let by = game.object(hider).unwrap().reference();
        let from = game.object(card).unwrap().zone();
        let hide = Event::ZoneChanged {
            object: card,
            from,
            to: Zone::Exile,
            cause: ZoneCause::Hideaway { by },
        };
        apply_event(&mut game, &hide).unwrap();
        for controller in controllers {
            // The fold keeps the looks before each event that changes a controller.
            r406_keep_looks(&mut game);
            game.objects.get_mut(&hider).unwrap().controller = PlayerId::from_index(*controller);
        }
        let viewer = PlayerId::from_index(viewer);
        assert_eq!(
            game.object(card).unwrap().face_down(),
            Some(FaceDown::Hideaway { by })
        );
        assert_eq!(game.may_look_at(viewer, card), looks);
        // The permanent leaving ends the link: the card stays hidden, and nobody else ever looks at it.
        let leave = Event::ZoneChanged {
            object: hider,
            from: Zone::Battlefield,
            to: Zone::Graveyard(ME),
            cause: ZoneCause::Destroyed,
        };
        apply_event(&mut game, &leave).unwrap();
        assert_eq!(game.may_look_at(viewer, card), looks);
    }

    #[test]
    fn nobody_may_look_at_an_object_the_game_does_not_have() {
        let game = game();
        assert!(!game.may_look_at(ME, ObjectId(9_999)));
    }

    #[test]
    fn nothing_is_offered_when_nothing_resolves_or_the_step_asks_nothing() {
        let mut game = game();
        assert_eq!(
            offered_cards(&game),
            None,
            "a Source with no rules resolves without a question"
        );
        game.resolving = None;
        assert_eq!(offered_cards(&game), None);
    }
}
