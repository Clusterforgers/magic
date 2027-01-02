//! Goal: what belongs together is one question and one answer that reaches the states and the log of the single answers: targets with their shares (CR 601.2c, 601.2d), the types of several mana, and the same choice about each of several cards (CR 608.2d), and a question with the one its answer leads to (how much to pay, which cards a may takes, the targets X counts after the X of CR 601.2b, the cards that pay a cost any number of times, the places of the cards a search finds, the targets of several kinds of CR 601.2c, the target of a mode or a way to cast, the card a cost takes and a target no such card can be); every illegal share, count or answer is refused and changes nothing; a question whose answer shows something or asks something more stands alone; and a log that was stored with the single answers loads and plays on.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{
    CardsChoice, CostsChoice, DivideChoice, ModeChoice, NumberChoice, OptionChoice, Target,
    TargetChoice, TargetOptions, YesNoChoice,
};
use mtg_engine::decision::DecisionKind;
use mtg_engine::error::IllegalAnswer;
use mtg_engine::resolve::{AsOne, Then};
use mtg_engine::turn::Step;
use mtg_engine::{Answer, Engine, EngineError, Event, StepChoice};
use mtg_testkit::bot::RandomBot;
use mtg_testkit::cards::{creature, forest, free_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::{Scenario, ready};
use proptest::prelude::*;
use rstest::rstest;

use crate::common::pid;

/// A free sorcery that runs `effects`.
fn sorcery(name: &str, effects: &str) -> Arc<CardDefinition> {
    let ability = format!(r#"{{"Spell":{{"effects":{effects}}}}}"#);
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(ManaCost::parse("{0}").unwrap())
            .with_rules(serde_json::from_str(&ability).unwrap()),
    )
}

/// `effects` done for each creature its caster controls, bound to `each`.
fn for_each(name: &str, effects: &str) -> Arc<CardDefinition> {
    sorcery(
        name,
        &format!(
            r#"[{{"RepeatEach":{{"over":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}},"as":"each","effects":{effects}}}}}]"#
        ),
    )
}

/// A free sorcery that destroys a target `what` for the additional cost `cost`.
fn costing(name: &str, cost: &str, what: &str) -> Arc<CardDefinition> {
    let extra = format!(r#"{{"AdditionalCost":{{"cost":{cost},"required":true}}}}"#);
    let ability = format!(
        r#"{{"Spell":{{"targets":[{{"what":{{"Object":{what}}},"bounds":{{"min":1,"max":1}}}}],"effects":[{{"Destroy":{{"what":{{"Target":0}}}}}}]}}}}"#
    );
    Arc::new(
        CardDefinition::new(name)
            .with_type(CardType::Sorcery)
            .with_mana_cost(ManaCost::parse("{0}").unwrap())
            .with_rules(serde_json::from_str(&extra).unwrap())
            .with_rules(serde_json::from_str(&ability).unwrap()),
    )
}

/// The tables whose questions belong together, each named by the card seat 0 plays or controls.
fn asking_card(name: &str) -> Arc<CardDefinition> {
    match name {
        "Pay or Sacrifice" => for_each(
            name,
            r#"[{"Pay":{"cost":[{"PayLife":4}],"unpaid":[{"Sacrifice":{"filter":[{"Is":{"Bound":"each"}}]}}]}}]"#,
        ),
        "May Tap" => for_each(
            name,
            r#"[{"May":{"effects":[{"Tap":{"what":{"Bound":"each"}}}]}}]"#,
        ),
        "Top or Bottom" => for_each(
            name,
            r#"[{"OneOf":{"options":[[{"Move":{"what":{"Bound":"each"},"to":{"Library":{"place":"Top"}}}}],[{"Move":{"what":{"Bound":"each"},"to":{"Library":{"place":"Bottom"}}}}]]}}]"#,
        ),
        "Any Combination" => sorcery(
            name,
            r#"[{"AddMana":{"mana":{"AnyCombination":{"count":4}}}}]"#,
        ),
        "May Sacrifice" => sorcery(
            name,
            r#"[{"May":{"effects":[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}]}},{"Draw":{}}]"#,
        ),
        "Two or Life" => sorcery(
            name,
            r#"[{"Pay":{"cost":[{"ReturnToHand":{"filter":[{"Type":"Land"}],"count":2}}],"unpaid":[{"LoseLife":{"amount":3}}]}}]"#,
        ),
        "May Search" => sorcery(
            name,
            r#"[{"May":{"effects":[{"Search":{"filter":[{"Type":"Land"}],"as":"found"}},{"Move":{"what":{"Bound":"found"},"to":"Hand"}},{"Shuffle":{}}]}}]"#,
        ),
        "May Draw" => for_each(name, r#"[{"May":{"effects":[{"Draw":{}}]}}]"#),
        "Pay Mana" => for_each(
            name,
            r#"[{"Pay":{"cost":"{1}","unpaid":[{"Destroy":{"what":{"Bound":"each"}}}]}}]"#,
        ),
        "Each Pays" => for_each(
            name,
            r#"[{"Pay":{"who":"EachPlayer","cost":[{"PayLife":1}],"unpaid":[{"Destroy":{"what":{"Bound":"each"}}}]}}]"#,
        ),
        "Tap and Lose" => for_each(
            name,
            r#"[{"May":{"effects":[{"Tap":{"what":{"Bound":"each"}}}]}},{"LoseLife":{"amount":1}}]"#,
        ),
        "Discard to Destroy" => costing(
            name,
            r#"[{"Discard":{"filter":[],"count":1}}]"#,
            r#"[{"Type":"Creature"}]"#,
        ),
        "Sacrifice to Destroy" => costing(
            name,
            r#"[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}]"#,
            r#"[{"Type":"Creature"},{"ControlledBy":"Opponents"}]"#,
        ),
        "Sacrifice to Destroy Any" => costing(
            name,
            r#"[{"Sacrifice":{"filter":[{"Type":"Creature"}]}}]"#,
            r#"[{"Type":"Creature"}]"#,
        ),
        printed => card(printed).unwrap(),
    }
}

/// Seat 0 holds the card (and controls it when it is an enchantment), with mana for it and three creatures; seat 1
/// has two more.
fn table(name: &str, seed: u64) -> Engine {
    let asking = asking_card(name);
    let lies = name == "Sylvan Library";
    let mut mine: Vec<_> = (0..3)
        .map(|at| ready(free_creature(&format!("Mine {at}"), 1, 2)))
        .collect();
    mine.extend(
        ["Forest", "Mountain", "Swamp", "Island"]
            .iter()
            .flat_map(|land| std::iter::repeat_n(*land, 4))
            .map(|land| ready(card(land).unwrap())),
    );
    let more: &[&str] = match name {
        // One of each kind it destroys.
        "Decimate" => &["Sol Ring", "Propaganda"],
        "Seeds of Strength" => &["Plains"],
        _ => &[],
    };
    mine.extend(more.iter().map(|kind| ready(card(kind).unwrap())));
    if lies {
        mine.push(ready(Arc::clone(&asking)));
    }
    // Cards of its color pay for a March.
    let color = match name {
        "March of Swirling Mist" => Some(Color::Blue),
        "March of Wretched Sorrow" => Some(Color::Black),
        _ => None,
    };
    let mut hand = if lies { Vec::new() } else { vec![asking] };
    hand.extend(
        color.iter().flat_map(|color| {
            (0..3).map(|at| creature(&format!("Spare {at}"), 9, &[*color], 1, 1))
        }),
    );
    if name == "Discard to Destroy" {
        hand.extend((0..3).map(|at| free_creature(&format!("Spare {at}"), 1, 1)));
    }
    Scenario::new(2)
        .seed(seed)
        .at(2, 0, if lies { Step::Upkeep } else { Step::Main1 })
        .hand(0, hand)
        .battlefield(0, mine)
        .battlefield(
            1,
            (0..2).map(|at| ready(free_creature(&format!("Theirs {at}"), 1, 2))),
        )
        .library(
            0,
            (0..12).map(|at| match (name, at % 2) {
                // A search for basic lands needs some to find.
                ("Cultivate" | "Peregrination", 0) => forest(),
                _ => free_creature(&format!("Card {at}"), 1, 1),
            }),
        )
        .library(1, (0..12).map(|_| forest()))
        .build()
        .unwrap()
}

/// Numbers from a list of bytes, over and over.
struct Picks<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Picks<'_> {
    fn below(&mut self, n: usize) -> usize {
        let byte = self.bytes[self.at % self.bytes.len()];
        self.at += 1;
        usize::from(byte) % n.max(1)
    }
}

/// `total` shared among `targets`, one for each and the rest as `picks` has it.
fn shares_of(targets: &[Target], total: u32, picks: &mut Picks<'_>) -> Vec<(Target, u32)> {
    let mut shares: Vec<(Target, u32)> = targets.iter().map(|target| (*target, 1)).collect();
    for _ in shares.len()..total as usize {
        let at = picks.below(shares.len());
        shares[at].1 += 1;
    }
    shares
}

/// `count` of `all`, each once.
fn some_of<T: Clone>(all: &[T], count: usize, picks: &mut Picks<'_>) -> Vec<T> {
    let mut left = all.to_vec();
    (0..count)
        .map(|_| left.remove(picks.below(left.len())))
        .collect()
}

/// An answer to `kind` and, where it leads to `then`, the answer to that.
fn leading_to(then: &Then, kind: &DecisionKind, picks: &mut Picks<'_>) -> Vec<Answer> {
    let number = |n: u32| Answer::ChooseNumber(NumberChoice::Number(n));
    match (then, kind) {
        (Then::Number(options), DecisionKind::YesNo(_)) => {
            if picks.below(4) == 0 {
                return vec![Answer::YesNo(YesNoChoice(false))];
            }
            let span = options.max.unwrap() - options.min + 1;
            let paid = options.min + u32::try_from(picks.below(span as usize)).unwrap();
            vec![Answer::YesNo(YesNoChoice(true)), number(paid)]
        }
        (Then::Cards(options), DecisionKind::YesNo(_)) => {
            if picks.below(4) == 0 {
                return vec![Answer::YesNo(YesNoChoice(false))];
            }
            let least = options.min as usize;
            let count = least + picks.below(options.max as usize - least + 1);
            let cards = some_of(&options.from, count, picks);
            vec![
                Answer::YesNo(YesNoChoice(true)),
                Answer::ChooseCards(CardsChoice(cards)),
            ]
        }
        (Then::Targets(options), DecisionKind::ChooseNumber(_)) => {
            let x = options.min as usize + picks.below((options.max - options.min + 1) as usize);
            let targets = some_of(&options.legal, x, picks);
            let mut answers = vec![number(u32::try_from(x).unwrap())];
            if x > 0 {
                answers.push(Answer::ChooseTargets(TargetChoice::Targets(targets)));
            }
            answers
        }
        (Then::Cards(options), DecisionKind::ChooseNumber(_)) => {
            let least = options.min as usize;
            let times = least + picks.below(options.max as usize - least + 1);
            let mut answers = vec![number(u32::try_from(times).unwrap())];
            if times > 0 {
                let cards = some_of(&options.from, times, picks);
                answers.push(Answer::ChooseCards(CardsChoice(cards)));
            }
            answers
        }
        (Then::Split(first), DecisionKind::ChooseCards(options)) => {
            let count = picks.below(options.max as usize + 1);
            let found = some_of(&options.from, count, picks);
            let kept = some_of(&found, count.min(*first as usize), picks);
            let mut answers = vec![Answer::ChooseCards(CardsChoice(found))];
            if count > *first as usize {
                answers.push(Answer::ChooseCards(CardsChoice(kept)));
            }
            answers
        }
        (Then::Others(later), DecisionKind::ChooseTargets(options)) => {
            let mut taken: Vec<Vec<Target>> = Vec::new();
            let all = std::iter::once((options, &[][..]))
                .chain(later.iter().map(|one| (&one.options, one.apart.as_slice())));
            for (options, apart) in all {
                let open: Vec<Target> = (options.legal.iter().copied())
                    .filter(|target| !apart.iter().any(|at| taken[*at as usize].contains(target)))
                    .collect();
                let least = options.min as usize;
                let most = (options.max as usize).min(open.len());
                let count = least + picks.below(most.saturating_sub(least) + 1);
                taken.push(some_of(&open, count.min(open.len()), picks));
            }
            taken
                .into_iter()
                .map(|targets| Answer::ChooseTargets(TargetChoice::Targets(targets)))
                .collect()
        }
        (Then::Target(target), DecisionKind::ChooseCards(options)) => vec![
            Answer::ChooseCards(CardsChoice(some_of(&options.from, 1, picks))),
            Answer::ChooseTargets(TargetChoice::Targets(some_of(&target.legal, 1, picks))),
        ],
        (Then::Choices(all), _) => {
            let one = &all[picks.below(all.len())];
            let target = one.options.legal[picks.below(one.options.legal.len())];
            vec![
                one.choice.clone(),
                Answer::ChooseTargets(TargetChoice::Targets(vec![target])),
            ]
        }
        (then, kind) => panic!("{} does not lead to {then:?}", kind.name()),
    }
}

/// The answers to the questions of `run`, no more yeses than can be paid for.
fn answers_of(run: &AsOne, kind: &DecisionKind, picks: &mut Picks<'_>) -> Vec<Answer> {
    if let Some(then) = &run.then {
        return leading_to(then, kind, picks);
    }
    let mut yeses = run.most_yes.unwrap_or(u32::MAX);
    (0..run.times)
        .map(|_| match kind {
            DecisionKind::YesNo(_) => {
                let yes = yeses > 0 && picks.below(2) == 0;
                yeses -= u32::from(yes);
                Answer::YesNo(YesNoChoice(yes))
            }
            DecisionKind::ChooseOption(options) => {
                Answer::ChooseOption(OptionChoice(picks.below(options.options.len())))
            }
            other => panic!("{} is not asked as one", other.name()),
        })
        .collect()
}

/// The single answers `answer` stands for, given one after the other.
fn one_by_one(engine: &mut Engine, answer: &Answer) -> Vec<Event> {
    match answer {
        // A cost paid several times asks for its card each time, but for one that is left alone.
        Answer::AsOne(answers)
            if let [
                Answer::ChooseNumber(NumberChoice::Number(times)),
                Answer::ChooseCards(cards),
            ] = answers.as_slice() =>
        {
            let mut events = engine.apply(answers[0].clone()).unwrap();
            assert_eq!(cards.0.len(), *times as usize);
            for card in &cards.0 {
                if matches!(
                    engine.decision().map(|d| &d.kind),
                    Some(DecisionKind::ChooseCards(_))
                ) {
                    let one = Answer::ChooseCards(CardsChoice(vec![*card]));
                    events.extend(engine.apply(one).unwrap());
                }
            }
            events
        }
        Answer::AsOne(answers) => answers
            .iter()
            .flat_map(|answer| engine.apply(answer.clone()).unwrap())
            .collect(),
        Answer::ChooseTargets(TargetChoice::Shares(shares)) => {
            let targets = shares.iter().map(|(target, _)| *target).collect();
            let mut events = engine
                .apply(Answer::ChooseTargets(TargetChoice::Targets(targets)))
                .unwrap();
            // The division of a card with more target specifications is asked after the last of them.
            if let Some(DecisionKind::DivideAmount(_)) = engine.decision().map(|d| &d.kind) {
                events.extend(divide(engine, shares));
            }
            events
        }
        other => panic!("{} is one answer already", other.name()),
    }
}

fn divide(engine: &mut Engine, shares: &[(Target, u32)]) -> Vec<Event> {
    engine
        .apply(Answer::DivideAmount(DivideChoice::Division(
            shares.to_vec(),
        )))
        .unwrap()
}

/// The targets with shares, when the question offers them and at least one target is taken.
fn shared(options: &TargetOptions, picks: &mut Picks<'_>) -> Option<Vec<(Target, u32)>> {
    let total = options.divide.as_ref()?.total;
    let most = (options.max.min(total) as usize).min(options.legal.len());
    let least = (options.min as usize).max(1);
    let count = least + picks.below(most - least + 1);
    let mut left = options.legal.clone();
    let targets: Vec<Target> = (0..count)
        .map(|_| left.remove(picks.below(left.len())))
        .collect();
    Some(shares_of(&targets, total, picks))
}

/// Plays the table on two engines, one with each question that belongs together answered at once and one with the
/// single answers, and holds them to the same state and log. How many questions were answered at once.
fn play_both_ways(name: &str, seed: u64, bytes: &[u8]) -> usize {
    let mut at_once = table(name, seed);
    let mut single = at_once.clone();
    let mut picks = Picks { bytes, at: 0 };
    let mut bot = RandomBot::new(seed, 0).favouring(name);
    let mut merged = 0;
    // The shares of the single engine that wait for its division question.
    let mut owed: Vec<Vec<(Target, u32)>> = Vec::new();
    for _ in 0..60 {
        let Some(decision) = at_once.decision().cloned() else {
            break;
        };
        let together = match &decision.kind {
            DecisionKind::ChooseTargets(options) if options.divide.is_some() => {
                shared(options, &mut picks)
                    .map(|shares| Answer::ChooseTargets(TargetChoice::Shares(shares)))
            }
            kind => at_once
                .as_one()
                .map(|run| Answer::AsOne(answers_of(&run, kind, &mut picks))),
        };
        if let Some(answer) = together {
            merged += 1;
            let events = at_once.apply(answer.clone()).unwrap();
            let others = one_by_one(&mut single, &answer);
            assert_eq!(events, others, "{name}: {answer:?}");
            if let Answer::ChooseTargets(TargetChoice::Shares(shares)) = answer {
                owed.push(shares);
            }
        } else {
            if let Some(DecisionKind::DivideAmount(options)) = single.decision().map(|d| &d.kind) {
                let shares = owed
                    .iter()
                    .rfind(|shares| {
                        shares
                            .iter()
                            .map(|(target, _)| *target)
                            .eq(options.among.iter().copied())
                    })
                    .unwrap()
                    .clone();
                divide(&mut single, &shares);
            }
            assert_eq!(single.decision(), at_once.decision(), "{name}");
            let answer = bot.choose_in(&decision, at_once.state());
            let events = at_once.apply(answer.clone());
            assert_eq!(events, single.apply(answer), "{name}");
            events.unwrap();
        }
        assert_eq!(single.state_hash(), at_once.state_hash(), "{name}");
    }
    assert_eq!(single.events(), at_once.events(), "{name}: one log");
    let loaded = Engine::resume(at_once.setup().clone(), at_once.events().to_vec()).unwrap();
    assert_eq!(loaded.state_hash(), at_once.state_hash());
    merged
}

#[rstest]
#[case::one_or_two_targets("Forked Bolt")]
#[case::a_trigger_with_any_number("Fury")]
#[case::counters("Verdurous Gearhulk")]
#[case::another_specification_after_it("Magma Opus")]
#[case::one_of_two_types_many_times("Culling Ritual")]
#[case::any_combination("Any Combination")]
#[case::life_for_each_card_of_a_hand("Sylvan Library")]
#[case::life_or_a_sacrifice("Pay or Sacrifice")]
#[case::a_may_for_each("May Tap")]
#[case::a_small_choice_for_each("Top or Bottom")]
#[case::how_much_with_whether("Minds Aglow")]
#[case::the_targets_x_counts("Curse of the Swine")]
#[case::the_creatures_a_cost_sacrifices("Plumb the Forbidden")]
#[case::the_creatures_a_cost_taps("Explosive Singularity")]
#[case::the_cards_a_cost_exiles("March of Swirling Mist")]
#[case::the_cards_a_cost_exiles_before_a_target("March of Wretched Sorrow")]
#[case::a_search_with_two_places("Cultivate")]
#[case::another_search_with_two_places("Peregrination")]
#[case::four_kinds_of_targets("Decimate")]
#[case::two_kinds_of_targets("Plague Spores")]
#[case::another_target("Consume Strength")]
#[case::three_targets_that_may_be_one("Seeds of Strength")]
#[case::mine_and_theirs("Prey Upon")]
#[case::a_may_with_its_card("May Sacrifice")]
#[case::a_price_of_cards("Two or Life")]
#[case::a_mode_with_its_target("Izzet Charm")]
#[case::a_way_to_cast_with_its_target("Cyclonic Rift")]
#[case::a_discarded_card_with_the_target("Discard to Destroy")]
#[case::a_sacrifice_with_the_target("Sacrifice to Destroy")]
fn one_answer_is_the_single_answers(#[case] name: &str) {
    let merged: usize = (0..12u64)
        .map(|seed| {
            let bytes = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15).to_le_bytes();
            play_both_ways(name, seed, &bytes)
        })
        .sum();
    assert!(merged >= 6, "{name} was asked at once {merged} times");
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn any_answer_at_once_reaches_the_states_of_the_single_ones(
        which in 0usize..28,
        seed in 0u64..1_000,
        bytes in proptest::collection::vec(any::<u8>(), 1..24),
    ) {
        let name = [
            "Forked Bolt", "Fury", "Verdurous Gearhulk", "Magma Opus", "Culling Ritual",
            "Any Combination", "Sylvan Library", "Pay or Sacrifice", "May Tap", "Top or Bottom",
            "Minds Aglow", "Curse of the Swine", "Cultivate", "Plumb the Forbidden",
            "Explosive Singularity", "March of Swirling Mist", "Decimate", "Consume Strength",
            "Seeds of Strength", "Prey Upon", "May Sacrifice", "Two or Life",
            "Izzet Charm", "Burst Lightning", "Into the Roil", "Cyclonic Rift",
            "Discard to Destroy", "Sacrifice to Destroy", "Sacrifice to Destroy Any",
        ][which];
        play_both_ways(name, seed, &bytes);
    }
}

/// The engine at the first question that is asked at once or after `kind` is asked, with everything before it passed.
fn at_question(name: &str, stop: impl Fn(&Engine) -> bool) -> Engine {
    let mut engine = table(name, 7);
    let mut bot = RandomBot::new(7, 0).favouring(name);
    for _ in 0..60 {
        if stop(&engine) {
            return engine;
        }
        let decision = engine.decision().unwrap().clone();
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    }
    panic!("{name} never asked");
}

fn asks_a_choice(engine: &Engine) -> bool {
    engine.state().resolving().is_some()
        && matches!(
            engine.decision().map(|d| &d.kind),
            Some(DecisionKind::YesNo(_) | DecisionKind::ChooseOption(_))
        )
}

#[rstest]
#[case::a_drawn_card_is_learnt("May Draw")]
#[case::a_payment_asks_which_mana("Pay Mana")]
#[case::another_player_answers_in_between("Each Pays")]
#[case::more_follows_for_each("Tap and Lose")]
#[case::a_yes_opens_the_library("May Search")]
fn a_choice_with_something_in_between_stands_alone(#[case] name: &str) {
    let mut engine = at_question(name, asks_a_choice);
    assert_eq!(engine.as_one(), None);
    let hash = engine.state_hash();
    let refused = engine.apply(Answer::AsOne(vec![Answer::YesNo(YesNoChoice(false))]));
    assert!(
        matches!(refused, Err(EngineError::Illegal(_))),
        "{refused:?}"
    );
    assert_eq!(engine.state_hash(), hash);
}

/// A card the cost takes may be the target too: it pays first, and the question names the cards that would be gone.
#[test]
fn a_cost_whose_cards_may_be_the_target_is_asked_with_it() {
    let pays = |engine: &Engine| {
        matches!(
            engine.decision().map(|asked| &asked.kind),
            Some(DecisionKind::ChooseCards(_))
        )
    };
    for (name, either) in [
        ("Sacrifice to Destroy Any", true),
        ("Sacrifice to Destroy", false),
    ] {
        let engine = at_question(name, pays);
        let Some(DecisionKind::ChooseCards(cost)) = engine.decision().map(|asked| &asked.kind)
        else {
            panic!("{name} asks for a card");
        };
        let together = engine.as_one().unwrap();
        let Some(Then::Target(aimed)) = together.then.as_deref() else {
            panic!("{name}: {together:?}");
        };
        let both = |card: &&ObjectId| {
            (aimed.legal.iter())
                .any(|target| matches!(target, Target::Object(one) if one.id == **card))
        };
        let both: Vec<ObjectId> = cost.from.iter().filter(both).copied().collect();
        assert_eq!(!both.is_empty(), either, "{name}");
        assert_eq!(**aimed.paid, both, "{name}");
    }
}

/// With a kicker and without it the same targets are there, so a press on one would say nothing of the cost.
#[rstest]
#[case("Burst Lightning")]
#[case("Into the Roil")]
fn an_optional_cost_stands_alone(#[case] name: &str) {
    let engine = at_question(name, |engine| {
        matches!(
            engine.decision().map(|asked| &asked.kind),
            Some(DecisionKind::ChooseCosts(_))
        )
    });
    assert_eq!(engine.as_one(), None);
}

#[test]
fn a_question_names_the_cards_in_order_and_how_many_can_be_paid_for() {
    for (life, most) in [(20, None), (12, None), (11, Some(2)), (4, Some(1))] {
        let mut engine = Scenario::new(2)
            .at(2, 0, Step::Main1)
            .life(0, life)
            .hand(0, [asking_card("Pay or Sacrifice")])
            .battlefield(
                0,
                (0..3).map(|at| ready(free_creature(&format!("Mine {at}"), 1, 2))),
            )
            .library(0, [forest()])
            .library(1, [forest()])
            .build()
            .unwrap();
        let mut bot = RandomBot::new(3, 0).favouring("Pay or Sacrifice");
        while !asks_a_choice(&engine) {
            let decision = engine.decision().unwrap().clone();
            let answer = bot.choose_in(&decision, engine.state());
            engine.apply(answer).unwrap();
        }
        let run = engine.as_one().unwrap();
        assert_eq!((run.times, run.most_yes), (3, most), "{life} life");
        assert_eq!(run.cards.len(), 3);
        let yes = |count: usize| {
            Answer::AsOne(
                (0..3)
                    .map(|at| Answer::YesNo(YesNoChoice(at < count)))
                    .collect(),
            )
        };
        if let Some(most) = most {
            let refused = engine.apply(yes(most as usize + 1));
            assert_eq!(
                refused,
                Err(EngineError::Illegal(IllegalAnswer::Unaffordable(
                    "every yes"
                )))
            );
        }
        let kept = most.map_or(3, |most| most as usize);
        engine.apply(yes(kept)).unwrap();
        let life_now = engine.state().player(pid(0)).unwrap().life();
        assert_eq!(life_now, life - 4 * i32::try_from(kept).unwrap());
    }
}

#[rstest]
#[case::too_few("Culling Ritual", 1, 0)]
#[case::too_many("Culling Ritual", 9, 0)]
#[case::an_option_not_offered("Any Combination", 4, 5)]
fn an_answer_that_does_not_fit_changes_nothing(
    #[case] name: &str,
    #[case] count: usize,
    #[case] option: usize,
) {
    let mut engine = at_question(name, |engine| engine.as_one().is_some());
    let (hash, log) = (engine.state_hash(), engine.events().len());
    let answers = vec![Answer::ChooseOption(OptionChoice(option)); count];
    assert!(matches!(
        engine.apply(Answer::AsOne(answers)),
        Err(EngineError::Illegal(_))
    ));
    assert_eq!((engine.state_hash(), engine.events().len()), (hash, log));
}

#[rstest]
#[case::a_share_of_nothing(&[0, 2], IllegalAnswer::NotOffered("share of nothing"))]
#[case::too_little(&[1], IllegalAnswer::WrongTotal { expected: 2, got: 1 })]
#[case::too_much(&[2, 1], IllegalAnswer::WrongTotal { expected: 2, got: 3 })]
#[case::no_target(&[], IllegalAnswer::WrongCount { expected: 1, got: 0 })]
fn shares_that_do_not_divide_the_amount_are_refused(
    #[case] shares: &[u32],
    #[case] refusal: IllegalAnswer,
) {
    let mut engine = at_question("Forked Bolt", |engine| {
        matches!(
            engine.decision().map(|d| &d.kind),
            Some(DecisionKind::ChooseTargets(_))
        )
    });
    let DecisionKind::ChooseTargets(options) = engine.decision().unwrap().kind.clone() else {
        panic!("targets are asked");
    };
    let given = options
        .legal
        .iter()
        .copied()
        .zip(shares.iter().copied())
        .collect();
    assert_eq!(
        engine.apply(Answer::ChooseTargets(TargetChoice::Shares(given))),
        Err(EngineError::Illegal(refusal))
    );
    // A spell that divides nothing takes no shares.
    let twice = [options.legal[0]; 2].map(|target| (target, 1)).to_vec();
    assert_eq!(
        engine.apply(Answer::ChooseTargets(TargetChoice::Shares(twice))),
        Err(EngineError::Illegal(IllegalAnswer::Duplicate("target")))
    );
}

/// Pairs of answers whose second does not answer what the first leads to.
fn led_astray(name: &str, engine: &Engine) -> Vec<Vec<Answer>> {
    let run = engine.as_one().unwrap();
    let yes = |yes| Answer::YesNo(YesNoChoice(yes));
    let number = |n| Answer::ChooseNumber(NumberChoice::Number(n));
    let targets =
        |targets: &[Target]| Answer::ChooseTargets(TargetChoice::Targets(targets.to_vec()));
    let cards = |cards: &[_]| Answer::ChooseCards(CardsChoice(cards.to_vec()));
    match (*run.then.unwrap(), &engine.decision().unwrap().kind) {
        (Then::Number(options), _) => vec![
            vec![yes(false), number(options.min)],
            vec![yes(true), number(options.max.unwrap() + 1)],
            vec![yes(true), yes(true)],
            vec![yes(true), number(1), number(1)],
        ],
        (Then::Targets(options), _) => vec![
            vec![number(2), targets(&options.legal[..1])],
            vec![number(1), targets(&options.legal[..2])],
            vec![number(2), targets(&[options.legal[0]; 2])],
            vec![number(1), targets(&[Target::Player(pid(0))])],
        ],
        (Then::Cards(options), DecisionKind::YesNo(_)) => vec![
            vec![yes(false), cards(&options.from[..1])],
            vec![yes(true), cards(&[])],
            vec![yes(true), cards(&options.from[..=options.max as usize])],
            vec![yes(true), cards(&[mtg_core::ids::ObjectId(u64::MAX)])],
            vec![yes(true), number(1)],
        ],
        (Then::Cards(options), _) => vec![
            vec![number(2), cards(&options.from[..1])],
            vec![number(1), cards(&options.from[..2])],
            vec![number(2), cards(&[options.from[0]; 2])],
            vec![number(1), cards(&[mtg_core::ids::ObjectId(u64::MAX)])],
        ],
        (Then::Split(_), DecisionKind::ChooseCards(options)) => vec![
            vec![cards(&options.from[..1]), cards(&options.from[..1])],
            vec![cards(&options.from[..2]), cards(&options.from[..2])],
            vec![cards(&options.from[..2]), cards(&options.from[2..3])],
            vec![cards(&options.from[..2]), cards(&[])],
        ],
        (Then::Others(later), DecisionKind::ChooseTargets(options)) => {
            let (own, next) = (options.legal[0], &later[0].options.legal);
            let other = *next.iter().find(|target| **target != own).unwrap();
            vec![
                // The second names what "another" shuts out, nobody, too many, or nothing it may take.
                vec![targets(&[own]), targets(&[own])],
                vec![targets(&[own]), targets(&[])],
                vec![targets(&[own]), targets(&[other; 2])],
                vec![targets(&[own]), targets(&[Target::Player(pid(0))])],
                vec![targets(&[own]), yes(true)],
                vec![targets(&[own]), targets(&[other]), targets(&[other])],
            ]
        }
        (Then::Choices(all), _) => {
            let (choice, own) = (all[0].choice.clone(), all[0].options.legal[0]);
            vec![
                vec![choice.clone(), targets(&[])],
                vec![choice.clone(), targets(&[own; 2])],
                vec![
                    choice.clone(),
                    targets(&[Target::Object(mtg_engine::object::ObjectRef {
                        id: mtg_core::ids::ObjectId(u64::MAX),
                        counter: 0,
                    })]),
                ],
                vec![choice.clone(), yes(true)],
                // A choice that is not offered, and one of another question.
                vec![
                    Answer::ChooseMode(ModeChoice::Modes(vec![9])),
                    targets(&[own]),
                ],
                vec![number(1), targets(&[own])],
                vec![choice, targets(&[own]), targets(&[own])],
            ]
        }
        (Then::Target(target), DecisionKind::ChooseCards(options)) => {
            let (pays, aimed) = (options.from[0], target.legal[0]);
            let Target::Object(at) = aimed else {
                panic!("a creature");
            };
            vec![
                // The target first, the target as the payment, nothing for one of the two, and one too many.
                vec![targets(&[aimed]), cards(&[pays])],
                vec![cards(&[at.id]), targets(&[aimed])],
                vec![cards(&[pays]), targets(&[])],
                vec![cards(&[]), targets(&[aimed])],
                vec![cards(&options.from[..2]), targets(&[aimed])],
                vec![cards(&[pays]), targets(&[aimed]), targets(&[aimed])],
                vec![cards(&[pays]), yes(true)],
            ]
        }
        (then, _) => panic!("{name} leads to {then:?}"),
    }
}

#[rstest]
#[case("Minds Aglow")]
#[case("Curse of the Swine")]
#[case("Plumb the Forbidden")]
#[case("Cultivate")]
#[case("Consume Strength")]
#[case("May Sacrifice")]
#[case("Two or Life")]
#[case("Izzet Charm")]
#[case("Cyclonic Rift")]
#[case("Discard to Destroy")]
#[case("Sacrifice to Destroy")]
fn a_second_answer_that_does_not_follow_from_the_first_changes_nothing(#[case] name: &str) {
    let mut engine = at_question(name, |engine| engine.as_one().is_some());
    let (hash, log) = (engine.state_hash(), engine.events().len());
    for answers in led_astray(name, &engine) {
        let refused = engine.apply(Answer::AsOne(answers.clone()));
        assert!(
            matches!(refused, Err(EngineError::Illegal(_))),
            "{answers:?}: {refused:?}"
        );
        assert_eq!((engine.state_hash(), engine.events().len()), (hash, log));
    }
}

/// The cost is one question in the words of the card, whatever the number of cards; the log and the steps are those of
/// each card picked alone. A cost of mana, and one whose cards are too few for the words, keeps the number.
#[rstest]
#[case("Plumb the Forbidden", "Sacrifice any number of creatures.", 3)]
#[case(
    "Explosive Singularity",
    "Tap any number of untapped creatures you control.",
    3
)]
#[case(
    "March of Swirling Mist",
    "Exile any number of blue cards from your hand.",
    3
)]
fn a_cost_paid_any_number_of_times_asks_for_its_cards_at_once(
    #[case] name: &str,
    #[case] words: &str,
    #[case] most: u32,
) {
    let engine = at_question(name, |engine| engine.as_one().is_some());
    let Some(Then::Cards(options)) = engine.as_one().and_then(|run| run.then.map(|then| *then))
    else {
        panic!("the cards come with the number");
    };
    assert_eq!((options.min, options.max), (0, most));
    assert_eq!((options.text.as_str(), options.can_cancel), (words, true));
    let mut engine = engine;
    let last = options.from[most as usize - 1];
    let taken = vec![last, options.from[0]];
    engine
        .apply(Answer::AsOne(vec![
            Answer::ChooseNumber(NumberChoice::Number(2)),
            Answer::ChooseCards(CardsChoice(taken.clone())),
        ]))
        .unwrap();
    let picked: Vec<_> = engine
        .announced_steps(pid(0))
        .into_iter()
        .filter_map(|step| match step.chose {
            StepChoice::Cards { cards, .. } => Some(cards),
            _ => None,
        })
        .flatten()
        .collect();
    assert_eq!(picked, taken);
}

#[test]
fn x_is_announced_before_the_targets_it_counts_and_each_can_be_asked_again() {
    let mut engine = at_question("Curse of the Swine", |engine| engine.as_one().is_some());
    let Some(Then::Targets(options)) = engine.as_one().and_then(|run| run.then.map(|then| *then))
    else {
        panic!("the targets come with X");
    };
    assert_eq!((options.min, options.max), (0, 5), "every creature");
    let chosen = options.legal[..2].to_vec();
    engine
        .apply(Answer::AsOne(vec![
            Answer::ChooseNumber(NumberChoice::Number(2)),
            Answer::ChooseTargets(TargetChoice::Targets(chosen.clone())),
        ]))
        .unwrap();
    let steps = engine.announced_steps(pid(0));
    let chose: Vec<_> = steps.iter().map(|step| step.chose.clone()).collect();
    assert_eq!(chose, [StepChoice::X(2), StepChoice::Targets(chosen)]);
    engine.apply(Answer::Back(steps[0].back.unwrap())).unwrap();
    assert!(
        engine.as_one().is_some(),
        "X and its targets are asked again"
    );
}

/// Each kind of target offers what it offers alone, in the order of the card, and says which it must differ from; a
/// target that hangs on an earlier one is asked for after it.
#[rstest]
#[case::four_kinds("Decimate", vec![vec![]; 3])]
#[case::another("Consume Strength", vec![vec![0]])]
#[case::the_same_may_be_named_again("Seeds of Strength", vec![vec![]; 2])]
#[case::one_kind("Forked Bolt", vec![])]
fn targets_that_hang_on_no_other_are_offered_together(
    #[case] name: &str,
    #[case] apart: Vec<Vec<u32>>,
) {
    let mut engine = at_question(name, |engine| {
        matches!(
            engine.decision().map(|d| &d.kind),
            Some(DecisionKind::ChooseTargets(_))
        )
    });
    let later = match engine.as_one().and_then(|run| run.then.map(|then| *then)) {
        Some(Then::Others(later)) => later,
        None => Vec::new(),
        then => panic!("{then:?}"),
    };
    let places: Vec<Vec<u32>> = later.iter().map(|one| one.apart.clone()).collect();
    assert_eq!(places, apart);
    // Asked one after the other each question is the one shown before, less what it must differ from.
    let mut chosen: Vec<Target> = Vec::new();
    for one in later {
        let DecisionKind::ChooseTargets(now) = engine.decision().unwrap().kind.clone() else {
            panic!("a target is asked");
        };
        chosen.push(now.legal[0]);
        engine
            .apply(Answer::ChooseTargets(TargetChoice::Targets(vec![
                now.legal[0],
            ])))
            .unwrap();
        let DecisionKind::ChooseTargets(next) = &engine.decision().unwrap().kind else {
            panic!("the next target is asked");
        };
        let open: Vec<Target> = (one.options.legal.iter().copied())
            .filter(|target| !one.apart.iter().any(|at| chosen[*at as usize] == *target))
            .collect();
        assert_eq!(next.legal, open);
        assert_eq!((next.min, next.max), (one.options.min, one.options.max));
    }
}

/// The creatures a cost must tap at the least for the rest to be paid are asked for with their number.
#[rstest]
#[case(10, 3, None)]
#[case(4, 8, Some((6, 8, "Tap 6 or more untapped creatures you control.")))]
#[case(9, 3, Some((1, 3, "Tap one or more untapped creatures you control.")))]
fn a_cost_that_needs_some_cards_says_how_many(
    #[case] lands: usize,
    #[case] bears: usize,
    #[case] asked: Option<(u32, u32, &str)>,
) {
    let name = "Explosive Singularity";
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [card(name).unwrap()])
        .battlefield(
            0,
            (0..lands)
                .map(|_| ready(card("Mountain").unwrap()))
                .chain((0..bears).map(|_| ready(card("Grizzly Bears").unwrap()))),
        )
        .library(0, [forest()])
        .library(1, [forest()])
        .build()
        .unwrap();
    let mut bot = RandomBot::new(3, 0).favouring(name);
    while engine.as_one().is_none() {
        let decision = engine.decision().unwrap().clone();
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    }
    let Some(Then::Cards(options)) = engine.as_one().and_then(|run| run.then.map(|then| *then))
    else {
        panic!("the cards come with the number");
    };
    let most = u32::try_from(bears).unwrap();
    let expected = asked.unwrap_or((0, most, "Tap any number of untapped creatures you control."));
    assert_eq!((options.min, options.max, options.text.as_str()), expected);
}

/// The spell `name` with the mana for an X of `most`, at the question for X; the creatures of the other seat are its
/// targets.
fn asking_for_x(name: &str, land: &str, others: usize, most: usize) -> Engine {
    let spell = card(name).unwrap();
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [spell])
        .battlefield(0, (0..others + most).map(|_| ready(card(land).unwrap())))
        .battlefield(1, (0..4).map(|_| ready(card("Grizzly Bears").unwrap())))
        .library(0, (0..9).map(|_| forest()))
        .library(1, (0..9).map(|_| forest()))
        .build()
        .unwrap();
    let mut bot = RandomBot::new(3, 0).favouring(name);
    for _ in 0..40 {
        let decision = engine.decision().unwrap().clone();
        if matches!(decision.kind, DecisionKind::ChooseNumber(_)) {
            return engine;
        }
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    }
    panic!("{name} never asked for X");
}

#[rstest]
#[case::damage_to_one("Blaze", "Mountain", 1, false)]
#[case::damage_that_exiles("Disintegrate", "Mountain", 1, false)]
#[case::one_player_draws("Stroke of Genius", "Island", 3, false)]
#[case::x_creatures("Curse of the Swine", "Island", 2, true)]
#[case::x_creatures_tapped("Icy Blast", "Island", 1, true)]
fn only_targets_that_x_counts_stand_for_it(
    #[case] name: &str,
    #[case] land: &str,
    #[case] others: usize,
    #[case] counts: bool,
    #[values(1, 2, 3)] most: usize,
) {
    let engine = asking_for_x(name, land, others, most);
    let with_targets = engine
        .as_one()
        .and_then(|run| run.then)
        .is_some_and(|then| matches!(*then, Then::Targets(_)));
    assert_eq!(with_targets, counts, "{name} with X up to {most}");
}

#[rstest]
#[case::nothing_to_pay_with(1, false)]
#[case::one_mana(2, true)]
fn how_much_is_asked_only_where_there_is_a_choice(#[case] islands: usize, #[case] asked: bool) {
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [card("Minds Aglow").unwrap()])
        .battlefield(0, (0..islands).map(|_| ready(card("Island").unwrap())))
        .library(0, (0..9).map(|_| forest()))
        .library(1, (0..9).map(|_| forest()))
        .build()
        .unwrap();
    let mut bot = RandomBot::new(3, 0).favouring("Minds Aglow");
    while !asks_a_choice(&engine) {
        let decision = engine.decision().unwrap().clone();
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    }
    assert_eq!(engine.as_one().is_some(), asked);
}

/// A creature with this toughness, indestructible when `lasting`.
fn wall(name: &str, toughness: i32, lasting: bool) -> CardDefinition {
    let wall = CardDefinition::clone(&free_creature(name, 1, toughness));
    if lasting {
        wall.with_rules(Ability::Keyword(Keyword::Indestructible))
    } else {
        wall
    }
}

#[rstest]
#[case::damage(false, &[("One", 1, false, Some(1)), ("Two", 2, false, Some(2)), ("Three", 3, false, None), ("Lasting", 1, true, None)])]
#[case::deathtouch(true, &[("One", 1, false, Some(1)), ("Three", 3, false, Some(1)), ("Lasting", 1, true, None)])]
fn the_question_says_the_least_share_that_destroys_each_target(
    #[case] deathtouch: bool,
    #[case] walls: &[(&str, i32, bool, Option<u32>)],
) {
    let mut bolt = CardDefinition::clone(&card("Forked Bolt").unwrap());
    if deathtouch {
        bolt = bolt.with_rules(Ability::Keyword(Keyword::Deathtouch));
    }
    let mut engine = Scenario::new(2)
        .at(2, 0, Step::Main1)
        .hand(0, [Arc::new(bolt)])
        .battlefield(0, (0..3).map(|_| ready(card("Mountain").unwrap())))
        .battlefield(
            1,
            walls.iter().map(|(name, toughness, lasting, _)| {
                ready(Arc::new(wall(name, *toughness, *lasting)))
            }),
        )
        .library(0, [forest()])
        .library(1, [forest()])
        .build()
        .unwrap();
    let mut bot = RandomBot::new(1, 0).favouring("Forked Bolt");
    let options = loop {
        let decision = engine.decision().unwrap().clone();
        if let DecisionKind::ChooseTargets(options) = decision.kind {
            break options;
        }
        let answer = bot.choose_in(&decision, engine.state());
        engine.apply(answer).unwrap();
    };
    let divide = options.divide.unwrap();
    assert_eq!(
        (divide.total, divide.lethal.len()),
        (2, options.legal.len())
    );
    for (target, least) in options.legal.iter().zip(&divide.lethal) {
        let expected = target.object().and_then(|object| {
            let name = &engine.state().object(object.id).unwrap().card().name;
            walls.iter().find(|(of, ..)| of == name).unwrap().3
        });
        assert_eq!(*least, expected, "{target:?}");
    }
}

/// Logs a server stored before one answer could hold several, each with the answers that were given.
const OLD_LOGS: &str = include_str!("as_one_old_logs.json");

/// What `stored` says that `now` does not, as a path; what was added to the log since is not in `stored` and is left out.
fn unlike(stored: &serde_json::Value, now: &serde_json::Value, at: &str) -> Option<String> {
    use serde_json::Value::{Array, Object};
    match (stored, now) {
        (Object(old), Object(new)) => old.iter().find_map(|(key, value)| {
            let at = format!("{at}.{key}");
            new.get(key)
                .map_or_else(|| Some(at.clone()), |now| unlike(value, now, &at))
        }),
        (Array(old), Array(new)) if old.len() == new.len() => old
            .iter()
            .zip(new)
            .enumerate()
            .find_map(|(index, (value, now))| unlike(value, now, &format!("{at}[{index}]"))),
        _ => (stored != now).then(|| format!("{at}: {stored} is now {now}")),
    }
}

/// The answer to a question that shows options that cannot be chosen beside the one that can, or beside no cost to pay.
fn only_answer(engine: &Engine) -> Option<Answer> {
    match &engine.decision()?.kind {
        DecisionKind::ChooseOption(options)
            if options.options.len() == 1 && !options.barred.is_empty() =>
        {
            Some(Answer::ChooseOption(OptionChoice(0)))
        }
        DecisionKind::ChooseCosts(options)
            if options.optional.is_empty() && !options.barred.is_empty() =>
        {
            Some(Answer::ChooseCosts(CostsChoice::Costs(Vec::new())))
        }
        _ => None,
    }
}

/// The log with the draw of the turn before the ability that waits at the start of the draw step (CR 504.1); a stored log
/// has it on the stack first, and loads that way.
fn with_the_draw_first(mut log: serde_json::Value) -> serde_json::Value {
    let events = log.as_array_mut().unwrap();
    for at in 2..events.len() {
        let three = &mut events[at - 2..=at];
        let is = |at: usize, kind: &str| three[at].get(kind).is_some();
        if is(0, "AbilityPutOnStack") && is(1, "CardDrawn") && is(2, "PriorityGranted") {
            three.rotate_left(1);
        }
    }
    log
}

#[test]
fn a_log_stored_with_the_single_answers_loads_and_its_answers_still_play() {
    // The card seat 0 plays, the seed, the answers given and the log.
    let logs: Vec<(String, u64, Vec<Answer>, serde_json::Value)> =
        serde_json::from_str(OLD_LOGS).unwrap();
    assert_eq!(logs.len(), 3);
    for (name, seed, answers, stored) in logs {
        let mut played = table(&name, seed);
        let events: Vec<Event> = serde_json::from_value(stored.clone()).unwrap();
        let mut loaded = Engine::resume(played.setup().clone(), events).unwrap();
        for answer in answers {
            // The one way or cost that was open was not asked when these answers were given; the log is the same.
            while let Some(only) = only_answer(&played) {
                if std::mem::discriminant(&only) == std::mem::discriminant(&answer) {
                    break;
                }
                played.apply(only).unwrap();
            }
            played.apply(answer).unwrap();
        }
        // Which option was taken is a note the log keeps since.
        let known: Vec<&Event> = (played.events().iter())
            .filter(|event| !matches!(event, Event::OptionTaken { .. }))
            .collect();
        let now = serde_json::to_value(known).unwrap();
        let stored = with_the_draw_first(stored);
        assert_eq!(unlike(&stored, &now, "log"), None, "{name}");
        // The loaded game goes on as the played one does: the same questions, whatever is answered.
        let mut bot = RandomBot::new(seed, 0);
        for step in 0..60 {
            assert_eq!(played.decision(), loaded.decision(), "{name}, step {step}");
            let Some(decision) = played.decision().cloned() else {
                break;
            };
            let answer = bot.choose_in(&decision, played.state());
            played.apply(answer.clone()).unwrap();
            loaded.apply(answer).unwrap();
        }
    }
}

#[test]
fn targets_with_their_shares_are_one_step_that_can_be_asked_again() {
    let asks_targets = |engine: &Engine| {
        matches!(
            engine.decision().map(|d| &d.kind),
            Some(DecisionKind::ChooseTargets(_))
        )
    };
    let mut engine = at_question("Forked Bolt", asks_targets);
    let DecisionKind::ChooseTargets(options) = engine.decision().unwrap().kind.clone() else {
        panic!("targets are asked");
    };
    let shares = vec![(options.legal[0], 1), (options.legal[1], 1)];
    engine
        .apply(Answer::ChooseTargets(TargetChoice::Shares(shares.clone())))
        .unwrap();
    let steps = engine.announced_steps(pid(0));
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].chose, StepChoice::Shares(shares));
    engine.apply(Answer::Back(steps[0].back.unwrap())).unwrap();
    assert!(asks_targets(&engine));
    let DecisionKind::ChooseTargets(again) = &engine.decision().unwrap().kind else {
        panic!("targets are asked again");
    };
    assert_eq!(again.divide, options.divide);
}
