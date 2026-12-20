//! What the abilities a card prints can do away from the battlefield, read once as an object is made from the card: the
//! cheap checks that let trigger detection, replacement gathering and the characteristics of a card outside the
//! battlefield pass over a card with nothing there to find (`docs/performance.md`, Profile).

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::ids::ObjectId;

use crate::ability_reader::{added_by, rules_of_every_face, works_anywhere, works_elsewhere};
use crate::l292_haunt::works_in_exile_too;
use crate::object::{GameObject, ObjectKind};
use crate::state::GameState;
use crate::zones::Zone;

/// What the abilities a card prints on any of its faces, and those its printed keywords add, can do. An object takes
/// them from its card as it is made, and the card of an object never changes, so they hold for its whole life.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct CardFacts {
    /// One of them works from a zone other than the battlefield, or from anywhere (`ability_reader::works_in`).
    elsewhere: bool,
    /// One of them is a characteristic-defining ability (CR 604.3), which works in every zone.
    defines: bool,
}

impl CardFacts {
    /// The facts of a card with this definition.
    pub(crate) fn of(definition: &CardDefinition) -> CardFacts {
        let mut facts = CardFacts::default();
        for rules in rules_of_every_face(definition) {
            facts.note(rules);
            if let Ability::Keyword(keyword) = &**rules {
                added_by(keyword).iter().for_each(|added| facts.note(added));
            }
        }
        facts
    }

    fn note(&mut self, ability: &Ability) {
        self.elsewhere |=
            works_elsewhere(ability) || works_anywhere(ability) || works_in_exile_too(ability);
        self.defines |= matches!(ability, Ability::Static { defining: true, .. });
    }
}

/// Whether the abilities of `object` are the ones its card prints with those its keywords add, read as the facts were:
/// no permanent (whose copy effect, merge or doors make another card of it), no face-down card (whose face-down
/// characteristics stand in for the card) and no spell cast another way, which carries that way's riders.
fn as_printed(object: &GameObject) -> bool {
    object.permanent.is_none() && object.face_down.is_none() && object.cast_way().is_none()
}

/// The objects whose abilities may work where they are, in id order: every permanent, and each card elsewhere that may
/// have an ability that works in the zone it is in, one its card prints or its keywords add or one an effect or a static
/// ability gave it (`ability_reader::provided_here`, which the layers hold). Replacement gathering and trigger detection
/// read these for every event instead of every object of the game (`GameState::working_objects`).
pub(crate) fn working(state: &GameState) -> Vec<ObjectId> {
    let mut held = state.layers().held_ids().peekable();
    let mut found = Vec::new();
    for object in state.objects() {
        let id = object.id();
        while held.next_if(|held| *held < id).is_some() {}
        let layered = held.next_if_eq(&id).is_some();
        let may = layered
            || object.zone() == Zone::Battlefield
            || !as_printed(object)
            || object.facts.elsewhere;
        if may && object.kind() != ObjectKind::Ability {
            found.push(id);
        }
    }
    found
}

/// Whether `object` may have a characteristic-defining ability (`layers::outside`).
pub(crate) fn may_define(object: &GameObject) -> bool {
    !as_printed(object) || object.facts.defines
}

#[cfg(test)]
mod tests {
    //! Goal: the facts of a card name the abilities that work outside the battlefield and the characteristic-defining
    //! ones on every face and among those its keywords add, and an object whose card says neither is passed over only
    //! while it reads its abilities from that card.
    use std::sync::Arc;

    use mtg_cards::keyword::Keyword;
    use mtg_core::ids::{ObjectId, PlayerId};
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::zones::Zone;

    fn card(rules: Vec<Ability>) -> CardDefinition {
        CardDefinition {
            rules: rules.into_iter().map(Arc::new).collect(),
            ..Arc::unwrap_or_clone(creature("Card", 2, 2))
        }
    }

    #[rstest]
    #[case::vanilla(vec![], (false, false))]
    #[case::flying(vec![Ability::Keyword(Keyword::Flying)], (false, false))]
    #[case::cycling(vec![Ability::Keyword(Keyword::Cycling(mtg_cards::cost::Cost::default()))], (true, false))]
    fn facts_of_printed_rules(#[case] rules: Vec<Ability>, #[case] facts: (bool, bool)) {
        let read = CardFacts::of(&card(rules));
        assert_eq!((read.elsewhere, read.defines), facts);
    }

    #[test]
    fn a_face_counts_as_the_card() {
        let mut whole = card(Vec::new());
        whole.faces = vec![
            card(Vec::new()),
            card(vec![Ability::Keyword(Keyword::Cycling(
                mtg_cards::cost::Cost::default(),
            ))]),
        ];
        assert!(CardFacts::of(&whole).elsewhere);
    }

    #[test]
    fn only_a_card_read_as_printed_is_passed_over() {
        let mut game = state(vec![Vec::new(), Vec::new()], vec![Vec::new(), Vec::new()]);
        let id = ObjectId(900);
        let mut object = GameObject::new(
            id,
            PlayerId(0),
            Arc::new(card(Vec::new())),
            Zone::Hand(PlayerId(0)),
        );
        assert!(!may_define(&object));
        game.objects.insert(id, object.clone());
        assert!(!working(&game).contains(&id));
        object.face_down = Some(crate::object::FaceDown::Foretold { turn: 1 });
        assert!(may_define(&object));
        game.objects.insert(id, object);
        game.layers.reset();
        assert!(working(&game).contains(&id));
        assert_eq!(*game.working_objects(), *working(&game));
    }
}
