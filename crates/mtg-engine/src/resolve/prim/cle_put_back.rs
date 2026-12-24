//! `Effect::ClePutBack`: a player the effect names puts cards back on top of their owners' libraries in any order.

use mtg_cards::effect::Effect;

use super::{move_to, wrong_effect};
use crate::resolve::{Cx, ResolveError, Run};

/// The first player still in the game `who` names orders the cards of each library; the controller does with no such
/// player left, as the cards are put back either way.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::ClePutBack { who, what } = effect else {
        return Err(wrong_effect("ClePutBack"));
    };
    let by = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| cx.state().is_alive(*player))
        .unwrap_or_else(|| cx.controller());
    move_to::cle_put_back(cx, by, what)
}
