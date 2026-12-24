//! Goal: a question a card asks by a rule of its own (a color, a creature type, a name or a player as it enters, whether to pay for it, what its additional cost takes) carries that rule in the card's words and marks the clause that asks, at tables of two and four; and a creature that entered as a copy says to every seat what its card is printed as, which a token does not.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::PlayerId;
use mtg_engine::choose::YesNoChoice;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::setup::PresetPermanent;
use mtg_protocol::{AskingView, StateView};
use mtg_testkit::cards::{forest, free_creature, island, mountain, plains, swamp};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// Seat 0 holds `name` over lands of every kind, a Bear and an Elk.
fn table(seats: usize, name: &str) -> Driver {
    let lands: Vec<PresetPermanent> = (0..3)
        .flat_map(|_| [plains(), island(), swamp(), mountain(), forest()])
        .chain([free_creature("Bear", 2, 2), free_creature("Elk", 3, 3)])
        .map(ready)
        .collect();
    let mut scenario = Scenario::new(seats)
        .hand_named(0, [name])
        .battlefield(0, lands);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| forest()));
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Whether a card asks `kind` by itself.
const fn asks(kind: &DecisionKind) -> bool {
    matches!(
        kind,
        DecisionKind::ChooseOption(_)
            | DecisionKind::ChooseName(_)
            | DecisionKind::ChooseCards(_)
            | DecisionKind::YesNo(_)
    )
}

/// Pays what is asked from the lands and answers anything else passively.
fn onward(driver: &mut Driver) {
    if matches!(driver.decision().unwrap().kind, DecisionKind::PayMana(_)) {
        driver.answer(Answer::PayMana(PayChoice::Auto)).unwrap();
    } else {
        driver.answer_passively().unwrap();
    }
}

/// The whole text and the marked words of the first question the card asks as it is cast or enters.
fn question(driver: &mut Driver) -> (String, String) {
    for _ in 0..20 {
        let decision = driver.decision().unwrap();
        if asks(&decision.kind) {
            let asking = AskingView::of(driver.state(), decision.player, decision).unwrap();
            let text = asking.text.unwrap_or_default();
            let units: Vec<u16> = text.encode_utf16().collect();
            let marked = asking.clause.map_or_else(String::new, |(start, end)| {
                String::from_utf16(&units[start as usize..end as usize]).unwrap()
            });
            return (text, marked);
        }
        onward(driver);
    }
    panic!("the card asks nothing");
}

#[rstest]
#[case::color("Painter's Servant", "Painter's Servant enters", "hoose a color")]
#[case::creature_type(
    "Adaptive Automaton",
    "Adaptive Automaton enters",
    "hoose a creature type"
)]
#[case::name("Pithing Needle", "Pithing Needle enters", "hoose a card name")]
#[case::extra_cost("Village Rites", "dditional cost", "acrifice a creature")]
#[case::extra_cost_of_a_land("Harrow", "dditional cost", "acrifice a land")]
fn a_card_that_asks_by_itself_says_so_in_its_words(
    #[values(2, 4)] seats: usize,
    #[case] name: &str,
    #[case] text: &str,
    #[case] clause: &str,
) {
    let mut driver = table(seats, name);
    driver.begin_cast(name).unwrap();
    let (whole, marked) = question(&mut driver);
    assert!(whole.contains(text), "{whole}");
    assert!(marked.contains(clause), "{marked:?} of {whole:?}");
    assert!(!marked.contains(" enters,"), "{marked}");
}

#[rstest]
fn a_creature_that_entered_as_a_copy_says_what_it_is_printed_as(#[values(2, 4)] seats: usize) {
    let mut driver = table(seats, "Clone");
    driver.begin_cast("Clone").unwrap();
    for _ in 0..20 {
        match &driver.decision().unwrap().kind {
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true))).unwrap();
            }
            DecisionKind::Priority(_)
                if driver.state().stack().is_empty() && driver.state().resolving().is_none() =>
            {
                break;
            }
            DecisionKind::ChooseCards(options) => {
                let first = options.from.iter().take(1).copied().collect();
                driver
                    .answer(Answer::ChooseCards(mtg_engine::choose::CardsChoice(first)))
                    .unwrap();
            }
            _ => onward(&mut driver),
        }
    }
    for viewer in 0..seats {
        let view = StateView::for_player(driver.state(), PlayerId::from_index(viewer));
        let printed: Vec<Option<String>> = view
            .objects
            .iter()
            .filter(|object| object.name == "Bear")
            .map(|object| object.copy.as_ref().and_then(|copy| copy.printed.clone()))
            .collect();
        assert_eq!(printed.len(), 2, "seat {viewer}");
        assert!(printed.contains(&None) && printed.contains(&Some("Clone".to_owned())));
    }
}
