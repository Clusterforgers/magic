//! Eminence: "if ~ is in the command zone or on the battlefield" is an intervening "if" about the card as it triggered
//! (CR 603.4), so the ability does nothing once the card has left that zone, even for the other one (CR 400.7).

use mtg_cards::ability::Ability;
use mtg_cards::refs::ZoneKind;

use crate::ability_reader::printed;
use crate::object::GameObject;
use crate::state::GameState;

/// Whether `rules`, the ability on the stack `object` is, is one of eminence whose card has changed zones since: a
/// trigger from the command zone, or its twin that works on the battlefield.
pub(super) fn lapsed(state: &GameState, object: &GameObject, rules: &Ability) -> bool {
    let Ability::Triggered { from, .. } = rules else {
        return false;
    };
    let Some(ability) = object.ability() else {
        return false;
    };
    let source = ability.source();
    // A card stays an object wherever it goes; what is gone was a title or a dungeon, whose ability needs it no more (CR
    // 113.7a: the monarch's draw once another player is the monarch).
    let Some(card) = state.object(source.id) else {
        return false;
    };
    card.reference() != source
        && (*from == ZoneKind::Command || printed(card).any(|(_, other)| is_twin(other, rules)))
}

/// Whether `other` is `rules` again from the command zone.
fn is_twin(other: &Ability, rules: &Ability) -> bool {
    let (
        Ability::Triggered {
            when,
            effects,
            from: ZoneKind::Command,
            ..
        },
        Ability::Triggered {
            when: same_event,
            effects: same_effects,
            from: ZoneKind::Battlefield,
            ..
        },
    ) = (other, rules)
    else {
        return false;
    };
    when == same_event && effects == same_effects
}
