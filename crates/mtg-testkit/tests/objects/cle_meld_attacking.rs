//! Goal: a meld whose permanent "enters tapped and attacking" (Mishra, Claimed by Gix; CR 701.42, 508.4): the two cards
//! meld only while both attack and one player owns and controls both, the melded creature attacks the player its
//! controller chooses, was never declared as an attacker, and an attack without the partner only drains.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_engine::Engine;
use mtg_engine::choose::ChoiceOption;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::replay;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::{Driver, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_life, cle_settle, cle_table};
use crate::common::{on_battlefield, pid};

const MISHRA: &str = "Mishra, Claimed by Gix";
const ENGINE: &str = "Phyrexian Dragon Engine";
const LOST: &str = "Mishra, Lost to Phyrexia";

/// `seats` seats with Mishra under seat 0 and the Dragon Engine under `partner`, at seat 0's declare attackers step.
fn table(seats: usize, partner: usize) -> (Scenario, Driver) {
    let scenario = cle_table(seats, 0, Vec::new())
        .battlefield(0, [ready(cle_card("mishra_claimed_by_gix"))])
        .battlefield(partner, [ready(cle_card("phyrexian_dragon_engine"))]);
    let setup = setup(&scenario);
    let mut driver = Driver::new(Engine::new(setup).unwrap()).unwrap();
    driver.idle_until(1, Step::DeclareAttackers).unwrap();
    (scenario, driver)
}

fn setup(scenario: &Scenario) -> mtg_engine::GameSetup {
    scenario
        .clone()
        .setup()
        .unwrap()
        .with_conjurable([(LOST.to_owned(), cle_card("mishra_lost_to_phyrexia"))])
}

/// Resolves what is on the stack, attacking the player of `seat` when asked what the melded creature attacks.
fn resolve(driver: &mut Driver, seat: usize) -> Result<bool, ScriptError> {
    let mut asked = false;
    for _ in 0..200 {
        if on_battlefield(driver.state(), LOST).is_some() {
            return Ok(asked);
        }
        let kind = driver.decision()?.kind.clone();
        match kind {
            DecisionKind::ChooseOption(options)
                if options.options.contains(&ChoiceOption::Player(pid(seat))) =>
            {
                asked = true;
                let index = options
                    .options
                    .iter()
                    .position(|option| *option == ChoiceOption::Player(pid(seat)))
                    .unwrap();
                driver.answer(Answer::ChooseOption(mtg_engine::choose::OptionChoice(
                    index,
                )))?;
            }
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                return Ok(asked);
            }
            _ => {
                cle_answer(driver)?;
            }
        }
    }
    panic!("the stack does not empty");
}

#[rstest]
fn cle_the_melded_creature_enters_tapped_and_attacks_who_its_controller_chooses(
    #[values(2, 3, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let (scenario, mut driver) = table(seats, 0);
    driver.attack(&[(MISHRA, 1), (ENGINE, 1)])?;
    let chosen = seats - 1;
    let asked = resolve(&mut driver, chosen)?;
    assert_eq!(asked, seats > 2, "one defender is not asked");
    for seat in 1..seats {
        assert_eq!(cle_life(&driver, seat), 18, "two creatures attacked");
    }
    let lost = on_battlefield(driver.state(), LOST).expect("the pair melds");
    assert_eq!(cle_all(&driver, ENGINE), []);
    assert_eq!(driver.state().zone(Zone::Exile), []);
    let object = driver.state().object(lost).unwrap();
    assert!(object.permanent().unwrap().tapped());
    let attackers = driver.state().combat().attackers();
    assert_eq!(attackers.len(), 1);
    assert_eq!(attackers[0].object(), lost);
    assert_eq!(attackers[0].target(), AttackTarget::Player(pid(chosen)));
    // Its enters trigger is on the stack once, no attack trigger beside it.
    let triggers = driver.state().stack().len() + driver.state().pending_triggers().len();
    assert!(triggers <= 1, "{triggers} triggers");
    let replayed = replay(&setup(&scenario), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), driver.state().state_hash());
    Ok(())
}

#[rstest]
#[case::the_partner_stays_home(0, &[(MISHRA, 1)], 19)]
#[case::mishra_stays_home(0, &[(ENGINE, 1)], 19)]
#[case::another_players_partner(1, &[(MISHRA, 1)], 19)]
fn cle_nothing_melds_unless_both_attack_under_one_player(
    #[case] partner: usize,
    #[case] attacks: &[(&str, usize)],
    #[case] life: i32,
) -> Result<(), ScriptError> {
    let (_, mut driver) = table(4, partner);
    driver.attack(attacks)?;
    if matches!(driver.decision()?.kind, DecisionKind::Priority(_)) {
        cle_settle(&mut driver)?;
    }
    assert!(on_battlefield(driver.state(), LOST).is_none());
    assert_eq!(cle_all(&driver, MISHRA).len(), 1);
    assert_eq!(cle_all(&driver, ENGINE).len(), 1);
    assert_eq!(cle_life(&driver, 2), life);
    Ok(())
}
