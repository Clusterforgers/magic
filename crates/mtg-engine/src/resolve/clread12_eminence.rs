//! Eminence: "if ~ is in the command zone or on the battlefield" is an intervening "if" about the card as it triggered
//! (CR 603.4), so the trigger from the command zone does nothing once the card has left that zone, even for the
//! battlefield (CR 400.7). Its twin from the battlefield says so itself, with an `if` that counts the source: two
//! triggers alike whose text sets no such condition ("At the beginning of your upkeep, you gain 2 life.") resolve
//! without their source (CR 113.7a). So does a trigger from the command zone whose text only says when it triggers ("This
//! ability triggers only if ~ is in the command zone or on the battlefield."), which its `AtTrigger` condition tells.

use mtg_cards::ability::Ability;
use mtg_cards::refs::ZoneKind;
use mtg_cards::value::Condition;

use crate::object::GameObject;
use crate::state::GameState;

/// Whether `rules`, the ability on the stack `object` is, is a trigger from the command zone whose card has changed zones
/// since.
pub(super) fn lapsed(state: &GameState, object: &GameObject, rules: &Ability) -> bool {
    let Ability::Triggered {
        from: ZoneKind::Command,
        intervening_if,
        ..
    } = rules
    else {
        return false;
    };
    if matches!(intervening_if, Some(Condition::AtTrigger(_))) {
        return false;
    }
    let Some(ability) = object.ability() else {
        return false;
    };
    let source = ability.source();
    // A card stays an object wherever it goes; what is gone was a title or a dungeon, whose ability needs it no more (CR
    // 113.7a: the monarch's draw once another player is the monarch).
    state
        .object(source.id)
        .is_some_and(|card| card.reference() != source)
}
