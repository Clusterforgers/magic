//! Goal: a condition on what blocked or was blocked by the source this turn judges each creature as it was at the block:
//! Sea Troll against a blue and a green creature, blocking and blocked, still there and gone, at tables of two and three
//! seats.
#![allow(clippy::unwrap_used)]

use mtg_core::color::Color;
use mtg_engine::decision::DecisionKind;
use mtg_engine::turn::Step;
use mtg_testkit::cards::creature;
use mtg_testkit::{Driver, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{
    cle_all, cle_announce, cle_answer, cle_card, cle_lands, cle_settle, cle_table, cle_until,
};
use crate::common::pid;

#[rstest]
#[case::blue(Color::Blue, true)]
#[case::green(Color::Green, false)]
fn cle6_a_creature_blocked_this_turn_counts_as_it_was(
    #[case] color: Color,
    #[case] offered: bool,
    #[values(true, false)] troll_attacks: bool,
    #[values(true, false)] gone: bool,
    #[values(2, 3)] seats: usize,
) -> Result<(), ScriptError> {
    let troll = ready(cle_card("sea_troll"));
    let other = ready(creature("Rival", 1, &[color], 1, 1));
    let (mine, theirs) = if troll_attacks {
        (troll, other)
    } else {
        (other, troll)
    };
    let table = cle_table(seats, 2, vec![cle_card("murder")])
        .battlefield(0, [mine])
        .battlefield(1, [theirs])
        .battlefield(1, cle_lands(1));
    let mut driver = Driver::from_scenario(table)?;
    let (attacker, blocker, seat) = if troll_attacks {
        ("Sea Troll", "Rival", 0)
    } else {
        ("Rival", "Sea Troll", 1)
    };
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[(attacker, 1)])?;
    cle_until(&mut driver, |kind| {
        matches!(kind, DecisionKind::DeclareBlockers(_))
    })?;
    driver.block(&[(blocker, attacker)])?;
    if gone {
        driver.begin_cast("Murder")?;
        cle_announce(&mut driver, 0, "Rival")?;
        cle_settle(&mut driver)?;
        assert_eq!(cle_all(&driver, "Rival"), []);
    }
    while driver.decision()?.player != pid(seat) {
        cle_answer(&mut driver)?;
    }
    assert_eq!(driver.state().turn().step(), Step::DeclareBlockers);
    assert_eq!(driver.begin_activation("Sea Troll").is_ok(), offered);
    Ok(())
}
