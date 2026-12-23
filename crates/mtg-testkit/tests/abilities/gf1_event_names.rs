//! Goal: what a trigger names is the thing its card says: "that creature" and "its controller" of combat damage to a player are the creature that dealt it and who controls it, never the damaged player; "it" and "its controller" of an attack or a block are the attacker or the blocker alone, never the creature on the other side; and a card that "is also" a Cleric is one in every zone.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_core::card::Subtype;
use mtg_engine::characteristics;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{forest, keyworded_creature};
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use crate::common::{names, on_battlefield, pid};

/// Plays on with a yes to each question until the postcombat main phase.
fn finish(driver: &mut Driver) {
    for _ in 0..80 {
        if driver.state().turn().step() == Step::Main2 && driver.state().stack().is_empty() {
            return;
        }
        if matches!(driver.decision().unwrap().kind, DecisionKind::YesNo(_)) {
            driver.answer(Answer::YesNo(YesNoChoice(true))).unwrap();
        } else {
            driver.answer_passively().unwrap();
        }
    }
    panic!("the combat does not end");
}

fn lives(driver: &Driver) -> Vec<i32> {
    let players = driver.state().players().iter();
    players.map(|player| 20 - player.life()).collect()
}

/// What seat 0, whose Muscle Sliver dealt combat damage to seat 1, gets of a trigger of a card another seat may control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Gets {
    Counter,
    Card,
    Token,
    Returned,
}

#[rstest]
#[case::sphere_grid("Sphere Grid", 0, Gets::Counter, [0, 2, 0])]
#[case::marcus("Marcus, Mutant Mayor", 0, Gets::Counter, [0, 2, 0])]
#[case::brood_sliver("Brood Sliver", 1, Gets::Token, [0, 2, 0])]
#[case::synapse_sliver("Synapse Sliver", 1, Gets::Card, [0, 2, 0])]
#[case::edric("Edric, Spymaster of Trest", 2, Gets::Card, [0, 2, 0])]
#[case::gix("Gix, Yawgmoth Praetor", 2, Gets::Card, [1, 2, 0])]
#[case::dissipation_field("Dissipation Field", 1, Gets::Returned, [0, 2, 0])]
fn combat_damage_names_the_creature_that_dealt_it(
    #[case] name: &str,
    #[case] owner: usize,
    #[case] gets: Gets,
    #[case] lost: [i32; 3],
) {
    let attacker = "Muscle Sliver";
    // The attacker makes itself a 2/2.
    let mut scenario = Scenario::new(3)
        .battlefield(0, [ready(card(attacker).unwrap())])
        .battlefield(owner, [ready(card(name).unwrap())]);
    for seat in 0..3 {
        scenario = scenario.library(seat, vec![forest(); 5]);
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.pass_until(Step::DeclareAttackers).unwrap();
    let hands =
        |driver: &Driver| [0, 1, 2].map(|seat| driver.state().zone(Zone::Hand(pid(seat))).len());
    let before = hands(&driver);
    driver.attack(&[(attacker, 1)]).unwrap();
    finish(&mut driver);
    let state = driver.state();
    let held = on_battlefield(state, attacker);
    let counters = held.map_or(0, |id| {
        let permanent = state.object(id).unwrap().permanent().unwrap();
        permanent.counters_of(&CounterKind::PlusOnePlusOne)
    });
    let drawn = usize::from(matches!(gets, Gets::Card | Gets::Returned));
    assert_eq!(hands(&driver), [before[0] + drawn, before[1], before[2]]);
    assert_eq!(counters, u32::from(gets == Gets::Counter));
    assert_eq!(held.is_none(), gets == Gets::Returned);
    let tokens = names(state, Zone::Battlefield);
    let token = tokens.iter().filter(|name| *name == "Sliver").count();
    assert_eq!(token, usize::from(gets == Gets::Token));
    assert_eq!(lives(&driver), lost);
}

/// The Attacker of seat 0 is blocked by the Blocker of seat 1, with `name` attached to one of them.
#[rstest]
#[case::nettling_blocks("Nettling Curse", 1, [0, 3])]
#[case::nettling_attacks("Nettling Curse", 0, [3, 0])]
#[case::sinister_blocks("Sinister Possession", 1, [0, 2])]
#[case::sinister_attacks("Sinister Possession", 0, [2, 0])]
#[case::contaminated_blocks("Contaminated Bond", 1, [0, 3])]
fn an_attack_or_block_names_the_enchanted_creature_alone(
    #[case] name: &str,
    #[case] host: usize,
    #[case] lost: [i32; 2],
) {
    let mut driver = blocked(|scenario| {
        scenario.battlefield(0, [attached_to(ready(card(name).unwrap()), host, 0)])
    });
    finish(&mut driver);
    assert_eq!(lives(&driver), lost);
}

fn blocked(with: impl Fn(Scenario) -> Scenario) -> Driver {
    let creature = |name| ready(keyworded_creature(name, 2, &[], 1, 6, &[]));
    let scenario = Scenario::new(2)
        .battlefield(0, [creature("Attacker")])
        .battlefield(1, [creature("Blocker")]);
    let mut driver = Driver::from_scenario(with(scenario)).unwrap();
    driver.pass_until(Step::DeclareAttackers).unwrap();
    driver.attack(&[("Attacker", 1)]).unwrap();
    driver.pass_until(Step::DeclareBlockers).unwrap();
    driver.block(&[("Blocker", "Attacker")]).unwrap();
    driver
}

#[test]
fn a_minefield_hurts_each_creature_once() {
    let mut driver =
        blocked(|scenario| scenario.battlefield(0, [ready(card("Powerstone Minefield").unwrap())]));
    finish(&mut driver);
    for name in ["Attacker", "Blocker"] {
        let id = driver.id_of(name).unwrap();
        let marked = driver.state().object(id).unwrap().permanent().unwrap();
        // 2 of the Minefield and 1 of the other creature.
        assert_eq!(marked.damage(), 3, "{name}");
    }
}

#[test]
fn a_card_that_is_also_a_cleric_is_one_in_every_zone() {
    let name = "Burakos, Party Leader";
    let driver = Driver::from_scenario(
        Scenario::new(2)
            .battlefield_named(0, [name])
            .hand_named(0, [name])
            .library_named(0, [name])
            .graveyard_named(0, [name]),
    )
    .unwrap();
    let state = driver.state();
    let me = pid(0);
    for zone in [
        Zone::Battlefield,
        Zone::Hand(me),
        Zone::Library(me),
        Zone::Graveyard(me),
    ] {
        let id = *state
            .zone(zone)
            .iter()
            .find(|id| state.object(**id).unwrap().card().name == name)
            .unwrap();
        let seen = characteristics(state, id).unwrap();
        let printed = &state.object(id).unwrap().card().subtypes;
        for role in ["Cleric", "Rogue", "Warrior", "Wizard", "Orc"] {
            assert!(
                seen.has_subtype(printed, &Subtype(role.to_owned())),
                "{role} in {zone:?}"
            );
        }
    }
}
