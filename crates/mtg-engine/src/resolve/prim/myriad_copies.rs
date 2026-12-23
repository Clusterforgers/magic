//! `Effect::MyriadCopies`: token copies of an attacking creature attack the other opponents (CR 702.116a).

use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};

use super::create_token::{MadeFrom, attackable, copy_of_object};
use super::wrong_effect;
use crate::choose::{ChoiceOption, Questions, Stop, Target};
use crate::combat::{AttackTarget, defending_player};
use crate::events::Event;
use crate::object::ObjectRef;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::tokens::TokenCreated;

/// The opponents of the controller who are still in the game and are not `defending`, in turn order.
fn others(cx: &Cx<'_>, defending: Option<PlayerId>) -> Vec<PlayerId> {
    let state = cx.state();
    state
        .turn_order_from(state.turn().active())
        .into_iter()
        .filter(|player| {
            state.is_opponent(cx.scope.controller, *player) && Some(*player) != defending
        })
        .collect()
}

/// The option that makes no token for an opponent.
const NONE: &str = "No token";

/// What the creature `named` attacks; when it no longer attacks, what it attacked as it left combat (CR 508.5a). `None`
/// for a creature that never attacked.
fn attacked(cx: &Cx<'_>, named: ObjectRef) -> Option<AttackTarget> {
    let state = cx.state();
    let combat = state.combat();
    combat
        .attackers()
        .iter()
        .find(|attacker| {
            attacker.object() == named.id
                && state
                    .object(named.id)
                    .map(crate::object::GameObject::reference)
                    == Some(named)
        })
        .map(crate::combat::Attacker::target)
        .or_else(|| combat.left_attacking(named.id))
}

/// For each creature `of` names that attacks or attacked, its controller may create a token that is a copy of it for every
/// opponent other than the player it attacks, or whose planeswalker it attacks, tapped and attacking that opponent or a
/// planeswalker they control: one question for each opponent. A creature that has left is copied as it last existed.
/// The tokens are never declared as attackers, so nothing that triggers on attacking sees them (CR 508.4). Nothing happens for a creature that never attacked.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::MyriadCopies { of, bind } = effect else {
        return Err(wrong_effect("MyriadCopies"));
    };
    let state = cx.state();
    let first = state.next_object().get();
    let controller = cx.scope.controller;
    let targets = attackable(state, controller);
    let mut questions = Questions::new(cx);
    let mut made: Vec<(MadeFrom, AttackTarget)> = Vec::new();
    for named in cx.scope.objects(of)? {
        let Some(target) = attacked(cx, named) else {
            continue;
        };
        let defending = defending_player(state, target);
        let Some(copy) = copy_of_object(cx, named, &[], false)? else {
            continue;
        };
        let name = &copy.0.name;
        for opponent in others(cx, defending) {
            let theirs: Vec<_> = targets
                .iter()
                .filter(|(target, _)| match target {
                    AttackTarget::Player(player) => *player == opponent,
                    AttackTarget::Planeswalker(walker) => {
                        !crate::battle::is_battle(state, *walker)
                            && defending_player(state, *target) == Some(opponent)
                    }
                })
                .collect();
            if theirs.is_empty() {
                continue;
            }
            let options = theirs
                .iter()
                .map(|(_, option)| option.clone())
                .chain([ChoiceOption::Label(NONE.to_owned())])
                .collect();
            let text = format!("Create a token copy of {name} attacking this opponent?");
            match questions.w9b_option(controller, options, text) {
                Ok(index) => {
                    made.extend(theirs.get(index).map(|(target, _)| (copy.clone(), *target)));
                }
                Err(stop) => return Stop::settle(Err(stop)),
            }
        }
    }
    questions.end()?;
    let events: Vec<Event> = made
        .iter()
        .zip(first..)
        .map(|(((definition, copy_of), target), id)| {
            Event::TokenCreated(TokenCreated {
                object: ObjectId(id),
                copy_of: *copy_of,
                controller,
                name: definition.name.clone(),
                tapped: true,
                attacking: Some(*target),
                blocking: None,
                definition: definition.clone(),
            })
        })
        .collect();
    // A token is a new object: its zone-change counter starts at 0.
    let bound = bind
        .iter()
        .map(|name| {
            let named = (first..).zip(&made).map(|(id, _)| {
                Target::Object(ObjectRef {
                    id: ObjectId(id),
                    counter: 0,
                })
            });
            (name.clone(), named.collect())
        })
        .collect();
    Ok(Run::Done {
        events,
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}
