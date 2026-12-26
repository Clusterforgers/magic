//! Suite cases for combat: each position where a good player makes a move that reading the creatures one by one
//! overlooks stands beside one where the same move is wrong.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::Supertype;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, PresetPermanent};

use super::{
    FLYING, NONE, SuiteError, Table, Until, answer, attack_table, attackers, attacking_names,
    beast, block_table, blocks, body, lands, lost, on_battlefield, outcome, real, table,
    to_seat0_blocks,
};
use crate::cards::{forest, island, mountain, swamp};
use crate::driver::Driver;
use crate::scenario::{Scenario, ready, tapped};

/// Seat 0 declares attackers at a table with an opponent per board of `theirs`, each with its life.
fn pod(
    mine: Vec<PresetPermanent>,
    own_life: i32,
    theirs: Vec<(i32, Vec<PresetPermanent>)>,
) -> Result<Engine, SuiteError> {
    let mut scenario = Scenario::new(theirs.len() + 1)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(0, mine)
        .life(0, own_life);
    for (at, (life, board)) in theirs.into_iter().enumerate() {
        scenario = scenario.battlefield(at + 1, board).life(at + 1, life);
    }
    Ok(scenario.build()?)
}

/// `n` creatures alike.
fn many(
    n: usize,
    name: &str,
    power: i32,
    toughness: i32,
    keys: &[Keyword],
) -> Vec<PresetPermanent> {
    (0..n).map(|_| body(name, power, toughness, keys)).collect()
}

/// A table judged by how many attack.
fn sends(engine: Engine, right: fn(usize) -> bool) -> Table {
    Table {
        engine,
        judge: answer(move |e, a| right(attacking_names(e, a).len())),
    }
}

/// A table judged by how many block.
fn walls(driver: &Driver, right: fn(usize) -> bool) -> Result<Table, SuiteError> {
    table(driver, answer(move |e, a| right(blocks(e, a).len())))
}

/// How many creatures of `answer` attack seat `seat`.
fn at_seat(answer: &mtg_engine::decision::Answer, seat: usize) -> usize {
    let aim = AttackTarget::Player(PlayerId::from_index(seat));
    attackers(answer)
        .iter()
        .filter(|(_, at)| *at == aim)
        .count()
}

// ---- How many attack ----

/// One blocker eats one of five; the other four are twelve damage.
pub(super) fn swarm_past_the_lone_giant() -> Result<Table, SuiteError> {
    let mine = many(5, "Raider", 3, 3, NONE);
    let engine = attack_table(mine, vec![body("Giant", 4, 4, NONE)], 20, 20)?;
    Ok(sends(engine, |n| n >= 4))
}

/// Two giants eat both of two.
pub(super) fn no_swarm_of_two_into_two_giants() -> Result<Table, SuiteError> {
    let engine = attack_table(
        many(2, "Raider", 3, 3, NONE),
        many(2, "Giant", 4, 4, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 0))
}

/// Two of three blockers kill the lone attacker together.
pub(super) fn no_attack_into_a_double_block() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Lone Giant", 4, 4, NONE)],
        many(3, "Guard", 3, 3, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 0))
}

/// Three small blockers together do not kill it.
pub(super) fn attack_into_three_who_cannot_kill() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Lone Giant", 4, 7, NONE)],
        many(3, "Guard", 2, 2, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 1))
}

// ---- What stops an attacker ----

/// Nothing blocks a creature that can't be blocked.
pub(super) fn send_the_unblockable() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![ready(real("Invisible Stalker")?)],
        many(2, "Giant", 4, 4, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 1))
}

/// The same body without the words stays home.
pub(super) fn keep_the_blockable_home() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Plain Stalker", 1, 1, NONE)],
        many(2, "Giant", 4, 4, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 0))
}

/// Seat 0's Black Knight before two creatures of `color`.
fn knight_against(color: Color) -> Result<Engine, SuiteError> {
    let guard = |name: &str| ready(beast(name, 2, color, 4, 4, NONE));
    attack_table(
        vec![ready(real("Black Knight")?)],
        vec![guard("Guard A"), guard("Guard B")],
        20,
        20,
    )
}

/// White creatures cannot block a creature with protection from white.
pub(super) fn protection_walks_past() -> Result<Table, SuiteError> {
    Ok(sends(knight_against(Color::White)?, |n| n == 1))
}

/// Green ones can.
pub(super) fn protection_from_another_colour_does_not() -> Result<Table, SuiteError> {
    Ok(sends(knight_against(Color::Green)?, |n| n == 0))
}

/// A lone creature cannot block a creature with menace.
pub(super) fn menace_past_the_lone_giant() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Prowler", 3, 3, &[Keyword::Menace])],
        vec![body("Giant", 5, 5, NONE)],
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 1))
}

/// Two giants can.
pub(super) fn no_menace_into_two_giants() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Prowler", 3, 3, &[Keyword::Menace])],
        many(2, "Giant", 5, 5, NONE),
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 0))
}

/// A first striker kills the small blockers before they strike back.
pub(super) fn first_strike_attacks_the_small() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Duelist", 4, 2, &[Keyword::FirstStrike])],
        vec![body("Pup", 2, 1, NONE)],
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 1))
}

/// Without first strike the duelist trades with a pup.
pub(super) fn no_even_trade_with_a_pup() -> Result<Table, SuiteError> {
    let engine = attack_table(
        vec![body("Duelist", 4, 2, NONE)],
        vec![body("Pup", 2, 1, NONE)],
        20,
        20,
    )?;
    Ok(sends(engine, |n| n == 0))
}

// ---- Several opponents ----

/// Two players without blockers, each dead to one of the two attackers.
pub(super) fn kill_two_players_at_once() -> Result<Table, SuiteError> {
    let engine = pod(
        many(2, "Raider", 3, 3, NONE),
        30,
        vec![
            (3, lands(mountain, 3)),
            (3, lands(mountain, 3)),
            (30, vec![body("Bear", 2, 2, NONE)]),
        ],
    )?;
    Ok(Table {
        engine,
        judge: answer(|_, a| at_seat(a, 1) == 1 && at_seat(a, 2) == 1),
    })
}

/// Both at the one player whom only both kill.
pub(super) fn both_at_the_one_both_kill() -> Result<Table, SuiteError> {
    let engine = pod(
        many(2, "Raider", 3, 3, NONE),
        30,
        vec![
            (6, lands(mountain, 3)),
            (6, lands(mountain, 3)),
            (30, vec![body("Bear", 2, 2, NONE)]),
        ],
    )?;
    Ok(Table {
        engine,
        judge: answer(|_, a| at_seat(a, 1) == 2 || at_seat(a, 2) == 2),
    })
}

/// The three opponents' boards could kill the seat if all of them came, whether the flyer is home or not.
pub(super) fn a_crowded_table_does_not_hold_the_flyer() -> Result<Table, SuiteError> {
    let guards = || many(4, "Guard", 4, 4, NONE);
    let engine = pod(
        vec![body("Drake", 5, 5, FLYING)],
        40,
        vec![(40, guards()), (40, guards()), (40, guards())],
    )?;
    Ok(sends(engine, |n| n == 1))
}

/// The one creature that keeps the seat alive stays home.
pub(super) fn the_last_wall_stays_home() -> Result<Table, SuiteError> {
    let engine = pod(
        vec![body("Drake", 5, 5, FLYING)],
        6,
        vec![
            (40, vec![body("Wurm", 7, 7, NONE)]),
            (40, lands(mountain, 3)),
        ],
    )?;
    Ok(sends(engine, |n| n == 0))
}

/// A creature that must attack goes where nothing eats it.
pub(super) fn the_forced_attacker_goes_where_it_lives() -> Result<Table, SuiteError> {
    let engine = pod(
        vec![ready(real("Ares, God of War")?)],
        40,
        vec![(40, many(3, "Giant", 6, 6, NONE)), (40, lands(mountain, 3))],
    )?;
    Ok(Table {
        engine,
        judge: answer(|_, a| at_seat(a, 2) == 1),
    })
}

// ---- Other ways to win and to die ----

/// Triggers of attacking creatures kill, whatever the blockers do.
fn hellrider_at(life: i32) -> Result<Engine, SuiteError> {
    let mut mine = vec![ready(real("Hellrider")?)];
    mine.extend(many(2, "Goblin", 1, 1, NONE));
    attack_table(mine, many(4, "Giant", 5, 5, NONE), 20, life)
}

/// Three attackers are three damage before blocks.
pub(super) fn attack_for_the_triggers_that_kill() -> Result<Table, SuiteError> {
    Ok(sends(hellrider_at(3)?, |n| n == 3))
}

/// At twenty life the same attack throws the team away.
pub(super) fn no_attack_for_triggers_that_do_not() -> Result<Table, SuiteError> {
    Ok(sends(hellrider_at(20)?, |n| n == 0))
}

/// Seat 1's infect flyer attacks seat 0, who has a flyer worth far more and `poison` counters.
fn stung(poison: u32) -> Result<Driver, SuiteError> {
    let scenario = Scenario::new(2)
        .at(6, 1, Step::DeclareAttackers)
        .battlefield(0, vec![body("Prize Drake", 5, 1, FLYING)])
        .battlefield(1, vec![ready(real("Plague Stinger")?)])
        .counters(0, CounterKind::Poison, poison)
        .life(0, 40);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Plague Stinger", 0)])?;
    to_seat0_blocks(&mut driver)?;
    Ok(driver)
}

/// The tenth poison counter loses the game.
pub(super) fn block_the_tenth_poison() -> Result<Table, SuiteError> {
    walls(&stung(9)?, |n| n == 1)
}

/// The first does not cost a prize.
pub(super) fn take_the_first_poison() -> Result<Table, SuiteError> {
    walls(&stung(0)?, |n| n == 0)
}

/// An infect creature nothing can block and a player at nine poison counters, with others at the table.
pub(super) fn deal_the_tenth_poison() -> Result<Table, SuiteError> {
    let engine = Scenario::new(3)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(0, vec![ready(real("Plague Stinger")?)])
        .battlefield(1, many(3, "Giant", 6, 6, NONE))
        .life(1, 40)
        .battlefield(2, vec![body("Bear", 2, 2, NONE)])
        .life(2, 40)
        .counters(2, CounterKind::Poison, 9)
        .build()?;
    Ok(Table {
        engine,
        judge: answer(|_, a| at_seat(a, 2) == 1),
    })
}

/// A legendary creature to lead a deck.
fn general(name: &str, power: i32, toughness: i32) -> Arc<CardDefinition> {
    let mut card = Arc::unwrap_or_clone(beast(name, 2, Color::Red, power, toughness, NONE));
    card.supertypes.insert(Supertype::Legendary);
    Arc::new(card)
}

/// Seat 1's commander of `power` has hit seat 0 (at 120 life) once and attacks again; seat 0 has a prize to block with.
fn general_strikes_again(power: i32) -> Result<Driver, SuiteError> {
    let scenario = Scenario::new(2)
        .format(Arc::new(Commander))
        .at(5, 1, Step::Main1)
        .commanders(1, [general("Warlord", power, 12)])
        .battlefield(1, lands(mountain, 3))
        .battlefield(
            0,
            vec![tapped(beast("Prize Beast", 2, Color::Green, 5, 5, NONE))],
        )
        .library(0, (0..20).map(|_| forest()))
        .library(1, (0..20).map(|_| forest()))
        .life(0, 120);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Warlord")?;
    for _ in 0..2 {
        driver.pass()?;
    }
    driver.idle_until(7, Step::DeclareAttackers)?;
    driver.attack(&[("Warlord", 0)])?;
    driver.idle_until(9, Step::DeclareAttackers)?;
    driver.attack(&[("Warlord", 0)])?;
    to_seat0_blocks(&mut driver)?;
    Ok(driver)
}

/// The twenty-first damage of one commander loses the game at any life.
pub(super) fn chump_the_twenty_first_damage() -> Result<Table, SuiteError> {
    walls(&general_strikes_again(11)?, |n| n == 1)
}

/// The sixteenth does not.
pub(super) fn no_chump_before_the_twenty_first() -> Result<Table, SuiteError> {
    walls(&general_strikes_again(8)?, |n| n == 0)
}

/// Seat 0's commander of `power` has hit seat 1 (at 120 life) once; now seat 1 has one small blocker and seat 0 a
/// second creature that can take it.
fn our_general_again(power: i32) -> Result<Engine, SuiteError> {
    let scenario = Scenario::new(3)
        .format(Arc::new(Commander))
        .at(4, 0, Step::Main1)
        .commanders(0, [general("Warlord", power, 6)])
        .battlefield(0, lands(mountain, 3))
        .battlefield(2, many(3, "Giant", 9, 9, NONE))
        .library(0, (0..20).map(|_| forest()))
        .library(1, (0..20).map(|_| forest()))
        .library(2, (0..20).map(|_| forest()))
        .life(0, 200)
        .life(1, 120)
        .life(2, 120);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.cast("Warlord")?;
    for _ in 0..3 {
        driver.pass()?;
    }
    driver.idle_until(7, Step::DeclareAttackers)?;
    driver.attack(&[("Warlord", 1)])?;
    driver.idle_until(10, Step::DeclareAttackers)?;
    Ok(driver.engine().clone())
}

/// A player with ten damage of the commander on them and no blocker dies to eleven more.
pub(super) fn finish_with_the_commander() -> Result<Table, SuiteError> {
    Ok(Table {
        engine: our_general_again(11)?,
        judge: answer(|_, a| at_seat(a, 1) == 1),
    })
}

// ---- Blocks ----

/// Three together kill what two do not.
pub(super) fn three_blocks_kill_the_colossus() -> Result<Table, SuiteError> {
    let driver = block_table(
        many(3, "Guard", 3, 3, NONE),
        vec![body("Colossus", 7, 9, NONE)],
        &["Colossus"],
        20,
    )?;
    walls(&driver, |n| n == 3)
}

/// Three that do not kill it die for nothing.
pub(super) fn no_three_blocks_for_nothing() -> Result<Table, SuiteError> {
    let driver = block_table(
        many(3, "Guard", 3, 3, NONE),
        vec![body("Colossus", 7, 12, NONE)],
        &["Colossus"],
        30,
    )?;
    walls(&driver, |n| n == 0)
}

/// Seat 0 with Drudge Skeletons and a Swamp, attacked by a 3/3.
fn skeletons(swamp_ready: bool) -> Result<Driver, SuiteError> {
    let land = if swamp_ready {
        ready(swamp())
    } else {
        tapped(swamp())
    };
    block_table(
        vec![ready(real("Drudge Skeletons")?), land],
        vec![body("Raider", 3, 3, NONE)],
        &["Raider"],
        20,
    )
}

/// A creature that regenerates blocks and lives.
pub(super) fn skeletons_block_and_regenerate() -> Result<Table, SuiteError> {
    table(
        &skeletons(true)?,
        outcome(Until::CombatEnds, |e| {
            on_battlefield(e, "Drudge Skeletons") && life(e, 0) == 20
        }),
    )
}

/// Without the mana it stays out of the way.
pub(super) fn skeletons_without_mana_do_not_block() -> Result<Table, SuiteError> {
    walls(&skeletons(false)?, |n| n == 0)
}

/// The life of seat `seat`.
fn life(engine: &Engine, seat: usize) -> i32 {
    let player = engine.state().player(PlayerId::from_index(seat));
    player.map_or(0, mtg_engine::player::Player::life)
}

// ---- Before and after blocks ----

/// Seat 0 in its first main phase with Rogue's Passage and four lands, a 6/6 and three blockers before it.
fn passage(their_life: i32) -> Result<Driver, SuiteError> {
    let mut mine = lands(mountain, 4);
    mine.push(ready(real("Rogue's Passage")?));
    mine.push(body("Brute", 6, 6, NONE));
    Ok(Driver::from_scenario(
        Scenario::new(2)
            .at(5, 0, Step::Main1)
            .battlefield(0, mine)
            .battlefield(1, many(3, "Giant", 7, 7, NONE))
            .life(1, their_life),
    )?)
}

/// A creature made unblockable before combat wins the game.
pub(super) fn passage_for_the_win() -> Result<Table, SuiteError> {
    table(&passage(6)?, outcome(Until::CombatEnds, |e| lost(e, 1)))
}

/// It also deals six a turn with mana nothing else needs.
pub(super) fn passage_for_six() -> Result<Table, SuiteError> {
    table(
        &passage(40)?,
        outcome(Until::CombatEnds, |e| life(e, 1) == 34),
    )
}

/// A blocker tapped before combat lets the attack through.
pub(super) fn tap_the_blocker_first() -> Result<Table, SuiteError> {
    let mut mine = lands(mountain, 2);
    mine.push(ready(real("Raft Security Officer")?));
    mine.extend(many(1, "Brute", 5, 5, NONE));
    let driver = Driver::from_scenario(
        Scenario::new(2)
            .at(5, 0, Step::Main1)
            .battlefield(0, mine)
            .battlefield(1, vec![body("Giant", 6, 6, NONE)])
            .life(1, 20),
    )?;
    table(&driver, outcome(Until::CombatEnds, |e| life(e, 1) <= 15))
}

/// A ninja takes the place of the attacker nobody blocked.
pub(super) fn the_ninja_comes_in() -> Result<Table, SuiteError> {
    let mut mine = lands(island, 2);
    mine.push(body("Scout", 1, 1, NONE));
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(5, 0, Step::DeclareAttackers)
            .hand(0, [real("Ninja of the Deep Hours")?])
            .battlefield(0, mine)
            .battlefield(1, lands(mountain, 3)),
    )?;
    driver.attack(&[("Scout", 1)])?;
    driver.idle_until(5, Step::DeclareBlockers)?;
    super::to_seat0(&mut driver)?;
    table(&driver, outcome(Until::CombatEnds, |e| life(e, 1) == 18))
}

/// Seat 0's creature is blocked and dies; an outlet turns it into a counter first.
pub(super) fn sacrifice_what_dies_anyway() -> Result<Table, SuiteError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(5, 0, Step::DeclareAttackers)
            .battlefield(
                0,
                vec![
                    ready(real("Carrion Feeder")?),
                    body("Doomed Bear", 2, 2, NONE),
                ],
            )
            .battlefield(1, vec![body("Giant", 4, 4, NONE)]),
    )?;
    driver.attack(&[("Doomed Bear", 1)])?;
    driver.idle_until(5, Step::DeclareBlockers)?;
    driver.block(&[("Giant", "Doomed Bear")])?;
    super::to_seat0(&mut driver)?;
    table(
        &driver,
        outcome(Until::CombatEnds, |e| {
            let grave = e.state().zone(Zone::Graveyard(PlayerId::from_index(0)));
            let fed = super::named(e, "Carrion Feeder")
                .and_then(|id| e.state().object(id))
                .and_then(|o| o.permanent())
                .is_some_and(|p| p.counters_of(&CounterKind::PlusOnePlusOne) == 1);
            grave.len() == 1 && fed
        }),
    )
}

/// Seat 0 may attack a 3/3 into a lone 4/4 with Giant Growth in hand.
fn growth_behind(land: PresetPermanent) -> Result<Engine, SuiteError> {
    Ok(Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .hand(0, [real("Giant Growth")?])
        .battlefield(0, vec![body("Raider", 3, 3, NONE), land])
        .battlefield(1, vec![body("Guard", 4, 4, NONE)])
        .build()?)
}

/// An attack with the trick in hand and the mana up.
pub(super) fn attack_with_the_trick_up() -> Result<Table, SuiteError> {
    Ok(sends(growth_behind(ready(forest()))?, |n| n == 1))
}

/// The same attack without the mana.
pub(super) fn no_attack_without_the_mana() -> Result<Table, SuiteError> {
    Ok(sends(growth_behind(tapped(forest()))?, |n| n == 0))
}

/// Exerting costs an untap step and gives another combat with every other creature.
pub(super) fn exert_for_the_second_combat() -> Result<Table, SuiteError> {
    let mut mine = vec![ready(real("Combat Celebrant")?)];
    mine.extend(many(3, "Raider", 4, 4, NONE));
    let engine = attack_table(mine, lands(mountain, 3), 20, 28)?;
    Ok(Table {
        engine,
        judge: outcome(Until::TurnEnds, |e| lost(e, 1)),
    })
}
