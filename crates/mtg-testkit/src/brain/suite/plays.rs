//! Suite cases for the plays at priority a quick look passes over, each beside a position in which the same play is
//! wrong: cards put aside for a later turn, two spells for the price of one, mana made for a spell, a land kept for what
//! grows with it, abilities that open the way for an attack or are used as often as the mana allows.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, PresetPermanent};

use super::{
    Case, NONE, SuiteError, Table, Theme, Until, beast, body, count_named, in_hand, lands,
    on_battlefield, outcome, own_main, real, table,
};
use crate::cards::{forest, island, mountain, plains, swamp};
use crate::driver::Driver;
use crate::scenario::{ready, with_counters};

/// Seat 0 plays its turn from the first main phase with `hand` and `mine` against `theirs`; judged as the turn ends.
fn own_turn(
    hand: Vec<Arc<CardDefinition>>,
    mine: Vec<PresetPermanent>,
    theirs: Vec<PresetPermanent>,
    check: impl Fn(&Engine) -> bool + 'static,
) -> Result<Table, SuiteError> {
    let driver = Driver::from_scenario(own_main(hand, mine, theirs, 4))?;
    table(&driver, outcome(Until::TurnEnds, check))
}

/// `mana` with `others` beside them.
fn with(mut mana: Vec<PresetPermanent>, others: Vec<PresetPermanent>) -> Vec<PresetPermanent> {
    mana.extend(others);
    mana
}

/// Whether a card named `name` lies in exile.
fn exiled(engine: &Engine, name: &str) -> bool {
    let state = engine.state();
    state
        .zone(Zone::Exile)
        .iter()
        .any(|id| state.object(*id).is_some_and(|o| o.card().name == name))
}

/// The life of `seat`.
fn life(engine: &Engine, seat: usize) -> i32 {
    engine
        .state()
        .player(PlayerId::from_index(seat))
        .map_or(0, mtg_engine::player::Player::life)
}

/// The counters on the first permanent named `name`.
fn counters(engine: &Engine, name: &str) -> u32 {
    let state = engine.state();
    state
        .zone(Zone::Battlefield)
        .iter()
        .filter_map(|id| state.object(*id))
        .find(|object| object.card().name == name)
        .and_then(|object| object.permanent())
        .map_or(0, |permanent| {
            permanent.counters().map(|(_, count)| count).sum()
        })
}

/// Two mana with nothing else to do make next turn's card cheaper.
fn foretell_with_mana_left_over() -> Result<Table, SuiteError> {
    let name = "Behold the Multiverse";
    own_turn(
        vec![real(name)?],
        lands(island, 2),
        lands(forest, 3),
        move |e| exiled(e, name),
    )
}

/// A creature that can be cast is cast, not put aside.
fn cast_rather_than_foretell() -> Result<Table, SuiteError> {
    let name = "Augury Raven";
    own_turn(
        vec![real(name)?],
        lands(island, 4),
        lands(forest, 3),
        move |e| on_battlefield(e, name),
    )
}

/// The mana goes to a creature first and to a foretold card when it is left over.
fn develop_rather_than_foretell() -> Result<Table, SuiteError> {
    let guard = beast("Tidal Guard", 1, Color::Blue, 3, 3, NONE);
    own_turn(
        vec![real("Behold the Multiverse")?, guard],
        lands(island, 2),
        lands(forest, 3),
        |e| on_battlefield(e, "Tidal Guard"),
    )
}

/// A card that can only be suspended is suspended.
fn suspend_on_the_first_turn() -> Result<Table, SuiteError> {
    let name = "Ancestral Vision";
    own_turn(
        vec![real(name)?],
        lands(island, 1),
        lands(forest, 1),
        move |e| exiled(e, name),
    )
}

/// A creature far out of reach is on its way for one mana.
fn suspend_what_is_out_of_reach() -> Result<Table, SuiteError> {
    let name = "Durkwood Baloth";
    own_turn(
        vec![real(name)?],
        lands(forest, 1),
        lands(forest, 1),
        move |e| exiled(e, name),
    )
}

/// The same creature is cast once the mana is there.
fn cast_rather_than_suspend() -> Result<Table, SuiteError> {
    let name = "Durkwood Baloth";
    own_turn(
        vec![real(name)?],
        lands(forest, 6),
        lands(forest, 5),
        move |e| on_battlefield(e, name),
    )
}

/// A plot cost that can be paid before the mana cost is paid with mana nothing else uses.
fn plot_what_is_out_of_reach() -> Result<Table, SuiteError> {
    let name = "Blacksnag Buzzard";
    own_turn(
        vec![real(name)?],
        lands(swamp, 2),
        lands(forest, 2),
        move |e| exiled(e, name),
    )
}

/// The spell of a prepared creature is cast with the mana left.
fn cast_the_prepared_spell() -> Result<Table, SuiteError> {
    let name = "Adventurous Eater // Have a Bite";
    own_turn(vec![real(name)?], lands(swamp, 4), lands(forest, 4), |e| {
        life(e, 0) == 21
    })
}

/// Two creatures for all the mana are better than one a little bigger for most of it.
fn two_spells_for_the_price_of_one() -> Result<Table, SuiteError> {
    let hand = vec![
        beast("Stout Rhino", 4, Color::Green, 4, 5, NONE),
        beast("Elk A", 2, Color::Green, 3, 3, NONE),
        beast("Elk B", 2, Color::Green, 3, 3, NONE),
    ];
    own_turn(hand, lands(forest, 6), lands(mountain, 5), |e| {
        on_battlefield(e, "Elk A") && on_battlefield(e, "Elk B")
    })
}

/// One great creature is better than two small ones for the same mana.
fn one_spell_that_is_worth_two() -> Result<Table, SuiteError> {
    let hand = vec![
        beast(
            "Elder Wurm",
            5,
            Color::Green,
            7,
            7,
            &[mtg_cards::keyword::Keyword::Trample],
        ),
        beast("Pup A", 2, Color::Green, 2, 2, NONE),
        beast("Pup B", 2, Color::Green, 2, 2, NONE),
    ];
    own_turn(hand, lands(forest, 6), lands(mountain, 5), |e| {
        on_battlefield(e, "Elder Wurm")
    })
}

/// A land that lets a great attacker past a wall of blockers is used before the attack.
fn open_the_way_for_the_attacker() -> Result<Table, SuiteError> {
    let mine = with(
        lands(forest, 4),
        vec![
            ready(real("Rogue's Passage")?),
            body("Our Giant", 6, 6, NONE),
        ],
    );
    let theirs = with(
        lands(mountain, 4),
        vec![
            body("Wall A", 4, 7, NONE),
            body("Wall B", 4, 7, NONE),
            body("Wall C", 4, 7, NONE),
        ],
    );
    own_turn(vec![], mine, theirs, |e| life(e, 1) <= 14)
}

/// Nothing is spent on a way that is open: the mana casts a creature.
fn the_way_is_open_already() -> Result<Table, SuiteError> {
    let mine = with(
        lands(forest, 4),
        vec![
            ready(real("Rogue's Passage")?),
            body("Our Giant", 6, 6, NONE),
        ],
    );
    let hand = vec![beast("Stout Rhino", 4, Color::Green, 4, 5, NONE)];
    own_turn(hand, mine, lands(mountain, 4), |e| {
        on_battlefield(e, "Stout Rhino") && life(e, 1) <= 14
    })
}

/// Mana made by a spell casts what the lands alone do not.
fn a_ritual_for_the_dragon() -> Result<Table, SuiteError> {
    let dragon = beast(
        "Ember Dragon",
        4,
        Color::Red,
        6,
        6,
        &[mtg_cards::keyword::Keyword::Flying],
    );
    own_turn(
        vec![real("Seething Song")?, dragon],
        lands(mountain, 3),
        lands(forest, 3),
        |e| on_battlefield(e, "Ember Dragon"),
    )
}

/// Mana with nothing to spend it on is not made.
fn keep_the_ritual() -> Result<Table, SuiteError> {
    let far = beast("Distant Titan", 8, Color::Red, 9, 9, NONE);
    own_turn(
        vec![real("Seething Song")?, far],
        lands(mountain, 3),
        lands(forest, 3),
        |e| in_hand(e, "Seething Song"),
    )
}

/// What grows as a land enters comes before the land when the mana is there without it.
fn the_land_waits_for_the_tracker() -> Result<Table, SuiteError> {
    let hand = vec![real("Tireless Tracker")?, forest()];
    own_turn(hand, lands(forest, 3), lands(mountain, 3), |e| {
        on_battlefield(e, "Clue") || life(e, 0) == 0
    })
}

/// The land comes first when it pays for the creature.
fn the_land_pays_for_the_tracker() -> Result<Table, SuiteError> {
    let hand = vec![real("Tireless Tracker")?, forest()];
    own_turn(hand, lands(forest, 2), lands(mountain, 3), |e| {
        on_battlefield(e, "Tireless Tracker")
    })
}

/// An ability is used as often as the mana allows when nothing else wants it.
fn level_up_with_all_the_mana() -> Result<Table, SuiteError> {
    let mine = with(lands(plains, 7), vec![ready(real("Student of Warfare")?)]);
    own_turn(vec![], mine, lands(mountain, 4), |e| {
        counters(e, "Student of Warfare") >= 7
    })
}

/// The mana casts the better creature before it raises a level.
fn a_creature_before_a_level() -> Result<Table, SuiteError> {
    let mine = with(
        lands(plains, 5),
        vec![with_counters(
            ready(real("Student of Warfare")?),
            mtg_cards::value::CounterKind::Other("level".into()),
            2,
        )],
    );
    let hand = vec![beast(
        "Great Griffin",
        4,
        Color::White,
        5,
        5,
        &[mtg_cards::keyword::Keyword::Flying],
    )];
    own_turn(hand, mine, lands(mountain, 4), |e| {
        on_battlefield(e, "Great Griffin")
    })
}

/// A land too many is cycled with mana left over.
fn cycle_the_spare_land() -> Result<Table, SuiteError> {
    let hand = vec![real("Barren Moor")?, swamp()];
    own_turn(hand, lands(swamp, 9), lands(mountain, 4), |e| {
        !in_hand(e, "Barren Moor") && !on_battlefield(e, "Barren Moor")
    })
}

/// A land that is needed is played, not cycled.
fn play_the_needed_land() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Barren Moor")?,
        beast("Stout Rhino", 4, Color::Black, 4, 5, NONE),
    ];
    own_turn(hand, lands(swamp, 2), lands(mountain, 4), |e| {
        on_battlefield(e, "Barren Moor")
    })
}

/// A creature that is dying anyway pays for two cards.
fn sacrifice_the_doomed_for_cards() -> Result<Table, SuiteError> {
    let scenario = crate::Scenario::new(2)
        .at(6, 1, mtg_engine::turn::Step::Main1)
        .hand(0, [real("Village Rites")?])
        .battlefield(0, with(lands(swamp, 1), vec![body("Our Bear", 3, 3, NONE)]))
        .hand(1, [real("Doom Blade")?, forest(), forest()])
        .battlefield(1, lands(swamp, 4));
    let driver = super::on_stack(scenario, "Doom Blade", &["Our Bear"])?;
    table(
        &driver,
        super::answer(|e, a| super::casts(e, a, "Village Rites")),
    )
}

/// A creature nobody threatens is not given up for two cards when it is worth more.
fn keep_the_healthy_creature() -> Result<Table, SuiteError> {
    let mine = with(lands(swamp, 1), vec![body("Our Ogre", 5, 5, NONE)]);
    own_turn(
        vec![real("Village Rites")?],
        mine,
        lands(mountain, 4),
        |e| on_battlefield(e, "Our Ogre"),
    )
}

/// A creature in the graveyard that comes back as a token does so with mana left over.
fn embalm_with_mana_left_over() -> Result<Table, SuiteError> {
    let scenario = own_main(vec![], lands(plains, 2), lands(mountain, 3), 4)
        .graveyard(0, [real("Sacred Cat")?]);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| count_named(e, "Sacred Cat") == 1),
    )
}

/// A card is cast from the graveyard with mana left over.
fn flashback_with_mana_left_over() -> Result<Table, SuiteError> {
    let scenario = own_main(vec![], lands(forest, 7), lands(mountain, 3), 4)
        .graveyard(0, [real("Grizzly Fate")?]);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| count_named(e, "Bear") >= 2),
    )
}

/// A creature out of reach comes down face down.
fn cast_it_face_down() -> Result<Table, SuiteError> {
    own_turn(
        vec![real("Exalted Angel")?],
        lands(plains, 3),
        lands(mountain, 3),
        |e| !in_hand(e, "Exalted Angel"),
    )
}

/// The commander comes back for two more mana when there is nothing better to do.
fn cast_the_commander_again() -> Result<Table, SuiteError> {
    let leader = crate::commander_cards::legend("Old King", 2, &[Color::White], 4, 4);
    let scenario = crate::Scenario::new(3)
        .format(Arc::new(mtg_engine::format::Commander))
        .commanders(0, [leader])
        .at(9, 0, mtg_engine::turn::Step::Main1)
        .battlefield(0, lands(plains, 5));
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| on_battlefield(e, "Old King")),
    )
}

/// What draws a card for each great creature is cast before the creature when the mana pays for both.
fn the_payoff_before_what_it_sees() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Elemental Bond")?,
        beast("Stout Rhino", 4, Color::Green, 6, 6, NONE),
    ];
    let drawn = beast("Far Rhino", 9, Color::Green, 6, 6, NONE);
    let scenario = own_main(hand, lands(forest, 8), lands(mountain, 4), 4)
        .library(0, vec![drawn, forest(), forest(), forest()]);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            on_battlefield(e, "Stout Rhino") && in_hand(e, "Far Rhino")
        }),
    )
}

/// With mana for one of them the creature comes first.
fn the_creature_before_its_payoff() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Elemental Bond")?,
        beast("Stout Rhino", 4, Color::Green, 6, 6, NONE),
    ];
    own_turn(hand, lands(forest, 6), lands(mountain, 4), |e| {
        on_battlefield(e, "Stout Rhino")
    })
}

/// Without a land in hand the cards are drawn first: a land among them pays for something better.
fn draw_before_the_creature() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Funeral Rites")?,
        beast("Small Rhino", 2, Color::Black, 3, 3, NONE),
    ];
    let great = beast("Great Rhino", 3, Color::Black, 6, 6, NONE);
    let scenario = own_main(hand, lands(swamp, 6), lands(mountain, 4), 4)
        .library(0, vec![swamp(), great, swamp(), swamp(), swamp(), swamp()]);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| on_battlefield(e, "Great Rhino")),
    )
}

/// With mana for one of them the creature comes before the cards.
fn the_creature_before_the_cards() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Funeral Rites")?,
        beast("Stout Rhino", 3, Color::Black, 4, 5, NONE),
    ];
    own_turn(hand, lands(swamp, 4), lands(mountain, 4), |e| {
        on_battlefield(e, "Stout Rhino")
    })
}

/// A card that is a spell or a land is the spell once the lands pay for everything in hand.
fn the_spell_not_the_land() -> Result<Table, SuiteError> {
    let hand = vec![real("Hagra Mauling // Hagra Broodpit")?];
    let theirs = with(lands(mountain, 6), vec![body("Their Giant", 7, 7, NONE)]);
    own_turn(hand, lands(swamp, 7), theirs, |e| {
        !on_battlefield(e, "Their Giant")
    })
}

/// The same card is the land while the hand waits for one.
fn the_land_not_the_spell() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Hagra Mauling // Hagra Broodpit")?,
        beast("Stout Rhino", 4, Color::Black, 5, 5, NONE),
    ];
    own_turn(hand, lands(swamp, 3), lands(mountain, 4), |e| {
        e.state().zone(Zone::Battlefield).len() == 8
    })
}

/// A land with two sides is played on the side whose mana the hand asks for.
fn the_other_side_of_the_land() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Hengegate Pathway // Mistgate Pathway")?,
        beast("Blue Rhino", 3, Color::Blue, 5, 5, NONE),
    ];
    own_turn(hand, lands(mountain, 3), lands(mountain, 4), |e| {
        on_battlefield(e, "Blue Rhino")
    })
}

/// Seat 0 with a flyer, a Bonesplitter on nothing and a creature to cast for all its mana, seat 1 at `life`.
fn equip_or_cast(
    life: i32,
    check: impl Fn(&Engine) -> bool + 'static,
) -> Result<Table, SuiteError> {
    let mine = with(
        lands(forest, 4),
        vec![
            ready(real("Bonesplitter")?),
            body("Our Hawk", 2, 2, &[mtg_cards::keyword::Keyword::Flying]),
        ],
    );
    let hand = vec![beast("Stout Rhino", 3, Color::Green, 4, 5, NONE)];
    let scenario = own_main(hand, mine, lands(mountain, 4), 4).life(1, life);
    let driver = Driver::from_scenario(scenario)?;
    table(&driver, outcome(Until::TurnEnds, check))
}

/// The Equipment that makes the attack lethal goes on before a creature takes its mana.
fn equip_for_the_last_points() -> Result<Table, SuiteError> {
    equip_or_cast(4, |e| life(e, 1) <= 0)
}

/// Two more damage are worth less than a creature.
fn a_creature_before_the_equipment() -> Result<Table, SuiteError> {
    equip_or_cast(20, |e| on_battlefield(e, "Stout Rhino"))
}

/// A solid creature is worth the mana of a counterspell that may find nothing to counter.
fn tap_out_for_a_solid_creature() -> Result<Table, SuiteError> {
    let hand = vec![
        real("Counterspell")?,
        beast("Stout Serpent", 2, Color::Blue, 3, 3, NONE),
    ];
    own_turn(hand, lands(island, 4), lands(mountain, 4), |e| {
        on_battlefield(e, "Stout Serpent")
    })
}

/// The cases of the overlooked plays.
pub(super) fn cases() -> Vec<Case> {
    macro_rules! case {
        ($build:ident) => {
            Case {
                name: stringify!($build),
                theme: Theme::Play,
                build: $build,
            }
        };
    }
    vec![
        case!(foretell_with_mana_left_over),
        case!(cast_rather_than_foretell),
        case!(develop_rather_than_foretell),
        case!(suspend_on_the_first_turn),
        case!(suspend_what_is_out_of_reach),
        case!(cast_rather_than_suspend),
        case!(plot_what_is_out_of_reach),
        case!(cast_the_prepared_spell),
        case!(two_spells_for_the_price_of_one),
        case!(one_spell_that_is_worth_two),
        case!(open_the_way_for_the_attacker),
        case!(the_way_is_open_already),
        case!(a_ritual_for_the_dragon),
        case!(keep_the_ritual),
        case!(the_land_waits_for_the_tracker),
        case!(the_land_pays_for_the_tracker),
        case!(level_up_with_all_the_mana),
        case!(a_creature_before_a_level),
        case!(cycle_the_spare_land),
        case!(play_the_needed_land),
        case!(sacrifice_the_doomed_for_cards),
        case!(keep_the_healthy_creature),
        case!(embalm_with_mana_left_over),
        case!(flashback_with_mana_left_over),
        case!(cast_it_face_down),
        case!(cast_the_commander_again),
        case!(the_payoff_before_what_it_sees),
        case!(the_creature_before_its_payoff),
        case!(draw_before_the_creature),
        case!(the_creature_before_the_cards),
        case!(the_spell_not_the_land),
        case!(the_land_not_the_spell),
        case!(the_other_side_of_the_land),
        case!(equip_for_the_last_points),
        case!(a_creature_before_the_equipment),
        case!(tap_out_for_a_solid_creature),
    ]
}
