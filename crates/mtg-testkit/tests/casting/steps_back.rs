//! Goal: a step back in an announcement (`Answer::Back`) changes nothing but the question asked: for casts and activations of every kind (faces, ways, modes, optional and repeated costs, cards for a cost, X, targets, divisions) under seeded answers, going back to any step and giving the same answers ends in the same log, state and steps as never having gone back, and giving other answers ends as if only those were given; it writes no event, only the seat that announces is told its steps, and it is refused where nothing is announced, for a choice something random or hidden (a die, a card drawn, a target the game chose) or another seat's answer came after, and past the last answer.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::choose::{
    CardsChoice, ChoiceOption, CostsChoice, DivideChoice, ModeChoice, NumberChoice, TargetChoice,
};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::error::IllegalAnswer;
use mtg_engine::manual::ManualAction;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, EngineError, StepChoice};
use mtg_testkit::bot::RandomBot;
use mtg_testkit::{Driver, Scenario};
use rstest::rstest;

const ME: PlayerId = PlayerId(0);

/// How a play begins.
#[derive(Debug, Clone, Copy)]
enum Play {
    /// Cast from the hand.
    Cast(&'static str),
    /// Activated on the battlefield: the card and the place of the ability.
    Activate(&'static str, usize),
}

/// A table of `seats` where seat 0 has mana of every colour, creatures and cards to give up, and `play` begun.
fn begun(play: Play, seats: usize) -> Engine {
    let (Play::Cast(name) | Play::Activate(name, _)) = play;
    let mut hand = vec![
        "Lightning Bolt",
        "Reality Shift",
        "Force of Negation",
        "Swords to Plowshares",
    ];
    let mut own = vec!["Grizzly Bears", "Llanowar Elves", "Serra Angel", "Sol Ring"];
    for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
        own.extend([land; 4]);
    }
    match play {
        Play::Cast(_) => hand.push(name),
        Play::Activate(..) => own.push(name),
    }
    let mut scenario = Scenario::new(seats)
        .seed(7)
        .at(4, 0, Step::Main1)
        .hand_named(0, hand)
        .battlefield_named(0, own)
        .graveyard_named(0, ["Lightning Bolt", "Llanowar Elves"])
        .library_named(0, ["Forest"; 12]);
    for seat in 1..seats {
        scenario = scenario
            .battlefield_named(seat, ["Grizzly Bears", "Serra Angel", "Sol Ring", "Island"])
            .library_named(seat, ["Forest"; 12]);
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    match play {
        Play::Cast(name) => driver.begin_cast(name).unwrap(),
        Play::Activate(name, ability) => {
            driver.begin_ability(name, ability).unwrap();
        }
    }
    driver.engine().clone()
}

/// Whether `answer` backs out instead of choosing.
fn backs_out(answer: &Answer) -> bool {
    match answer {
        Answer::Undo
        | Answer::ChooseTargets(TargetChoice::Cancel)
        | Answer::ChooseMode(ModeChoice::Cancel)
        | Answer::ChooseNumber(NumberChoice::Cancel)
        | Answer::ChooseCosts(CostsChoice::Cancel)
        | Answer::DivideAmount(DivideChoice::Cancel) => true,
        Answer::ChooseCards(CardsChoice(cards)) => cards.is_empty(),
        _ => false,
    }
}

/// A legal answer of `bot` that goes on with the announcement; `None` when it finds none.
fn goes_on(engine: &Engine, bot: &mut RandomBot) -> Option<Answer> {
    let decision = engine.decision()?;
    (0..64)
        .map(|_| bot.choose(decision))
        .find(|answer| !backs_out(answer) && engine.clone().apply(answer.clone()).is_ok())
}

/// The questions of an announcement, answered one after another.
struct Walk {
    /// The engine at each question but the last, with the answer given there.
    walked: Vec<(Engine, Answer)>,
    /// The engine at the last question: the payment, or the one whose answer ends an announcement that costs no mana.
    end: Engine,
    /// The answer to the last question.
    last: Answer,
}

/// The announcement `engine` has begun, answered by `bot` and paid automatically.
fn walk(mut engine: Engine, bot: &mut RandomBot) -> Walk {
    let mut walked = Vec::new();
    loop {
        let answer = if matches!(engine.decision().unwrap().kind, DecisionKind::PayMana(_)) {
            Answer::PayMana(PayChoice::Auto)
        } else {
            goes_on(&engine, bot).expect("an answer that goes on")
        };
        let mut next = engine.clone();
        next.apply(answer.clone()).unwrap();
        if !next.announcing() || walked.len() > 30 {
            return Walk {
                walked,
                end: engine,
                last: answer,
            };
        }
        walked.push((std::mem::replace(&mut engine, next), answer));
    }
}

/// What the seat that announces and the table can tell of `engine`.
fn told(engine: &Engine) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        engine.decision().cloned(),
        engine.announced_steps(ME),
        engine.events().to_vec(),
        engine.state_hash(),
    )
}

/// Ends the announcement with `last` and passes until it has resolved, answering as the seats' passive answers do.
fn finished(mut engine: Engine, last: &Answer) -> impl PartialEq + std::fmt::Debug + use<> {
    engine.apply(last.clone()).unwrap();
    for _ in 0..12 {
        let Some(decision) = engine.decision() else {
            break;
        };
        let answer = Driver::passive_answer(decision);
        if engine.apply(answer).is_err() {
            break;
        }
    }
    (engine.events().to_vec(), engine.state_hash())
}

fn back(n: usize) -> Answer {
    Answer::Back(u32::try_from(n).unwrap())
}

#[rstest]
#[case::one_target(Play::Cast("Lightning Bolt"), 1)]
#[case::a_way(Play::Cast("Cyclonic Rift"), 1)]
#[case::a_way_with_a_card(Play::Cast("Solitude"), 1)]
#[case::faces(Play::Cast("Bonecrusher Giant"), 1)]
#[case::split_faces(Play::Cast("Fire // Ice"), 2)]
#[case::two_modes_and_targets(Play::Cast("Kolaghan's Command"), 2)]
#[case::four_modes_of_two(Play::Cast("Austere Command"), 1)]
#[case::kicker_and_a_target(Play::Cast("Rite of Replication"), 2)]
#[case::kicker_that_changes_the_target(Play::Cast("Bloodchief's Thirst"), 2)]
#[case::buyback_or_kicker(Play::Cast("Into the Roil"), 2)]
#[case::a_repeated_kicker(Play::Cast("Everflowing Chalice"), 1)]
#[case::x_and_as_many_targets(Play::Cast("Curse of the Swine"), 2)]
#[case::x_and_targets(Play::Cast("Fireball"), 2)]
#[case::x_and_a_division(Play::Cast("Crackle with Power"), 2)]
#[case::a_division(Play::Cast("Forked Bolt"), 1)]
#[case::three_shared(Play::Cast("Arc Lightning"), 1)]
#[case::a_sacrifice(Play::Cast("Village Rites"), 1)]
#[case::one_of_two_sacrifices(Play::Cast("Deadly Dispute"), 1)]
#[case::entwine(Play::Cast("Tooth and Nail"), 1)]
#[case::splice_offered(Play::Cast("Glacial Ray"), 1)]
#[case::an_x_creature(Play::Cast("Walking Ballista"), 1)]
#[case::a_sacrifice_ability(Play::Activate("Goblin Bombardment", 0), 1)]
#[case::life_a_sacrifice_and_a_target(Play::Activate("Yawgmoth, Thran Physician", 1), 1)]
fn going_back_to_any_step_and_giving_the_same_answers_changes_nothing(
    #[case] play: Play,
    #[case] fewest: usize,
    #[values(2, 4)] seats: usize,
) {
    let start = begun(play, seats);
    let mut most = 0;
    for seed in 0..12 {
        let mut bot = RandomBot::new(seed, 0);
        let Walk { walked, end, last } = walk(start.clone(), &mut bot);
        most = most.max(walked.len());
        let paid = finished(end.clone(), &last);
        let steps = end.announced_steps(ME);
        let offered: Vec<_> = steps.iter().map(|step| step.back).collect();
        let every: Vec<_> = (0..walked.len()).map(|n| u32::try_from(n).ok()).collect();
        assert_eq!(
            offered, every,
            "{play:?} seed {seed}: every step has its way back"
        );
        for seat in 1..=seats {
            assert_eq!(end.announced_steps(PlayerId::from_index(seat)), []);
        }
        for n in 0..=walked.len() {
            let mut again = end.clone();
            let events = again.apply(back(n)).unwrap();
            assert!(events.is_empty(), "a step back writes nothing");
            let there = walked.get(n).map_or(&end, |(there, _)| there);
            assert_eq!(
                told(&again),
                told(there),
                "{play:?} seed {seed} back to {n}"
            );
            // Back from the middle, and twice over.
            for (_, answer) in &walked[n..] {
                again.apply(answer.clone()).unwrap();
                let at = again.announced_steps(ME).len();
                again.apply(back(at)).unwrap();
            }
            assert_eq!(
                told(&again),
                told(&end),
                "{play:?} seed {seed} by way of {n}"
            );
            assert_eq!(
                finished(again, &last),
                paid,
                "{play:?} seed {seed} by way of {n}"
            );
        }
    }
    assert!(most >= fewest, "{play:?} asked {most} questions at most");
}

#[rstest]
#[case::modes_and_targets(Play::Cast("Kolaghan's Command"))]
#[case::kicker(Play::Cast("Bloodchief's Thirst"))]
#[case::x(Play::Cast("Curse of the Swine"))]
#[case::a_division(Play::Cast("Crackle with Power"))]
#[case::a_way(Play::Cast("Cyclonic Rift"))]
#[case::cards(Play::Cast("Solitude"))]
fn other_answers_after_a_step_back_end_as_if_only_they_were_given(#[case] play: Play) {
    let start = begun(play, 3);
    for seed in 0..20 {
        let Walk { walked, end, .. } = walk(start.clone(), &mut RandomBot::new(seed, 0));
        for (n, asked) in walked.iter().enumerate() {
            let mut turned = end.clone();
            turned.apply(back(n)).unwrap();
            let bot = RandomBot::new(seed + 100, 1);
            let one = walk(turned, &mut bot.clone()).end;
            let other = walk(asked.0.clone(), &mut bot.clone()).end;
            assert_eq!(told(&one), told(&other), "{play:?} seed {seed} from {n}");
        }
    }
}

#[test]
fn a_step_back_is_refused_where_nothing_is_announced_and_past_the_last_answer() {
    let refused = |engine: &mut Engine, n: usize| {
        let before = told(engine);
        assert_eq!(
            engine.apply(back(n)).unwrap_err(),
            EngineError::Illegal(IllegalAnswer::NotOffered("a step back"))
        );
        assert_eq!(told(engine), before);
    };
    let mut engine = begun(Play::Cast("Lightning Bolt"), 2);
    refused(&mut engine, 1);
    engine.apply(back(0)).unwrap();
    engine.apply(Answer::Undo).unwrap();
    assert!(!engine.announcing());
    refused(&mut engine, 0);
}

/// Casts `name` with `source` on the battlefield, whose mana ability `ability` is activated at the payment.
fn paying_with(name: &str, source: &str) -> Engine {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(4, 0, Step::Main1)
            .hand_named(0, [name])
            .battlefield_named(0, ["Mountain", "Swamp", "Forest", "Forest", source])
            .battlefield_named(1, ["Grizzly Bears", "Serra Angel"])
            .library_named(0, ["Forest"; 8]),
    )
    .unwrap();
    driver.begin_cast(name).unwrap();
    let mut bot = RandomBot::new(3, 0);
    walk(driver.engine().clone(), &mut bot).end
}

#[test]
fn a_die_rolled_for_mana_ends_the_way_back_but_not_the_way_out() {
    let mut engine = paying_with("Kolaghan's Command", "Vexing Puzzlebox");
    let steps = engine.announced_steps(ME);
    assert!(
        steps.len() >= 2 && steps.iter().all(|step| step.back.is_some()),
        "{steps:?}"
    );
    let DecisionKind::PayMana(options) = &engine.decision().unwrap().kind else {
        panic!("the payment was expected");
    };
    let roll = options.announced[0];
    engine
        .apply(Answer::PayMana(PayChoice::Activate(roll)))
        .unwrap();
    let mut bot = RandomBot::new(1, 0);
    while !matches!(engine.decision().unwrap().kind, DecisionKind::PayMana(_)) {
        let answer = bot.choose(engine.decision().unwrap());
        engine.apply(answer).unwrap();
    }
    let shown = engine.announced_steps(ME);
    assert_eq!(shown.len(), steps.len(), "what was chosen stays in sight");
    assert!(shown.iter().all(|step| step.back.is_none()), "{shown:?}");
    for n in 0..shown.len() {
        assert!(engine.apply(back(n)).is_err(), "back to {n}");
    }
    assert!(engine.decision().unwrap().kind.can_undo());
    engine.apply(back(shown.len())).unwrap();
    engine.apply(Answer::Undo).unwrap();
    assert!(!engine.announcing());
}

#[rstest]
#[case::a_card_drawn(ManualAction::Draw { count: 1 })]
#[case::a_library_searched(ManualAction::Search {})]
#[case::anything_by_hand(ManualAction::Life { player: PlayerId(1), delta: 2 })]
fn a_manual_action_ends_the_way_back_to_the_answers_before_it(#[case] action: ManualAction) {
    let start = begun(Play::Cast("Kolaghan's Command"), 2);
    let walked = walk(start, &mut RandomBot::new(5, 0)).walked;
    let (mut engine, answer) = walked.last().unwrap().clone();
    engine.manual(PlayerId(1), &action).unwrap();
    engine.apply(answer).unwrap();
    let ways: Vec<bool> = engine
        .announced_steps(ME)
        .iter()
        .map(|step| step.back.is_some())
        .collect();
    let (last, before) = ways.split_last().unwrap();
    assert!(*last, "the answer after it may be given again");
    assert!(
        !before.is_empty() && before.iter().all(|way| !way),
        "{ways:?}"
    );
}

#[test]
fn each_step_says_what_was_chosen_in_the_words_of_its_question() {
    let chosen = |play: Play, seed: u64| -> Vec<StepChoice> {
        let end = walk(begun(play, 2), &mut RandomBot::new(seed, 0)).end;
        end.announced_steps(ME)
            .into_iter()
            .map(|step| step.chose)
            .collect()
    };
    for seed in 0..6 {
        let command = chosen(Play::Cast("Kolaghan's Command"), seed);
        assert!(
            matches!(&command[0], StepChoice::Modes(modes) if modes.len() == 2 && modes.iter().all(|mode| !mode.is_empty())),
            "{command:?}"
        );
        let rift = chosen(Play::Cast("Cyclonic Rift"), seed);
        assert!(
            matches!(&rift[0], StepChoice::Option(ChoiceOption::Label(way)) if !way.is_empty()),
            "{rift:?}"
        );
        let swine = chosen(Play::Cast("Curse of the Swine"), seed);
        assert!(matches!(swine[0], StepChoice::X(_)), "{swine:?}");
        let chalice = chosen(Play::Cast("Everflowing Chalice"), seed);
        assert!(
            matches!(&chalice[0], StepChoice::Times { cost, .. } if cost.contains("Multikicker")),
            "{chalice:?}"
        );
        let rites = chosen(Play::Cast("Village Rites"), seed);
        assert!(
            matches!(&rites[0], StepChoice::Cards { cards, text } if cards.len() == 1 && text.starts_with("Sacrifice")),
            "{rites:?}"
        );
    }
}
