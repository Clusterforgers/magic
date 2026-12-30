//! Rules that last for the next turn of the player they name ("Target player skips all combat phases of their next
//! turn", CR 614.10): `Duration::TheirNextTurn` applies from a later turn on and ends with the first turn of that player.

use mtg_cards::modify::Duration;

use mtg_core::ids::PlayerId;

use crate::choose::Target;
use crate::events::Event;
use crate::prohibit::covers;
use crate::rules::{Rule, RuleEffect};
use crate::state::GameState;

/// Whether the rule covers one of the players whose turn it is: the players of a team share it (CR 805.4).
fn covers_any(who: &[Target], active: &[PlayerId]) -> bool {
    active.iter().any(|player| covers(who, Some(*player), None))
}

/// The expiries of the rules whose player's next turn is the turn that is ending.
pub(crate) fn r377_their_turn_over(state: &GameState) -> Vec<Event> {
    let turn = state.turn();
    let active = state.active_players();
    state
        .rule_effects()
        .iter()
        .filter(|effect| effect.duration == Duration::TheirNextTurn && turn.number() > effect.turn)
        .filter(|effect| match &effect.rule {
            Rule::Cant { who, .. } => covers_any(who, &active),
            Rule::MustAttackAt { turn_of, .. } => active.iter().any(|p| turn_of.contains(p)),
            Rule::MayCast { who, .. } => active.iter().any(|p| who.contains(p)),
            _ => true,
        })
        .map(|effect| Event::RuleExpired { id: effect.id })
        .collect()
}

/// Whether the rule waits for a later turn: one for the next turn of its player, begun this turn, and a prohibition for
/// that turn during the turns of other players before it ("can't cast instant or sorcery spells during that player's next
/// turn"), as a permission does ("During your next turn, you may play that card").
pub(crate) fn r377_waits(state: &GameState, effect: &RuleEffect) -> bool {
    effect.duration == Duration::TheirNextTurn
        && (state.turn().number() <= effect.turn
            || match &effect.rule {
                Rule::Cant { who, .. } => !covers_any(who, &state.active_players()),
                Rule::MayCast { who, .. } => !who.iter().any(|player| state.is_active(*player)),
                _ => false,
            })
}
