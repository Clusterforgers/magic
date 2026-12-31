//! Goal: a hand looked at or revealed as a permanent enters is logged and seen before the choice made from it is asked
//! (CR 608.2c, 614.12), by the seats it is shown to alone, once, and no longer once the permanent is there: for every
//! card that chooses after it (Arachne, Anointed Peacekeeper, Sorcerous Spyglass, Alhammarret), cast or put onto the
//! battlefield, at tables of two to four seats; and the log replays to the live state.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{ChoiceOption, NameChoice, OptionChoice, Target};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::zones::Zone;
use mtg_engine::{Event, replay};
use mtg_testkit::cards::{creature, instant, island, plains, swamp};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError};
use rstest::rstest;

use crate::common::casting::lands;

/// The hands shown in the log, each as often as it was.
fn hands_shown(driver: &Driver) -> Vec<Vec<ObjectId>> {
    (driver.engine().events().iter())
        .filter_map(|event| match event {
            Event::HandLooked(looked) => Some(looked.cards.clone()),
            Event::Revealed(revealed) => Some(revealed.cards.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the choice made from the hand is asked: a name, a card type or a name revealed.
fn is_the_choice(kind: &DecisionKind) -> bool {
    match kind {
        DecisionKind::ChooseName(_) => true,
        DecisionKind::ChooseOption(options) => (options.options.iter())
            .any(|option| matches!(option, ChoiceOption::Label(label) if label == "Land" || label == "Shock")),
        _ => false,
    }
}

#[rstest]
fn the_hand_is_seen_before_the_choice_is_asked(
    #[values(
        ("Arachne, Psionic Weaver", false),
        ("Anointed Peacekeeper", false),
        ("Sorcerous Spyglass", false),
        ("Alhammarret, High Arbiter", true)
    )]
    (name, public): (&str, bool),
    #[values(2, 3, 4)] seats: usize,
    #[values(false, true)] put: bool,
) -> Result<(), ScriptError> {
    let entering = card(name).unwrap();
    let mut scenario = Scenario::new(seats).battlefield(0, lands(7, plains));
    // Put onto the battlefield it enters while another spell resolves.
    scenario = if put {
        scenario
            .battlefield(0, lands(6, swamp))
            .graveyard(0, vec![entering])
            .hand(0, vec![card("Beacon of Unrest").unwrap()])
    } else {
        scenario
            .battlefield(0, lands(2, island))
            .hand(0, vec![entering])
    };
    for seat in 1..seats {
        let hand = vec![
            creature("Elf", 0, &[Color::Green], 1, 1),
            instant("Shock", 0, &[Color::Red]),
        ];
        scenario = scenario.hand(seat, hand);
    }
    let mut driver = Driver::from_scenario(scenario)?;
    if put {
        let state = driver.state();
        let card = state.zone(Zone::Graveyard(PlayerId(0)))[0];
        let target = Target::Object(state.object(card).unwrap().reference());
        driver.cast_at("Beacon of Unrest", &[target])?;
    } else {
        driver.cast(name)?;
    }
    for _ in 0..64 {
        let decision = driver.decision()?.clone();
        if is_the_choice(&decision.kind) {
            break;
        }
        let answer = match &decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    let decision = driver.decision()?.clone();
    assert!(is_the_choice(&decision.kind), "{decision:?}");
    let shown = hands_shown(&driver);
    assert_eq!(shown.len(), if public { seats - 1 } else { 1 });
    let state = driver.state();
    for viewer in 0..seats {
        for id in shown.iter().flatten() {
            let sees = public || viewer == 0;
            assert_eq!(state.is_shown_to(PlayerId::from_index(viewer), *id), sees);
        }
    }
    let answer = match &decision.kind {
        DecisionKind::ChooseName(_) => Answer::ChooseName(NameChoice("Shock".to_owned())),
        _ => Answer::ChooseOption(OptionChoice(0)),
    };
    driver.answer(answer)?;
    assert_eq!(hands_shown(&driver), shown, "shown once");
    let id = driver.id_of(name)?;
    let state = driver.state();
    assert_eq!(state.object(id).unwrap().zone(), Zone::Battlefield);
    let seen = |id: &ObjectId| state.is_shown_to(PlayerId(0), *id);
    assert!(!shown.iter().flatten().any(seen), "known no longer");
    let replayed = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(replayed.state_hash(), state.state_hash());
    Ok(())
}
