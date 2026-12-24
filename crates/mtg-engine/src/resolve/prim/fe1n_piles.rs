//! `Effect::SeparatePiles`: a player separates objects into two piles (CR 700.3) and another chooses one of them.

use mtg_cards::effect::{Effect, FaceDownPiles};
use mtg_cards::refs::Ref;
use mtg_core::ids::{ObjectId, PlayerId};

use super::an_opponent::one_chooser;
use super::wrong_effect;
use crate::choose::{ChoiceOption, Questions, Stop, Target};
use crate::library::Revealed;
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::state::GameState;

/// The names of the objects of a pile, or a word for no card; only how many it holds when it is face down.
fn describe(state: &GameState, pile: &[ObjectId], face_down: bool) -> String {
    if face_down {
        return match pile.len() {
            1 => "1 face-down card".to_owned(),
            count => format!("{count} face-down cards"),
        };
    }
    if pile.is_empty() {
        return "no cards".to_owned();
    }
    let names: Vec<String> = pile
        .iter()
        .map(|id| {
            state
                .object(*id)
                .map_or_else(String::new, |o| o.card().name.clone())
        })
        .collect();
    names.join(", ")
}

/// The first player `who` names who is in the game.
fn player_of(cx: &Cx<'_>, who: &Ref) -> Result<Option<PlayerId>, ResolveError> {
    Ok(cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| cx.state().is_alive(*player)))
}

/// The piles of a separation.
struct Piles {
    /// The pile chosen.
    chosen: Vec<Target>,
    /// The other pile.
    rest: Vec<Target>,
    /// The cards of the face-up pile beside a face-down one.
    face_up: Vec<ObjectId>,
}

/// The separator picks the cards of the first pile, the face-down one when one is, and the rest make the second; the
/// chooser then picks a pile. Nobody left to choose leaves both piles unmade.
fn walk(
    cx: &Cx<'_>,
    separator: PlayerId,
    chooser: &Ref,
    objects: &[crate::object::ObjectRef],
    face_down: FaceDownPiles,
) -> Result<Option<Piles>, Stop> {
    let ids: Vec<ObjectId> = objects.iter().map(|object| object.id).collect();
    let mut questions = Questions::new(cx);
    let first = questions.cards(
        separator,
        ids.clone(),
        (0, ids.len()),
        match face_down {
            FaceDownPiles::None => {
                "Separate the cards into two piles: choose the cards of the first pile."
            }
            FaceDownPiles::One => {
                "Separate the cards into a face-down pile and a face-up pile: choose the cards of the face-down pile."
            }
            FaceDownPiles::Both => {
                "Separate the cards into two face-down piles: choose the cards of the first pile."
            }
        }
        .to_owned(),
    )?;
    let second: Vec<ObjectId> = ids
        .iter()
        .copied()
        .filter(|id| !first.contains(id))
        .collect();
    let Some(chooser) = one_chooser(cx, &mut questions, chooser)? else {
        return Ok(None);
    };
    let state = cx.state();
    let options = vec![
        ChoiceOption::Label(format!(
            "Pile 1: {}",
            describe(state, &first, face_down != FaceDownPiles::None)
        )),
        ChoiceOption::Label(format!(
            "Pile 2: {}",
            describe(state, &second, face_down == FaceDownPiles::Both)
        )),
    ];
    let picked = questions.w9b_option(chooser, options, "Choose a pile.".to_owned())?;
    questions.end()?;
    let split = |pile: &[ObjectId]| -> Vec<Target> {
        objects
            .iter()
            .filter(|object| pile.contains(&object.id))
            .map(|object| Target::Object(*object))
            .collect()
    };
    let (chosen, rest) = if picked == 0 {
        (&first, &second)
    } else {
        (&second, &first)
    };
    Ok(Some(Piles {
        chosen: split(chosen),
        rest: split(rest),
        face_up: if face_down == FaceDownPiles::One {
            second.clone()
        } else {
            Vec::new()
        },
    }))
}

/// The objects `what` names are separated by the first player `who` names, and the player `chooser` names (one opponent
/// of the controller's choice for `Ref::Opponents`) takes a pile: that pile is bound as `chosen_as` and the other as `rest_as`. Nothing to separate, or nobody to separate or to
/// choose, binds both names to nothing. The face-up pile beside a face-down one is shown to every player.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::SeparatePiles {
        who,
        what,
        face_down,
        chooser,
        chosen_as,
        rest_as,
    } = effect
    else {
        return Err(wrong_effect("SeparatePiles"));
    };
    let objects = cx.scope.objects(what)?;
    let somebody_chooses = player_of(cx, chooser)?.is_some();
    let mut events = Vec::new();
    let piles = match player_of(cx, who)? {
        Some(separator) if somebody_chooses && !objects.is_empty() => {
            match walk(cx, separator, chooser, &objects, *face_down) {
                Ok(None) => (Vec::new(), Vec::new()),
                Ok(Some(piles)) => {
                    events.push(crate::events::Event::R112Grouped {
                        object: cx.resolving.object,
                    });
                    if !piles.face_up.is_empty() {
                        events.push(crate::events::Event::Revealed(Revealed {
                            player: separator,
                            cards: piles.face_up,
                        }));
                    }
                    (piles.chosen, piles.rest)
                }
                Err(stop) => return Stop::settle(Err(stop)),
            }
        }
        _ => (Vec::new(), Vec::new()),
    };
    Ok(Run::Done {
        events,
        bound: vec![(chosen_as.clone(), piles.0), (rest_as.clone(), piles.1)],
        snapshots: Vec::new(),
        next: Next::Sibling,
    })
}
