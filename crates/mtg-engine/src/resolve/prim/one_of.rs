//! `Effect::OneOf`: a player chooses one of several lists of effects as the effect resolves, and the step goes into it.

use mtg_cards::effect::Effect;
use mtg_cards::refs::Ref;

use super::an_opponent::one_chooser;
use super::w2d_villainous::w2d_option;
use super::wrong_effect;
use crate::characteristics::controller_of;
use crate::choose::{Questions, Stop};
use crate::resolve::{Cx, Next, ResolveError, Run};
use crate::zones::Zone;

/// The player the effect names (one opponent of the controller's choice for `Ref::Opponents`, else the first one still in
/// the game) chooses one of the options, a public choice labelled with the words of its effects, and the step goes into
/// it; nobody in the game to choose is no choice. An option the player can't carry out is not offered while another one
/// can be (CR 608.2d), so one left is taken unasked. A clock that runs out takes the first option, as for every question.
pub(super) fn run(cx: &Cx<'_>, effect: &Effect) -> Result<Run, ResolveError> {
    let Effect::OneOf { who, options } = effect else {
        return Err(wrong_effect("OneOf"));
    };
    Stop::settle(pick(cx, who, options))
}

/// The option taken by the player who chooses, entered.
fn pick(cx: &Cx<'_>, who: &Ref, options: &[Vec<Effect>]) -> Result<Run, Stop> {
    let mut questions = Questions::new(cx);
    let Some(player) = one_chooser(cx, &mut questions, who)? else {
        return Ok(Run::events(Vec::new()));
    };
    let mut offered = Vec::new();
    for (at, option) in options.iter().enumerate() {
        if possible(cx, option)? {
            offered.push(at);
        }
    }
    if offered.is_empty() {
        offered = (0..options.len()).collect();
    }
    let labels = offered
        .iter()
        .map(|at| {
            let fallback = format!("Option {}", at + 1);
            w2d_option(cx, player, &options[*at], &fallback)
        })
        .collect();
    let ways: Vec<&[Effect]> = offered.iter().map(|at| options[*at].as_slice()).collect();
    let labels = super::cl20_apart::told_apart(cx, player, labels, &ways);
    let picked = questions.w9b_option(player, labels, "Choose one.".to_owned())?;
    questions.end()?;
    Ok(Run::Done {
        events: Vec::new(),
        bound: Vec::new(),
        snapshots: Vec::new(),
        next: Next::Enter(offered.get(picked).copied().unwrap_or(0)),
    })
}

/// Whether an option does anything: one whose every effect is a discard by players with no cards in hand, a sacrifice by
/// players who control nothing it takes or the unlocking of a door by players without a locked one is impossible, and so is one that begins with a choice of objects
/// the controller must make among none ("reveal a card from your hand" with no cards in hand); any other effect is
/// possible.
pub(super) fn possible(cx: &Cx<'_>, effects: &[Effect]) -> Result<bool, ResolveError> {
    let state = cx.state();
    if let Some(Effect::Choose {
        who, from, count, ..
    }) = effects.first()
        && who.is_you()
        && count.fixed_min().is_some_and(|least| least > 0)
        && cx.scope.refs(from).is_ok_and(|found| found.is_empty())
    {
        return Ok(false);
    }
    for effect in effects {
        let doers = match effect {
            Effect::Discard { who, .. } => cx
                .scope
                .players(who)?
                .into_iter()
                .filter(|player| state.is_alive(*player))
                .any(|player| !state.zone(Zone::Hand(player)).is_empty()),
            Effect::Sacrifice { who, filter, .. } => {
                let matching = cx.scope.matching(filter)?;
                cx.scope
                    .players(who)?
                    .into_iter()
                    .filter(|player| state.is_alive(*player))
                    .any(|player| {
                        matching.iter().any(|permanent| {
                            state
                                .object(permanent.id)
                                .is_some_and(|object| object.zone() == Zone::Battlefield)
                                && controller_of(state, permanent.id) == Some(player)
                                && crate::prohibit::may_sacrifice(state, player, permanent.id)
                                && !crate::rules::ep24_spared_sacrifice(
                                    state,
                                    player,
                                    cx.controller(),
                                )
                        })
                    })
            }
            Effect::UnlockDoor { who } => cx
                .scope
                .players(who)?
                .into_iter()
                .filter(|player| state.is_alive(*player))
                .any(|player| !crate::dk1c5_rooms::dk1c5_locked(state, player).is_empty()),
            _ => true,
        };
        if doers {
            return Ok(true);
        }
    }
    Ok(effects.is_empty())
}

#[cfg(test)]
mod tests {
    //! Goal: a choice of lists asks the player it names between the options they can carry out in the words of their effects (all of them when none can be, CR 608.2d), takes the one left unasked, goes into the option chosen, asks nobody when that player has left, and refuses another effect by name.
    use mtg_core::ids::PlayerId;
    use rstest::rstest;

    use super::super::w2d_villainous::w2d_label;
    use super::*;
    use crate::choose::{Choice, ChoiceOption};
    use crate::decision::DecisionKind;
    use crate::fixtures::{creature, state};
    use crate::resolve::{Resolving, Scope};
    use crate::state::GameState;
    use crate::zones::Zone;

    const THREE: &str = r#"{"OneOf":{"who":"Opponents","options":[[{"Draw":{}}],[{"GainLife":{"amount":3}}],[{"LoseLife":{"amount":2}}]]}}"#;

    fn game() -> GameState {
        state(
            vec![vec![], vec![]],
            vec![vec![creature("Source", 1, 1)], vec![]],
        )
    }

    fn play(
        game: &GameState,
        journal: Vec<(PlayerId, Choice)>,
        json: &str,
    ) -> Result<Run, ResolveError> {
        let source = game.object(game.zone(Zone::Battlefield)[0]).unwrap();
        let resolving = Resolving {
            journal,
            ..Resolving::begin(source.id())
        };
        let cx = Cx {
            scope: Scope::announcing(game, PlayerId(0), source.reference()),
            resolving: &resolving,
        };
        run(&cx, &serde_json::from_str(json).unwrap())
    }

    #[test]
    fn the_named_player_is_asked_among_every_option() {
        let Run::Ask(decision) = play(&game(), Vec::new(), THREE).unwrap() else {
            panic!("a choice asks");
        };
        assert_eq!(decision.player, PlayerId(1));
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("the options are labels");
        };
        assert_eq!(
            options.options,
            [
                ChoiceOption::Label("Source's controller draws a card".to_owned()),
                ChoiceOption::Label("Source's controller gains 3 life".to_owned()),
                ChoiceOption::Label("Source's controller loses 2 life".to_owned())
            ]
        );
    }

    #[rstest]
    #[case::the_first(0)]
    #[case::the_second(1)]
    #[case::the_third(2)]
    fn the_option_chosen_is_entered(#[case] picked: usize) {
        let run = play(&game(), vec![(PlayerId(1), Choice::Option(picked))], THREE).unwrap();
        assert!(matches!(run, Run::Done { next: Next::Enter(n), .. } if n == picked));
    }

    /// Seat 1 discards a card or sacrifices a creature; `hand` and `creature` say what it holds.
    fn discard_or_sacrifice(hand: bool, creature_held: bool) -> GameState {
        state(
            vec![
                vec![],
                if hand {
                    vec![creature("Card", 1, 1)]
                } else {
                    vec![]
                },
            ],
            vec![
                vec![creature("Source", 1, 1)],
                if creature_held {
                    vec![creature("Bear", 2, 2)]
                } else {
                    vec![]
                },
            ],
        )
    }

    const DISCARD_OR_SACRIFICE: &str = r#"{"OneOf":{"who":"Opponents","options":[[{"Discard":{"who":"Opponents"}}],[{"Sacrifice":{"who":"Opponents","filter":[{"Type":"Creature"}]}}]]}}"#;

    #[rstest]
    #[case::both_possible(true, true, None)]
    #[case::no_card_to_discard(false, true, Some(1))]
    #[case::nothing_to_sacrifice(true, false, Some(0))]
    fn an_option_the_player_cant_carry_out_is_not_offered(
        #[case] hand: bool,
        #[case] held: bool,
        #[case] taken: Option<usize>,
    ) {
        let run = play(
            &discard_or_sacrifice(hand, held),
            Vec::new(),
            DISCARD_OR_SACRIFICE,
        )
        .unwrap();
        match taken {
            None => assert!(matches!(run, Run::Ask(_)), "both options are asked"),
            Some(option) => {
                assert!(matches!(run, Run::Done { next: Next::Enter(n), .. } if n == option));
            }
        }
    }

    #[test]
    fn with_no_option_possible_every_option_is_offered() {
        let Run::Ask(decision) = play(
            &discard_or_sacrifice(false, false),
            Vec::new(),
            DISCARD_OR_SACRIFICE,
        )
        .unwrap() else {
            panic!("the choice is asked");
        };
        let DecisionKind::ChooseOption(options) = decision.kind else {
            panic!("the options are labels");
        };
        assert_eq!(options.options.len(), 2);
    }

    #[rstest]
    #[case::a_bound_discard(r#"[{"Discard":{"as":"d1"}}]"#, "Discard a card")]
    #[case::the_defending_player_s_bound_discard(
        r#"[{"Discard":{"who":"Defending","as":"d2"}}]"#,
        "Defending player discards a card"
    )]
    #[case::a_bound_sacrifice(
        r#"[{"Sacrifice":{"filter":[],"as":"s1"}}]"#,
        "Sacrifice a permanent"
    )]
    fn an_option_is_labelled_in_the_words_of_its_effects_whatever_it_binds(
        #[case] json: &str,
        #[case] label: &str,
    ) {
        let effects: Vec<Effect> = serde_json::from_str(json).unwrap();
        assert_eq!(
            w2d_label(&effects, "Option 1"),
            ChoiceOption::Label(label.to_owned())
        );
    }

    #[test]
    fn another_effect_is_refused_by_name() {
        let error = play(&game(), Vec::new(), r#"{"Draw":{}}"#).unwrap_err();
        assert!(error.to_string().contains("OneOf"), "{error}");
    }
}
