//! Goal: before combat Normal casts an instant that takes a blocker out of the way when the attack it opens kills, and
//! keeps it when no attack comes of it; it uses a planeswalker's ability that costs no loyalty and gives the seat as
//! much as any opponent, at tables of every size.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::value::CounterKind;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{Engine, PresetPermanent};
use mtg_testkit::Scenario;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::{Level, brain};
use mtg_testkit::cards::{creature, island, mountain, plains};
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::{ready, with_counters};
use rstest::rstest;

use crate::common::pid;

/// The policy without `rule`.
fn without(rule: Rule) -> Knobs {
    let mut knobs = Knobs::TUNED;
    knobs.without = f64::from(rule as u8);
    knobs
}

/// `count` creatures of `size`/`size`.
fn bodies(name: &str, count: usize, size: i32) -> Vec<PresetPermanent> {
    (0..count)
        .map(|at| ready(creature(&format!("{name} {at}"), 2, &[], size, size)))
        .collect()
}

/// Two lands of each colour the instants here cost.
fn lands() -> Vec<PresetPermanent> {
    [island(), mountain(), plains()]
        .into_iter()
        .flat_map(|land| [ready(land.clone()), ready(land)])
        .collect()
}

/// Seat 0 in its first main phase with the instant `name`, two creatures of power 3 where it `attacks`, and one big
/// blocker before the opponent, who is at `life`.
fn duel(name: &str, attacks: bool, life: i32) -> Engine {
    let mine = bodies("Ours", if attacks { 2 } else { 0 }, 3);
    Scenario::new(2)
        .at(7, 0, Step::Main1)
        .battlefield(0, lands().into_iter().chain(mine))
        .hand(0, [card(name).unwrap()])
        .battlefield(1, bodies("Wall", 1, 6))
        .life(0, 20)
        .life(1, life)
        .build()
        .unwrap()
}

/// What Normal does at the priority `engine` asks for.
fn play(engine: &Engine) -> PriorityAction {
    let decision = engine.decision().unwrap().clone();
    assert_eq!(decision.player, pid(0));
    match brain(Level::Normal, 11, pid(0), false).choose(&decision, Some(engine)) {
        Answer::Priority(play) => play,
        other => panic!("{other:?}"),
    }
}

fn casts(engine: &Engine) -> bool {
    matches!(play(engine), PriorityAction::CastSpell(_))
}

/// The instants that hold one blocker off, by tapping it or by a rule about blocks.
#[rstest]
fn an_instant_opens_the_way_for_an_attack_that_kills(
    #[values(
        "Blustersquall",
        "Dispatch",
        "Falter",
        "Stun",
        "A Good Day to Pie",
        "Sonic Assault"
    )]
    name: &str,
) {
    assert!(casts(&duel(name, true, 6)), "{name} is kept");
}

/// Instants that do nothing else wait where no creature attacks.
#[rstest]
fn an_instant_that_opens_no_attack_is_kept(
    #[values("Blustersquall", "Dispatch", "Falter", "A Good Day to Pie")] name: &str,
    #[values(6, 20)] life: i32,
) {
    assert!(!casts(&duel(name, false, life)), "{name} is spent");
}

#[test]
fn without_the_rule_the_way_stays_shut() {
    let engine = duel("Blustersquall", true, 6);
    let old = with_knobs(without(Rule::Parted), || casts(&engine));
    assert!(!old, "the rule does nothing here");
}

/// Seat 0 of `seats` with a planeswalker whose first ability gives cards to more than the seat.
fn table(seats: usize, name: &str) -> Engine {
    let walker = with_counters(ready(card(name).unwrap()), CounterKind::Loyalty, 3);
    let scenario = Scenario::new(seats)
        .at(7, 0, Step::Main1)
        .battlefield(0, lands().into_iter().chain([walker]))
        .battlefield(1, bodies("Theirs", 2, 2));
    (0..seats)
        .fold(scenario, |scenario, seat| {
            let deck = (0..20).map(|_| plains());
            scenario.life(seat, 40).library(seat, deck)
        })
        .build()
        .unwrap()
}

#[rstest]
fn an_ability_that_gives_as_much_to_the_seat_is_used(
    #[values("Teyo, Geometric Tactician", "Jace Beleren")] name: &str,
    #[values(2, 3, 4)] seats: usize,
) {
    let used = play(&table(seats, name));
    assert!(
        matches!(used, PriorityAction::Activate(_)),
        "{name} among {seats}: {used:?}"
    );
}

#[test]
fn without_the_rule_a_card_for_each_is_left_in_a_pod() {
    let engine = table(4, "Teyo, Geometric Tactician");
    let old = with_knobs(without(Rule::Level), || play(&engine));
    assert_eq!(old, PriorityAction::Pass, "the rule does nothing here");
}
