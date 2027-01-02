//! `Effect::Choose`: a player chooses some of a set of players or objects and binds what they chose.

use mtg_cards::effect::Effect;
use mtg_cards::refs::TargetSet;
use mtg_cards::value::Amount;
use mtg_core::ids::{ObjectId, PlayerId};

use super::an_opponent::one_of_opponents;
use super::wrong_effect;
use crate::choose::{
    ChoiceOption, OptionChooser, Optioned, Picked, Selection, Stop, Target, bounds_together,
    pick_options, pick_selections_within,
};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::wording;
use crate::zones::Zone;

/// The player `who` names (the controller by default) chooses between `count.min` and `count.max` of what `from`
/// names, and the choice is bound to `as`; what was not chosen is bound to `rest_as` when it has a name. Players are
/// chosen one at a time from a `ChooseOption` (a defending player, an opponent), objects from a `ChooseCards`. A
/// player with nothing to choose between (the only opponent, or as many candidates as they must take) is not asked.
/// Several players who choose each choose from the same set, or each from their own when `from` names `Ref::Chooser`
/// ("each player chooses a creature they control"), and what they chose is bound together. `Ref::Opponents` choosing from
/// one set is "an opponent": the controller picks which of several makes the choice.
#[allow(clippy::too_many_lines)]
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::Choose {
        who,
        from,
        count,
        bind,
        rest_as,
        differ,
    } = effect
    else {
        return Err(wrong_effect("Choose"));
    };
    let mut choosers: Vec<PlayerId> = cx
        .scope
        .players(who)?
        .into_iter()
        .filter(|player| cx.state().is_alive(*player))
        .collect();
    let (mut candidates, mut own) = candidates_of(cx, from, &choosers)?;
    super::clw_still_there::keep(cx, (from, bind), &mut candidates, &mut own)?;
    // What can't be chosen is still one of the others.
    let everything = rest_as.is_some().then(|| candidates.clone());
    super::clw_still_there::keep_sacrificeable(
        cx,
        (bind, rest_as.is_some()),
        &mut candidates,
        &mut own,
    );
    super::ce7_hosts::keep(cx, bind, &mut candidates, &mut own);
    super::clj2_sources::keep(cx, from, &mut candidates, &mut own)?;
    let total = candidates.len();
    let min = at_most(cx, &count.min, total)?;
    let most = match &count.max {
        None => total,
        Some(amount) => at_most(cx, amount, total)?,
    }
    .max(min);
    let after_naming;
    let mut asking = cx.clone();
    if matches!(who, mtg_cards::refs::Ref::Opponents)
        && choosers.len() > 1
        && own.iter().all(|mine| *mine == own[0])
        && min < total
    {
        match one_of_opponents(cx, &choosers) {
            Ok((player, rest)) => {
                choosers = vec![player];
                own.truncate(1);
                after_naming = rest;
                asking.resolving = &after_naming;
            }
            Err(stop) => return Stop::settle(Err(stop)),
        }
    }
    let cx = &asking;
    if choosers.len() == 1
        && min == most
        && differ.is_none()
        && let Some(taken) = super::ce9_alike::taken(cx, from, &candidates, min)
    {
        return Ok(settled(
            bind,
            rest_as.as_deref(),
            everything.unwrap_or(candidates),
            taken,
        ));
    }
    let players: Vec<PlayerId> = candidates.iter().filter_map(|t| t.player()).collect();
    let objects: Vec<_> = candidates.iter().filter_map(|t| t.object()).collect();
    let chosen: Vec<Target> = if total == 0 {
        Vec::new()
    } else if objects.is_empty() {
        if (min, most) != (1, 1) {
            return Err(ResolveError::Invalid(
                "a choice among players takes exactly one".into(),
            ));
        }
        match ask_for_players(cx, from, &choosers, &players)? {
            Optioned::Ask(decision) => return Ok(Run::Ask(decision)),
            Optioned::Done(taken) => taken
                .into_iter()
                .filter_map(|(_, index)| players.get(index).copied().map(Target::Player))
                .collect(),
        }
    } else if players.is_empty() {
        let laid_out = objects.iter().all(|card| {
            cx.state()
                .object(card.id)
                .is_some_and(|card| !matches!(card.zone(), Zone::Battlefield | Zone::Stack))
        });
        let fighter = if laid_out {
            None
        } else {
            super::ce9_alike::fighter_words(cx, bind)?
        };
        let mut selections = selections(&choosers, &own, (min, most));
        if let Some(TargetSet::OneOfEachType(types)) = differ {
            super::ce9_of_each::rule(cx, types, &mut selections);
        } else if let Some(
            rule @ (TargetSet::DifferentNames
            | TargetSet::DifferentPowers
            | TargetSet::DifferentManaValues
            | TargetSet::DifferentControllers
            | TargetSet::DifferentColorSets),
        ) = differ
        {
            for selection in &mut selections {
                selection.groups = groups(cx, rule, &selection.from, &objects);
            }
        }
        let mut totals = Vec::with_capacity(selections.len());
        if let Some(rule @ (TargetSet::TotalPowerAtLeast(_) | TargetSet::CardTypesAtLeast(_))) =
            differ
        {
            for selection in &mut selections {
                let total = cx.scope.least_or_none(rule, &selection.from, most)?;
                if let Some(total) = &total {
                    selection.text = wording::choose_least(from, laid_out, total);
                }
                totals.push(total);
            }
        } else if let mtg_cards::refs::Ref::Each(filter) = from {
            for selection in &selections {
                totals.push(cx.scope.r6003_total(filter, &selection.from)?);
            }
        }
        // The question names no more than can be chosen together.
        for (at, selection) in selections.iter_mut().enumerate() {
            let total = totals.get(at).and_then(Option::as_ref);
            let (low, high) = bounds_together(cx.state(), selection, total);
            if selection.text.is_empty() {
                selection.text = match &fighter {
                    Some(words) => words.clone(),
                    None if laid_out => wording::choose_cards(from, low, high),
                    None => wording::choose_objects(from, low, high),
                };
            }
        }
        match pick_selections_within(cx, &selections, &totals)? {
            Picked::Ask(decision) => return Ok(Run::Ask(decision)),
            Picked::Done(taken) => taken
                .into_iter()
                .flat_map(|(_, cards)| cards)
                .filter_map(|id| objects.iter().find(|o| o.id == id).copied())
                .map(Target::Object)
                .collect(),
        }
    } else {
        return Err(ResolveError::Invalid(
            "a choice is among players or among objects, not both".into(),
        ));
    };
    Ok(settled(
        bind,
        rest_as.as_deref(),
        everything.unwrap_or(candidates),
        chosen,
    ))
}

/// Asks each of `choosers` for one of the `players`, whom `from` names.
fn ask_for_players(
    cx: &Cx<'_>,
    from: &mtg_cards::refs::Ref,
    choosers: &[PlayerId],
    players: &[PlayerId],
) -> Result<Optioned, ResolveError> {
    let options: Vec<ChoiceOption> = players.iter().map(|p| ChoiceOption::Player(*p)).collect();
    let text = wording::choose_player(from);
    let choosers: Vec<OptionChooser> = choosers
        .iter()
        .map(|player| OptionChooser {
            player: *player,
            options: options.clone(),
            text: text.clone(),
        })
        .collect();
    pick_options(cx, &choosers)
}

/// The choice bound to `bind`, and what of the `candidates` was not chosen to `rest_as`.
fn settled(
    bind: &str,
    rest_as: Option<&str>,
    candidates: Vec<Target>,
    mut chosen: Vec<Target>,
) -> Run {
    // Players who chose alike chose once.
    let mut seen = Vec::with_capacity(chosen.len());
    chosen.retain(|target| {
        let fresh = !seen.contains(target);
        seen.push(*target);
        fresh
    });
    let mut bound = vec![(bind.to_owned(), chosen.clone())];
    if let Some(rest) = rest_as {
        let others = candidates
            .into_iter()
            .filter(|target| !chosen.contains(target))
            .collect();
        bound.push((rest.to_owned(), others));
    }
    Run::Done {
        events: Vec::new(),
        bound,
        snapshots: Vec::new(),
        next: Next::Sibling,
    }
}

/// The group of each object by what `rule` keeps apart: equal keys share a group, numbered in order of first sight.
pub(super) fn groups(
    cx: &Cx<'_>,
    rule: &mtg_cards::refs::TargetSet,
    from: &[ObjectId],
    objects: &[crate::object::ObjectRef],
) -> Vec<u32> {
    let mut keys: Vec<u64> = Vec::new();
    from.iter()
        .map(|id| {
            let key = objects
                .iter()
                .find(|object| object.id == *id)
                .map_or(u64::MAX, |object| {
                    crate::choose::together_key(cx.state(), rule, &Target::Object(*object))
                });
            let at = keys
                .iter()
                .position(|seen| *seen == key)
                .unwrap_or_else(|| {
                    keys.push(key);
                    keys.len() - 1
                });
            u32::try_from(at).unwrap_or(u32::MAX)
        })
        .collect()
}

/// The choice of objects each chooser makes among their own candidates, as many as they have when they have fewer; its
/// words come once its rules are known.
fn selections(
    choosers: &[PlayerId],
    own: &[Vec<Target>],
    (min, most): (usize, usize),
) -> Vec<Selection> {
    choosers
        .iter()
        .zip(own)
        .map(|(player, mine)| {
            let ids: Vec<ObjectId> = mine
                .iter()
                .filter_map(|t| t.object())
                .map(|o| o.id)
                .collect();
            let low = min.min(ids.len());
            Selection {
                one_per_name: false,
                player: *player,
                max: most.min(ids.len()).max(low),
                min: low,
                from: ids,
                text: String::new(),
                groups: Vec::new(),
                kinds: Vec::new(),
            }
        })
        .collect()
}

/// What `from` names for each chooser, read with `Ref::Chooser` naming them, and all of it together in the order first
/// named; with no chooser, what it names with nobody choosing. Without `Ref::Chooser` every chooser has the same set. "One
/// of them" that died is chosen as the card it became (CR 400.7j, 603.10a).
pub(super) fn candidates_of(
    cx: &Cx<'_>,
    from: &mtg_cards::refs::Ref,
    choosers: &[PlayerId],
) -> Result<(Vec<Target>, Vec<Vec<Target>>), ResolveError> {
    if matches!(from, mtg_cards::refs::Ref::Triggering)
        && let Some(cards) = super::delayed_trigger::carried_triggering(cx)?
    {
        let own = vec![cards.clone(); choosers.len()];
        return Ok((cards, own));
    }
    // What the cost moved is chosen from where the cost put it (CR 400.7, "one of the exiled cards").
    if matches!(from, mtg_cards::refs::Ref::Paid) {
        let cards = where_the_cost_put(cx, cx.scope.refs(from)?);
        let own = vec![cards.clone(); choosers.len()];
        return Ok((cards, own));
    }
    if choosers.is_empty() {
        return Ok((cx.scope.refs(from)?, Vec::new()));
    }
    let mut own = Vec::with_capacity(choosers.len());
    for player in choosers {
        let before = cx.scope.chooser.replace(Some(*player));
        let found = cx.scope.refs(from);
        cx.scope.chooser.set(before);
        own.push(found?);
    }
    let all = if own.iter().all(|mine| *mine == own[0]) {
        own[0].clone()
    } else {
        let mut all: Vec<Target> = Vec::new();
        for target in own.iter().flatten() {
            if !all.contains(target) {
                all.push(*target);
            }
        }
        all
    };
    Ok((all, own))
}

/// The objects a cost took, each that it moved to a public zone as the card it became there.
fn where_the_cost_put(cx: &Cx<'_>, paid: Vec<Target>) -> Vec<Target> {
    paid.into_iter()
        .map(|target| {
            let Target::Object(taken) = target else {
                return target;
            };
            cx.state()
                .object(taken.id)
                .filter(|now| {
                    now.counter() == taken.counter + 1
                        && !matches!(now.zone(), Zone::Hand(_) | Zone::Library(_))
                })
                .map_or(target, |now| Target::Object(now.reference()))
        })
        .collect()
}

/// The amount as a count, no more than `total`.
fn at_most(cx: &Cx<'_>, amount: &Amount, total: usize) -> Result<usize, ResolveError> {
    let count = usize::try_from(cx.scope.amount(amount)?.max(0)).unwrap_or(usize::MAX);
    Ok(count.min(total))
}

#[cfg(test)]
mod tests {
    //! Goal: a choice binds what the player chose and, when asked, the rest: players are chosen from a choice of options and objects from a choice of cards, both in the words of the card; the player asked is the one named, anyone with nothing to choose between is not asked, bounds are kept and clamped to what there is, a choice that mixes players with objects or takes more than one player is refused, objects chosen apart ("with different powers") take no two of one power, and a counted choice with a total ("up to two ... with total power 4 or less") keeps both.
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::decision::DecisionKind;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    /// Seat 0 holds A, B and C; every seat but 0 holds nothing; the Source is on seat 0's battlefield.
    fn game(seats: usize) -> GameState {
        let mut hands = vec![vec![
            creature("A", 1, 1),
            creature("B", 1, 1),
            creature("C", 1, 1),
        ]];
        hands.extend((1..seats).map(|_| Vec::new()));
        let mut battlefield = vec![vec![creature("Source", 1, 1)]];
        battlefield.extend((1..seats).map(|_| Vec::new()));
        state(hands, battlefield)
    }

    fn effect(json: &str) -> Effect {
        serde_json::from_str(json).unwrap()
    }

    fn run_with(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        effect: &Effect,
    ) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, ME, source.reference()),
            resolving: &resolving,
        };
        run(&cx, effect)
    }

    fn bound(run: Run) -> Vec<(String, Vec<Target>)> {
        match run {
            Run::Done { bound, next, .. } => {
                assert_eq!(next, Next::Sibling);
                bound
            }
            Run::Ask(decision) => panic!("nothing was to be asked: {decision:?}"),
            Run::Cast(cast) => panic!("nothing was to be cast: {cast:?}"),
        }
    }

    fn players(list: &[usize]) -> Vec<Target> {
        list.iter()
            .map(|seat| Target::Player(PlayerId::from_index(*seat)))
            .collect()
    }

    /// Seat 0's battlefield holds the Source (power 1) and creatures of power 2, 2 and 3; the other seats hold one
    /// creature of power 3 each.
    fn r4709_game(seats: usize) -> GameState {
        let mut battlefield = vec![vec![
            creature("Source", 1, 1),
            creature("Twin", 2, 2),
            creature("Twin", 2, 2),
            creature("Big", 3, 3),
        ]];
        battlefield.extend((1..seats).map(|_| vec![creature("Foe", 3, 3)]));
        state(vec![Vec::new(); seats], battlefield)
    }

    const APART: &str = r#"{"Choose":{"from":{"Each":[{"Type":"Creature"}]},"count":{"min":0,"max":null},"as":"chosen","differ":"DifferentPowers"}}"#;

    #[rstest]
    #[case::two_seats(2)]
    #[case::three_seats(3)]
    #[case::four_seats(4)]
    fn creatures_chosen_apart_take_one_of_each_power(#[case] seats: usize) {
        let game = r4709_game(seats);
        let Run::Ask(decision) = run_with(&game, vec![], &effect(APART)).unwrap() else {
            panic!("the controller is asked which creatures");
        };
        let DecisionKind::ChooseCards(options) = decision.kind else {
            panic!("a choice of cards was expected");
        };
        // Powers 1, 2 and 3: at most three, the twins share a group, every power-3 creature shares one.
        assert_eq!(options.max, 3);
        assert_eq!(options.groups.len(), options.from.len());
        let group =
            |id: ObjectId| options.groups[options.from.iter().position(|o| *o == id).unwrap()];
        let field = game.zone(Zone::Battlefield);
        assert_eq!(group(field[1]), group(field[2]));
        assert_ne!(group(field[1]), group(field[3]));
        for foe in &field[4..] {
            assert_eq!(group(*foe), group(field[3]));
        }
        // One twin and the big one are bound.
        let journal = vec![(ME, Choice::Cards(vec![field[1], field[3]]))];
        let done = bound(run_with(&game, journal, &effect(APART)).unwrap());
        let ids: Vec<ObjectId> = done[0]
            .1
            .iter()
            .filter_map(|t| t.object())
            .map(|o| o.id)
            .collect();
        assert_eq!(ids, [field[1], field[3]]);
        // The same pair of twins as an answer is no answer.
        let journal = vec![(ME, Choice::Cards(vec![field[1], field[2]]))];
        assert!(run_with(&game, journal, &effect(APART)).is_err());
    }

    const DEFENDER: &str = r#"{"Choose":{"from":"Opponents","as":"defender"}}"#;

    #[test]
    fn the_only_opponent_is_chosen_without_a_question() {
        let done = bound(run_with(&game(2), vec![], &effect(DEFENDER)).unwrap());
        assert_eq!(done, [("defender".to_owned(), players(&[1]))]);
    }

    #[rstest]
    #[case::three_seats(3, &[1, 2])]
    #[case::four_seats(4, &[1, 2, 3])]
    fn several_opponents_are_asked_which_in_the_words_of_the_card(
        #[case] seats: usize,
        #[case] offered: &[usize],
    ) {
        let Run::Ask(decision) = run_with(&game(seats), vec![], &effect(DEFENDER)).unwrap() else {
            panic!("the controller is asked which opponent");
        };
        assert_eq!(decision.player, ME);
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("a choice of option was expected");
        };
        let expected: Vec<ChoiceOption> = offered
            .iter()
            .map(|seat| ChoiceOption::Player(PlayerId::from_index(*seat)))
            .collect();
        assert_eq!(options.options, expected);
        assert_eq!(options.text, "Choose an opponent.");
    }

    #[rstest]
    #[case::the_first(0, 1)]
    #[case::the_last(1, 2)]
    fn the_option_chosen_is_what_is_bound(#[case] index: usize, #[case] seat: usize) {
        let journal = vec![(ME, Choice::Option(index))];
        let done = bound(run_with(&game(3), journal, &effect(DEFENDER)).unwrap());
        assert_eq!(done, [("defender".to_owned(), players(&[seat]))]);
    }

    #[test]
    fn another_player_chooses_when_the_effect_says_so() {
        let json = r#"{"Choose":{"who":{"Target":0},"from":"EachPlayer","as":"one"}}"#;
        // Nobody was targeted, so nobody chooses and nothing is bound but the empty name.
        let done = bound(run_with(&game(3), vec![], &effect(json)).unwrap());
        assert_eq!(done, [("one".to_owned(), Vec::new())]);
        let json = r#"{"Choose":{"who":"Opponents","from":"EachPlayer","as":"one"}}"#;
        // "An opponent chooses": the controller says which one, who is then asked alone.
        let Run::Ask(naming) = run_with(&game(3), vec![], &effect(json)).unwrap() else {
            panic!("the controller is asked");
        };
        assert_eq!(naming.player, ME);
        let named = vec![(ME, Choice::Option(1))];
        let Run::Ask(decision) = run_with(&game(3), named.clone(), &effect(json)).unwrap() else {
            panic!("the opponent is asked");
        };
        assert_eq!(decision.player, PlayerId(2));
        let journal = [named, vec![(PlayerId(2), Choice::Option(0))]].concat();
        let done = bound(run_with(&game(3), journal, &effect(json)).unwrap());
        assert_eq!(done, [("one".to_owned(), players(&[0]))]);
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("a choice of option was expected");
        };
        assert_eq!(options.text, "Choose a player.");
        assert_eq!(options.options.len(), 3);
    }

    const FROM_HAND: &str = r#"[{"In":"Hand"},{"OwnedBy":"You"}]"#;

    fn cards(game: &GameState) -> Vec<ObjectId> {
        game.zone(Zone::Hand(ME)).to_vec()
    }

    fn objects(game: &GameState, picks: &[usize]) -> Vec<Target> {
        let hand = cards(game);
        picks
            .iter()
            .map(|at| Target::Object(game.object(hand[*at]).unwrap().reference()))
            .collect()
    }

    #[test]
    fn cards_are_asked_for_within_the_bounds_and_the_rest_is_bound_too() {
        let game = game(2);
        let json = format!(
            r#"{{"Choose":{{"from":{{"Each":{FROM_HAND}}},"count":{{"min":2,"max":2}},"as":"back","rest_as":"kept"}}}}"#
        );
        let choose = effect(&json);
        let Run::Ask(decision) = run_with(&game, vec![], &choose).unwrap() else {
            panic!("the controller is asked");
        };
        let DecisionKind::ChooseCards(options) = decision.kind else {
            panic!("a choice of cards was expected");
        };
        assert_eq!(options.from, cards(&game));
        assert_eq!((options.min, options.max), (2, 2));
        assert_eq!(options.text, "Choose 2 cards in your hand.");
        let journal = vec![(ME, Choice::Cards(vec![cards(&game)[2], cards(&game)[0]]))];
        let done = bound(run_with(&game, journal, &choose).unwrap());
        assert_eq!(
            done,
            [
                ("back".to_owned(), objects(&game, &[2, 0])),
                ("kept".to_owned(), objects(&game, &[1]))
            ]
        );
    }

    #[rstest]
    #[case::the_default_is_one("", (1, 1))]
    #[case::one_of_three(r#""count":{"min":1,"max":1},"#, (1, 1))]
    #[case::up_to_two(r#""count":{"min":0,"max":2},"#, (0, 2))]
    #[case::any_number(r#""count":{"min":0,"max":null},"#, (0, 3))]
    #[case::more_than_there_are(r#""count":{"min":1,"max":9},"#, (1, 3))]
    fn the_bounds_are_clamped_to_the_cards_there_are(
        #[case] count: &str,
        #[case] expected: (u32, u32),
    ) {
        let json = format!(r#"{{"Choose":{{"from":{{"Each":{FROM_HAND}}},{count}"as":"some"}}}}"#);
        let game = game(2);
        let Run::Ask(decision) = run_with(&game, vec![], &effect(&json)).unwrap() else {
            panic!("the controller is asked");
        };
        let DecisionKind::ChooseCards(options) = decision.kind else {
            panic!("a choice of cards was expected");
        };
        assert_eq!((options.min, options.max), expected);
    }

    #[rstest]
    #[case::all_of_them(r#""count":{"min":3,"max":3}"#, 3)]
    #[case::more_than_there_are(r#""count":{"min":5,"max":5}"#, 3)]
    #[case::none(r#""count":{"min":0,"max":0}"#, 0)]
    fn what_there_is_no_choice_about_is_bound_without_a_question(
        #[case] count: &str,
        #[case] taken: usize,
    ) {
        let json = format!(
            r#"{{"Choose":{{"from":{{"Each":{FROM_HAND}}},{count},"as":"some","rest_as":"left"}}}}"#
        );
        let game = game(2);
        let done = bound(run_with(&game, vec![], &effect(&json)).unwrap());
        let all: Vec<usize> = (0..taken).collect();
        let rest: Vec<usize> = (taken..3).collect();
        assert_eq!(
            done,
            [
                ("some".to_owned(), objects(&game, &all)),
                ("left".to_owned(), objects(&game, &rest))
            ]
        );
    }

    #[test]
    fn nothing_to_choose_from_binds_nothing() {
        let json =
            r#"{"Choose":{"from":{"Each":[{"In":"Graveyard"}]},"as":"some","rest_as":"left"}}"#;
        let done = bound(run_with(&game(2), vec![], &effect(json)).unwrap());
        assert_eq!(
            done,
            [
                ("some".to_owned(), Vec::new()),
                ("left".to_owned(), Vec::new())
            ]
        );
    }

    #[rstest]
    #[case::two_players(
        r#"{"Choose":{"from":"EachPlayer","count":{"min":2,"max":2},"as":"x"}}"#,
        "a choice among players takes exactly one"
    )]
    #[case::players_or_no_one(
        r#"{"Choose":{"from":"EachPlayer","count":{"min":0,"max":1},"as":"x"}}"#,
        "a choice among players takes exactly one"
    )]
    fn a_choice_the_options_cannot_express_is_refused(#[case] json: &str, #[case] why: &str) {
        assert_eq!(
            run_with(&game(3), vec![], &effect(json)).unwrap_err(),
            ResolveError::Invalid(why.into())
        );
    }

    #[test]
    fn a_wrong_answer_in_the_journal_is_refused() {
        let journal = vec![(ME, Choice::Option(7))];
        assert!(matches!(
            run_with(&game(3), journal, &effect(DEFENDER)),
            Err(ResolveError::Invalid(_))
        ));
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        assert_eq!(
            run_with(&game(2), vec![], &effect(r#"{"Draw":{}}"#)).unwrap_err(),
            ResolveError::Invalid("the Choose primitive was given another effect".into())
        );
    }

    /// "Up to two creature cards with total power 4 or less": the count and the total hold together.
    const UP_TO_TWO_WITHIN: &str = r#"{"Choose":{"from":{"Each":[{"Type":"Creature"},{"TotalAtMost":{"stat":"Power","most":4}}]},"count":{"min":0,"max":2},"as":"picked"}}"#;

    #[rstest]
    #[case::twins_at_four(&[1, 2], true)]
    #[case::source_and_big_at_four(&[0, 3], true)]
    #[case::one_alone(&[3], true)]
    #[case::none(&[], true)]
    #[case::twin_and_big_over_four(&[1, 3], false)]
    #[case::source_and_twin_at_three(&[0, 1], true)]
    #[case::three_cards(&[0, 1, 2], false)]
    fn a_counted_choice_with_a_total_keeps_both(#[case] picks: &[usize], #[case] allowed: bool) {
        let game = r4709_game(2);
        let Run::Ask(decision) = run_with(&game, vec![], &effect(UP_TO_TWO_WITHIN)).unwrap() else {
            panic!("the controller is asked which creatures");
        };
        let DecisionKind::ChooseCards(options) = decision.kind else {
            panic!("a choice of cards was expected");
        };
        assert_eq!((options.min, options.max), (0, 2));
        assert_eq!(options.total.as_ref().map(|total| total.most), Some(4));
        let field = game.zone(Zone::Battlefield);
        let picked: Vec<ObjectId> = picks.iter().map(|at| field[*at]).collect();
        let journal = vec![(ME, Choice::Cards(picked.clone()))];
        let run = run_with(&game, journal, &effect(UP_TO_TWO_WITHIN));
        assert_eq!(run.is_ok(), allowed, "{picks:?}");
        if allowed {
            let done = bound(run.unwrap());
            let ids: Vec<ObjectId> = done[0]
                .1
                .iter()
                .filter_map(|t| t.object())
                .map(|o| o.id)
                .collect();
            assert_eq!(ids, picked);
        }
    }
}
