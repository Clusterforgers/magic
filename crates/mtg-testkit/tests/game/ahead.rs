//! Goal: the seats still to receive priority in a round are named in the order in which they receive it, for two to six seats, with and without teams that share their turns, from every seat that opens the round, and none is named before the first seat has passed; what each would be asked is exactly what it is asked once it holds priority, a copy handed to it stands where the game will, and the beginning of the round changes with anything but a pass.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::Decision;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, free_creature, instant};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

const PASS: Answer = Answer::Priority(PriorityAction::Pass);

/// Seats in `layout` (their teams, sharing turns; none for a table without) at the first main phase of seat 0, which
/// casts its creature; every other seat holds an instant, castable or not, and a land.
fn table(seats: usize, layout: &[u32]) -> Driver {
    let teams = (!layout.is_empty()).then(|| Teams {
        mode: TeamMode::SharedTurns,
        seats: layout.to_vec(),
    });
    let mut scenario = Scenario::new(seats)
        .house_rules(HouseRules {
            teams,
            ..HouseRules::default()
        })
        .at(1, 0, Step::Main1)
        .hand(0, [free_creature("Bear", 2, 2)]);
    for seat in 1..seats {
        let cost = if seat % 2 == 0 { 0 } else { 7 };
        scenario = scenario
            .hand(seat, [instant("Trick", cost, &[])])
            .battlefield(seat, [ready(forest())]);
    }
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Bear").unwrap();
    driver
}

fn holder(driver: &Driver) -> PlayerId {
    driver.engine().decision().unwrap().player
}

/// Passes round the table, checking each seat against what was said of it before; the order of the seats after the first.
fn walk(driver: &mut Driver) -> Vec<PlayerId> {
    assert_eq!(
        driver.engine().seats_ahead(),
        [],
        "nobody is asked ahead of the first seat"
    );
    let began = driver.engine().round_began();
    assert_eq!(began, driver.engine().events().len());
    driver.pass().unwrap();
    let mut order = vec![holder(driver)];
    let ahead = driver.engine().seats_ahead();
    let asked: Vec<Decision> = ahead
        .iter()
        .map(|seat| driver.engine().decision_ahead(*seat).unwrap())
        .collect();
    for (at, (seat, asked)) in ahead.iter().zip(&asked).enumerate() {
        assert_eq!(driver.engine().seats_ahead(), ahead[at..]);
        let beside = driver.engine().seats_beside();
        assert!(ahead[at..].starts_with(&beside), "teammates come first");
        assert_eq!(driver.engine().round_began(), began);
        let copy = driver.engine().handed_to(*seat).unwrap();
        assert_eq!(copy.offered_decision().as_ref(), Some(asked));
        driver.pass().unwrap();
        assert_eq!(driver.engine().offered_decision().as_ref(), Some(asked));
        order.push(*seat);
    }
    assert_eq!(driver.engine().seats_ahead(), []);
    assert!(driver.engine().handed_to(holder(driver)).is_none());
    order
}

#[rstest]
#[case::duel(2, &[], &[1])]
#[case::three(3, &[], &[1, 2])]
#[case::four(4, &[], &[1, 2, 3])]
#[case::six(6, &[], &[1, 2, 3, 4, 5])]
#[case::giant_together(4, &[0, 0, 1, 1], &[1, 2, 3])]
#[case::giant_apart(4, &[0, 1, 0, 1], &[2, 3, 1])]
#[case::against_one(4, &[0, 0, 0, 1], &[1, 2, 3])]
#[case::three_teams(6, &[0, 1, 2, 0, 1, 2], &[3, 4, 1, 2, 5])]
fn the_seats_are_named_in_the_order_they_receive_priority(
    #[case] seats: usize,
    #[case] layout: &[u32],
    #[case] expected: &[usize],
) {
    let mut driver = table(seats, layout);
    let order: Vec<usize> = walk(&mut driver).iter().map(|p| p.index()).collect();
    assert_eq!(order, expected);
    let began = driver.engine().round_began();
    driver.pass().unwrap();
    assert!(
        driver.engine().round_began() > began,
        "the spell resolved: another round"
    );
}

#[rstest]
#[case::three(3)]
#[case::five(5)]
fn an_answer_in_the_round_begins_another_with_the_seat_that_gave_it(#[case] seats: usize) {
    let mut driver = table(seats, &[]);
    driver.pass().unwrap();
    driver.pass().unwrap();
    assert_eq!(holder(&driver).index(), 2);
    let began = driver.engine().round_began();
    let DecisionKind::Priority(options) = &driver.engine().decision().unwrap().kind else {
        panic!("seat 2 holds priority");
    };
    let cast = PriorityAction::CastSpell(options.castable[0]);
    driver.answer(Answer::Priority(cast)).unwrap();
    while !matches!(
        driver.engine().decision().unwrap().kind,
        DecisionKind::Priority(_)
    ) {
        assert_eq!(driver.engine().seats_ahead(), [], "a spell is being cast");
        let pay = Answer::PayMana(mtg_engine::decision::PayChoice::Auto);
        driver.answer(pay).unwrap();
    }
    assert!(driver.engine().round_began() > began);
    let order: Vec<usize> = walk(&mut driver).iter().map(|p| p.index()).collect();
    let expected: Vec<usize> = (3..seats).chain(0..2).collect();
    assert_eq!(order, expected);
    driver.answer(PASS).unwrap();
}
