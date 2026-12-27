//! `Effect::May`: a player may do the effects.

use mtg_cards::effect::Effect;
use mtg_cards::value::Condition;
use mtg_core::ids::PlayerId;

use super::put_counters::holders;
use super::wrong_effect;
use crate::characteristics::controller_of;
use crate::choose::{Said, Target, pick_yes_no};
use crate::resolve::{Bindings, Cx, Next, ResolveError, Run};
use crate::wording;
use crate::zones::Zone;

/// The name under which the `May` at `position` binds whether it was accepted, which a following `If` of `Performed`
/// reads ("you may draw a card. If you do, discard a card"): the controller when it was, nothing when it was not. A
/// position runs once in a resolution, so the name is bound once, and the step that binds it is in the log.
pub(super) fn performed_name(position: &[usize]) -> String {
    let path: Vec<String> = position.iter().map(ToString::to_string).collect();
    format!("?performed {}", path.join("."))
}

/// Whether the step at `position` did what it says, for an "if you do" after it: no when it bound nothing under its
/// name (a `May` declined, a sacrifice that took nothing) or when a step directly inside its `May` did nothing ("you
/// may sacrifice a creature" with none to sacrifice); `None` when it reported nothing either way.
pub(super) fn was_done(bindings: &Bindings, position: &[usize]) -> Option<bool> {
    let name = performed_name(position);
    let inside = format!("{name}.0.");
    let inside_failed = bindings.iter().any(|(bound, who)| {
        who.is_empty()
            && bound
                .strip_prefix(&inside)
                .is_some_and(|rest| !rest.contains('.'))
    });
    match bindings.get(&name) {
        Some(who) => Some(!who.is_empty() && !inside_failed),
        None => inside_failed.then_some(false),
    }
}

/// The players the effect names who are still in the game are asked in turn order whether they will, until one says
/// yes: the controller by default, any seat otherwise. The effects then run; with no yes (or nobody to ask) they are
/// skipped. The question reads as the effects do ("Draw a card?") when the words for them exist. Whether they were
/// accepted is bound for an `If` that asks "if you do" (`performed_name`). Before an "if you do" the first effect is a
/// cost (CR 118.12): while it can't be carried out in full nobody may say yes (CR 118.3), so nobody is asked.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::May { who, effects, bind } = effect else {
        return Err(wrong_effect("May"));
    };
    let players: Vec<PlayerId> = if unpayable(cx, effects)? {
        Vec::new()
    } else {
        cx.scope
            .players(who)?
            .into_iter()
            .filter(|player| cx.state().is_alive(*player))
            .collect()
    };
    // The question goes to the first player who has not answered.
    let asked = players.get(cx.journal().len()).copied();
    let text = asked
        .and_then(|player| super::chooser_words::may_for(cx, player, effects))
        .or_else(|| asked.and_then(|_| super::w2d_villainous::ce7_either_question(effects)))
        .unwrap_or_else(|| wording::may(effects));
    Ok(match pick_yes_no(cx, &players, &text)? {
        Said::Ask(decision) => Run::Ask(decision),
        Said::Done(yes) => Run::Done {
            events: Vec::new(),
            bound: std::iter::once((
                performed_name(cx.resolving.position()),
                if yes {
                    vec![Target::Player(cx.scope.controller)]
                } else {
                    Vec::new()
                },
            ))
            .chain(bind.iter().map(|name| {
                // The one answer after which nobody else is asked is the yes.
                let agreed = yes.then(|| cx.journal().last()).flatten();
                (
                    name.clone(),
                    agreed
                        .map(|(who, _)| Target::Player(*who))
                        .into_iter()
                        .collect(),
                )
            }))
            .collect(),
            snapshots: Vec::new(),
            next: if yes { Next::Enter(0) } else { Next::Sibling },
        },
    })
}

/// Whether the effects are a cost and an "if you do" (CR 118.12) whose cost can't be carried out in full: fewer
/// counters of the kind to remove than it takes (or nothing left to remove them from), or fewer cards in hand or
/// permanents to sacrifice than it takes.
fn unpayable(cx: &Cx<'_>, effects: &[Effect]) -> Result<bool, ResolveError> {
    let if_you_do = effects.iter().skip(1).any(|effect| {
        matches!(
            effect,
            Effect::If {
                condition: Condition::Performed,
                ..
            }
        )
    });
    let Some(cost) = effects.first().filter(|_| if_you_do) else {
        return Ok(false);
    };
    let state = cx.state();
    Ok(match cost {
        Effect::RemoveCounters {
            from,
            counter: Some(counter),
            count,
            up_to: false,
            ..
        } => {
            let taken = usize::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(usize::MAX);
            let holders = holders(cx, from)?;
            (holders.is_empty() && taken > 0)
                || holders.into_iter().any(|holder| {
                    usize::try_from(crate::counters::held_by(state, holder, counter))
                        .is_ok_and(|held| held < taken)
                })
        }
        Effect::Discard { who, count, .. } => {
            let taken = usize::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(usize::MAX);
            cx.scope
                .players(who)?
                .into_iter()
                .any(|player| state.zone(Zone::Hand(player)).len() < taken)
        }
        Effect::Sacrifice {
            who, filter, count, ..
        } => {
            let taken = usize::try_from(cx.scope.amount(count)?.max(0)).unwrap_or(usize::MAX);
            let matching = cx.scope.matching(filter)?;
            cx.scope.players(who)?.into_iter().any(|player| {
                let held = matching
                    .iter()
                    .filter(|permanent| {
                        state
                            .object(permanent.id)
                            .is_some_and(|object| object.zone() == Zone::Battlefield)
                            && controller_of(state, permanent.id) == Some(player)
                            && crate::prohibit::may_sacrifice(state, player, permanent.id)
                            && !crate::rules::ep24_spared_sacrifice(state, player, cx.controller())
                    })
                    .count();
                held < taken
            })
        }
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    //! Goal: a "may" asks the player it names (the controller by default, any seat otherwise) the question in the words of its effects, goes into its effects on a yes and past them on a no, asks the players it names in turn order until one says yes, asks nobody who has left the game or who can't carry out in full the cost before an "if you do" (counters to remove from a source still there, cards to discard, permanents to sacrifice; CR 118.12, 118.3), and refuses another effect by name.
    use rstest::rstest;

    use super::*;
    use crate::choose::Choice;
    use crate::decision::DecisionKind;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const ME: PlayerId = PlayerId(0);

    fn game(seats: usize) -> GameState {
        let mut battlefield = vec![vec![creature("Source", 1, 1)]];
        battlefield.extend((1..seats).map(|_| Vec::new()));
        state(vec![Vec::new(); seats], battlefield)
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

    fn question(run: Run) -> (PlayerId, String) {
        let Run::Ask(decision) = run else {
            panic!("a question was expected");
        };
        let DecisionKind::YesNo(options) = decision.kind else {
            panic!("a yes-or-no question was expected");
        };
        (decision.player, options.text)
    }

    fn went(run: Run) -> Next {
        let Run::Done {
            events,
            bound,
            snapshots,
            next,
        } = run
        else {
            panic!("the effect was expected to be done");
        };
        assert!(events.is_empty() && snapshots.is_empty());
        // The only thing bound is whether the effects were accepted, under the name of the position.
        assert_eq!(bound.len(), 1);
        let (name, accepted) = &bound[0];
        assert_eq!(*name, performed_name(&[0]));
        assert_eq!(!accepted.is_empty(), matches!(next, Next::Enter(_)));
        next
    }

    #[rstest]
    #[case::draw(r#"{"May":{"effects":[{"Draw":{}}]}}"#, "Draw a card?")]
    #[case::two_cards(r#"{"May":{"effects":[{"Draw":{"count":2}}]}}"#, "Draw 2 cards?")]
    #[case::two_things(
        r#"{"May":{"effects":[{"Draw":{}},{"GainLife":{"amount":3}}]}}"#,
        "Draw a card and gain 3 life?"
    )]
    #[case::three_things(
        r#"{"May":{"effects":[{"Draw":{}},{"Discard":{}},{"LoseLife":{"amount":1}}]}}"#,
        "Draw a card, discard a card and lose 1 life?"
    )]
    #[case::no_words_for_the_effect_yet(r#"{"May":{"effects":[{"Untap":{"what":"This"}}]}}"#, "")]
    #[case::done_by_someone_else(r#"{"May":{"effects":[{"Draw":{"who":"Opponents"}}]}}"#, "")]
    fn the_controller_is_asked_in_the_words_of_the_effects(#[case] json: &str, #[case] text: &str) {
        let asked = question(run_with(&game(2), vec![], &effect(json)).unwrap());
        assert_eq!(asked, (ME, text.to_owned()));
    }

    #[test]
    fn the_player_the_effect_names_is_asked_not_the_controller() {
        let may = effect(r#"{"May":{"who":"Opponents","effects":[{"Draw":{}}]}}"#);
        assert_eq!(
            question(run_with(&game(2), vec![], &may).unwrap()).0,
            PlayerId(1)
        );
    }

    #[rstest]
    #[case::yes(true, Next::Enter(0))]
    #[case::no(false, Next::Sibling)]
    fn the_answer_decides_whether_the_effects_are_entered(
        #[case] yes: bool,
        #[case] expected: Next,
    ) {
        let may = effect(r#"{"May":{"effects":[{"Draw":{}}]}}"#);
        let journal = vec![(ME, Choice::YesNo(yes))];
        assert_eq!(went(run_with(&game(2), journal, &may).unwrap()), expected);
    }

    #[rstest]
    #[case::the_first_says_yes(&[(1, true)], Some(Next::Enter(0)), None)]
    #[case::the_first_says_no_so_the_second_is_asked(&[(1, false)], None, Some(2))]
    #[case::the_second_says_yes(&[(1, false), (2, true)], Some(Next::Enter(0)), None)]
    #[case::all_say_no(&[(1, false), (2, false), (3, false)], Some(Next::Sibling), None)]
    #[case::the_first_says_no_the_second_no_the_third_is_asked(&[(1, false), (2, false)], None, Some(3))]
    fn several_players_are_asked_in_turn_order_until_one_says_yes(
        #[case] given: &[(usize, bool)],
        #[case] done: Option<Next>,
        #[case] asked: Option<usize>,
    ) {
        let may = effect(r#"{"May":{"who":"Opponents","effects":[{"Draw":{}}]}}"#);
        let journal = given
            .iter()
            .map(|(seat, yes)| (PlayerId::from_index(*seat), Choice::YesNo(*yes)))
            .collect();
        match (run_with(&game(4), journal, &may).unwrap(), done, asked) {
            (run @ Run::Done { .. }, Some(next), None) => assert_eq!(went(run), next),
            (run @ Run::Ask(_), None, Some(seat)) => {
                assert_eq!(question(run).0, PlayerId::from_index(seat));
            }
            (other, ..) => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn nobody_is_asked_when_nobody_is_left_to_decide() {
        // A target that was never chosen names nobody; the effects are skipped.
        let may = effect(r#"{"May":{"who":{"Target":0},"effects":[{"Draw":{}}]}}"#);
        assert_eq!(
            went(run_with(&game(2), vec![], &may).unwrap()),
            Next::Sibling
        );
    }

    /// Seat 0 holds `cards` cards and its Source `counters` charge counters; seat 1 holds nothing.
    fn holding(cards: usize, counters: u32) -> GameState {
        let mut setup = crate::fixtures::setup(
            vec![
                (0..cards)
                    .map(|n| creature(&format!("Card {n}"), 1, 1))
                    .collect(),
                Vec::new(),
            ],
            vec![vec![creature("Source", 1, 1)], Vec::new()],
        );
        setup.players[0].battlefield[0].counters.push((
            mtg_cards::value::CounterKind::Other("charge".into()),
            counters,
        ));
        GameState::from_setup(&setup).unwrap()
    }

    fn cost_then_if_you_do(cost: &str) -> Effect {
        effect(&format!(
            r#"{{"May":{{"effects":[{cost},{{"If":{{"condition":"Performed","then":[{{"Draw":{{}}}}]}}}}]}}}}"#
        ))
    }

    const REMOVE_TWO: &str =
        r#"{"RemoveCounters":{"from":"This","counter":{"Other":"charge"},"count":2}}"#;
    const DISCARD_TWO: &str = r#"{"Discard":{"count":2}}"#;
    const SACRIFICE_TWO: &str = r#"{"Sacrifice":{"filter":[{"Type":"Creature"}],"count":2}}"#;

    #[rstest]
    #[case::enough_counters(REMOVE_TWO, 0, 2, true)]
    #[case::too_few_counters(REMOVE_TWO, 0, 1, false)]
    #[case::enough_cards(DISCARD_TWO, 2, 0, true)]
    #[case::too_few_cards(DISCARD_TWO, 1, 0, false)]
    #[case::one_creature_of_two(SACRIFICE_TWO, 0, 0, false)]
    fn a_cost_before_if_you_do_is_offered_only_in_full(
        #[case] cost: &str,
        #[case] cards: usize,
        #[case] counters: u32,
        #[case] asked: bool,
    ) {
        let run = run_with(
            &holding(cards, counters),
            Vec::new(),
            &cost_then_if_you_do(cost),
        )
        .unwrap();
        if asked {
            assert_eq!(question(run).0, ME);
        } else {
            assert_eq!(went(run), Next::Sibling, "nobody is asked");
        }
    }

    #[test]
    fn counters_cant_be_removed_from_a_source_that_left_the_battlefield() {
        let mut setup =
            crate::fixtures::setup(vec![Vec::new(), Vec::new()], vec![Vec::new(), Vec::new()]);
        setup.players[0].graveyard.push(creature("Source", 1, 1));
        let game = GameState::from_setup(&setup).unwrap();
        let source = game.object(game.zone(Zone::Graveyard(ME))[0]).unwrap();
        let resolving = Resolving::begin(source.id());
        let cx = Cx {
            scope: Scope::announcing(&game, ME, source.reference()),
            resolving: &resolving,
        };
        let one = REMOVE_TWO.replace(r#","count":2"#, "");
        assert_eq!(
            went(run(&cx, &cost_then_if_you_do(&one)).unwrap()),
            Next::Sibling
        );
    }

    #[test]
    fn without_if_you_do_a_step_done_in_part_is_still_offered() {
        let run = run_with(
            &holding(1, 0),
            Vec::new(),
            &effect(&format!(r#"{{"May":{{"effects":[{DISCARD_TWO}]}}}}"#)),
        )
        .unwrap();
        assert_eq!(question(run).0, ME);
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        let error = run_with(&game(2), vec![], &effect(r#"{"Draw":{}}"#)).unwrap_err();
        assert_eq!(
            error,
            ResolveError::Invalid("the May primitive was given another effect".into())
        );
    }
}
