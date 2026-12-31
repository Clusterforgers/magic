//! Goal: a creature that deals damage by its toughness is read, sent and put in the way as one that does, whichever
//! creatures the card says it of, and one that attacks despite defender counts as an attacker.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_cards::keyword::Keyword;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::forecast::combat_forecast;
use mtg_engine::turn::Step;
use mtg_testkit::brain::eval::creature_value;
use mtg_testkit::brain::knobs::{Knobs, Rule, with_knobs};
use mtg_testkit::brain::{Level, Seen, brain};
use mtg_testkit::cards::keyworded;
use mtg_testkit::corpus::card;
use mtg_testkit::driver::Driver;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::common::pid;

/// The rules of the bots without [`Rule::Sturdy`].
fn before() -> Knobs {
    let mut knobs = Knobs::TUNED;
    knobs.without = f64::from(Rule::Sturdy as u8);
    knobs
}

/// Seat 0's turn to attack, with `source` and one creature of the size, and what the seats after it have.
fn table(source: &str, size: (i32, i32), defender: bool) -> Scenario {
    let keywords: &[Keyword] = if defender { &[Keyword::Defender] } else { &[] };
    let one = keyworded("Subject", size.0, size.1, keywords);
    let own = [ready(one), ready(card(source).unwrap())];
    Scenario::new(2)
        .at(6, 0, Step::DeclareAttackers)
        .battlefield(0, own)
}

#[rstest]
fn its_strength_is_what_the_engine_makes_it_deal(
    #[values(
        "Felothar the Steadfast",
        "Assault Formation",
        "Ancient Lumberknot",
        "Bedrock Tortoise",
        "Arcades, the Strategist",
        "Grizzly Bears"
    )]
    source: &str,
    #[values((0, 4), (2, 3), (3, 1), (2, 2))] size: (i32, i32),
    #[values(false, true)] defender: bool,
) {
    let mut driver = Driver::from_scenario(table(source, size, defender)).unwrap();
    let engine = driver.engine();
    let seen = Seen::new(engine.state(), pid(1));
    let body = seen
        .bodies()
        .into_iter()
        .find(|body| engine.state().object(body.id).unwrap().card().name == "Subject")
        .unwrap();
    // With nobody who may attack, no attack is asked for.
    let offered = matches!(&driver.decision().unwrap().kind, DecisionKind::DeclareAttackers(options)
        if options.attackers.iter().any(|one| one.object == body.id));
    assert_eq!(offered, !body.keys.defender, "{source}: attacks");
    if !offered {
        return;
    }
    let sent = vec![(body.id, AttackTarget::Player(pid(1)))];
    driver.answer(Answer::DeclareAttackers(sent)).unwrap();
    let forecast = combat_forecast(driver.engine().state());
    let told = forecast.creatures.iter().find(|one| one.object == body.id);
    let dealt = i32::try_from(told.unwrap().dealt).unwrap();
    assert_eq!(body.strength(), dealt, "{source}: {size:?}");
}

/// Whether Normal, asked to attack or to block as `asked` says, uses the Subject.
fn used(scenario: Scenario, blocks: bool, knobs: &Knobs) -> bool {
    let mut driver = Driver::from_scenario(scenario).unwrap();
    for _ in 0..12 {
        let decision = driver.decision().unwrap().clone();
        let state = driver.engine().state();
        let subject = |id| state.object(id).unwrap().card().name == "Subject";
        let mut bot = brain(Level::Normal, 1, decision.player, false);
        let mut choose = || with_knobs(*knobs, || bot.choose(&decision, Some(driver.engine())));
        let answer = match &decision.kind {
            DecisionKind::DeclareAttackers(_) if !blocks => {
                let Answer::DeclareAttackers(sent) = choose() else {
                    panic!("no attack");
                };
                return sent.iter().any(|(id, _)| subject(*id));
            }
            DecisionKind::DeclareBlockers(_) => {
                let Answer::DeclareBlockers(blocks) = choose() else {
                    panic!("no blocks");
                };
                return blocks.iter().any(|(id, _)| subject(*id));
            }
            DecisionKind::DeclareAttackers(options) => Answer::DeclareAttackers(
                options
                    .attackers
                    .iter()
                    .map(|one| (one.object, one.defenders[0]))
                    .collect(),
            ),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer).unwrap();
    }
    panic!("nobody was asked");
}

#[rstest]
#[case::all_creatures("Assault Formation", false)]
#[case::the_tougher("Ancient Lumberknot", false)]
#[case::defenders("Arcades, the Strategist", true)]
fn it_attacks_an_open_player(#[case] source: &str, #[case] defender: bool) {
    let open = || table(source, (0, 5), defender);
    assert!(used(open(), false, &Knobs::TUNED));
    assert!(!used(open(), false, &before()), "the rule changes nothing");
}

#[rstest]
#[case::all_creatures("Assault Formation", false)]
#[case::the_tougher("Ancient Lumberknot", false)]
#[case::defenders("Arcades, the Strategist", true)]
fn it_blocks_what_it_kills(#[case] source: &str, #[case] defender: bool) {
    let keywords: &[Keyword] = if defender { &[Keyword::Defender] } else { &[] };
    let raider = keyworded("Raider", 3, 3, &[]);
    let subject = keyworded("Subject", 0, 4, keywords);
    let scenario = Scenario::new(2)
        .at(6, 1, Step::DeclareAttackers)
        .battlefield(0, [ready(subject), ready(card(source).unwrap())])
        .battlefield(1, [ready(raider)]);
    assert!(used(scenario, true, &Knobs::TUNED));
}

#[rstest]
#[case::all_creatures("Assault Formation", (0, 5), false, true)]
#[case::the_tougher("Ancient Lumberknot", (0, 5), false, true)]
#[case::not_the_stronger("Ancient Lumberknot", (3, 1), false, false)]
#[case::defenders("Arcades, the Strategist", (0, 5), true, true)]
#[case::not_the_others("Arcades, the Strategist", (0, 5), false, false)]
fn it_is_worth_what_it_deals(
    #[case] source: &str,
    #[case] size: (i32, i32),
    #[case] defender: bool,
    #[case] more: bool,
) {
    let engine = table(source, size, defender).build().unwrap();
    let worth = |knobs: Knobs| {
        with_knobs(knobs, || {
            let seen = Seen::new(engine.state(), pid(1));
            let named = |id| engine.state().object(id).unwrap().card().name == "Subject";
            let body = seen.bodies().into_iter().find(|body| named(body.id));
            creature_value(&body.unwrap())
        })
    };
    let (new, old) = (worth(Knobs::TUNED), worth(before()));
    assert_eq!(new > old + 1.0, more, "{source}: {new} after {old}");
    assert!(more || (new - old).abs() < 1e-9);
}
