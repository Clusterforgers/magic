//! Goal: what a resolved ability leaves behind reaches every seat of a table of two to four and says no more than is public: the value chosen for a permanent (and only that there is one while it is secret), the cards in exile linked to a permanent, who may play a card in exile, by what and until whose turn, the delayed triggers and the rules that last, the dungeon room, the counters of a card in exile, and the players a restriction names; an ordinary table says none of it.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::GameState;
use mtg_engine::choose::{OptionChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::effects::{Duration, Modification};
use mtg_engine::object::Chosen;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_protocol::{ObjectView, StateView, TableView};
use mtg_testkit::cards::{bear, forest, island, mountain, plains, swamp, w11d_venturer};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

fn seat(index: usize) -> PlayerId {
    PlayerId::from_index(index)
}

fn object(state: &GameState, viewer: usize, id: ObjectId) -> ObjectView {
    StateView::for_player(state, seat(viewer))
        .objects
        .into_iter()
        .find(|o| o.id == id)
        .unwrap()
}

/// The lands to pay for anything.
fn lands() -> Vec<mtg_engine::setup::PresetPermanent> {
    (0..3)
        .flat_map(|_| [plains(), island(), swamp(), mountain(), forest()])
        .map(ready)
        .collect()
}

/// A table of `seats` where seat 0 holds `hand` over every land and seat 1 has a Bear; each library is of Bears.
fn table(seats: usize, hand: &[&str]) -> Driver {
    let mut scenario = Scenario::new(seats)
        .at(1, 0, Step::Main1)
        .hand_named(0, hand.iter().copied())
        .battlefield(0, lands())
        .battlefield(1, [ready(bear())]);
    for index in 0..seats {
        scenario = scenario.library(index, (0..12).map(|_| bear()));
    }
    Driver::from_scenario(scenario).unwrap()
}

/// Resolves the whole stack: an offer is taken, the first of the objects or players on offer is chosen, and anything
/// else is answered passively.
fn settle(driver: &mut Driver) {
    for _ in 0..60 {
        if driver.state().stack().is_empty()
            && driver.state().pending_triggers().is_empty()
            && matches!(driver.decision().unwrap().kind, DecisionKind::Priority(_))
        {
            return;
        }
        match &driver.decision().unwrap().kind {
            DecisionKind::ChooseTargets(_) => {
                let bear = driver.target_named("Grizzly Bears").unwrap();
                driver.choose_targets(&[bear]).unwrap();
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true))).unwrap();
            }
            DecisionKind::ChooseOption(_) => {
                driver
                    .answer(Answer::ChooseOption(OptionChoice(0)))
                    .unwrap();
            }
            _ => {
                driver.answer_passively().unwrap();
            }
        }
    }
    panic!("the stack does not empty");
}

#[rstest]
fn an_ordinary_table_says_none_of_it(#[values(2, 3, 4)] seats: usize) {
    let driver = table(seats, &["Banisher Priest"]);
    for viewer in 0..seats {
        let json =
            serde_json::to_string(&StateView::for_player(driver.state(), seat(viewer))).unwrap();
        for field in ["chosen", "exiled_with", "playable\"", "lasting", "dungeon"] {
            assert!(!json.contains(&format!("\"{field}")), "{field} is left out");
        }
    }
}

#[rstest]
#[case::color(Chosen::Color(mtg_core::color::Color::Blue))]
#[case::number(Chosen::Number(3))]
#[case::player(Chosen::Player(PlayerId::from_index(1)))]
fn the_chosen_value_round_trips_as_a_view(#[case] chosen: Chosen) {
    let json = serde_json::to_value(&chosen).unwrap();
    assert_eq!(serde_json::from_value::<Chosen>(json).unwrap(), chosen);
}

#[rstest]
fn every_seat_reads_the_player_chosen_for_a_permanent(#[values(2, 3, 4)] seats: usize) {
    let mut driver = table(seats, &["True-Name Nemesis"]);
    driver.cast("True-Name Nemesis").unwrap();
    settle(&mut driver);
    let id = driver.id_of("True-Name Nemesis").unwrap();
    let expected = driver
        .state()
        .object(id)
        .unwrap()
        .permanent()
        .unwrap()
        .chosen()
        .cloned();
    assert!(matches!(expected, Some(Chosen::Player(_))));
    for viewer in 0..seats {
        let view = object(driver.state(), viewer, id);
        assert_eq!(view.chosen, expected, "seat {viewer}");
        assert!(!view.chosen_secretly);
    }
}

#[rstest]
#[case::priest("Banisher Priest")]
#[case::light("Banishing Light")]
fn the_card_a_permanent_holds_in_exile_is_listed_on_it(
    #[values(2, 3, 4)] seats: usize,
    #[case] name: &str,
) {
    let mut driver = table(seats, &[name]);
    let gone = driver.id_of("Grizzly Bears").unwrap();
    driver.cast(name).unwrap();
    settle(&mut driver);
    let holder = driver.id_of(name).unwrap();
    let exiled = driver.state().zone(Zone::Exile).to_vec();
    assert_eq!(exiled.len(), 1, "{gone:?} is exiled");
    for viewer in 0..seats {
        assert_eq!(object(driver.state(), viewer, holder).exiled_with, exiled);
        assert!(
            object(driver.state(), viewer, exiled[0])
                .playable
                .is_empty(),
            "nobody may play it"
        );
    }
}

#[rstest]
#[case::next_turn("Reckless Impulse", 2, Some(0))]
#[case::next_turn_again("Light Up the Stage", 2, Some(0))]
fn a_card_playable_from_exile_says_who_by_what_and_until_whose_turn(
    #[values(2, 3, 4)] seats: usize,
    #[case] name: &str,
    #[case] cards: usize,
    #[case] by: Option<usize>,
) {
    let mut driver = table(seats, &[name]);
    driver.cast(name).unwrap();
    settle(&mut driver);
    let exiled = driver.state().zone(Zone::Exile).to_vec();
    assert_eq!(exiled.len(), cards);
    for viewer in 0..seats {
        for id in &exiled {
            let view = object(driver.state(), viewer, *id);
            let [play] = view.playable.as_slice() else {
                panic!("one permission: {:?}", view.playable)
            };
            assert_eq!(play.player, seat(0));
            assert_eq!(play.source, name);
            assert_eq!(
                play.duration.as_deref(),
                Some("until the end of your next turn")
            );
            assert_eq!(play.by, by.map(seat));
            assert!(!play.free);
        }
    }
}

#[rstest]
fn a_card_exiled_face_down_says_who_may_play_it_and_not_what_it_is(
    #[values(2, 3, 4)] seats: usize,
) {
    let mut driver = table(seats, &["Gonti, Lord of Luxury"]);
    driver.cast("Gonti, Lord of Luxury").unwrap();
    for _ in 0..60 {
        if driver.state().stack().is_empty() && driver.state().pending_triggers().is_empty() {
            break;
        }
        match &driver.decision().unwrap().kind {
            DecisionKind::ChooseTargets(_) => {
                let foe = driver.target_player(1);
                driver.choose_targets(&[foe]).unwrap();
            }
            _ => {
                driver.answer_passively().unwrap();
            }
        }
    }
    for id in driver.state().zone(Zone::Exile).to_vec() {
        for viewer in 1..seats {
            let view = object(driver.state(), viewer, id);
            assert_eq!(view.name, "", "seat {viewer} does not know the card");
            assert!(view.playable.iter().all(|play| play.player == seat(0)));
        }
    }
}

#[rstest]
fn a_delayed_trigger_is_listed_with_its_words_and_the_permanent_it_names(
    #[values(2, 3, 4)] seats: usize,
) {
    let mut driver = table(seats, &["Through the Breach", "Coiling Oracle"]);
    driver.cast("Through the Breach").unwrap();
    for _ in 0..40 {
        let kind = driver.decision().unwrap().kind.clone();
        // The spell leaves the stack before its choices are asked, so the stack alone does not tell that it is done.
        if driver.state().stack().is_empty() && matches!(kind, DecisionKind::Priority(_)) {
            break;
        }
        match kind {
            DecisionKind::ChooseCards(options) => {
                driver
                    .answer(Answer::ChooseCards(mtg_engine::choose::CardsChoice(
                        options.from.iter().take(1).copied().collect(),
                    )))
                    .unwrap();
            }
            DecisionKind::YesNo(_) => {
                driver.answer(Answer::YesNo(YesNoChoice(true))).unwrap();
            }
            _ => {
                driver.answer_passively().unwrap();
            }
        }
    }
    let put = driver.id_of("Coiling Oracle").unwrap();
    for viewer in 0..seats {
        let table = TableView::of(driver.state(), seat(viewer));
        let waiting: Vec<_> = table.lasting.iter().filter(|entry| entry.waits).collect();
        assert_eq!(waiting.len(), 1, "{:?}", table.lasting);
        assert_eq!(waiting[0].source, "Through the Breach");
        assert_eq!(waiting[0].controller, seat(0));
        assert_eq!(waiting[0].about, [put]);
        let words = waiting[0].text.clone().unwrap().to_lowercase();
        assert!(words.contains("sacrifice"), "{words}");
        let back: TableView =
            serde_json::from_value(serde_json::to_value(&table).unwrap()).unwrap();
        assert_eq!(back, table);
    }
    driver
        .idle_until(1 + u32::try_from(seats).unwrap(), Step::Main1)
        .unwrap();
    assert_eq!(TableView::of(driver.state(), seat(0)).lasting, []);
}

#[rstest]
#[case::silence("Silence", &["can't cast spells"])]
#[case::fog("Fog", &["prevent all combat damage"])]
#[case::protection("Teferi's Protection", &["life total can't change", "protection from everything"])]
fn a_rule_that_lasts_is_listed_once_with_what_it_does_until_it_ends(
    #[values(2, 3, 4)] seats: usize,
    #[case] name: &str,
    #[case] does: &[&str],
) {
    let mut driver = table(seats, &[name]);
    driver.cast(name).unwrap();
    settle(&mut driver);
    for viewer in 0..seats {
        let table = TableView::of(driver.state(), seat(viewer));
        let [entry] = table.lasting.as_slice() else {
            panic!("one entry: {:?}", table.lasting)
        };
        assert_eq!((entry.source.as_str(), entry.waits), (name, false));
        assert_eq!(entry.controller, seat(0));
        assert!(entry.duration.is_some());
        let text = entry.text.clone().unwrap().to_lowercase();
        for part in does {
            assert!(text.contains(part), "{part}: {text}");
        }
    }
    let gone = 1 + u32::try_from(seats).unwrap();
    driver.idle_until(gone, Step::Main1).unwrap();
    assert_eq!(TableView::of(driver.state(), seat(0)).lasting, []);
}

#[rstest]
fn silence_says_on_each_opponent_how_long_they_cant_cast(#[values(2, 3, 4)] seats: usize) {
    let mut driver = table(seats, &["Silence"]);
    driver.cast("Silence").unwrap();
    settle(&mut driver);
    let table = TableView::of(driver.state(), seat(1));
    for player in &table.players {
        let told: Vec<_> = player
            .sources
            .iter()
            .map(|source| (source.source.as_str(), source.duration.as_deref()))
            .collect();
        if player.seat == seat(0) {
            assert_eq!(told, []);
        } else {
            assert_eq!(told, [("Silence", Some("until end of turn"))]);
        }
    }
}

#[rstest]
fn the_dungeon_room_is_told_to_every_seat(#[values(2, 3, 4)] seats: usize) {
    let scenario = Scenario::new(seats).hand(0, [w11d_venturer("Venture")]);
    let mut driver = Driver::from_scenario(scenario).unwrap();
    driver.cast("Venture").unwrap();
    while !driver.state().stack().is_empty() || !driver.state().pending_triggers().is_empty() {
        driver.answer_passively().unwrap();
    }
    for viewer in 0..seats {
        let table = TableView::of(driver.state(), seat(viewer));
        let dungeon = table.players[0].dungeon.clone().unwrap();
        assert_eq!(dungeon.name, "Lost Mine of Phandelver");
        assert_eq!(dungeon.room, "Cave Entrance");
        assert_eq!(dungeon.next, ["Goblin Lair", "Mine Tunnels"]);
        assert!(dungeon.text.starts_with("Scry"), "{}", dungeon.text);
        assert!(table.players[1].dungeon.is_none());
    }
}

#[rstest]
#[case::cant_attack(Modification::CantAttackYou { you: PlayerId::from_index(0), attacked: mtg_cards::modify::Attacked::Both }, "Can't attack")]
#[case::goaded(Modification::Goaded { by: PlayerId::from_index(0) }, "Goaded by")]
fn a_restriction_names_its_player_and_whose_turn_ends_it(
    #[values(2, 3, 4)] seats: usize,
    #[case] change: Modification,
    #[case] effect: &str,
) {
    let mut driver = table(seats, &["Silence"]);
    let bear = driver.id_of("Grizzly Bears").unwrap();
    let source = driver.id_of("Plains").unwrap();
    let only = driver.on(bear);
    driver
        .add_effect_from(source, only, change, Duration::UntilYourNextTurn)
        .unwrap();
    for viewer in 0..seats {
        let view = object(driver.state(), viewer, bear);
        let [told] = view.modifiers.as_slice() else {
            panic!("one line: {:?}", view.modifiers)
        };
        assert_eq!(told.effect, effect);
        assert_eq!(told.players, [seat(0)]);
        assert_eq!(told.duration.as_deref(), Some("until your next turn"));
        assert_eq!(told.by, Some(seat(0)));
    }
}

#[rstest]
#[case::vision("Ancestral Vision", 4)]
#[case::bolt("Rift Bolt", 1)]
fn a_suspended_card_shows_its_time_counters(
    #[values(2, 3, 4)] seats: usize,
    #[case] name: &str,
    #[case] turns: u32,
) {
    let mut driver = table(seats, &[name]);
    let DecisionKind::Priority(options) = driver.decision().unwrap().kind.clone() else {
        panic!("priority")
    };
    let (card, _) = (options.suspendable[0], name);
    driver
        .answer(Answer::Priority(
            mtg_engine::decision::PriorityAction::Suspend(card),
        ))
        .unwrap();
    while !matches!(driver.decision().unwrap().kind, DecisionKind::Priority(_)) {
        driver
            .answer(Answer::PayMana(mtg_engine::decision::PayChoice::Auto))
            .unwrap();
    }
    let id = driver.state().zone(Zone::Exile)[0];
    for viewer in 0..seats {
        let view = object(driver.state(), viewer, id);
        assert_eq!(
            view.counters,
            [(
                mtg_cards::value::CounterKind::Other("time".to_owned()),
                turns
            )]
        );
    }
}

#[rstest]
#[case::limit("Rule of Law")]
#[case::noncreature("Deafening Silence")]
fn a_ban_that_leaves_some_spell_is_not_told_as_no_spells(
    #[values(2, 4)] seats: usize,
    #[case] name: &str,
) {
    let mut driver = table(seats, &[name]);
    driver.cast(name).unwrap();
    settle(&mut driver);
    let table = TableView::of(driver.state(), seat(1));
    for player in &table.players {
        assert!(
            !player
                .effects
                .contains(&mtg_engine::rules::PlayerEffect::CantCastSpells),
            "{name} leaves seat {:?} some spell",
            player.seat
        );
    }
}
