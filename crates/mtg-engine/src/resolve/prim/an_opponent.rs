//! "An opponent": of several opponents a step names for one choice, its controller says which one makes it.

use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;

use crate::choose::{ChoiceOption, Questions, Stop};
use crate::resolve::{Cx, ResolveError, Resolving};
use crate::wording;

/// The player who makes the one choice `who` names a player for: "an opponent" (`Ref::Opponents`) is the opponent in the
/// game the controller picks, asked when there are several; of other players named, the first still in the game.
pub(super) fn one_chooser(
    cx: &Cx<'_>,
    questions: &mut Questions<'_>,
    who: &Ref,
) -> Result<Option<PlayerId>, Stop> {
    let players: Vec<PlayerId> = cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| cx.state().is_alive(*player))
        .collect();
    if !matches!(who, Ref::Opponents) || players.len() < 2 {
        return Ok(players.first().copied());
    }
    let options = players.iter().copied().map(ChoiceOption::Player).collect();
    let picked = questions.w9b_option(cx.controller(), options, wording::choose_player(who))?;
    Ok(players.get(picked).copied())
}

/// The one of several `opponents` the controller names, and the resolution as the choice after it reads it: without the
/// answer that named them.
pub(super) fn one_of_opponents(
    cx: &Cx<'_>,
    opponents: &[PlayerId],
) -> Result<(PlayerId, Resolving), Stop> {
    let mut naming = cx.resolving.clone();
    let rest = naming.journal.split_off(naming.journal.len().min(1));
    let named = Cx {
        scope: cx.scope.clone(),
        resolving: &naming,
    };
    let options = opponents
        .iter()
        .copied()
        .map(ChoiceOption::Player)
        .collect();
    let mut questions = Questions::new(&named);
    let picked = questions.w9b_option(
        cx.controller(),
        options,
        wording::choose_player(&Ref::Opponents),
    )?;
    questions.end()?;
    let player = opponents
        .get(picked)
        .copied()
        .ok_or_else(|| ResolveError::Invalid("no opponent to choose".into()))?;
    naming.journal = rest;
    Ok((player, naming))
}
