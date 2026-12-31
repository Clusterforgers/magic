//! `Effect::RepeatWhile`: the body is done again and again while a condition holds, at most `most` times.

use mtg_cards::effect::{Effect, MOST_PASSES};
use mtg_core::ids::PlayerId;

use super::ce9_yes_does::is_idle_pass;
use super::repeat_each::{clear_pass, repeat_at};
use super::wrong_effect;
use crate::choose::{Said, Target, pick_yes_no};
use crate::resolve::tree::is_next_pass;
use crate::resolve::{CLEAR, Cx, Next, ResolveError, Run};

/// The question a repeat that asks puts before a pass.
const AGAIN: &str = "Repeat this process?";

/// The name under which the passes made so far are counted, one name for each repeat; no card can write it, since a name
/// has no `~`.
fn passes_name(cx: &Cx<'_>) -> String {
    let at: Vec<String> = repeat_at(cx).iter().map(ToString::to_string).collect();
    format!("~passes:{}", at.join("."))
}

/// The passes made so far: the count is the length of the list bound under the counter's name.
fn made(cx: &Cx<'_>, name: &str) -> usize {
    if is_next_pass(cx.resolving.position()) {
        cx.resolving.bindings().get(name).map_or(0, Vec::len)
    } else {
        0
    }
}

/// Begins a pass, at the effect itself and at the start of each next pass: the pass begins when fewer than `most` (and
/// never more than [`MOST_PASSES`]) have been made and the condition holds in the state the passes before left (the
/// first pass of an `at_least_once` repeat begins without it); the counter is bound anew at the first entry, so a repeat
/// inside another starts from nought each time. A pass that `ask` gates then waits for a yes from one of the players it
/// names who are still in the game, asked in turn order; with none the repeat is done. Otherwise the repeat is done and
/// the resolution goes on.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::RepeatWhile {
        condition,
        effects,
        most,
        times,
        at_least_once,
        ask,
    } = effect
    else {
        return Err(wrong_effect("RepeatWhile"));
    };
    let name = passes_name(cx);
    let count = made(cx, &name);
    let mut bound_on_passes = usize::try_from((*most).min(MOST_PASSES)).unwrap_or(0);
    if let Some(times) = times {
        let wanted = usize::try_from(cx.scope.amount(times)?.max(0)).unwrap_or(usize::MAX);
        bound_on_passes = bound_on_passes.min(wanted);
    }
    let mut bound = Vec::new();
    let checked = count > 0 || !*at_least_once;
    let mut ends = count >= bound_on_passes || (checked && !cx.scope.holds(condition)?);
    // Only the length counts: one stand-in entry for each pass made, this one included.
    let mut begun = clear_pass(cx, effects, std::slice::from_ref(&name));
    begun.push((name.clone(), vec![Target::Player(PlayerId(0)); count + 1]));
    if let Some(ask) = ask.as_ref().filter(|_| checked && !ends) {
        let players: Vec<PlayerId> = cx
            .scope
            .players(ask)?
            .into_iter()
            .filter(|player| cx.state().is_alive(*player))
            // Nobody is asked for a pass that does nothing (CR 608.2d).
            .filter(|player| {
                !(cx.journal().is_empty() && is_idle_pass(cx, *player, effects, begun.clone()))
            })
            .collect();
        match pick_yes_no(cx, &players, AGAIN)? {
            Said::Ask(decision) => return Ok(Run::Ask(decision)),
            Said::Done(yes) => ends = !yes,
        }
    }
    if ends {
        if cx.resolving.bindings().contains_key(&name) {
            bound.push((format!("{CLEAR}{name}"), Vec::new()));
        }
        return Ok(Run::Done {
            events: Vec::new(),
            bound,
            snapshots: Vec::new(),
            next: Next::Sibling,
        });
    }
    Ok(Run::Done {
        events: Vec::new(),
        bound: begun,
        snapshots: Vec::new(),
        next: Next::Enter(0),
    })
}
