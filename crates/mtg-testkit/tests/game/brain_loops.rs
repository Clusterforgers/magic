//! Goal: no loop holds a table of bots, whether or not the engine sees it: a bot runs one that grows without end once a turn, a hundred times where the engine offers it and some dozens of times by hand, and then lets it end, one that brings the same position back stops after a few rounds, one that wins runs until it has won, one that asks for a target or an object its player must give is given another one, and the games a bot plays out in its head cut each short.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::mana::ManaCost;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameResult};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Horizon, Level, Search, Settings, brain, paced_brain};
use mtg_testkit::cards::{creature, forest, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::loop_answer::{GROWING, OFFERS};
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// Most answers the table takes to the end of the turn: a hundred iterations are one answer.
const ANSWERS: usize = 800;

/// A permanent that costs nothing with this ability.
fn made(name: &str, ability: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(ability).unwrap();
    let made = CardDefinition::new(name)
        .with_type(CardType::Creature)
        .with_mana_cost(ManaCost::parse("{0}").unwrap())
        .with_power_toughness(1, 1)
        .with_rules(ability);
    Arc::new(made)
}

/// The loops: what is in play and what starts them.
fn loops(name: &str) -> (Vec<Arc<CardDefinition>>, Arc<CardDefinition>) {
    let seed = made(
        "Seedling",
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}"#,
    );
    let grower = || {
        made(
            "Enduring Grower",
            r#"{"Triggered":{"when":{"Batch":{"CountersPut":{"what":["Other",{"Type":"Creature"},{"ControlledBy":"You"}],"counter":"+1/+1","each":true}}},"effects":[{"May":{"effects":[{"PutCounters":{"on":"This","counter":"+1/+1"}}]}}]}}"#,
        )
    };
    let drain = || {
        made(
            "Draining Growth",
            r#"{"Triggered":{"when":{"Batch":{"CountersPut":{"what":[{"Type":"Creature"},{"ControlledBy":"You"}],"counter":"+1/+1","each":true}}},"effects":[{"LoseLife":{"who":"Opponents","amount":1}},{"FlipCoin":{}}]}}"#,
        )
    };
    match name {
        "copies" => (
            vec![card("Enchanted Evening").unwrap()],
            card("Ondu Spiritdancer").unwrap(),
        ),
        "blinks" => (
            vec![card("Felidar Guardian").unwrap()],
            card("Felidar Guardian").unwrap(),
        ),
        "counters" => (vec![grower(), grower()], seed),
        "drain" => (vec![grower(), grower(), drain()], seed),
        "twins" => (
            Vec::new(),
            Arc::new(
                CardDefinition::clone(&entering(
                    "Twin",
                    r#"{"May":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This"}}}}]}}"#,
                    "",
                ))
                .with_supertype(Supertype::Legendary),
            ),
        ),
        "spawn" => (
            vec![creature("Bear", 2, &[Color::Green], 2, 2)],
            entering(
                "Spawner",
                r#"{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}}}}"#,
                r#""targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"You"}]}}],"#,
            ),
        ),
        "populates" => (
            vec![creature("Bear", 2, &[Color::Green], 2, 2)],
            entering(
                "Breeder",
                r#"{"Choose":{"from":{"Each":[{"Type":"Creature"},{"ControlledBy":"You"}]},"as":"one"}},{"CreateToken":{"token":{"CopyOf":{"of":{"Bound":"one"}}}}}"#,
                "",
            ),
        ),
        other => panic!("{other}"),
    }
}

/// A creature that costs nothing and does `effects` as it enters.
fn entering(name: &str, effects: &str, targets: &str) -> Arc<CardDefinition> {
    let when = r#""when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}}"#;
    made(
        name,
        &format!(r#"{{"Triggered":{{{when},{targets}"effects":[{effects}]}}}}"#),
    )
}

/// A table of `seats` whose seat 0 can start the loop `name`, a "you may" driving each: Enchanted Evening makes Ondu
/// Spiritdancer an enchantment, so each copy it makes copies itself; two Felidar Guardians blink each other for
/// nothing; two creatures put counters on themselves for each other's, for more and more power or for a life of each
/// opponent's a time.
fn table(seats: usize, name: &str) -> Scenario {
    let (beside, starts) = loops(name);
    let mut mine: Vec<_> = beside.into_iter().map(ready).collect();
    mine.extend((0..8).map(|_| ready(plains())));
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .hand(0, [starts])
        .battlefield(0, mine);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    scenario
}

/// Plays `table` to the end of the turn, all seats at `level`, within `most` answers.
fn played(mut table: Engine, level: Level, seed: u64, most: usize) -> Engine {
    let mut bots: Vec<_> = (0..table.state().players().len())
        .map(|seat| match level {
            Level::Hard | Level::VeryHard => paced_brain(level, seed, pid(seat)),
            _ => brain(level, seed, pid(seat), false),
        })
        .collect();
    let mut answers = 0;
    while let Some(decision) = table.decision().cloned() {
        if table.state().turn().number() != 5 {
            break;
        }
        let answer = bots[decision.player.index()].choose(&decision, Some(&table));
        apply_answer(&mut table, &decision, answer).unwrap();
        answers += 1;
        let permanents = table.state().zone(Zone::Battlefield).len();
        assert!(
            answers < most && permanents < 150,
            "{answers} answers, {permanents} permanents"
        );
    }
    table
}

#[rstest]
fn a_bot_runs_a_growing_loop_once_and_lets_it_end(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("copies", "blinks", "counters")] name: &str,
    #[values(2, 4)] seats: usize,
    #[values(1, 2)] seed: u64,
) {
    let table = played(table(seats, name).build().unwrap(), level, seed, ANSWERS);
    let run: Vec<u32> = table
        .events()
        .iter()
        .filter_map(|event| match event {
            Event::LoopRepeated(summary) => Some(summary.iterations),
            _ => None,
        })
        .collect();
    assert!(
        run.len() <= 1 && run.iter().all(|times| *times <= GROWING),
        "{run:?}"
    );
    if level != Level::Easy && name == "copies" {
        assert_eq!(run, [GROWING]);
    }
}

/// Creatures that copy themselves as they enter: by a "may" of a token that has ceased to exist by then, a target the
/// player has to choose and a choice it has to make.
#[rstest]
fn a_creature_that_copies_itself_ends(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("twins", "spawn", "populates")] name: &str,
) {
    played(table(2, name).build().unwrap(), level, 1, ANSWERS);
}

/// The engine does not see this loop, which takes more rounds to win than a bot takes offers that lead nowhere.
#[rstest]
fn a_loop_that_wins_is_run_until_it_has_won(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[values(2, 3)] seats: usize,
) {
    let life = i32::try_from(2 * OFFERS).unwrap();
    let start = (1..seats).fold(table(seats, "drain"), |table, seat| table.life(seat, life));
    let end = played(start.build().unwrap(), level, 1, 4000);
    let seen = end
        .events()
        .iter()
        .any(|event| matches!(event, Event::LoopOffered(_)));
    assert!(
        !seen,
        "the engine sees the loop: another one is wanted here"
    );
    assert_eq!(end.result(), Some(GameResult::Winner(pid(0))));
}

/// A loop played out in a simulation is cut short: a few rounds show what it is worth.
#[rstest]
fn a_simulated_loop_makes_few_tokens(
    #[values(Settings::NORMAL, Settings::HARD)] settings: Settings,
    #[values(1, 2, 3)] seed: u64,
) {
    let table = table(2, "copies").build().unwrap();
    let mut search = Search::new(pid(0), settings.untimed(), seed);
    let DecisionKind::Priority(options) = &table.decision().unwrap().kind else {
        panic!("{:?}", table.decision());
    };
    let cast = Answer::Priority(PriorityAction::CastSpell(options.castable[0]));
    let (_, after) = search
        .play_out(table.clone(), cast, Horizon::Settle)
        .unwrap();
    let permanents = after.state().zone(Zone::Battlefield).len();
    assert!((20..60).contains(&permanents), "{permanents} permanents");
}

/// Seat 0 has cast Venser, Fervent Forger beside an opponent's Venser and `theirs`: "When Venser enters, ... create two
/// tokens that are copies of target permanent an opponent controls", with no way to say no, so each copy of the other
/// Venser may copy it again.
fn vensers(seats: usize, theirs: Vec<Arc<CardDefinition>>) -> Engine {
    let venser = || card("Venser, Fervent Forger").unwrap();
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .hand(0, [venser()])
        .battlefield(0, (0..6).map(|_| ready(mountain())))
        .battlefield(1, [venser()].into_iter().chain(theirs).map(ready));
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut table = scenario.build().unwrap();
    let DecisionKind::Priority(options) = &table.decision().unwrap().kind else {
        panic!("{:?}", table.decision());
    };
    let cast = PriorityAction::CastSpell(options.castable[0]);
    table.apply(Answer::Priority(cast)).unwrap();
    table.apply(Answer::PayMana(PayChoice::Auto)).unwrap();
    table
}

#[rstest]
fn a_trigger_that_must_be_aimed_does_not_bring_itself_back_for_ever(
    #[values(Level::Easy, Level::Normal, Level::Hard, Level::VeryHard)] level: Level,
    #[values(2, 4)] seats: usize,
) {
    let angel = creature("Angel", 4, &[Color::White], 6, 6);
    let theirs = vec![angel, card("Thran Dynamo").unwrap()];
    let end = played(vensers(seats, theirs), level, 3, 300);
    let copied = |event: &&Event| matches!(event, Event::TokenCreated(_));
    let tokens = end.events().iter().filter(copied).count();
    assert!(tokens >= 2, "{tokens} tokens");
}

/// The only thing the trigger may take is the Venser that brings it back.
#[rstest]
fn a_trigger_with_one_target_ends(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values(2, 4)] seats: usize,
) {
    played(vensers(seats, Vec::new()), level, 3, 300);
}

/// Seven creatures that cost nothing and each kill a token or take one of its own, beside something worse to take: a
/// bot that means to does it seven times in a turn.
#[rstest]
#[case::removal(
    r#"{"Destroy":{"what":{"Target":0}}}"#,
    r#""targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"#,
    1
)]
fn the_same_kind_of_target_is_taken_as_often_as_it_helps(
    #[values(Level::Normal, Level::Hard)] level: Level,
    #[case] effects: &str,
    #[case] targets: &str,
    #[case] side: usize,
) {
    let killer = entering("Killer", effects, targets);
    let soldier = creature("Soldier", 3, &[Color::White], 3, 3);
    let wall = creature("Wall", 1, &[Color::White], 0, 1);
    let mut scenario = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, vec![killer; 7])
        .battlefield(
            side,
            (0..7).map(|_| ready(soldier.clone())).chain([ready(wall)]),
        );
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let end = played(scenario.build().unwrap(), level, 1, ANSWERS);
    let left: Vec<_> = end
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| end.state().object(*id))
        .map(|object| object.card().name.clone())
        .filter(|name| name != "Killer")
        .collect();
    assert_eq!(left, ["Wall"]);
}
