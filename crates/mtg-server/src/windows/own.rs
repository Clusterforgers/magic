//! Goal: with the `Answerable` stack stops a seat is asked at its own spell or ability only where something it could do may be a response to a spell or ability on the stack: one that counters, copies, bounces or turns such an object, from the hand, the board, the graveyard or an ability of a creature with flash, and anything it can do while its own object is not settled (it takes, counts, untaps or changes what the seat has); a sacrifice outlet, a protection spell, a draw, a creature, damage or an ability from the graveyard alone is none where the object is settled, nor are mana abilities; where it is not asked it is passed for behind the same dwell as a seat that cannot act; a stop, Full Control, clauses to play by hand and another player's object ask as ever, and every other level judges as it did.
use mtg_core::ids::PlayerId;
use mtg_engine::turn::Step;
use mtg_protocol::{AutoChoices, FullControlMode, StackStops, Stop, StopSide};
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

use super::{Verdict, verdict};
use crate::stops::Stops;
use crate::yields::Yields;
use Verdict::{Ask, Dwell, Pass};

const ME: PlayerId = PlayerId(0);

/// The basic lands, of which the seat has [`EACH`]: enough for any two plays of the tests.
const LANDS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// How many of each.
const EACH: usize = 7;

/// The lands of the seat.
fn lands() -> impl Iterator<Item = &'static str> {
    LANDS.into_iter().cycle().take(LANDS.len() * EACH)
}

/// What the seat could respond with, by where it is.
#[derive(Debug, Clone, Copy)]
enum Holds {
    /// A card in hand.
    Hand(&'static str),
    /// A permanent that is no longer summoning sick.
    Board(&'static str),
    /// A card in the graveyard.
    Graveyard(&'static str),
    /// Lands alone.
    Nothing,
}
use Holds::{Board, Graveyard, Hand, Nothing};

fn card(name: &str) -> std::sync::Arc<mtg_cards::CardDefinition> {
    mtg_testkit::corpus::card(name).unwrap_or_else(|error| panic!("{name}: {error}"))
}

/// Seat 0 has cast `own` in its first main phase, at the creature or player `at` names if it has a target, and holds
/// `holds`; each seat has a Bear and a library.
fn cast(own: &str, at: Option<At>, holds: Holds) -> Driver {
    let mut hand = vec![card(own)];
    let mut board = vec![ready(card("Grizzly Bears"))];
    board.extend(lands().map(|land| ready(card(land))));
    let mut graveyard = vec![card("Opt")];
    match holds {
        Hand(name) => hand.push(card(name)),
        Board(name) => board.push(ready(card(name))),
        Graveyard(name) => graveyard.push(card(name)),
        Nothing => {}
    }
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, hand)
            .graveyard(0, graveyard)
            .library(0, vec![card("Forest"); 20])
            .library(1, vec![card("Forest"); 20])
            .battlefield(0, board)
            .battlefield(1, [ready(card("Gigantosaurus"))]),
    )
    .unwrap();
    match at {
        None => drop(driver.cast(own).unwrap()),
        Some(at) => {
            let target = match at {
                At::Foe => driver.target_player(1),
                At::TheirCreature => driver.target_named("Gigantosaurus").unwrap(),
                At::MyCreature => driver.target_named("Grizzly Bears").unwrap(),
            };
            driver.cast_at(own, &[target]).unwrap();
        }
    }
    assert_eq!(driver.decision().unwrap().player, ME);
    assert!(!driver.state().stack().is_empty(), "{own} is on the stack");
    driver
}

/// What a spell of the seat is aimed at.
#[derive(Debug, Clone, Copy)]
enum At {
    Foe,
    TheirCreature,
    MyCreature,
}
use At::{Foe, MyCreature, TheirCreature};

fn holding(level: StackStops) -> Stops {
    let mut stops = Stops::new(2);
    let choices = AutoChoices {
        stack_stops: level,
        ..AutoChoices::default()
    };
    stops.set_auto_choices(ME, choices);
    stops
}

fn judged(driver: &Driver, stops: &Stops) -> Verdict {
    let decision = driver.decision().unwrap();
    verdict(decision, stops, &mut Yields::new(2), driver.state())
}

fn can_act(driver: &Driver) -> bool {
    let mtg_engine::DecisionKind::Priority(options) = &driver.decision().unwrap().kind else {
        panic!("the seat has priority");
    };
    options.can_act
}

/// The plays that act on a spell or ability on the stack.
#[rstest]
fn what_acts_on_the_stack_is_asked_for_at_any_own_spell(
    #[values(
        Hand("Counterspell"),
        Hand("Twincast"),
        Hand("Reverberate"),
        Hand("Deflecting Swat"),
        Hand("Remand"),
        Hand("Unsubstantiate"),
        Hand("Dualcaster Mage"),
        Hand("Mystic Snake"),
        Hand("Venser, Shaper Savant"),
        Hand("Spell Queller"),
        Hand("Teferi, Mage of Zhalfir"),
        Board("Rootha, Mercurial Artist"),
        Board("Glen Elendra Archmage")
    )]
    holds: Holds,
    #[values(
        ("Dragon Fodder", None),
        ("Murder", Some(TheirCreature)),
        ("Wrath of God", None)
    )]
    own: (&str, Option<At>),
) {
    let driver = cast(own.0, own.1, holds);
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), Ask);
}

/// The plays that leave the stack alone.
const OTHERS: [Holds; 12] = [
    Hand("Akroma's Blessing"),
    Hand("Giant Growth"),
    Hand("Lightning Bolt"),
    Hand("Murder"),
    Hand("Sudden Shock"),
    Hand("Village Rites"),
    Hand("Boros Charm"),
    Board("Mind Stone"),
    Hand("Boon Satyr"),
    Board("Goblin Bombardment"),
    Graveyard("Reassembling Skeleton"),
    Graveyard("Momentary Blink"),
];

#[rstest]
fn what_leaves_the_stack_alone_waits_at_a_spell_that_is_settled(
    #[values(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11)] play: usize,
    #[values(
        ("Grizzly Bears", None),
        ("Solemn Simulacrum", None),
        ("Sol Ring", None),
        ("Dragon Fodder", None),
        ("Sign in Blood", Some(Foe)),
        ("Lightning Bolt", Some(TheirCreature)),
        ("Murder", Some(TheirCreature))
    )]
    own: (&str, Option<At>),
) {
    let driver = cast(own.0, own.1, OTHERS[play]);
    assert_eq!(judged(&driver, &holding(StackStops::All)), Ask);
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), Dwell);
}

#[rstest]
fn what_saves_or_uses_something_is_asked_for_at_a_spell_that_is_not_settled(
    #[values(0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11)] play: usize,
    #[values(
        ("Wrath of God", None),
        ("Overwhelming Stampede", None),
        ("Murder", Some(MyCreature)),
        ("Overrun", None)
    )]
    own: (&str, Option<At>),
) {
    let driver = cast(own.0, own.1, OTHERS[play]);
    assert!(can_act(&driver), "{:?} can be used", OTHERS[play]);
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), Ask);
}

#[rstest]
#[case::a_scry_before_a_draw(Board("Viscera Seer"), "Solemn Simulacrum", None, Dwell)]
#[case::a_scry_before_a_drawing_spell(Board("Viscera Seer"), "Opt", None, Ask)]
#[case::a_fetch_before_a_search(Board("Sakura-Tribe Elder"), "Rampant Growth", None, Dwell)]
#[case::a_fetch_before_a_draw(Board("Sakura-Tribe Elder"), "Opt", None, Ask)]
#[case::a_draw_that_a_sweeper_leaves(Board("Mind Stone"), "Wrath of God", None, Dwell)]
#[case::a_sweeper_before_a_creature(Hand("Rout"), "Grizzly Bears", None, Ask)]
#[case::a_sweeper_before_removal(Hand("Rout"), "Murder", Some(TheirCreature), Dwell)]
#[case::the_top_before_a_search(Board("Sensei's Divining Top"), "Rampant Growth", None, Ask)]
#[case::a_card_that_gives_a_rule(Hand("Strength of Will"), "Grizzly Bears", None, Ask)]
#[case::a_fetch_before_a_creature(Board("Sakura-Tribe Elder"), "Grizzly Bears", None, Dwell)]
#[case::a_draw_before_a_search(Board("Mind Stone"), "Rampant Growth", None, Dwell)]
#[case::mana_alone(Board("Llanowar Elves"), "Grizzly Bears", None, Dwell)]
#[case::mana_alone_at_a_sweeper(Board("Llanowar Elves"), "Wrath of God", None, Dwell)]
#[case::lands_alone_at_a_sweeper(Nothing, "Wrath of God", None, Dwell)]
#[case::a_counterspell_under_split_second(Hand("Counterspell"), "Krosan Grip", None, Dwell)]
#[case::an_outlet_under_split_second(Board("Viscera Seer"), "Sudden Shock", Some(Foe), Dwell)]
fn a_play_is_judged_by_what_it_would_find(
    #[case] holds: Holds,
    #[case] own: &str,
    #[case] at: Option<At>,
    #[case] expected: Verdict,
) {
    let driver = if own == "Krosan Grip" {
        with_an_artifact(holds)
    } else {
        cast(own, at, holds)
    };
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), expected);
}

/// Seat 0 has cast Krosan Grip at a Sol Ring of the other seat.
fn with_an_artifact(holds: Holds) -> Driver {
    let Hand(held) = holds else {
        panic!("the card is in hand");
    };
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, [card("Krosan Grip"), card(held)])
            .battlefield(0, lands().map(|land| ready(card(land))))
            .battlefield(1, [ready(card("Sol Ring"))]),
    )
    .unwrap();
    let ring = driver.target_named("Sol Ring").unwrap();
    driver.cast_at("Krosan Grip", &[ring]).unwrap();
    driver
}

/// A second copy of a legend costs the seat one of them, which an outlet can use first.
#[rstest]
#[case::the_first_of_its_name(None, Dwell)]
#[case::one_is_there("Kid Loki".into(), Ask)]
fn a_second_legend_is_worth_a_response(
    #[case] there: Option<&'static str>,
    #[case] expected: Verdict,
) {
    let board = lands()
        .chain(there)
        .chain(["Goblin Bombardment", "Grizzly Bears"]);
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, [card("Kid Loki")])
            .battlefield(0, board.map(|name| ready(card(name)))),
    )
    .unwrap();
    driver.cast("Kid Loki").unwrap();
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), expected);
}

/// The seat's own triggered ability on top: a creature with one when it enters has resolved.
#[rstest]
#[case::a_draw_and_an_ability_copied("Elvish Visionary", Board("Strionic Resonator"), Ask)]
#[case::a_draw_and_an_outlet("Elvish Visionary", Board("Goblin Bombardment"), Dwell)]
#[case::a_draw_and_a_scry("Elvish Visionary", Board("Viscera Seer"), Ask)]
#[case::a_draw_and_protection("Elvish Visionary", Hand("Akroma's Blessing"), Dwell)]
#[case::a_draw_and_a_flashback("Elvish Visionary", Graveyard("Momentary Blink"), Dwell)]
fn an_own_ability_is_judged_like_an_own_spell(
    #[case] own: &str,
    #[case] holds: Holds,
    #[case] expected: Verdict,
) {
    let mut driver = cast(own, None, holds);
    driver.pass().unwrap();
    driver.pass().unwrap();
    assert_eq!(driver.state().stack().len(), 1, "the ability waits");
    assert_eq!(driver.decision().unwrap().player, ME);
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), expected);
}

#[rstest]
fn a_stop_full_control_and_every_other_level_ask_as_ever(
    #[values("Grizzly Bears", "Wrath of God")] own: &str,
    #[values(Hand("Giant Growth"), Hand("Counterspell"), Nothing)] holds: Holds,
) {
    let driver = cast(own, None, holds);
    let mut stopped = holding(StackStops::Answerable);
    let stop = Stop {
        side: StopSide::Own,
        step: Step::Main1,
        keep: true,
    };
    stopped.set(ME, stop).unwrap();
    assert_eq!(judged(&driver, &stopped), Ask);
    for mode in [FullControlMode::Held, FullControlMode::NextWindow] {
        let mut stops = holding(StackStops::Answerable);
        stops.set_full_control(ME, mode);
        assert_eq!(judged(&driver, &stops), Ask, "{mode:?}");
    }
    let plain = if can_act(&driver) { Ask } else { Dwell };
    for level in [StackStops::All, StackStops::Opponents, StackStops::Aimed] {
        assert_eq!(judged(&driver, &holding(level)), plain, "{level:?}");
    }
    assert_ne!(judged(&driver, &holding(StackStops::Answerable)), Pass);
}

#[test]
fn another_players_object_and_an_empty_stack_ask_as_ever() {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 1, Step::Main1)
            .hand(1, [card("Shield Sphere")])
            .hand(0, [card("Giant Growth")])
            .battlefield(0, [ready(card("Forest")), ready(card("Grizzly Bears"))]),
    )
    .unwrap();
    driver.cast("Shield Sphere").unwrap();
    driver.pass().unwrap();
    assert_eq!(driver.decision().unwrap().player, ME);
    assert_eq!(judged(&driver, &holding(StackStops::Answerable)), Ask);

    let main = Driver::from_scenario(
        Scenario::new(2)
            .at(3, 0, Step::Main1)
            .hand(0, [card("Giant Growth")])
            .battlefield(0, [ready(card("Forest")), ready(card("Grizzly Bears"))]),
    )
    .unwrap();
    assert_eq!(judged(&main, &holding(StackStops::Answerable)), Ask);
}
