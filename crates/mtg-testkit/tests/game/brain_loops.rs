//! Goal: no loop holds a table of bots, whether or not the engine sees it: a bot runs one that grows without end once a turn, until it has what it can use of it, and then lets it end, one that brings the same position back stops after a few rounds, one that wins runs until it has won, one that asks for a target or an object its player must give is given another one, and the games a bot plays out in its head cut each short.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{TriggersChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::loops::{LoopAnswer, LoopLife, LoopOptions, LoopStep, LoopTokens};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, GameResult};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::{Horizon, Level, Search, Settings, brain, paced_brain};
use mtg_testkit::cards::{creature, forest, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::loop_answer::{AGAIN, GROWING, OFFERS, loop_answer_in, piled_on_top};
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
        other => (own(other), beside(other)),
    }
}

/// A creature that copies itself by a "may" as it enters, the coin hiding the loop from the engine, and does `more`.
fn copier(name: &str, more: &str) -> Arc<CardDefinition> {
    let copy = r#"{"May":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This"}}}}]}},{"FlipCoin":{}}"#;
    entering(name, &format!("{copy}{more}"), "")
}

/// A creature of the type `own` that copies a creature of the type `other` as it enters.
fn mirror(own: &str, other: &str) -> Arc<CardDefinition> {
    let copy = r#"{"May":{"effects":[{"CreateToken":{"token":{"CopyOf":{"of":{"Target":0}}}}}]}},{"FlipCoin":{}}"#;
    let target = format!(
        r#""targets":[{{"what":{{"Object":[{{"Subtype":"{other}"}},{{"ControlledBy":"You"}}]}}}}],"#
    );
    let card = CardDefinition::clone(&entering(&format!("{own} Mirror"), copy, &target));
    Arc::new(card.with_subtype(own))
}

/// What is in play beside the loops that bring their own choice back once for each source.
fn own(name: &str) -> Vec<Arc<CardDefinition>> {
    let dancers = |count: usize| {
        let mut all = vec![card("Ondu Spiritdancer").unwrap(); count];
        all.push(card("Enchanted Evening").unwrap());
        all
    };
    match name {
        "dancers" => dancers(12),
        "crowd" => dancers(60),
        "mirrors" => vec![mirror("Rogue", "Cleric")],
        "sprouts" => vec![made(
            "Sprout",
            r#"{"Activated":{"cost":["Tap"],"effects":[{"CreateToken":{"token":{"CopyOf":{"of":"This","except":[{"AddKeyword":"Haste"}]}}}},{"FlipCoin":{}}]}}"#,
        )],
        _ => Vec::new(),
    }
}

/// What starts them.
fn beside(name: &str) -> Arc<CardDefinition> {
    match name {
        "dancers" | "crowd" => card("Ondu Spiritdancer").unwrap(),
        "mirrors" => mirror("Cleric", "Rogue"),
        "copier" => copier("Copier", ""),
        "draws" => copier("Reader", r#",{"Draw":{}}"#),
        "pays" => copier("Payer", r#",{"LoseLife":{"who":"You","amount":2}}"#),
        "drains" => copier("Drainer", r#",{"LoseLife":{"who":"Opponents","amount":1}}"#),
        "sprouts" => creature("Bear", 0, &[Color::Green], 2, 2),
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
fn played(table: Engine, level: Level, seed: u64, most: usize) -> Engine {
    counted(table, level, seed, most).0
}

/// [`played`], with how many answers it took.
fn counted(mut table: Engine, level: Level, seed: u64, most: usize) -> (Engine, usize) {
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
            answers < most && permanents < 180,
            "{answers} answers, {permanents} permanents"
        );
    }
    (table, answers)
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
        assert!(
            run.first().is_some_and(|times| (3..=30).contains(times)),
            "{run:?}"
        );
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

/// An offered loop runs until its tokens win the next attack past the blockers or a few are there, until its
/// opponents are dead with rounds to spare, and for no more than half of the seat's life unless it wins first.
#[rstest]
#[case::enough_to_win((2, 0), (20, 20), (1, 0, 0), 8)]
#[case::past_the_blockers((2, 4), (20, 20), (1, 0, 0), 12)]
#[case::a_few_where_it_cannot_win((2, 0), (20, 400), (1, 0, 0), 4)]
#[case::no_more_than_it_needs((12, 0), (20, 20), (1, 0, 0), 0)]
#[case::until_the_opponent_is_dead((2, 0), (20, 20), (0, 0, -1), 46)]
#[case::by_three_a_round((2, 0), (20, 20), (0, 0, -3), 20)]
#[case::an_opponent_who_cannot_die((2, 0), (20, 0), (0, 0, -1), 100)]
#[case::one_that_would_kill_it_first((2, 0), (20, 20), (0, -1, -1), 0)]
#[case::all_but_one_to_win((2, 0), (21, 20), (0, -1, -1), 20)]
#[case::half_of_its_life((2, 0), (20, 60), (2, -1, 0), 10)]
#[case::life((2, 0), (20, 20), (0, 1, 0), 100)]
fn an_offered_loop_runs_as_often_as_it_is_of_use(
    #[case] (mine, theirs): (usize, usize),
    #[case] (life, against): (i32, i32),
    #[case] (tokens, own, foe): (u32, i64, i64),
    #[case] times: u32,
) {
    let bear = || ready(creature("Bear", 2, &[Color::Green], 2, 2));
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .life(0, life)
        .life(1, against)
        .battlefield(0, (0..mine).map(|_| bear()))
        .battlefield(1, (0..theirs).map(|_| bear()))
        .build()
        .unwrap();
    let changes = [(0, own), (1, foe)];
    let options = LoopOptions {
        cards: Vec::new(),
        per_iteration: LoopStep {
            tokens: (tokens > 0)
                .then(|| LoopTokens {
                    controller: pid(0),
                    name: "Bear".to_owned(),
                    count: tokens,
                })
                .into_iter()
                .collect(),
            life: changes
                .into_iter()
                .filter(|(_, change)| *change != 0)
                .map(|(seat, change)| LoopLife {
                    player: pid(seat),
                    change,
                })
                .collect(),
        },
        mandatory: false,
        bounded: own < 0 || foe < 0,
        max: 5000,
        asked: 0,
        can_draw: false,
    };
    let answer = match times {
        0 => LoopAnswer::Stop,
        times => LoopAnswer::Repeat(times),
    };
    assert_eq!(
        loop_answer_in(table.state(), pid(0), &options),
        Answer::Loop(answer)
    );
}

/// Loops that bring their own choice back once for each source, as Ondu Spiritdancer's tokens do: a bot stops as soon as
/// it has enough to win its next attack or a few of what they make, whatever else a round does to it.
#[rstest]
fn a_loop_ends_once_the_bot_has_what_it_can_use(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("dancers", "crowd", "mirrors", "copier", "draws", "pays", "sprouts")] name: &str,
    #[values(2, 4)] seats: usize,
) {
    let start = table(seats, name).build().unwrap();
    let before = start.state().zone(Zone::Battlefield).len();
    let (end, answers) = counted(start, level, 1, 4000);
    let made = end
        .state()
        .zone(Zone::Battlefield)
        .len()
        .saturating_sub(before);
    assert!(end.state().is_alive(pid(0)));
    assert!(
        answers <= 250 || name == "crowd" && answers <= ANSWERS,
        "{answers} answers"
    );
    assert!(made <= 60, "{made} more permanents");
}

/// Two bots that each copy what the other makes: neither goes on for ever, whether or not the engine sees the loop.
#[rstest]
fn two_bots_end_the_loop_they_drive_together(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("", r#",{"FlipCoin":{}}"#)] coin: &str,
    #[values(2, 4)] seats: usize,
) {
    let echo = made(
        "Echo",
        &format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{{"Type":"Creature"}},{{"ControlledBy":"Opponents"}}],"to":"Battlefield"}}}},"effects":[{{"May":{{"effects":[{{"CreateToken":{{"token":{{"CopyOf":{{"of":"Triggering"}}}}}}}}]}}}}{coin}]}}}}"#
        ),
    );
    let mut start = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .hand(0, [entering("Spark", r#"{"FlipCoin":{}}"#, "")]);
    for seat in 0..seats {
        start = start
            .battlefield(seat, [ready(echo.clone())])
            .library(seat, (0..20).map(|_| forest()));
    }
    let mut start = start.build().unwrap();
    let DecisionKind::Priority(options) = &start.decision().unwrap().kind else {
        panic!("{:?}", start.decision());
    };
    let cast = PriorityAction::CastSpell(options.castable[0]);
    start.apply(Answer::Priority(cast)).unwrap();
    let (end, answers) = counted(start, level, 1, 4000);
    let table = end.state().zone(Zone::Battlefield).len();
    assert!(answers <= ANSWERS && table <= 150);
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

/// Combats that bring the next one: each attack untaps the attackers and adds a combat phase, and whoever is attacked
/// gains more than it loses. The coin hides the loop from the engine, so the bot itself stops attacking; without the coin
/// the engine offers the loop.
#[rstest]
fn combats_that_win_nothing_end(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values("", r#",{"FlipCoin":{}}"#)] coin: &str,
    #[values(2, 3)] seats: usize,
) {
    let raider = made(
        "Raider",
        &format!(
            r#"{{"Triggered":{{"when":{{"Attacks":{{"what":["This"]}}}},"effects":[{{"Untap":{{"what":{{"Each":[{{"Type":"Creature"}},{{"ControlledBy":"You"}}]}}}}}},{{"AddPhase":{{"phases":["Combat"]}}}}{coin}]}}}}"#
        ),
    );
    let relief = r#"{"Triggered":{"when":{"AttacksPlayer":{"what":[{"Type":"Creature"}],"at":"You"}},"effects":[{"GainLife":{"who":"You","amount":5}}]}}"#;
    let relief = CardDefinition::new("Relief")
        .with_type(CardType::Enchantment)
        .with_rules(serde_json::from_str(relief).unwrap());
    let relief = Arc::new(relief);
    let mut start = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .battlefield(0, vec![ready(raider); 3]);
    for seat in 0..seats {
        start = start.library(seat, (0..20).map(|_| forest()));
        if seat > 0 {
            start = start.battlefield(seat, [ready(Arc::clone(&relief))]);
        }
    }
    let (end, answers) = counted(start.build().unwrap(), level, 1, 2000);
    let combats = end.state().turn().combats();
    assert!(combats <= 130 && answers <= 1500, "{combats} combats");
}

/// While the seat always puts what brings the loop back on top, what the loop is run for piles up below: with the first
/// ones waiting it goes on top.
#[rstest]
fn what_piles_up_on_the_stack_goes_on_top(#[values(2, 3)] seats: usize) {
    let mut table = table(seats, "drain").build().unwrap();
    let DecisionKind::Priority(options) = &table.decision().unwrap().kind else {
        panic!("{:?}", table.decision());
    };
    let cast = PriorityAction::CastSpell(options.castable[0]);
    table.apply(Answer::Priority(cast)).unwrap();
    let mut asked = 0;
    loop {
        let decision = table.decision().unwrap().clone();
        let answer = match &decision.kind {
            DecisionKind::OrderTriggers(options) => {
                let named = |at: &usize| {
                    let source = table.state().object(options.triggers[*at].source.id);
                    source.unwrap().card().name.clone()
                };
                let mut order: Vec<usize> = (0..options.triggers.len()).collect();
                order.sort_by_key(|at| named(at) != "Draining Growth");
                if let Some(piled) = piled_on_top(&table, pid(0), options) {
                    let Answer::OrderTriggers(TriggersChoice(piled)) = piled else {
                        panic!("{piled:?}");
                    };
                    assert_eq!(named(piled.last().unwrap()), "Draining Growth");
                    break;
                }
                asked += 1;
                Answer::OrderTriggers(TriggersChoice(order))
            }
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        table.apply(answer).unwrap();
        assert!(asked < 20);
    }
    assert!(asked >= AGAIN, "{asked}");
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
    assert!((14..30).contains(&permanents), "{permanents} permanents");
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
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values(2, 4)] seats: usize,
) {
    let angel = creature("Angel", 4, &[Color::White], 6, 6);
    let theirs = vec![angel, card("Thran Dynamo").unwrap()];
    let end = played(vensers(seats, theirs), level, 3, 300);
    let copied = |event: &&Event| matches!(event, Event::TokenCreated(_));
    let tokens = end.events().iter().filter(copied).count();
    assert!(tokens >= 2, "{tokens} tokens");
}

/// Two Black Bolts ("whenever this becomes the target of a spell or ability an opponent controls, destroy target nonland
/// permanent that player controls") that are each other's best target bring each other back before anything resolves:
/// after three a bot aims at something else, in play and in the games in its head.
#[rstest]
fn triggers_that_set_each_other_off_on_the_stack_come_to_an_end(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
    #[values(2, 4)] seats: usize,
) {
    let bolt = || ready(card("Black Bolt, Inhuman King").unwrap());
    let poke = entering(
        "Poke",
        r#"{"Tap":{"what":{"Target":0}}}"#,
        r#""targets":[{"what":{"Object":[{"Type":"Creature"},{"ControlledBy":"Opponents"}]}}],"#,
    );
    let wall = || ready(creature("Wall", 1, &[Color::White], 0, 1));
    let mut scenario = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .hand(0, [poke])
        .battlefield(0, [bolt(), wall()])
        .battlefield(1, [bolt(), wall()]);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut table = scenario.build().unwrap();
    let DecisionKind::Priority(options) = &table.decision().unwrap().kind else {
        panic!("{:?}", table.decision());
    };
    let cast = PriorityAction::CastSpell(options.castable[0]);
    table.apply(Answer::Priority(cast)).unwrap();
    let (end, _) = counted(table, level, 3, 200);
    let put = |event: &&Event| matches!(event, Event::AbilityPutOnStack(_));
    let triggers = end.events().iter().filter(put).count();
    assert!(triggers <= 2 * AGAIN + 2, "{triggers} triggers");
}

/// Rionya's tokens of Redoubled Stormsinger, whose attack triggers each double them, three times over with two Harmonic
/// Prodigies: thousands of tokens in the games in a bot's head, which end with the first few dozen. It answers up to
/// the attack and makes it.
#[rstest]
fn tokens_that_double_with_every_trigger_end_a_game_in_the_head(
    #[values(Level::Easy, Level::Normal, Level::Hard)] level: Level,
) {
    let named = |name: &str| ready(card(name).unwrap());
    let mut scenario = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .hand(0, [forest()])
        .battlefield(
            0,
            [
                named("Rionya, Fire Dancer"),
                named("Harmonic Prodigy"),
                named("Harmonic Prodigy"),
                named("Redoubled Stormsinger"),
            ],
        )
        .battlefield(1, [ready(creature("Wall", 1, &[Color::White], 0, 1))]);
    for seat in 0..2 {
        scenario = scenario.library(seat, (0..20).map(|_| forest()));
    }
    let mut table = scenario.build().unwrap();
    let mut bots = [0, 1].map(|seat| match level {
        Level::Hard => paced_brain(level, 3, pid(seat)),
        _ => brain(level, 3, pid(seat), false),
    });
    for _ in 0..40 {
        let decision = table.decision().unwrap().clone();
        let answer = bots[decision.player.index()].choose(&decision, Some(&table));
        if let Answer::DeclareAttackers(attack) = &answer {
            assert!(attack.len() > 1, "{attack:?}");
            return;
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    panic!("no attack");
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
