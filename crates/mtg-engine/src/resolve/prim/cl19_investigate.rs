//! Investigating several times is creating a Clue token as often, one after the other (CR 701.16a, 608.2c): what replaces
//! or triggers on "one or more tokens" does so for each. A `CreateToken` of Clues whose next step logs that its player
//! investigated is that action; any other makes its tokens at once.

use mtg_cards::did::Action;
use mtg_cards::effect::{Effect, TokenRef};
use mtg_cards::value::Amount;
use mtg_core::ids::PlayerId;

use super::create_token;
use crate::choose::Target;

use crate::resolve::{CLEAR, Cx, Next, ResolveError, Run, rules_of, tree};

/// The name that holds one stand-in entry for each Clue still to be made.
const LEFT: &str = "~investigates";

/// Makes the tokens of `effect`: one Clue for each player at a time while they investigate, else all of them.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CreateToken { count, .. } = effect else {
        return create_token::run(cx, effect);
    };
    if !investigates(cx, effect) {
        return create_token::run(cx, effect);
    }
    let left = match cx.resolving.bindings().get(LEFT) {
        Some(left) => left.len(),
        None => cx.times(count)?,
    };
    if left < 2 && !cx.resolving.bindings().contains_key(LEFT) {
        return create_token::run(cx, effect);
    }
    let mut once = effect.clone();
    if let Effect::CreateToken { count, .. } = &mut once {
        *count = Amount::Fixed(1);
    }
    let mut ran = create_token::run(cx, &once)?;
    if let Run::Done { bound, next, .. } = &mut ran {
        if cx.resolving.bindings().contains_key(LEFT) {
            bound.push((format!("{CLEAR}{LEFT}"), Vec::new()));
        }
        if left > 1 {
            bound.push((LEFT.to_owned(), vec![Target::Player(PlayerId(0)); left - 1]));
            *next = Next::Again;
        }
    }
    Ok(ran)
}

/// Whether `effect` is the Clues of an investigation whose tokens no later step names.
fn investigates(cx: &Cx<'_>, effect: &Effect) -> bool {
    let Effect::CreateToken {
        token: TokenRef::Named(name),
        bind: None,
        ..
    } = effect
    else {
        return false;
    };
    if name != "clue" {
        return false;
    }
    let state = cx.state();
    let Some(object) = state.object(cx.resolving.object) else {
        return false;
    };
    rules_of(state, object).is_some_and(|rules| {
        let beside = tree::ce8_beside(
            rules.effects(),
            &object.choices().modes,
            cx.resolving.position(),
        );
        matches!(
            beside.and_then(|(_, later)| later.first()),
            Some(Effect::Performed {
                action: Action::Investigated,
                ..
            })
        )
    })
}
