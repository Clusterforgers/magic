//! Suite cases for plays any person makes without thinking: hitting the player who is open, taking a sure kill, blocking
//! enough to live, naming what is on the table, giving up the least and putting quiet permanents down.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::Answer;
use mtg_engine::turn::Step;
use mtg_engine::{Engine, PresetPermanent};

use super::{
    FLYING, NONE, SuiteError, Table, Until, answer, attack_table, attackers, beast, block_table,
    blocks, body, lands, named, on_battlefield, outcome, own_main, real, table, to_seat0,
};
use crate::cards::{forest, mountain, plains, swamp};
use crate::driver::Driver;
use crate::scenario::{Scenario, ready, tapped};

/// Seat 0 declares attackers at a table of `theirs`, one board per opponent, all at `life`.
fn pod_attack(
    mine: Vec<PresetPermanent>,
    theirs: Vec<Vec<PresetPermanent>>,
    life: i32,
) -> Result<Engine, SuiteError> {
    let mut scenario = Scenario::new(theirs.len() + 1)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(0, mine);
    for (at, board) in theirs.into_iter().enumerate() {
        scenario = scenario.battlefield(at + 1, board).life(at + 1, life);
    }
    Ok(scenario.build()?)
}

/// Whether every one of `n` attackers of an answer attacks seat `seat`.
fn all_at(answer: &Answer, n: usize, seat: usize) -> bool {
    let attack = attackers(answer);
    attack.len() == n
        && attack
            .iter()
            .all(|(_, target)| *target == AttackTarget::Player(PlayerId::from_index(seat)))
}

/// Walls of two opponents say nothing about the third, who has no creature.
pub(super) fn walls_elsewhere_do_not_stop_an_attack() -> Result<Table, SuiteError> {
    let wall = || vec![body("Wall A", 0, 6, NONE), body("Wall B", 3, 6, NONE)];
    let engine = pod_attack(
        vec![body("Ours A", 3, 3, NONE), body("Ours B", 3, 3, NONE)],
        vec![wall(), lands(mountain, 4), wall()],
        20,
    )?;
    Ok(Table {
        engine,
        judge: answer(|_, a| all_at(a, 2, 2)),
    })
}

/// A player with only tapped creatures is dead on the board.
pub(super) fn tapped_blockers_do_not_save_anyone() -> Result<Table, SuiteError> {
    let asleep = |name: &str| tapped(beast(name, 2, Color::Green, 5, 5, NONE));
    let engine = attack_table(
        vec![body("Ours A", 3, 3, NONE), body("Ours B", 3, 3, NONE)],
        vec![asleep("Asleep A"), asleep("Asleep B"), asleep("Asleep C")],
        4,
        6,
    )?;
    Ok(Table {
        engine,
        judge: answer(|_, a| all_at(a, 2, 1)),
    })
}

/// At a table of four the player within reach dies, whoever leads.
pub(super) fn kill_the_player_within_reach() -> Result<Table, SuiteError> {
    let scenario = Scenario::new(4)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(
            0,
            vec![
                body("Drake A", 2, 2, FLYING),
                body("Drake B", 2, 2, FLYING),
                body("Drake C", 2, 2, FLYING),
            ],
        )
        .battlefield(
            1,
            vec![body("Leader A", 6, 6, NONE), body("Leader B", 6, 6, NONE)],
        )
        .life(1, 40)
        .battlefield(
            2,
            vec![body("Weak A", 2, 3, NONE), body("Weak B", 2, 3, NONE)],
        )
        .life(2, 6)
        .battlefield(3, vec![body("Back A", 2, 2, NONE)])
        .life(3, 25);
    Ok(Table {
        engine: scenario.build()?,
        judge: answer(|_, a| all_at(a, 3, 2)),
    })
}

/// One chump block of three saves nobody; three do.
pub(super) fn block_all_three_to_live() -> Result<Table, SuiteError> {
    let driver = block_table(
        vec![
            body("Chump A", 1, 1, NONE),
            body("Chump B", 1, 1, NONE),
            body("Chump C", 1, 1, NONE),
        ],
        vec![
            body("Raider A", 4, 4, NONE),
            body("Raider B", 4, 4, NONE),
            body("Raider C", 4, 4, NONE),
        ],
        &["Raider A", "Raider B", "Raider C"],
        4,
    )?;
    table(&driver, answer(|e, a| blocks(e, a).len() == 3))
}

/// Seat 0's first main phase with only `card` in hand over `mana` lands of `land`, and `mine` against `theirs`.
fn lone_card(
    name: &str,
    land: fn() -> Arc<CardDefinition>,
    mana: usize,
    mine: Vec<PresetPermanent>,
    theirs: Vec<PresetPermanent>,
) -> Result<Driver, SuiteError> {
    let mut own = lands(land, mana);
    own.extend(mine);
    Ok(Driver::from_scenario(own_main(
        vec![real(name)?],
        own,
        theirs,
        4,
    ))?)
}

/// The creature type chosen is the one of the seat's own creatures.
pub(super) fn choose_the_type_we_play() -> Result<Table, SuiteError> {
    let mut mine = Vec::new();
    for _ in 0..3 {
        mine.push(ready(real("Llanowar Elves")?));
    }
    let driver = lone_card("Adaptive Automaton", forest, 3, mine, lands(mountain, 3))?;
    table(
        &driver,
        // Three Elves that hit for two each.
        outcome(Until::TurnEnds, |e| {
            e.state()
                .player(PlayerId::from_index(1))
                .is_some_and(|p| p.life() == 14)
        }),
    )
}

/// The name chosen is the ability on the other side of the table.
pub(super) fn name_what_they_activate() -> Result<Table, SuiteError> {
    let mut theirs = lands(swamp, 4);
    theirs.push(ready(real("Serpent Generator")?));
    let driver = lone_card("Pithing Needle", plains, 2, vec![], theirs)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            named(e, "Pithing Needle")
                .and_then(|id| mtg_engine::standing::chosen_for(e.state(), id))
                .is_some_and(|chosen| format!("{chosen:?}").contains("Serpent Generator"))
        }),
    )
}

/// Made to sacrifice a creature, the seat keeps the one that works for it every turn.
pub(super) fn sacrifice_the_idle_creature() -> Result<Table, SuiteError> {
    let scenario = Scenario::new(2)
        .at(5, 1, Step::Main1)
        .battlefield(
            0,
            vec![
                ready(real("Cephalid Looter")?),
                body("Idle Pup", 1, 1, NONE),
                body("Prize", 5, 5, FLYING),
            ],
        )
        .hand(1, [real("Consuming Vapors")?])
        .battlefield(1, lands(swamp, 4));
    let mut driver = Driver::from_scenario(scenario)?;
    let seat = driver.target_player(0);
    driver.cast_at("Consuming Vapors", &[seat])?;
    to_seat0(&mut driver)?;
    table(
        &driver,
        outcome(Until::StepChanges, |e| {
            !on_battlefield(e, "Idle Pup")
                && on_battlefield(e, "Cephalid Looter")
                && on_battlefield(e, "Prize")
        }),
    )
}

/// A creature that drew its card when it entered is a 1/1: removal goes at the bigger body.
pub(super) fn kill_the_brute_not_the_spent_drawer() -> Result<Table, SuiteError> {
    let mut theirs = lands(forest, 4);
    theirs.push(ready(real("Elvish Visionary")?));
    theirs.push(body("Brute", 4, 4, NONE));
    let driver = lone_card("Doom Blade", swamp, 2, vec![], theirs)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            on_battlefield(e, "Elvish Visionary") && !on_battlefield(e, "Brute")
        }),
    )
}

/// A permanent that does nothing yet does less in the hand.
pub(super) fn put_the_quiet_permanent_down() -> Result<Table, SuiteError> {
    let driver = lone_card("Swiftfoot Boots", plains, 3, vec![], lands(mountain, 3))?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| on_battlefield(e, "Swiftfoot Boots")),
    )
}
