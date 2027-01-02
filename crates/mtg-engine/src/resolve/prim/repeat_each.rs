//! `Effect::RepeatEach`: the body is done once for each player or object the effect names, with the name bound to the one
//! the pass is for.

use mtg_cards::effect::{Effect, bound_names, gathered_names};
use mtg_cards::refs::Ref;
use mtg_core::ids::{ObjectId, PlayerId};

use super::may::performed_name;
use super::wrong_effect;
use crate::choose::{
    CardsOptions, Choice, ChoiceOption, OptionChooser, Optioned, Target, pick_options,
};
use crate::decision::{Decision, DecisionKind};
use crate::resolve::tree::is_next_pass;
use crate::resolve::{Bindings, CLEAR, Cx, Next, ResolveError, Run};

/// The name under which the items still to come are kept; no card can write it, since a name has no `~`.
pub(in crate::resolve) fn left_name(bind: &str) -> String {
    format!("{bind}~left")
}

/// The position of the repeat itself, whether the step runs at its start or at the start of a next pass.
pub(super) fn repeat_at(cx: &Cx<'_>) -> Vec<usize> {
    let position = cx.resolving.position();
    let at = if is_next_pass(position) {
        position.split_last().map_or(position, |(_, holder)| holder)
    } else {
        position
    };
    at.to_vec()
}

/// The steps that free what the passes before bound: the names the body binds and `extra` that are held (but not a name an adding bind gathers into), and the answer
/// of every "may" in the body, which binds whether it was accepted under its position, run again by every pass.
pub(super) fn clear_pass(
    cx: &Cx<'_>,
    effects: &[Effect],
    extra: &[String],
) -> Vec<(String, Vec<Target>)> {
    pass_names(cx.resolving.bindings(), &repeat_at(cx), effects, extra)
}

/// [`clear_pass`] for the repeat at `at` with the names `held`.
pub(in crate::resolve) fn pass_names(
    held: &Bindings,
    at: &[usize],
    effects: &[Effect],
    extra: &[String],
) -> Vec<(String, Vec<Target>)> {
    let gathered = gathered_names(effects);
    let mut bound: Vec<(String, Vec<Target>)> = Vec::new();
    for name in bound_names(effects)
        .into_iter()
        .chain(extra.iter().cloned())
    {
        if held.contains_key(&name) && !gathered.contains(&name) {
            bound.push((format!("{CLEAR}{name}"), Vec::new()));
        }
    }
    let inside = format!("{}.", performed_name(at));
    bound.extend(
        held.keys()
            .filter(|name| name.starts_with(&inside))
            .map(|name| (format!("{CLEAR}{name}"), Vec::new())),
    );
    bound
}

/// The name under which a pass binds the caster who picked its card from the cards the repeat at `repeat` casts.
fn r6082g_picked_name(repeat: &[usize]) -> String {
    let path: Vec<String> = repeat.iter().map(ToString::to_string).collect();
    format!("?r6082g picked {}", path.join("."))
}

/// Whether the step running now is a cast in the body of a repeat whose pass is for a card its caster picked to go
/// next: the pick was the yes to that cast (CR 608.2g).
pub(super) fn r6082g_picked(cx: &Cx<'_>) -> bool {
    let position = cx.resolving.position();
    position
        .len()
        .checked_sub(2)
        .and_then(|at| position.get(..at))
        .is_some_and(|repeat| {
            cx.resolving
                .bindings()
                .get(&r6082g_picked_name(repeat))
                .is_some_and(|caster| !caster.is_empty())
        })
}

/// Whether `who` (a player, a destination) names the item of the pass, so that it differs from pass to pass.
pub(super) fn names_item<T: serde::Serialize>(who: &T, bind: &str) -> bool {
    let item = serde_json::json!({ "Bound": bind }).to_string();
    serde_json::to_string(who).is_ok_and(|json| json.contains(&item))
}

/// The cast a pass makes when its body casts the card of the pass, or a copy of it made first: one `CastFromZone` that
/// the same player makes in every pass and that has no steps of its own for a card not cast, after nothing but the
/// copies. Its caster casts those cards one at a time in the order they choose (CR 608.2g).
fn r6082g_cast<'a>(effects: &'a [Effect], bind: &str) -> Option<&'a Effect> {
    let mut names = vec![bind];
    for effect in effects {
        match effect {
            Effect::CopyCard {
                what: Ref::Bound(of),
                bind: copy,
                ..
            } if names.contains(&of.as_str()) => names.push(copy),
            Effect::CastFromZone {
                who,
                what: Ref::Bound(name),
                otherwise,
                ..
            } if names.contains(&name.as_str())
                && otherwise.is_empty()
                && !names_item(who, bind) =>
            {
                return Some(effect);
            }
            _ => return None,
        }
    }
    None
}

/// The card of the next pass of a repeat whose passes cast their cards.
enum R6082gOrder {
    /// The items in the order listed: the body casts no card of the pass.
    Listed,
    /// The caster is asked which card goes next.
    Ask(Decision),
    /// No card left is cast: none can be cast now, or the caster picked none.
    Stop,
    /// The card that goes next, and the caster when they picked it among others.
    Next(Target, Option<PlayerId>),
}

/// Which card the next pass is for, among the cards left that its caster can cast now (CR 608.2g: "that player may cast
/// those spells in the order of their choice"): with two or more the caster picks one, or none to cast no more (a cast
/// "if able" picks one each time); a single one, or cards of one name, go next and their cast asks yes or no; with none
/// the repeat is done. A card that cannot be cast now waits for a later pass, since a spell cast before it may be what
/// it targets.
fn r6082g_order(
    cx: &Cx<'_>,
    effects: &[Effect],
    bind: &str,
    items: &[Target],
) -> Result<R6082gOrder, ResolveError> {
    let Some(
        cast @ Effect::CastFromZone {
            who,
            free,
            play,
            must,
            ..
        },
    ) = r6082g_cast(effects, bind)
    else {
        return Ok(R6082gOrder::Listed);
    };
    let state = cx.state();
    let Some(player) = cx
        .scope
        .players(who)?
        .into_iter()
        .find(|player| state.is_alive(*player))
    else {
        return Ok(R6082gOrder::Listed);
    };
    let offered: Vec<(Target, ObjectId)> = items
        .iter()
        .filter_map(|item| {
            let named = item.object()?;
            let card = state
                .object(named.id)
                .filter(|card| card.counter() == named.counter)?;
            super::cast_from_zone::r6082g_offered(cx, player, cast, card)
                .then_some((*item, card.id()))
        })
        .collect();
    let name = |id: ObjectId| state.object(id).map(|card| card.card().name.as_str());
    match offered.as_slice() {
        [] => return Ok(R6082gOrder::Stop),
        [(item, _)] => return Ok(R6082gOrder::Next(*item, None)),
        // The order of cards of one name changes nothing: each is offered in turn, as found.
        [(item, first), rest @ ..]
            if rest.iter().all(|(_, other)| name(*other) == name(*first)) =>
        {
            return Ok(R6082gOrder::Next(*item, None));
        }
        _ => {}
    }
    match cx.journal() {
        [] => Ok(R6082gOrder::Ask(Decision {
            player,
            kind: DecisionKind::ChooseCards(CardsOptions {
                source: cx.scope.source.id,
                from: offered.iter().map(|(_, card)| *card).collect(),
                min: u32::from(*must),
                max: 1,
                text: crate::wording::r6082g_next_cast(*free, *play, *must),
                can_cancel: false,
                one_per_name: false,
                total: None,
                groups: Vec::new(),
                kinds: Vec::new(),
                targeted: Box::default(),
            }),
        })),
        [(by, Choice::Cards(cards))] if *by == player => match cards.as_slice() {
            [] if !*must => Ok(R6082gOrder::Stop),
            [card] => offered
                .iter()
                .find(|(_, offered)| offered == card)
                .map(|(item, _)| R6082gOrder::Next(*item, Some(player)))
                .ok_or_else(|| ResolveError::Invalid(format!("{card:?} is no card to cast next"))),
            _ => Err(ResolveError::Invalid(format!(
                "{cards:?} is not one card to cast next"
            ))),
        },
        other => Err(ResolveError::Invalid(format!(
            "{other:?} is no answer to which card to cast next"
        ))),
    }
}

/// The items with the player whose turn it is and their objects first, then each other player in turn order with theirs:
/// what a pass asks a player or an object's controller is asked in that order (CR 101.4).
fn in_turn_order(cx: &Cx<'_>, mut items: Vec<Target>) -> Vec<Target> {
    if items.len() < 2 {
        return items;
    }
    let turns = crate::stack::apnap_order(cx.state());
    items.sort_by_cached_key(|item| {
        let of = match item {
            Target::Player(player) => Some(*player),
            Target::Object(object) => cx.scope.seen(*object).map(|seen| seen.controller),
        };
        of.map(|of| turns.iter().position(|player| *player == of))
    });
    items
}

/// How many of the items stand in the order of turns where the first does: the player and what that player controls.
fn alike_in_turn(cx: &Cx<'_>, items: &[Target]) -> usize {
    let of = |item: &Target| match item {
        Target::Player(player) => Some(*player),
        Target::Object(object) => cx.scope.seen(*object).map(|seen| seen.controller),
    };
    let Some(first) = items.first().map(of) else {
        return 0;
    };
    items.iter().take_while(|item| of(item) == first).count()
}

/// Whether the order of the passes shows in what they do: each takes cards off the top of a library and does with what it
/// found something that depends on the item, beyond whose library it is.
fn order_shows(effects: &[Effect], bind: &str) -> bool {
    let takes = effects.iter().any(|effect| {
        matches!(
            effect,
            Effect::ExileTop { .. } | Effect::RevealUntil { .. } | Effect::ExileUntil { .. }
        )
    });
    takes
        && serde_json::to_value(effects).is_ok_and(|mut value| {
            without_who(&mut value);
            names_item(&value, bind)
        })
}

/// The rules without the players who do each step.
fn without_who(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(fields) => {
            fields.remove("who");
            fields.values_mut().for_each(without_who);
        }
        serde_json::Value::Array(items) => items.iter_mut().for_each(without_who),
        _ => {}
    }
}

/// The controller of the spell or ability says which of one player's group the next pass is for (CR 608.2f), with what
/// the pass before left on top of the library in sight.
fn next_of(cx: &Cx<'_>, group: &[Target]) -> Result<Optioned, ResolveError> {
    let options = group
        .iter()
        .map(|item| match item {
            Target::Player(player) => ChoiceOption::Player(*player),
            Target::Object(object) => ChoiceOption::Object(object.id),
        })
        .collect();
    let player = cx.controller();
    if !cx.state().is_alive(player) {
        return Ok(Optioned::Done(vec![(player, 0)]));
    }
    pick_options(
        cx,
        &[OptionChooser {
            player,
            options,
            text: "Choose which is next.".to_owned(),
        }],
    )
}

/// Begins a pass, at the effect itself: the first time it lists what to repeat for, and at the start of each next pass it
/// takes the next of those it listed then. The pass binds the name to its item and clears what the body of the passes
/// before bound, so the body may bind the same names again; with no item left the repeat is done and the resolution goes on.
/// When the passes cast their cards, the caster picks the card of each pass among those left, or stops (`r6082g_order`).
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::RepeatEach {
        over,
        bind,
        effects,
    } = effect
    else {
        return Err(wrong_effect("RepeatEach"));
    };
    let left = left_name(bind);
    let held = cx.resolving.bindings();
    let items = if is_next_pass(cx.resolving.position()) {
        held.get(&left).cloned().unwrap_or_default()
    } else {
        let items = cx.scope.refs(over)?;
        if matches!(over, Ref::R6602FromYou | Ref::R6501PlayersFromYou) {
            items
        } else {
            in_turn_order(cx, items)
        }
    };
    let picked_name = r6082g_picked_name(&repeat_at(cx));
    let (first, rest, picked) = match r6082g_order(cx, effects, bind, &items)? {
        R6082gOrder::Ask(decision) => return Ok(Run::Ask(decision)),
        R6082gOrder::Stop => return Ok(Run::events(Vec::new())),
        R6082gOrder::Next(card, caster) => {
            let rest: Vec<Target> = items.iter().copied().filter(|item| *item != card).collect();
            (card, rest, caster)
        }
        R6082gOrder::Listed => {
            let group = alike_in_turn(cx, &items);
            let at = if group > 1 && order_shows(effects, bind) {
                match next_of(cx, &items[..group])? {
                    Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
                    Optioned::Done(taken) => taken.first().map_or(0, |(_, at)| *at),
                }
            } else {
                0
            };
            let mut rest = items;
            if at >= rest.len() {
                return Ok(Run::events(Vec::new()));
            }
            (rest.remove(at), rest, None)
        }
    };
    let mut bound = clear_pass(
        cx,
        effects,
        &[bind.clone(), left.clone(), picked_name.clone()],
    );
    bound.push((bind.clone(), vec![first]));
    bound.push((left, rest));
    if let Some(caster) = picked {
        bound.push((picked_name, vec![Target::Player(caster)]));
    }
    Ok(Run::Done {
        events: Vec::new(),
        bound,
        snapshots: Vec::new(),
        next: Next::Enter(0),
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a repeat lists what it repeats for once, in the order the reference gives, binds the name to the first and keeps the rest for the passes to come; a pass clears the names the body bound before, a list with nothing in it or one that is used up goes on past the repeat, and another effect is refused by name; a body that only casts the card of its pass (or a copy of it) lets the caster order the casts, and a picked card is cast without a second question (CR 608.2g).
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::*;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;

    const ME: PlayerId = PlayerId(0);

    fn game(seats: usize) -> GameState {
        state(
            vec![vec![]; seats],
            std::iter::once(vec![creature("Source", 1, 1)])
                .chain(std::iter::repeat_n(vec![], seats - 1))
                .collect(),
        )
    }

    fn effect(over: &str) -> Effect {
        serde_json::from_str(&format!(
            r#"{{"RepeatEach":{{"over":{over},"as":"each","effects":[{{"LookAtTop":{{"as":"inner"}}}}]}}}}"#
        ))
        .unwrap()
    }

    /// The names the first step binds, and where it goes on.
    fn first(game: &GameState, over: &str) -> (Vec<(String, Vec<Target>)>, Next) {
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        match run(&cx, &effect(over)).unwrap() {
            Run::Done {
                bound,
                next,
                events,
                ..
            } => {
                assert_eq!(events.len(), 0);
                (bound, next)
            }
            other => panic!("a repeat asks nothing: {other:?}"),
        }
    }

    #[rstest]
    #[case::two_seats(2, r#""EachPlayer""#, 0, 1)]
    #[case::four_seats(4, r#""EachPlayer""#, 0, 3)]
    #[case::opponents_leave_you_out(3, r#""Opponents""#, 1, 1)]
    fn the_first_item_is_bound_and_the_others_are_kept(
        #[case] seats: usize,
        #[case] over: &str,
        #[case] first_seat: u64,
        #[case] left: usize,
    ) {
        let (bound, next) = first(&game(seats), over);
        assert_eq!(next, Next::Enter(0));
        assert_eq!(
            bound,
            [
                (
                    "each".to_owned(),
                    vec![Target::Player(PlayerId(first_seat))]
                ),
                ("each~left".to_owned(), bound[1].1.clone()),
            ]
        );
        assert_eq!(bound[1].1.len(), left);
    }

    /// Players named by an earlier step are asked in turn order whatever order they were named in; "starting with you" is
    /// an order of its own (CR 101.4).
    #[rstest]
    #[case::named_backwards(r#"{"Bound":"named"}"#, 0, &[0, 2, 3])]
    #[case::from_the_second(r#"{"Bound":"named"}"#, 1, &[2, 3, 0])]
    #[case::from_the_third(r#"{"Bound":"named"}"#, 2, &[2, 3, 0])]
    #[case::from_the_fourth(r#"{"Bound":"named"}"#, 3, &[3, 0, 2])]
    #[case::starting_with_you(r#""R6602FromYou""#, 2, &[0, 1, 2, 3])]
    fn players_are_asked_in_turn_order(
        #[case] over: &str,
        #[case] active: usize,
        #[case] expected: &[u64],
    ) {
        let mut game = game(4);
        game.turn.active = PlayerId::from_index(active);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let mut resolving = Resolving::begin(source.id());
        let players = |list: &[u64]| -> Vec<Target> {
            list.iter().map(|n| Target::Player(PlayerId(*n))).collect()
        };
        resolving
            .bindings
            .insert("named".into(), players(&[3, 2, 0]));
        let mut scope = Scope::announcing(&game, ME, source.reference());
        scope.bindings = &resolving.bindings;
        let cx = Cx {
            scope,
            resolving: &resolving,
        };
        let Run::Done { bound, .. } = run(&cx, &effect(over)).unwrap() else {
            panic!("a repeat asks nothing");
        };
        let order: Vec<Target> = bound.into_iter().flat_map(|(_, items)| items).collect();
        assert_eq!(order, players(expected));
    }

    #[test]
    fn nothing_to_repeat_for_goes_on_past_the_repeat() {
        let game = game(2);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let nobody = effect(r#"{"Each":[{"Named":"Nothing"}]}"#);
        let Run::Done {
            bound,
            next,
            events,
            ..
        } = run(&cx, &nobody).unwrap()
        else {
            panic!("a repeat asks nothing");
        };
        assert!(bound.is_empty() && events.is_empty());
        assert_eq!(next, Next::Sibling);
    }

    /// The step of the repeat at the start of a next pass, with these names held and the items kept for the passes to come.
    fn next_pass(left: &[u64]) -> (Vec<(String, Vec<Target>)>, Next) {
        let game = game(3);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let mut resolving = Resolving::begin(source.id());
        resolving.position = vec![0, 1];
        let players = |list: &[u64]| -> Vec<Target> {
            list.iter().map(|n| Target::Player(PlayerId(*n))).collect()
        };
        resolving.bindings.insert("each".into(), players(&[0]));
        resolving.bindings.insert("inner".into(), players(&[0]));
        resolving.bindings.insert("each~left".into(), players(left));
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        match run(&cx, &effect(r#""EachPlayer""#)).unwrap() {
            Run::Done { bound, next, .. } => (bound, next),
            other => panic!("a repeat asks nothing: {other:?}"),
        }
    }

    #[test]
    fn a_next_pass_frees_the_names_of_the_one_before_and_takes_the_next_item() {
        let (bound, next) = next_pass(&[1, 2]);
        let names: Vec<&str> = bound.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "~clear:inner",
                "~clear:each",
                "~clear:each~left",
                "each",
                "each~left"
            ]
        );
        assert_eq!(bound[3].1, [Target::Player(PlayerId(1))]);
        assert_eq!(bound[4].1, [Target::Player(PlayerId(2))]);
        assert_eq!(next, Next::Enter(0));
    }

    #[test]
    fn a_next_pass_frees_whether_a_may_of_the_body_was_accepted_and_keeps_the_others() {
        let game = game(3);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let mut resolving = Resolving::begin(source.id());
        resolving.position = vec![0, 1];
        let me = vec![Target::Player(ME)];
        resolving.bindings.insert("each".into(), me.clone());
        resolving
            .bindings
            .insert("each~left".into(), vec![Target::Player(PlayerId(1))]);
        resolving
            .bindings
            .insert(performed_name(&[0, 0, 0]), me.clone());
        resolving.bindings.insert(performed_name(&[1]), me);
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let Run::Done { bound, .. } = run(&cx, &effect(r#""EachPlayer""#)).unwrap() else {
            panic!("a repeat asks nothing");
        };
        let cleared: Vec<&str> = bound
            .iter()
            .filter_map(|(name, _)| name.strip_prefix(CLEAR))
            .collect();
        assert!(cleared.contains(&"?performed 0.0.0"), "{cleared:?}");
        assert!(!cleared.contains(&"?performed 1"), "{cleared:?}");
    }

    #[test]
    fn a_next_pass_with_nothing_left_goes_on_past_the_repeat() {
        let (bound, next) = next_pass(&[]);
        assert_eq!(bound, []);
        assert_eq!(next, Next::Sibling);
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        let game = game(2);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let error = run(&cx, &serde_json::from_str(r#"{"Draw":{}}"#).unwrap()).unwrap_err();
        assert!(error.to_string().contains("RepeatEach"), "{error}");
    }

    #[rstest]
    #[case::the_card(r#"[{"CastFromZone":{"what":{"Bound":"each"},"free":true}}]"#, true)]
    #[case::a_copy_of_it(
        r#"[{"CopyCard":{"what":{"Bound":"each"},"as":"copy"}},{"CastFromZone":{"what":{"Bound":"copy"}}}]"#,
        true
    )]
    #[case::a_land_played_too(r#"[{"CastFromZone":{"what":{"Bound":"each"},"play":true}}]"#, true)]
    #[case::another_card(r#"[{"CastFromZone":{"what":{"Bound":"other"}}}]"#, false)]
    #[case::by_the_owner_of_the_card(
        r#"[{"CastFromZone":{"who":{"OwnerOf":{"Bound":"each"}},"what":{"Bound":"each"}}}]"#,
        false
    )]
    #[case::with_steps_for_a_card_not_cast(
        r#"[{"CastFromZone":{"what":{"Bound":"each"},"otherwise":[{"Draw":{}}]}}]"#,
        false
    )]
    #[case::after_another_step(
        r#"[{"Draw":{}},{"CastFromZone":{"what":{"Bound":"each"}}}]"#,
        false
    )]
    #[case::no_cast(r#"[{"LookAtTop":{"as":"inner"}}]"#, false)]
    fn r6082g_a_body_that_casts_the_card_of_its_pass_lets_the_caster_order_them(
        #[case] body: &str,
        #[case] ordered: bool,
    ) {
        let effects: Vec<Effect> = serde_json::from_str(body).unwrap();
        assert_eq!(r6082g_cast(&effects, "each").is_some(), ordered);
    }

    #[test]
    fn r6082g_the_cast_of_a_picked_card_is_not_asked_again() {
        let game = game(2);
        let source = game
            .object(game.zone(crate::zones::Zone::Battlefield)[0])
            .unwrap();
        let mut resolving = Resolving::begin(source.id());
        resolving.position = vec![2, 0, 0];
        let picked = |resolving: &Resolving| {
            let cx = Cx {
                scope: Scope::announcing(&game, ME, source.reference()),
                resolving,
            };
            r6082g_picked(&cx)
        };
        assert!(!picked(&resolving));
        resolving
            .bindings
            .insert(r6082g_picked_name(&[2]), vec![Target::Player(ME)]);
        assert!(picked(&resolving));
        resolving.position = vec![1, 0, 0];
        assert!(!picked(&resolving), "another repeat's pick");
    }
}
