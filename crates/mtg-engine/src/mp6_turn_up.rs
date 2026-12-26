//! The ways to turn a face-down permanent face up: which its controller can pay and which one they chose (CR 708.7).

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::spend::SpecialAction;
use mtg_core::ids::{ObjectId, PlayerId};

use crate::characteristics::controller_of;
use crate::choose::{ChoiceOption, Choices};
use crate::effects::Modification;
use crate::events::Event;
use crate::face_down::{TurnUp, turn_ups};
use crate::keywords::keywords_of;
use crate::mana::{ManaOption, ManaPool, can_afford};
use crate::mana_takes::for_card;
use crate::object::{FaceDown, GameObject, ObjectKind, PermanentState};
use crate::spend::Spend;
use crate::state::GameState;

/// Whether the face-down permanent `id` would have a morph, megamorph or disguise ability face up: an effect that takes
/// all abilities away from it leaves no such cost to pay (CR 702.37e, 702.168d).
pub(crate) fn keeps_its_keyword(state: &GameState, id: ObjectId) -> bool {
    let takes_abilities = state.layers().get(id).is_some_and(|held| {
        held.applied.iter().any(|applied| {
            matches!(
                applied.modification,
                Modification::LoseAbilities | Modification::LoseAbilitiesExceptMana
            )
        })
    });
    if !takes_abilities {
        return true;
    }
    let Some(player) = controller_of(state, id) else {
        return false;
    };
    let mut up = state.clone();
    let turned = Event::TurnedFaceUp {
        object: id,
        player,
        x: 0,
    };
    crate::fold::apply_event(&mut up, &turned).is_ok()
        && keywords_of(&up, id).iter().any(|keyword| {
            matches!(
                keyword,
                Keyword::Morph(_) | Keyword::Megamorph(_) | Keyword::Disguise(_)
            )
        })
}

/// Whether the permanent can't be turned face down, whatever it copies: a double-faced card or token, a meld card, a
/// melded permanent, or a merged one with such a card in it (CR 712.13, 713.7, 731.2j).
pub(crate) fn stays_face_up(object: &GameObject) -> bool {
    let two_faced = |card: &CardDefinition| {
        card.turns_over() || (card.meld.card && object.kind() != ObjectKind::Token)
    };
    two_faced(object.own_card())
        || object
            .permanent()
            .and_then(PermanentState::merged)
            .is_some_and(|merged| merged.cards().any(two_faced))
}

/// What the payment of `up` for the permanent `id` is to restricted mana.
pub(crate) fn special(state: &GameState, id: ObjectId, up: &TurnUp) -> Spend {
    let cloaked = state.object(id).and_then(GameObject::face_down) == Some(FaceDown::Cloak);
    Spend::special(if up.disguise || (cloaked && !up.morph) {
        SpecialAction::TurnFaceUp
    } else {
        SpecialAction::TurnUpMorphOrManifest
    })
}

/// Whether `player` can pay `up` for the permanent `id` they control with this mana.
pub(crate) fn can_pay(
    state: &GameState,
    (player, id): (PlayerId, ObjectId),
    up: &TurnUp,
    (pool, sources, life): (&ManaPool, &[ManaOption], i32),
) -> bool {
    // The parts beyond mana take what the player has, never the permanent being turned up.
    let parts_paid = up.parts.is_empty()
        || crate::price::Price::casting(up.parts.clone())
            .claimed(state, player, id)
            .is_some();
    parts_paid
        && can_afford(
            &up.mana,
            pool,
            &for_card(state, sources, id),
            life,
            &special(state, id, up).r111_by(state, player),
        )
}

/// The way `choices` holds to turn `id` face up.
pub(crate) fn chosen(state: &GameState, id: ObjectId, choices: &Choices) -> Option<TurnUp> {
    turn_ups(state, id)
        .into_iter()
        .nth(usize::from(choices.cost_variant()))
}

/// The ways `player` can pay to turn `id` face up, each with its place among [`turn_ups`].
pub(crate) fn payable(state: &GameState, player: PlayerId, id: ObjectId) -> Vec<(u8, TurnUp)> {
    let ways = turn_ups(state, id);
    if ways.len() < 2 {
        return (0..).zip(ways).collect();
    }
    let Some(seat) = state.player(player) else {
        return Vec::new();
    };
    let sources = crate::priority::mana_options(state, player);
    let funds = (seat.mana(), sources.as_slice(), seat.life());
    (0..)
        .zip(ways)
        .filter(|(_, up)| can_pay(state, (player, id), up, funds))
        .collect()
}

/// The answers of the question which cost turns the permanent face up.
pub(crate) fn labels(ways: &[(u8, TurnUp)]) -> Vec<ChoiceOption> {
    ways.iter()
        .map(|(_, up)| {
            let word = match (up.megamorph, up.morph, up.disguise) {
                (true, ..) => "megamorph cost",
                (_, true, _) => "morph cost",
                (.., true) => "disguise cost",
                _ => "mana cost",
            };
            let x = "{X}".repeat(usize::try_from(up.x).unwrap_or(0));
            let mana = format!("{x}{}", up.mana);
            ChoiceOption::Label(if mana.is_empty() {
                format!("Pay its {word}")
            } else {
                format!("Pay its {word}, {mana}")
            })
        })
        .collect()
}
