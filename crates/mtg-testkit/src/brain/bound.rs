//! What a player cannot do on the turns to come ([`Rule::Bound`](super::knobs::Rule::Bound)): the mana of lands held
//! down through their next untap step and of a turn on which they may cast no spell.

use mtg_cards::modify::{Duration, Prohibited};
use mtg_cards::refs::{Pred, Ref};
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::Target;
use mtg_engine::effects::{Modification, Selector};
use mtg_engine::later_arrivals::LaterArrivals;
use mtg_engine::rules::{Rule as GameRule, RuleEffect};
use mtg_engine::turn::Step;

use super::knobs::{Rule, follows};
use super::seen::Seen;

/// What a mana is worth that the player would have spent.
const MANA: f64 = 0.7;
/// The mana a hidden card takes on the average.
const HIDDEN: u32 = 3;

/// What the mana `player` cannot use adds to a position's worth for them: nothing, or a loss.
pub fn worth(seen: &Seen<'_>, player: PlayerId) -> f64 {
    if !follows(Rule::Bound) {
        return 0.0;
    }
    let lost = held_down(seen, player).max(unspoken(seen, player));
    if lost == 0 {
        return 0.0;
    }
    -MANA * f64::from(lost.min(wanted(seen, player)))
}

/// The mana the hand of `player` can take: what its cards cost, or an average for hidden ones.
fn wanted(seen: &Seen<'_>, player: PlayerId) -> u32 {
    if player == seen.seat() {
        let hand = seen.own_hand().iter();
        return hand.map(|id| seen.mana_value(*id)).sum();
    }
    HIDDEN.saturating_mul(u32::try_from(seen.hand_size(player)).unwrap_or(u32::MAX))
}

/// The tapped lands of `player` that the next untap step leaves tapped.
fn held_down(seen: &Seen<'_>, player: PlayerId) -> u32 {
    let state = seen.state();
    let down: Vec<&Selector> = state
        .effects()
        .iter()
        .filter(|effect| effect.duration == Duration::NextUntapStep)
        .filter(|effect| matches!(effect.modification, Modification::DoesntUntap))
        .map(|effect| &effect.selector)
        .collect();
    if down.is_empty() {
        return 0;
    }
    let held = |id: &ObjectId| {
        let object = state.object(*id);
        down.iter().any(|selector| match selector {
            Selector::Objects(named) => {
                object.is_some_and(|object| named.contains(&object.reference()))
            }
            Selector::AllCreatures | Selector::CreaturesControlledBy(_) => false,
            Selector::Arriving(group) => names_lands(group, player),
        })
    };
    let lands = seen.bodies().into_iter().filter(|body| {
        body.controller == player && body.tapped && body.chars.types.contains(CardType::Land)
    });
    count(lands.filter(|body| held(&body.id)).count())
}

/// Whether the group is the lands of `player`, as "lands you control" names them.
fn names_lands(group: &LaterArrivals, player: PlayerId) -> bool {
    let preds = &group.what.0;
    let named = |pred: &Pred| match pred {
        Pred::Type(CardType::Land) => true,
        Pred::ControlledBy(Ref::You) => group.controller == player,
        _ => false,
    };
    preds.len() == 2 && preds.iter().all(named)
}

/// The mana `player` has for a turn of theirs on which no spell may be cast, this one while it still has a main phase.
fn unspoken(seen: &Seen<'_>, player: PlayerId) -> u32 {
    let state = seen.state();
    let silent: Vec<&RuleEffect> = state
        .rule_effects()
        .iter()
        .filter(|effect| silences(&effect.rule, player) && effect.is_active(state))
        .collect();
    if silent.is_empty() {
        return 0;
    }
    let sources = seen.bodies();
    let sources = sources
        .iter()
        .filter(|body| body.controller == player && body.source);
    if seen.is_active(player) {
        let over = matches!(seen.turn().step(), Step::End | Step::Cleanup);
        let open = sources.filter(|body| !body.tapped).count();
        return if over { 0 } else { count(open) };
    }
    let next = silent.iter().any(|effect| {
        effect.controller != player
            && matches!(
                effect.duration,
                Duration::UntilYourNextTurn | Duration::UntilEndOfYourNextTurn
            )
    });
    if next { count(sources.count()) } else { 0 }
}

/// Whether the rule keeps `player` from casting any spell.
fn silences(rule: &GameRule, player: PlayerId) -> bool {
    match rule {
        GameRule::CantCastSpells { who, turn } => {
            who.contains(&player) && turn.is_none_or(|turn| turn == player)
        }
        GameRule::Cant { who, action } => {
            who.contains(&Target::Player(player))
                && matches!(&**action, Prohibited::Cast { filter, more_than: None, unless: None }
                    if filter.is_empty())
        }
        _ => false,
    }
}

fn count(number: usize) -> u32 {
    u32::try_from(number).unwrap_or(u32::MAX)
}
