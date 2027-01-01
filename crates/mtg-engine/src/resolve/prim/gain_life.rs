//! `Effect::GainLife`: players gain life (CR 119.2).

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_core::ids::PlayerId;

use super::wrong_effect;
use crate::events::Event;
use crate::resolve::{Cx, ResolveError, Run};
use crate::rules::cant_gain_life;

/// Each player the effect names who is still in the game and can gain life gains the amount; a gain of nothing is no
/// event.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::GainLife { who, amount } = effect else {
        return Err(wrong_effect("GainLife"));
    };
    let amount = u32::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(u32::MAX);
    let mut events = Vec::new();
    if amount > 0 {
        for (player, times) in gainers(cx, who)? {
            if cx.state().is_alive(player) && !cant_gain_life(cx.state(), player) {
                events.push(Event::LifeGained {
                    player,
                    amount: amount.saturating_mul(times),
                });
            }
        }
    }
    Ok(Run::events(events))
}

/// The players who gain life and how many times each does: a player named twice ("you and that player each gain that much
/// life", when that player is you) gains it all in one event (Angel of Destiny, ruling of 2020-09-25).
fn gainers(cx: &Cx<'_>, who: &Ref) -> Result<Vec<(PlayerId, u32)>, ResolveError> {
    let named = match who {
        Ref::Union(parts) => {
            let mut all = Vec::new();
            for part in parts {
                all.extend(cx.scope.players(part)?);
            }
            all
        }
        who => cx.scope.players(who)?,
    };
    let mut gainers: Vec<(PlayerId, u32)> = Vec::new();
    for player in named {
        match gainers.iter_mut().find(|(known, _)| *known == player) {
            Some((_, times)) => *times += 1,
            None => gainers.push((player, 1)),
        }
    }
    Ok(gainers)
}
