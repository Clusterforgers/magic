//! Suite cases of plays whose questions were judged by another measure than the play: modes that cost mana, an X asked
//! for before the attack it is for, a land that pays for a bigger X, and what a wall is worth; beside each the table
//! where the same answer is wrong.

use mtg_cards::keyword::Keyword;
use mtg_engine::PresetPermanent;
use mtg_engine::zones::Zone;

use super::picks::{main_table, power};
use super::{
    Case, FLYING, NONE, SuiteError, Table, Theme, Until, body, lands, lost, on_battlefield,
    outcome, real, table,
};
use crate::cards::{forest, island, plains};
use crate::scenario::ready;

/// Collective Resistance with `count` Forests against the artifact `artifact` and the enchantment `enchantment`: whether
/// each of `gone` is off the table and the rest is not.
fn resist(
    count: usize,
    artifact: &'static str,
    enchantment: &'static str,
    gone: &'static [&'static str],
) -> Result<Table, SuiteError> {
    let theirs = vec![ready(real(artifact)?), ready(real(enchantment)?)];
    let mut driver = main_table(&["Collective Resistance"], lands(forest, count), theirs, 20)?;
    driver.begin_cast("Collective Resistance")?;
    table(
        &driver,
        outcome(Until::TurnEnds, move |e| {
            [artifact, enchantment]
                .iter()
                .all(|name| on_battlefield(e, name) != gone.contains(name))
        }),
    )
}

/// The mana pays for one mode, and the second one is the better.
fn destroy_the_enchantment_that_matters() -> Result<Table, SuiteError> {
    resist(2, "Alchemist's Vial", "Angelic Chorus", &["Angelic Chorus"])
}

/// The mana pays for one mode, and the first one is the better.
fn destroy_the_artifact_that_matters() -> Result<Table, SuiteError> {
    resist(
        2,
        "The Immortal Sun",
        "Angelic Chorus",
        &["The Immortal Sun"],
    )
}

/// The mana pays for both.
fn destroy_the_artifact_and_the_enchantment() -> Result<Table, SuiteError> {
    let gone = &["The Immortal Sun", "Angelic Chorus"];
    resist(3, "The Immortal Sun", "Angelic Chorus", gone)
}

/// Five giants stand before three of ours: with an X of three they walk past for the win, and a bigger X takes the
/// mana of the answer in hand.
fn slip_the_team_past_the_giants() -> Result<Table, SuiteError> {
    let ours = ["Our Wurm A", "Our Wurm B", "Our Wurm C"].map(|name| body(name, 4, 4, NONE));
    let mut mine = lands(island, 8);
    mine.extend(ours);
    let giants = (0..5).map(|at| body(&format!("Giant {at}"), 6, 6, NONE));
    let driver = main_table(
        &["Open into Wonder", "Counterspell"],
        mine,
        giants.collect(),
        12,
    )?;
    table(&driver, outcome(Until::TurnEnds, |e| lost(e, 1)))
}

/// The Horde of two Forests and the land in hand is one counter bigger after the land.
fn the_land_before_the_horde() -> Result<Table, SuiteError> {
    let driver = main_table(
        &["Hormagaunt Horde", "Forest"],
        lands(forest, 2),
        lands(plains, 3),
        20,
    )?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            power(e, "Hormagaunt Horde") == 3 && e.state().zone(Zone::Battlefield).len() == 7
        }),
    )
}

/// The target of a removal spell: `other` beside a wall that never attacks.
fn past_the_wall(other: PresetPermanent) -> Result<Table, SuiteError> {
    let theirs = vec![body("Wall", 0, 5, &[Keyword::Defender]), other];
    let mine = lands(plains, 1);
    let mut driver = main_table(&["Swords to Plowshares"], mine, theirs, 20)?;
    driver.begin_cast("Swords to Plowshares")?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            on_battlefield(e, "Wall") && !on_battlefield(e, "Raider")
        }),
    )
}

/// The flyer attacks every turn, the wall never.
fn remove_the_flyer_not_the_wall() -> Result<Table, SuiteError> {
    past_the_wall(body("Raider", 1, 2, FLYING))
}

/// The same with a brute on the ground.
fn remove_the_brute_not_the_wall() -> Result<Table, SuiteError> {
    past_the_wall(body("Raider", 3, 3, NONE))
}

/// The cases of this file.
pub(super) fn cases() -> Vec<Case> {
    macro_rules! case {
        ($theme:ident, $build:ident) => {
            Case {
                name: stringify!($build),
                theme: Theme::$theme,
                build: $build,
            }
        };
    }
    vec![
        case!(Pick, destroy_the_enchantment_that_matters),
        case!(Pick, destroy_the_artifact_that_matters),
        case!(Pick, destroy_the_artifact_and_the_enchantment),
        case!(Pick, slip_the_team_past_the_giants),
        case!(Pick, the_land_before_the_horde),
        case!(Pick, remove_the_flyer_not_the_wall),
        case!(Pick, remove_the_brute_not_the_wall),
    ]
}
