//! Goal: equal triggers that wait together ask one question that names how many ask it, over yes or no, options, modes and targets, on the stack and on the way there; only triggers next to each other, of one player, from cards of one name and with the same rules count, and none whose yes costs life or a permanent; the first answer is taken for each of the others in its turn and for nothing else, a trigger whose target is gone or whose library ran out asks anew, and the log is that of the answers given one by one.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::effect::Effect;
use mtg_cards::refs::Targetable;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{
    ModeChoice, OptionChoice, Target, TargetChoice, TriggersChoice, YesNoChoice,
};
use mtg_engine::decision::{PayChoice, PriorityAction};
use mtg_engine::triggers::SameQuestion;
use mtg_engine::turn::Step;
use mtg_engine::{Answer, DecisionKind, Engine};
use mtg_testkit::cards::{forest, free_creature};
use mtg_testkit::trigger_cards::{aimed_at, artifact_with, trigger, when};
use mtg_testkit::{Scenario, ready};
use proptest::prelude::*;
use rstest::rstest;

/// An artifact called `name` that does `what` at its controller's upkeep.
fn shrine(name: &str, what: &str) -> Arc<CardDefinition> {
    let effects = |json: &str| serde_json::from_str::<Vec<Effect>>(json).unwrap();
    let plain = |json: &str| trigger(when::your_upkeep(), effects(json));
    let rule = match what {
        "may gain life" => plain(r#"[{"May":{"effects":[{"GainLife":{"amount":1}}]}}]"#),
        "may draw" => plain(r#"[{"May":{"effects":[{"Draw":{}}]}}]"#),
        "pay mana" => {
            plain(r#"[{"Pay":{"cost":"{1}","paid":[{"GainLife":{"amount":1}}],"unpaid":[]}}]"#)
        }
        "pay life" => {
            plain(r#"[{"Pay":{"cost":[{"PayLife":1}],"paid":[{"Draw":{}}],"unpaid":[]}}]"#)
        }
        "may lose life" => {
            plain(r#"[{"May":{"effects":[{"LoseLife":{"amount":1}},{"Draw":{}}]}}]"#)
        }
        "may sacrifice" => plain(
            r#"[{"May":{"effects":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}},{"Draw":{}}]}}]"#,
        ),
        "one of two" => plain(
            r#"[{"OneOf":{"options":[[{"GainLife":{"amount":1}}],[{"LoseLife":{"who":"Opponents","amount":1}}]]}}]"#,
        ),
        "drain" => aimed_at(
            plain(r#"[{"LoseLife":{"who":{"Target":0},"amount":1}}]"#),
            Targetable::Player,
        ),
        "destroy" => aimed_at(
            plain(r#"[{"Destroy":{"what":{"Target":0}}}]"#),
            serde_json::from_str(r#"{"Object":[{"Type":"Creature"}]}"#).unwrap(),
        ),
        other => panic!("no rule {other}"),
    };
    artifact_with(name, vec![rule])
}

/// Player 0 comes to the upkeep with these shrines, `lands` Forests, `cards` cards in the library and three creatures.
fn table(shrines: &[(&str, &str)], lands: usize, cards: usize) -> Engine {
    let mut mine: Vec<_> = shrines
        .iter()
        .map(|(name, what)| ready(shrine(name, what)))
        .collect();
    mine.extend((0..lands).map(|_| ready(forest())));
    mine.extend((0..3).map(|at| ready(free_creature(&format!("Bear {at}"), 2, 2))));
    let mut engine = Scenario::new(2)
        .at(2, 1, Step::End)
        .battlefield(0, mine)
        .library(0, (0..cards).map(|_| forest()))
        .library(1, (0..10).map(|_| forest()))
        .build()
        .unwrap();
    while engine.state().turn().step() != Step::Upkeep {
        engine
            .apply(Answer::Priority(PriorityAction::Pass))
            .unwrap();
    }
    engine
}

/// Answers what is no trigger's question: the order as offered, a pass, the automatic payment.
fn plain(engine: &Engine) -> Option<Answer> {
    match &engine.decision()?.kind {
        DecisionKind::Priority(_) => Some(Answer::Priority(PriorityAction::Pass)),
        DecisionKind::OrderTriggers(options) => Some(Answer::OrderTriggers(TriggersChoice(
            (0..options.triggers.len()).collect(),
        ))),
        DecisionKind::PayMana(_) => Some(Answer::PayMana(PayChoice::Auto)),
        _ => None,
    }
}

/// Whether the triggers of this upkeep are over.
fn over(engine: &Engine) -> bool {
    engine.state().turn().step() != Step::Upkeep || engine.decision().is_none()
}

/// Goes to the next question of a trigger; false when the upkeep is over.
fn to_question(engine: &mut Engine) -> bool {
    while !over(engine) {
        let Some(answer) = plain(engine) else {
            return true;
        };
        engine.apply(answer).unwrap();
    }
    false
}

/// The answer number `pick` to the pending question.
fn answer(engine: &Engine, pick: usize) -> Answer {
    match &engine.decision().unwrap().kind {
        DecisionKind::YesNo(options) => {
            Answer::YesNo(YesNoChoice(!options.only_no && pick.is_multiple_of(2)))
        }
        DecisionKind::ChooseOption(options) => {
            Answer::ChooseOption(OptionChoice(pick % options.options.len()))
        }
        DecisionKind::ChooseMode(options) => {
            Answer::ChooseMode(ModeChoice::Modes(vec![pick % options.modes.len()]))
        }
        DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(vec![
            options.legal[pick % options.legal.len()],
        ])),
        other => panic!("unexpected {other:?}"),
    }
}

/// Plays the upkeep with the answer `pick` given for all it stands for: how many times the player was asked, and
/// how many the group was said to hold each time.
fn play(engine: &mut Engine, pick: usize) -> Vec<Option<u32>> {
    let mut asked = Vec::new();
    let mut given: Option<(SameQuestion, Answer)> = None;
    while !over(engine) {
        if let Some((same, answer)) = &given
            && same.takes(engine, answer)
        {
            assert!(same.stands(engine));
            let answer = answer.clone();
            engine.apply(answer).unwrap();
            continue;
        }
        if let Some(answer) = plain(engine) {
            engine.apply(answer).unwrap();
            continue;
        }
        let same = engine.same_question();
        asked.push(same.as_ref().map(SameQuestion::times));
        let answer = answer(engine, pick);
        given = same.map(|same| (same, answer.clone()));
        engine.apply(answer).unwrap();
    }
    if let Some((same, _)) = given {
        assert!(!same.stands(engine), "no trigger of the group is left");
    }
    asked
}

/// `count` shrines of one name.
fn alike(what: &'static str, count: usize) -> Vec<(&'static str, &'static str)> {
    vec![("Shrine", what); count]
}

#[rstest]
#[case::a_yes("may gain life", 0)]
#[case::a_no("may gain life", 1)]
#[case::a_card("may draw", 0)]
#[case::a_payment("pay mana", 0)]
#[case::an_option("one of two", 0)]
#[case::the_other_option("one of two", 1)]
#[case::a_target("drain", 0)]
#[case::another_target("drain", 1)]
fn one_answer_stands_for_all_and_reaches_the_state_of_the_single_answers(
    #[case] what: &'static str,
    #[case] pick: usize,
    #[values(2, 5, 12)] count: usize,
) {
    let mut engine = table(&alike(what, count), 12, 20);
    let mut single = table(&alike(what, count), 12, 20);
    assert_eq!(
        play(&mut engine, pick),
        [Some(u32::try_from(count).unwrap())]
    );
    let mut times = 0;
    while to_question(&mut single) {
        times += 1;
        let answer = answer(&single, pick);
        single.apply(answer).unwrap();
    }
    assert_eq!(times, count, "each trigger asks for itself");
    assert_eq!(engine.events(), single.events());
}

#[rstest]
#[case::one_alone(&[("A", "may gain life")], &[None])]
#[case::two_names(&[("A", "may gain life"), ("B", "may gain life")], &[None, None])]
#[case::other_rules(&[("A", "may gain life"), ("A", "may draw")], &[None, None])]
#[case::one_between(
    &[("A", "may gain life"), ("B", "may gain life"), ("A", "may gain life")],
    &[None, None, None]
)]
#[case::two_groups(
    &[("A", "may gain life"), ("A", "may gain life"), ("B", "may draw"), ("B", "may draw"), ("B", "may draw")],
    &[Some(3), Some(2)]
)]
#[case::targets_are_chosen_on_the_way_to_the_stack(
    &[("A", "drain"), ("A", "drain"), ("B", "drain"), ("B", "drain"), ("B", "drain")],
    &[Some(2), Some(3)]
)]
#[case::life_is_paid_one_by_one(&[("A", "pay life"), ("A", "pay life")], &[None, None])]
#[case::life_is_lost_one_by_one(&[("A", "may lose life"), ("A", "may lose life")], &[None, None])]
fn only_equal_triggers_next_to_each_other_are_a_group(
    #[case] shrines: &[(&str, &str)],
    #[case] asked: &[Option<u32>],
) {
    assert_eq!(play(&mut table(shrines, 0, 20), 0), asked);
}

#[test]
fn a_sacrifice_is_asked_one_by_one() {
    let mut engine = table(&alike("may sacrifice", 3), 0, 20);
    assert!(to_question(&mut engine));
    assert_eq!(engine.same_question(), None);
}

/// The first card that cannot be drawn is asked for: the group's yes was given while there were cards.
#[test]
fn an_empty_library_asks_anew() {
    let mut engine = table(&alike("may draw", 5), 0, 2);
    assert!(to_question(&mut engine));
    let same = engine.same_question().unwrap();
    let yes = Answer::YesNo(YesNoChoice(true));
    engine.apply(yes.clone()).unwrap();
    assert!(to_question(&mut engine));
    assert!(same.takes(&engine, &yes));
    engine.apply(yes.clone()).unwrap();
    assert!(to_question(&mut engine));
    assert!(!same.takes(&engine, &yes), "no card is left");
    assert!(same.stands(&engine));
}

/// A creature that left between the choices is no target any more: the trigger asks.
#[test]
fn a_target_that_is_gone_is_asked_for_anew() {
    let mut engine = table(&alike("destroy", 3), 0, 5);
    assert!(to_question(&mut engine));
    let same = engine.same_question().unwrap();
    let first = answer(&engine, 0);
    let gone = Answer::ChooseTargets(TargetChoice::Targets(vec![Target::Player(PlayerId(1))]));
    engine.apply(first.clone()).unwrap();
    assert!(same.takes(&engine, &first));
    assert!(!same.takes(&engine, &gone));
    assert!(!same.takes(&engine, &Answer::ChooseTargets(TargetChoice::Remove)));
}

/// The answer is the group's alone: no other question takes it.
#[test]
fn a_later_group_is_asked_for_itself() {
    let shrines = [
        ("A", "may gain life"),
        ("A", "may gain life"),
        ("B", "may gain life"),
        ("B", "may gain life"),
    ];
    let mut engine = table(&shrines, 0, 5);
    let yes = Answer::YesNo(YesNoChoice(true));
    assert!(to_question(&mut engine));
    let first = engine.same_question().unwrap();
    for _ in 0..2 {
        assert!(to_question(&mut engine));
        engine.apply(yes.clone()).unwrap();
    }
    assert!(to_question(&mut engine));
    assert!(!first.takes(&engine, &yes));
    assert!(!first.stands(&engine));
    assert_eq!(engine.same_question().unwrap().times(), 2);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Whatever stands on the table, the groups add up to the triggers, and the log is that of single answers.
    #[test]
    fn groups_hold_every_trigger_once(
        picks in prop::collection::vec((0_usize..2, 0_usize..5), 1..9),
        pick in 0_usize..4,
    ) {
        let names = ["A", "B"];
        let rules = ["may gain life", "may draw", "drain", "one of two", "pay mana"];
        let shrines: Vec<_> = picks.iter().map(|(name, rule)| (names[*name], rules[*rule])).collect();
        let mut engine = table(&shrines, 9, 30);
        let mut single = table(&shrines, 9, 30);
        let asked = play(&mut engine, pick);
        let held: u32 = asked.iter().map(|times| times.unwrap_or(1)).sum();
        prop_assert_eq!(held as usize, shrines.len());
        while to_question(&mut single) {
            let answer = answer(&single, pick);
            single.apply(answer).unwrap();
        }
        prop_assert_eq!(engine.events(), single.events());
    }
}
