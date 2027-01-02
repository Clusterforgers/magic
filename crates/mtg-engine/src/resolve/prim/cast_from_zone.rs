//! `Effect::CastFromZone`: a player may cast a card as part of a resolution (CR 608.2g), or play it (CR 305.1, 702.75a).

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;
use mtg_cards::value::CastWay;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};

use super::clmdbk_sides;
use super::cls2_rather_named::counted_names;
use super::may::performed_name;
use super::mp1_spell_limit::{Limit, faces_within};
use super::wrong_effect;
use crate::announce::Granted;
use crate::choose::{CardsOptions, Choice, Target, YesNoOptions};
use crate::decision::{Decision, DecisionKind};
use crate::object::{GameObject, ObjectKind};
use crate::priority::may_play_land_while_resolving;
use crate::resolve::{Cast, Cx, Next, ResolveError, Run};
use crate::ways;
use crate::wording;

/// The cards `what` names that are there, and those a name held before a step exiled them, as the cards they became in
/// exile ("exile that card. You may cast it"; CR 400.7).
fn named_cards<'a>(cx: &Cx<'a>, what: &Ref) -> Result<Vec<&'a GameObject>, ResolveError> {
    let mut found = cx.scope.live_objects(what)?;
    if matches!(what, Ref::Bound(_)) {
        let exiled = Ref::Arrived {
            of: Box::new(what.clone()),
            zone: mtg_cards::refs::ZoneKind::Exile,
        };
        for card in cx.scope.live_objects(&exiled)? {
            if !found.iter().any(|seen| seen.id() == card.id()) {
                found.push(card);
            }
        }
    }
    Ok(found)
}

/// The player the effect names is asked whether to cast the card, unless nothing lets them: a card that is not where it
/// was named, a land (unless the effect plays it), a card with no mana cost to pay (when it is not cast free), a spell
/// with no target to announce or a cost the player cannot pay is not cast, and nobody is asked. A yes begins the
/// announcement of the spell (`Run::Cast`): its modes, targets, X, costs and payment are asked like those of any cast, with
/// no way back, and the spell goes on the stack above the resolving object. The `otherwise` effects follow when the
/// player declines or the announcement cannot go on. A card its caster picked to go next among the cards a repeat casts
/// (`repeat_each`, CR 608.2g) is not asked about again: it stands as said, like a cast "if able".
///
/// An effect that plays the card (`play`) puts a land onto the battlefield as a land play, but only while the player
/// could: on their turn and with a land play left, in any phase and whatever is on the stack. Any other card is cast, and
/// one with a land among its faces is played as the side its player picks (`clmdbk_sides`).
///
/// A step with k questions runs k + 1 times. The journal holds the yes or no to the first question and, after a yes, the
/// answer the announcement logs along with the events of the cast: a yes when the spell was cast and a no when it could not
/// be. Nothing else is logged for the announcement, so a game rebuilt from its log in the middle of one asks it again.
#[allow(clippy::too_many_lines)] // the question, the cast "if able" with none, and the answers of the announcement
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::CastFromZone {
        who,
        what,
        free,
        play,
        must,
        ..
    } = effect
    else {
        return Err(wrong_effect("CastFromZone"));
    };
    let state = cx.state();
    let Some(player) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(c11b_cast_done(cx, effect, false));
    };
    if let Some(run) = played_side(cx, effect, player)? {
        return Ok(run);
    }
    if let Some(run) = one_of_several(cx, effect, player)? {
        return Ok(run);
    }
    let mut answers = cx.journal().iter();
    // A cast "if able" is asked no yes: it stands as said. So is the cast of a card its caster picked to go next from
    // the cards a repeat casts (CR 608.2g).
    let said = (player, Choice::YesNo(true));
    let picked = super::repeat_each::r6082g_picked(cx);
    let sure = *must || picked;
    let next = if sure { Some(&said) } else { answers.next() };
    let after = answers.next();
    if answers.next().is_some() {
        return Err(unexpected("a third answer"));
    }
    let offered = |card: &&GameObject| r6082g_offered(cx, player, effect, card);
    match (next, after) {
        (None, _) => {
            let card = named_cards(cx, what)?.into_iter().find(offered);
            Ok(card.map_or_else(
                || c11b_cast_done(cx, effect, false),
                |card| {
                    let granted = granted(cx, effect, card).ok().flatten();
                    let alternative = granted
                        .as_ref()
                        .and_then(|granted| cost_named(state, player, card, granted));
                    let sides = clmdbk_sides::has_land_side(state, effect, card)
                        .then(|| clmdbk_sides::name(cx, effect, player, card).ok())
                        .flatten();
                    let name = sides.unwrap_or_else(|| {
                        granted.as_ref().map_or_else(
                            || card.card().name.clone(),
                            |granted| only_name(state, player, card, granted),
                        )
                    });
                    Run::Ask(question(
                        player,
                        name.as_str(),
                        card.id(),
                        *free,
                        *play,
                        alternative
                            .as_ref()
                            .map(|(way, cost)| (*way, cost.as_str())),
                    ))
                },
            ))
        }
        (Some((who, Choice::YesNo(false))), None) if *who == player => {
            Ok(c11b_cast_done(cx, effect, false))
        }
        (Some((who, Choice::YesNo(true))), None) if *who == player => {
            let found = named_cards(cx, what)?.into_iter().find(offered);
            let Some(card) = found else {
                if sure {
                    return Ok(c11b_cast_done(cx, effect, false));
                }
                return Err(unexpected("a cast of a card that is gone"));
            };
            if *play && is_land(card) {
                return Ok(Run::Done {
                    events: crate::stack::land_played(cx.state(), player, card.id(), (None, None)),
                    bound: vec![performed(cx, true)],
                    snapshots: Vec::new(),
                    next: Next::Sibling,
                });
            }
            made(cx, effect, player, card)
        }
        (Some((first, Choice::YesNo(true))), Some((second, Choice::YesNo(cast))))
            if *first == player && *second == player =>
        {
            Ok(c11b_cast_done(cx, effect, *cast))
        }
        _ => Err(unexpected("an answer that was not asked")),
    }
}

/// The play of a card with a land among its faces once its player said yes to it or picked it: which side is asked where
/// several can be played (`clmdbk_sides`). `None` for any other card and before that answer.
fn played_side(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
) -> Result<Option<Run>, ResolveError> {
    let Effect::CastFromZone {
        what,
        play: true,
        must,
        ..
    } = effect
    else {
        return Ok(None);
    };
    let first = || -> Result<Option<&GameObject>, ResolveError> {
        Ok(named_cards(cx, what)?
            .into_iter()
            .find(|card| r6082g_offered(cx, player, effect, card)))
    };
    let journal = cx.journal();
    let (picked, rest) = if *must || super::repeat_each::r6082g_picked(cx) {
        (None, journal)
    } else {
        match journal.split_first() {
            Some(((_, Choice::YesNo(true)), rest)) => (None, rest),
            Some(((_, Choice::Cards(cards)), rest)) if !cards.is_empty() => {
                (cards.first().copied(), rest)
            }
            _ => return Ok(None),
        }
    };
    let side = match rest {
        [] => None,
        [(_, side @ Choice::Option(_))] => Some(side),
        [(_, Choice::Option(_)), (_, Choice::YesNo(cast))] => {
            return Ok(Some(c11b_cast_done(cx, effect, *cast)));
        }
        _ => return Ok(None),
    };
    let card = match picked {
        Some(id) => cx.state().object(id),
        None => first()?,
    };
    card.filter(|card| clmdbk_sides::has_land_side(cx.state(), effect, card))
        .map(|card| clmdbk_sides::play(cx, effect, player, card.id(), side))
        .transpose()
}

/// The cast of one spell from among several cards ("you may cast a spell from your hand"): the player picks one of the
/// cards they can cast now, or none, and the pick is the yes to its cast. `None` when at most one card is offered, which
/// is asked about by name, and for a cast nobody is asked about.
fn one_of_several(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
) -> Result<Option<Run>, ResolveError> {
    let Effect::CastFromZone {
        what,
        free,
        play,
        must,
        ..
    } = effect
    else {
        return Err(wrong_effect("CastFromZone"));
    };
    let mut answers = cx.journal().iter();
    match (answers.next(), answers.next()) {
        (None, _) if !*must && !super::repeat_each::r6082g_picked(cx) => {
            let from: Vec<ObjectId> = named_cards(cx, what)?
                .into_iter()
                .filter(|card| r6082g_offered(cx, player, effect, card))
                .map(GameObject::id)
                .collect();
            if from.len() < 2 {
                return Ok(None);
            }
            Ok(Some(Run::Ask(Decision {
                player,
                kind: DecisionKind::ChooseCards(CardsOptions {
                    source: cx.scope.source.id,
                    from,
                    min: 0,
                    max: 1,
                    text: wording::r6082g_next_cast(*free, *play, false),
                    can_cancel: false,
                    one_per_name: false,
                    total: None,
                    groups: Vec::new(),
                    kinds: Vec::new(),
                    targeted: Box::default(),
                }),
            })))
        }
        (Some((by, Choice::Cards(cards))), None) if *by == player => {
            let Some(id) = cards.first() else {
                return Ok(Some(c11b_cast_done(cx, effect, false)));
            };
            let card = cx
                .state()
                .object(*id)
                .ok_or_else(|| unexpected("a card that is gone"))?;
            if *play && is_land(card) {
                return Ok(Some(Run::Done {
                    events: crate::stack::land_played(cx.state(), player, *id, (None, None)),
                    bound: vec![performed(cx, true)],
                    snapshots: Vec::new(),
                    next: Next::Sibling,
                }));
            }
            made(cx, effect, player, card).map(Some)
        }
        (Some((by, Choice::Cards(_))), Some((again, Choice::YesNo(cast))))
            if *by == player && *again == player =>
        {
            Ok(Some(c11b_cast_done(cx, effect, *cast)))
        }
        _ => Ok(None),
    }
}

/// What the effect grants for `card`: how it is paid for and the faces it may be cast as. `None` for another effect.
pub(super) fn granted(
    cx: &Cx<'_>,
    effect: &Effect,
    card: &GameObject,
) -> Result<Option<Granted>, ResolveError> {
    let Effect::CastFromZone {
        free,
        way,
        transformed,
        rather,
        additional,
        spend_as,
        at_most,
        spell,
        ..
    } = effect
    else {
        return Ok(None);
    };
    let limit = Limit {
        spell: spell.as_ref(),
        at_most: at_most.as_ref(),
        transformed: *transformed,
    };
    Ok(Some(Granted {
        free: *free,
        way: *way,
        transformed: *transformed,
        rather: rather
            .as_ref()
            .map(|cost| counted_names(cx, cost))
            .transpose()?,
        additional: additional
            .as_ref()
            .map(|cost| counted_names(cx, cost))
            .transpose()?,
        spend_as: *spend_as,
        faces: faces_within(cx, card, limit)?,
    }))
}

/// The cast of `card` the effect has `player` make.
fn made(
    cx: &Cx<'_>,
    effect: &Effect,
    player: PlayerId,
    card: &GameObject,
) -> Result<Run, ResolveError> {
    let granted = granted(cx, effect, card)?.ok_or_else(|| wrong_effect("CastFromZone"))?;
    Ok(Run::Cast(Cast {
        player,
        card: card.id(),
        free: granted.free,
        way: granted.way,
        transformed: granted.transformed,
        rather: granted.rather,
        additional: granted.additional,
        spend_as: granted.spend_as,
        faces: granted.faces,
    }))
}

/// The name the question gives the spell: that of the back face for a card cast transformed (a defeated battle), of the
/// one face it can be cast as, else that of the card.
fn only_name(
    state: &crate::state::GameState,
    player: PlayerId,
    card: &GameObject,
    granted: &Granted,
) -> String {
    if granted.transformed
        && let Some(back) = card.card().faces.get(1)
    {
        return back.name.clone();
    }
    if granted.faces.is_some()
        && crate::faces::is_multi_face(state, card.id())
        && let [face] = crate::faces::grantable_faces(state, player, card.id(), granted).as_slice()
    {
        return crate::faces::describe(state, card.id(), *face).0;
    }
    card.card().name.clone()
}

/// Whether the cast `effect` lets `player` cast `card` now (or play it, for a land an effect plays): a land only while a
/// land play is open to them, any other card while the permission the effect grants lets it be cast.
pub(super) fn r6082g_offered(
    cx: &Cx<'_>,
    player: PlayerId,
    effect: &Effect,
    card: &GameObject,
) -> bool {
    let Effect::CastFromZone { play, .. } = effect else {
        return false;
    };
    let state = cx.state();
    if clmdbk_sides::has_land_side(state, effect, card) {
        return clmdbk_sides::any_open(cx, effect, player, card);
    }
    if *play && is_land(card) {
        return card.zone() != crate::zones::Zone::Battlefield
            && may_play_land_while_resolving(state, player)
            && crate::priority::land_card_open(state, player, card.id());
    }
    granted(cx, effect, card)
        .ok()
        .flatten()
        .is_some_and(|granted| ways::grantable(state, player, card.id(), &granted))
}

/// The way and the cost the question names: a madness or miracle cost, or the cost paid rather than the mana cost.
fn cost_named(
    state: &crate::state::GameState,
    player: PlayerId,
    card: &GameObject,
    granted: &Granted,
) -> Option<(CastWay, String)> {
    ways::alternative_cost(state, card.id(), granted.way).or_else(|| {
        let cost = granted.rather.as_ref()?;
        let way = ways::instead_way(state, player, card, cost, true)?;
        let words = ways::cost_words(way.mana.as_ref()?, &way.parts);
        Some((CastWay::Alternative, words))
    })
}

/// Whether the card is a land card, which is played and not cast.
fn is_land(card: &GameObject) -> bool {
    card.kind() == ObjectKind::Card && card.base_types().contains(CardType::Land)
}

/// Whether the card was cast or played, bound under the name a following "if you do" reads (`may::performed_name`): the
/// controller when it was, nothing when it was not.
pub(super) fn performed(cx: &Cx<'_>, did: bool) -> (String, Vec<Target>) {
    let who = if did {
        vec![Target::Player(cx.scope.controller)]
    } else {
        Vec::new()
    };
    (performed_name(cx.resolving.position()), who)
}

/// The step is done: on to the next effect when the spell was cast, into `otherwise` when it was not.
fn finished(cx: &Cx<'_>, cast: bool) -> Run {
    Run::Done {
        events: Vec::new(),
        bound: vec![performed(cx, cast)],
        snapshots: Vec::new(),
        next: if cast { Next::Sibling } else { Next::Enter(0) },
    }
}

/// The step after the announcement: [`finished`], and when the effect names the spell (`as`), the spell bound under that
/// name as the object it is on the stack (the topmost spell there, a card or the copy of one, cast above the resolving
/// object), or nothing when it was not cast.
fn c11b_cast_done(cx: &Cx<'_>, effect: &Effect, cast: bool) -> Run {
    let mut run = finished(cx, cast);
    let state = cx.state();
    if let (
        Effect::CastFromZone {
            bind: Some(name), ..
        },
        Run::Done { bound, .. },
    ) = (effect, &mut run)
    {
        let spell = state
            .stack()
            .iter()
            .rev()
            .filter_map(|id| state.object(*id))
            .take_while(|object| object.id() != cx.resolving.object())
            .find(|object| object.kind() != ObjectKind::Ability)
            .filter(|_| cast)
            .map(|spell| Target::Object(spell.reference()));
        bound.push((name.clone(), spell.into_iter().collect()));
    }
    run
}

fn unexpected(what: &str) -> ResolveError {
    ResolveError::Invalid(format!("{what} was given to the cast of a resolution"))
}

/// "Cast Lightning Bolt without paying its mana cost?", "Play Forest without paying its mana cost?"
fn question(
    player: PlayerId,
    name: &str,
    card: ObjectId,
    free: bool,
    play: bool,
    alternative: Option<(CastWay, &str)>,
) -> Decision {
    let text = if play {
        wording::play(name, free)
    } else {
        wording::cast(name, free, alternative)
    };
    Decision {
        player,
        kind: DecisionKind::YesNo(YesNoOptions::foreign(card, text)),
    }
}
