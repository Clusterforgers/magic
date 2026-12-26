//! Suite cases for the questions a play brings with it: how an amount is shared, which extra costs and modes are worth
//! it, how big X is, what a copy becomes and which effect applies first; beside each the table where the same answer is
//! wrong.

use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::characteristics;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, PresetPermanent};

use super::{
    FLYING, NONE, SuiteError, Table, Until, beast, body, filler, lands, lost, named,
    on_battlefield, on_stack, outcome, own_main, real, table, to_seat0, walker,
};
use crate::cards::{forest, island, mountain, plains, swamp};
use crate::driver::Driver;
use crate::scenario::{Scenario, ready, with_counters};

/// Seat 0's main phase with the cards `hand` over `mine`, against `theirs` at `life`.
pub(super) fn main_table(
    hand: &[&str],
    mine: Vec<PresetPermanent>,
    theirs: Vec<PresetPermanent>,
    life: i32,
) -> Result<Driver, SuiteError> {
    let hand = hand
        .iter()
        .map(|name| real(name))
        .collect::<Result<_, _>>()?;
    Ok(Driver::from_scenario(
        own_main(hand, mine, theirs, 3).life(1, life),
    )?)
}

/// The power of the permanent named `name`, 0 when it is gone.
pub(super) fn power(engine: &Engine, name: &str) -> i32 {
    let body = named(engine, name)
        .and_then(|id| characteristics(engine.state(), id))
        .and_then(|chars| chars.power);
    body.unwrap_or(0)
}

/// How many creatures of `power` seat 0 controls.
fn owned(engine: &Engine, power: i32) -> usize {
    let state = engine.state();
    let seat = PlayerId::from_index(0);
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| Some((*id, state.object(*id)?)))
        .filter(|(_, object)| object.controller() == seat)
        .filter(|(id, _)| {
            characteristics(state, *id).is_some_and(|chars| chars.power == Some(power))
        })
        .count()
}

/// A creature of `power` and `toughness` in play for the other side.
fn theirs(name: &str, power: i32, toughness: i32) -> PresetPermanent {
    ready(beast(name, 1, Color::Red, power, toughness, NONE))
}

/// Two damage kills both creatures of one toughness.
pub(super) fn split_the_bolt_over_two() -> Result<Table, SuiteError> {
    let two = vec![theirs("Raider A", 3, 1), theirs("Raider B", 3, 1)];
    let driver = main_table(&["Forked Bolt"], lands(mountain, 2), two, 20)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            !on_battlefield(e, "Raider A") && !on_battlefield(e, "Raider B")
        }),
    )
}

/// Two damage shared with a token spares the creature that matters.
pub(super) fn keep_the_bolt_whole_for_the_flyer() -> Result<Table, SuiteError> {
    let two = vec![body("Dread Kite", 4, 2, FLYING), theirs("Speck", 0, 1)];
    let driver = main_table(&["Forked Bolt"], lands(mountain, 2), two, 20)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Dread Kite")),
    )
}

/// Three damage goes where it kills: two at the tougher creature, one at the other.
pub(super) fn share_the_arc_by_toughness() -> Result<Table, SuiteError> {
    let two = vec![theirs("Hillside Brute", 4, 2), theirs("Raider", 3, 1)];
    let driver = main_table(&["Arc Lightning"], lands(mountain, 3), two, 20)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            !on_battlefield(e, "Hillside Brute") && !on_battlefield(e, "Raider")
        }),
    )
}

/// Creatures that die are no reason to leave a player at one life.
pub(super) fn all_of_the_arc_for_the_win() -> Result<Table, SuiteError> {
    let three = vec![
        theirs("Raider A", 3, 1),
        theirs("Raider B", 3, 1),
        theirs("Raider C", 3, 1),
    ];
    let driver = main_table(&["Arc Lightning"], lands(mountain, 3), three, 3)?;
    table(&driver, outcome(Until::TurnEnds, |e| lost(e, 1)))
}

/// The kicker is what kills.
pub(super) fn kick_the_burn_for_the_win() -> Result<Table, SuiteError> {
    let driver = main_table(
        &["Burst Lightning"],
        lands(mountain, 5),
        vec![theirs("Bystander", 2, 2)],
        4,
    )?;
    table(&driver, outcome(Until::TurnEnds, |e| lost(e, 1)))
}

/// A bolt for one mana leaves the mana for the creature in hand.
pub(super) fn leave_the_kicker_for_the_creature() -> Result<Table, SuiteError> {
    let mut hand = vec![real("Burst Lightning")?];
    hand.push(beast("Big Ally", 3, Color::Red, 5, 5, NONE));
    let driver = Driver::from_scenario(own_main(
        hand,
        lands(mountain, 5),
        vec![body("Quick Kite", 3, 2, FLYING)],
        3,
    ))?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            on_battlefield(e, "Big Ally") && !on_battlefield(e, "Quick Kite")
        }),
    )
}

/// Seat 1's `spell` (aimed at `targets`) on the stack over three creatures of seat 0, which holds `answer` with `own`
/// lands.
fn under_fire(
    spell: &str,
    targets: &[&str],
    answer: &str,
    own: Vec<PresetPermanent>,
) -> Result<Driver, SuiteError> {
    let mut mine = own;
    mine.extend([
        body("Our Dragon", 5, 5, FLYING),
        body("Our Giant", 5, 5, NONE),
        body("Our Knight", 4, 4, NONE),
    ]);
    let scenario = Scenario::new(2)
        .at(6, 1, Step::Main1)
        .hand(0, [real(answer)?])
        .battlefield(0, mine)
        .hand(1, std::iter::once(real(spell)?).chain(filler(3)))
        .battlefield(1, {
            let mut lands = lands(plains, 4);
            lands.extend(super::lands(swamp, 4));
            lands
        });
    on_stack(scenario, spell, targets)
}

/// Whether seat 0 still has its three creatures.
fn all_three(engine: &Engine) -> bool {
    ["Our Dragon", "Our Giant", "Our Knight"]
        .iter()
        .all(|name| on_battlefield(engine, name))
}

/// A card for the opponent is little for a board that survives the sweep.
pub(super) fn promise_the_gift_to_save_the_board() -> Result<Table, SuiteError> {
    let driver = under_fire("Wrath of God", &[], "Dawn's Truce", lands(plains, 2))?;
    table(&driver, outcome(Until::StepChanges, all_three))
}

/// A single creature is saved without a gift.
pub(super) fn no_gift_where_the_spell_is_enough() -> Result<Table, SuiteError> {
    let driver = under_fire(
        "Doom Blade",
        &["Our Dragon"],
        "Dawn's Truce",
        lands(plains, 2),
    )?;
    table(
        &driver,
        outcome(Until::StepChanges, |e| {
            let hand = Zone::Hand(PlayerId::from_index(1));
            all_three(e) && e.state().zone(hand).len() <= 3
        }),
    )
}

/// Of a charm's three modes one wins.
pub(super) fn the_charm_that_wins() -> Result<Table, SuiteError> {
    let mut mine = lands(mountain, 1);
    mine.extend(lands(plains, 1));
    let driver = main_table(&["Boros Charm"], mine, vec![theirs("Bystander", 2, 2)], 4)?;
    table(&driver, outcome(Until::TurnEnds, |e| lost(e, 1)))
}

/// Under a sweep another mode is right.
pub(super) fn the_charm_that_saves_the_board() -> Result<Table, SuiteError> {
    let mut mine = lands(mountain, 1);
    mine.extend(lands(plains, 1));
    let driver = under_fire("Wrath of God", &[], "Boros Charm", mine)?;
    table(&driver, outcome(Until::StepChanges, all_three))
}

/// All the mana goes into X when that wins.
pub(super) fn x_for_the_win() -> Result<Table, SuiteError> {
    let driver = main_table(
        &["Blaze"],
        lands(mountain, 7),
        vec![theirs("Bystander", 2, 2)],
        6,
    )?;
    table(&driver, outcome(Until::TurnEnds, |e| lost(e, 1)))
}

/// The bonus counter comes before the doubling.
pub(super) fn add_before_doubling() -> Result<Table, SuiteError> {
    let mut mine = lands(forest, 4);
    mine.push(ready(real("Hardened Scales")?));
    mine.push(ready(real("Branching Evolution")?));
    mine.push(body("Our Cub", 2, 2, NONE));
    let driver = main_table(&["New Horizons"], mine, lands(mountain, 3), 20)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| power(e, "Our Cub") == 6),
    )
}

/// The same with the enchantments the other way round on the table.
pub(super) fn add_before_doubling_whatever_came_first() -> Result<Table, SuiteError> {
    let mut mine = lands(forest, 4);
    mine.push(ready(real("Branching Evolution")?));
    mine.push(ready(real("Hardened Scales")?));
    mine.push(body("Our Cub", 2, 2, NONE));
    let driver = main_table(&["New Horizons"], mine, lands(mountain, 3), 20)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| power(e, "Our Cub") == 6),
    )
}

/// With no creature across the table a Clone copies the seat's own best.
pub(super) fn copy_our_own_best() -> Result<Table, SuiteError> {
    let mut mine = lands(island, 5);
    mine.push(body("Prize", 5, 5, FLYING));
    mine.push(body("Our Pup", 1, 1, NONE));
    let driver = main_table(&["Clone"], mine, lands(mountain, 4), 20)?;
    table(&driver, outcome(Until::TurnEnds, |e| owned(e, 5) == 2))
}

/// A Clone takes the better creature, whoever has it.
pub(super) fn copy_their_better_one() -> Result<Table, SuiteError> {
    let mut mine = lands(island, 5);
    mine.push(body("Our Pup", 1, 1, NONE));
    let mut other = lands(mountain, 4);
    other.push(body("Their Titan", 6, 6, NONE));
    let driver = main_table(&["Clone"], mine, other, 20)?;
    table(&driver, outcome(Until::TurnEnds, |e| owned(e, 6) == 1))
}

/// The trick goes to the creature that fights, not to the biggest one.
pub(super) fn pump_the_creature_that_fights() -> Result<Table, SuiteError> {
    let mut mine = lands(forest, 1);
    mine.push(body("Our Wurm", 5, 5, NONE));
    mine.push(body("Our Scout", 2, 2, NONE));
    let scenario = Scenario::new(2)
        .at(6, 0, Step::DeclareAttackers)
        .hand(0, [real("Giant Growth")?])
        .battlefield(0, mine)
        .battlefield(1, vec![body("Their Ogre", 4, 4, NONE)])
        .life(1, 30);
    let mut driver = Driver::from_scenario(scenario)?;
    driver.attack(&[("Our Wurm", 1), ("Our Scout", 1)])?;
    until(&mut driver, |kind| {
        matches!(kind, DecisionKind::DeclareBlockers(_))
    })?;
    driver.block(&[("Their Ogre", "Our Scout")])?;
    to_seat0(&mut driver)?;
    driver.begin_cast("Giant Growth")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            on_battlefield(e, "Our Scout") && !on_battlefield(e, "Their Ogre")
        }),
    )
}

/// Answers passively until the question `asked` looks for is pending.
fn until(driver: &mut Driver, asked: impl Fn(&DecisionKind) -> bool) -> Result<(), SuiteError> {
    for _ in 0..20 {
        let decision = driver.decision()?.clone();
        if asked(&decision.kind) {
            return Ok(());
        }
        driver.answer(Driver::passive_answer(&decision))?;
    }
    Err(SuiteError::NoDecision("question"))
}

/// Of two copies of a legend the one with the counters stays, whichever came first.
pub(super) fn keep_the_grown_legend() -> Result<Table, SuiteError> {
    let tyrant = "Terrian, World Tyrant";
    let mut mine = lands(forest, 5);
    mine.push(with_counters(
        ready(real(tyrant)?),
        CounterKind::PlusOnePlusOne,
        3,
    ));
    let mut driver = main_table(&[tyrant], mine, lands(mountain, 3), 20)?;
    driver.cast(tyrant)?;
    until(&mut driver, |kind| {
        matches!(kind, DecisionKind::ChooseCards(_))
    })?;
    table(
        &driver,
        outcome(Until::TurnEnds, move |e| {
            let state = e.state();
            state
                .zone(Zone::Battlefield)
                .iter()
                .any(|id| characteristics(state, *id).is_some_and(|chars| chars.power == Some(12)))
        }),
    )
}

/// Three creatures no small burn kills.
fn colossi() -> Vec<PresetPermanent> {
    ["Colossus A", "Colossus B", "Colossus C"]
        .map(|name| theirs(name, 6, 6))
        .into()
}

/// Two damage kills the flyer and only scratches the three creatures worth more.
pub(super) fn burn_the_one_that_dies() -> Result<Table, SuiteError> {
    let mut foes = colossi();
    foes.push(body("Quick Kite", 3, 2, FLYING));
    let mut driver = main_table(&["Burst Lightning"], lands(mountain, 1), foes, 20)?;
    driver.begin_cast("Burst Lightning")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Quick Kite")),
    )
}

/// Of two creatures the burn kills the better one dies, though the smaller takes less.
pub(super) fn burn_the_better_one_that_dies() -> Result<Table, SuiteError> {
    let mut foes = colossi();
    foes.extend([theirs("Speck", 1, 1), body("Dread Kite", 4, 3, FLYING)]);
    let mut driver = main_table(&["Lightning Bolt"], lands(mountain, 1), foes, 20)?;
    driver.begin_cast("Lightning Bolt")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Dread Kite")),
    )
}

/// The planeswalker within reach of the burn goes, not loyalty of the ones out of it.
pub(super) fn burn_the_walker_that_dies() -> Result<Table, SuiteError> {
    let foes = vec![
        walker("Garruk Wildspeaker", 7)?,
        walker("Sorin Markov", 8)?,
        walker("Ajani Goldmane", 7)?,
        walker("Jace Beleren", 3)?,
    ];
    let mut driver = main_table(&["Lightning Bolt"], lands(mountain, 1), foes, 20)?;
    driver.begin_cast("Lightning Bolt")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Jace Beleren")),
    )
}

/// A planeswalker out of reach is left for the creature the burn kills.
pub(super) fn burn_the_creature_beside_the_walkers() -> Result<Table, SuiteError> {
    let foes = vec![
        walker("Garruk Wildspeaker", 7)?,
        walker("Sorin Markov", 8)?,
        walker("Ajani Goldmane", 7)?,
        body("Quick Kite", 3, 2, FLYING),
    ];
    let mut driver = main_table(&["Burst Lightning"], lands(mountain, 1), foes, 20)?;
    driver.begin_cast("Burst Lightning")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Quick Kite")),
    )
}

/// Three damage shared out finishes the planeswalker and the creature it is enough for.
pub(super) fn share_the_arc_with_the_walker() -> Result<Table, SuiteError> {
    let mut foes = colossi();
    foes.extend([walker("Jace Beleren", 2)?, theirs("Raider", 3, 1)]);
    let mut driver = main_table(&["Arc Lightning"], lands(mountain, 3), foes, 20)?;
    driver.begin_cast("Arc Lightning")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            !on_battlefield(e, "Jace Beleren") && !on_battlefield(e, "Raider")
        }),
    )
}

/// Seat 0 with six small creatures and a big one, giving one up for `Ghoulcaller Gisa`'s Zombies.
pub(super) fn sacrifice_the_one_that_pays() -> Result<Table, SuiteError> {
    let mut mine = lands(swamp, 5);
    mine.push(ready(real("Ghoulcaller Gisa")?));
    mine.extend(
        [
            "Pup A", "Pup B", "Pup C", "Pup D", "Pup E", "Pup F", "Pup G", "Pup H",
        ]
        .map(|name| body(name, 1, 2, NONE)),
    );
    mine.push(body("Our Brute", 6, 1, NONE));
    let mut driver = main_table(&[], mine, lands(mountain, 3), 20)?;
    driver.begin_activation("Ghoulcaller Gisa")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| !on_battlefield(e, "Our Brute")),
    )
}

/// Where nothing is paid for the size, the least one is given up.
pub(super) fn sacrifice_the_least_one() -> Result<Table, SuiteError> {
    let mut mine = lands(swamp, 5);
    mine.extend(["Knight A", "Knight B", "Knight C"].map(|name| body(name, 4, 4, NONE)));
    mine.push(body("Pup", 1, 1, NONE));
    let mut driver = main_table(&["Fleshbag Marauder"], mine, lands(mountain, 3), 20)?;
    driver.cast("Fleshbag Marauder")?;
    until(&mut driver, |kind| {
        matches!(kind, DecisionKind::ChooseCards(_))
    })?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            ["Knight A", "Knight B", "Knight C"]
                .iter()
                .all(|name| on_battlefield(e, name))
        }),
    )
}
