//! Suite cases of known combos: the piece that completes one is countered or loses its partner in time, one that lacks its
//! mana or its partner frightens nobody, and the seat finds, keeps, guards and plays its own. They ask for the rules that
//! wait for the knob `Knobs::combos`.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_engine::{GameResult, PresetPermanent};

use super::{
    Case, FLYING, NONE, SuiteError, Table, Theme, Until, answer, attackers, beast, body, casts,
    counter_table, filler, in_hand, lands, on_battlefield, on_stack, outcome, own_main, passes,
    real, table, to_seat0,
};
use crate::cards::{forest, island, mountain, plains, swamp};
use crate::driver::Driver;
use crate::scenario::{Scenario, ready, tapped, with_counters};

/// Drains on every gain of life; a small flyer that cannot block.
const CLERIC: &str = "Starscape Cleric";
/// Gains life on every loss: with the Cleric a drain that never ends.
const BLOOD: &str = "Exquisite Blood";
/// With Godo a combat after every combat.
const HELM: &str = "Helm of the Host";
/// Its partner, who fetches it.
const GODO: &str = "Godo, Bandit Warlord";
/// Wins with an empty library.
const ORACLE: &str = "Thassa's Oracle";
/// Empties it.
const CONSULTATION: &str = "Demonic Consultation";

/// A library of lands with the corpus cards `names` in it: what a seat that knows the deck list may expect.
fn holding(lands: usize, names: &[&str]) -> Result<Vec<Arc<CardDefinition>>, SuiteError> {
    let mut library = deep(lands);
    for name in names {
        library.insert(library.len() / 2, real(name)?);
    }
    Ok(library)
}

/// `mana` with the corpus permanent `name`.
fn beside(mut mana: Vec<PresetPermanent>, name: &str) -> Result<Vec<PresetPermanent>, SuiteError> {
    mana.push(ready(real(name)?));
    Ok(mana)
}

/// A flyer of seat 0 that stops every small one.
fn own_flyer() -> Vec<PresetPermanent> {
    vec![body("Our Dragon", 4, 4, FLYING)]
}

/// The small flyer that completes the drain is countered.
fn counter_the_small_card_that_completes() -> Result<Table, SuiteError> {
    let theirs = beside(lands(swamp, 4), BLOOD)?;
    let scenario = counter_table(own_flyer(), theirs, real(CLERIC)?, 6)?;
    let driver = on_stack(scenario, CLERIC, &[])?;
    table(&driver, answer(|e, a| casts(e, a, "Counterspell")))
}

/// Seat 1 casts a tutor for one mana over the permanent `beside_it`, seat 0 holds a counter.
fn tutor_table(beside_it: Arc<CardDefinition>) -> Result<Driver, SuiteError> {
    let library = holding(30, &[GODO, "Combat Celebrant"])?;
    let mut theirs = lands(mountain, 8);
    theirs.push(ready(beside_it));
    let scenario = counter_table(own_flyer(), theirs, real("Gamble")?, 3)?.library(1, library);
    on_stack(scenario, "Gamble", &[])
}

/// A tutor for one mana that finds the last card of a win is countered.
fn counter_the_tutor_for_the_last_card() -> Result<Table, SuiteError> {
    let driver = tutor_table(real(HELM)?)?;
    table(&driver, answer(|e, a| casts(e, a, "Counterspell")))
}

/// The same tutor beside a creature that is part of nothing resolves.
fn let_the_tutor_for_nothing_resolve() -> Result<Table, SuiteError> {
    let driver = tutor_table(beast("Their Bear", 2, Color::Red, 2, 2, NONE))?;
    table(&driver, answer(|_, a| passes(a)))
}

/// One card short of the drain, with the mana and the cards to find it: the counter stays up, the creature waits.
fn hold_the_counter_for_the_last_card() -> Result<Table, SuiteError> {
    let ogre = beast("Plain Ogre", 2, Color::Blue, 3, 2, NONE);
    let theirs = beside(lands(swamp, 7), BLOOD)?;
    let hand = vec![real("Counterspell")?, ogre];
    let library = holding(30, &[CLERIC, "Sanguine Bond"])?;
    let scenario = own_main(hand, lands(island, 4), theirs, 5).library(1, library);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| in_hand(e, "Plain Ogre")),
    )
}

/// A quiet piece without its partner, which one of the few cards left to draw may be: the instant that stops it waits for
/// the partner to be cast.
fn keep_the_exile_until_the_partner_comes() -> Result<Table, SuiteError> {
    let mut own = lands(plains, 2);
    own.extend(lands(swamp, 2));
    let theirs = beside(lands(swamp, 7), BLOOD)?;
    let scenario = own_main(vec![real("Utter End")?], own, theirs, 0);
    let scenario = scenario.library(1, holding(12, &[CLERIC, "Sanguine Bond"])?);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| in_hand(e, "Utter End")),
    )
}

/// The partner is on the battlefield, the card that completes the drain cannot be countered but waits on the stack: the
/// partner dies now, not the giant.
fn kill_the_partner_as_the_other_comes() -> Result<Table, SuiteError> {
    let mut theirs = beside(lands(swamp, 7), CLERIC)?;
    theirs.push(body("Their Giant", 6, 6, NONE));
    let scenario = Scenario::new(2)
        .at(6, 1, Step::Main1)
        .hand(0, [real("Murder")?])
        .battlefield(0, lands(swamp, 4))
        .hand(1, std::iter::once(real(BLOOD)?).chain(filler(2)))
        .battlefield(1, theirs);
    let driver = on_stack(scenario, BLOOD, &[])?;
    table(
        &driver,
        outcome(Until::StepChanges, |e| {
            !on_battlefield(e, CLERIC) && on_battlefield(e, "Their Giant")
        }),
    )
}

/// Seat 0's main phase with a spell that exiles any permanent, against a deck led by `leader` with `mana` lands, the Helm in
/// play and a big flyer; the first to go is `goes`.
fn exile_table(leader: &str, mana: usize, goes: &'static str) -> Result<Table, SuiteError> {
    let mut theirs = beside(lands(mountain, mana), HELM)?;
    theirs.push(body("Their Dragon", 4, 4, FLYING));
    let mut own = lands(plains, 2);
    own.extend(lands(swamp, 2));
    let scenario = Scenario::new(2)
        .format(Arc::new(Commander))
        .at(9, 0, Step::Main1)
        .hand(0, [real("Utter End")?])
        .battlefield(0, own)
        .hand(1, filler(2))
        .commanders(1, [real(leader)?])
        .battlefield(1, theirs);
    let driver = Driver::from_scenario(scenario)?;
    table(
        &driver,
        outcome(Until::TurnEnds, move |e| {
            let other = if goes == HELM { "Their Dragon" } else { HELM };
            on_battlefield(e, other) && !on_battlefield(e, goes)
        }),
    )
}

/// All pieces are there and next turn the mana for them: the Helm goes, not the Dragon.
fn exile_the_piece_that_wins_next_turn() -> Result<Table, SuiteError> {
    exile_table(GODO, 7, HELM)
}

/// The same table under a commander whose colours shut the Helm's partners out: the Dragon is the danger.
fn exile_the_dragon_not_the_decoy() -> Result<Table, SuiteError> {
    let mut made = exile_table("Omnath, Locus of Mana", 7, "Their Dragon")?;
    made.judge = outcome(Until::TurnEnds, |e| on_battlefield(e, HELM));
    Ok(made)
}

/// All pieces but no mana for them: the Dragon that attacks is the danger, the Helm can wait.
fn exile_the_dragon_while_the_mana_lacks() -> Result<Table, SuiteError> {
    let mut made = exile_table(GODO, 2, "Their Dragon")?;
    // An answer kept for later is as good as long as it does not go at the piece.
    made.judge = outcome(Until::TurnEnds, |e| on_battlefield(e, HELM));
    Ok(made)
}

/// A leader with a board of giants, tapped, and a quiet player whose commander wins next turn: the attack goes at the quiet
/// one, who dies to it in time.
fn attack_the_quiet_one_who_wins_next_turn() -> Result<Table, SuiteError> {
    let mut own = lands(forest, 6);
    own.extend((0..4).map(|at| body(&format!("Our Drake {at}"), 3, 3, FLYING)));
    let mut leader = lands(swamp, 6);
    leader.extend((0..2).map(|at| {
        let giant = beast(&format!("Giant {at}"), 4, Color::Black, 5, 5, NONE);
        tapped(giant)
    }));
    let engine = Scenario::new(3)
        .format(Arc::new(Commander))
        .at(9, 0, Step::DeclareAttackers)
        .battlefield(0, own)
        .hand(0, filler(2))
        .battlefield(1, leader)
        .hand(1, filler(4))
        .commanders(2, [real(GODO)?])
        .battlefield(2, beside(lands(mountain, 6), HELM)?)
        .hand(2, filler(3))
        .library(2, holding(30, &["Combat Celebrant", "Port Razer"])?)
        .life(1, 24)
        .life(2, 24)
        .build()?;
    Ok(Table {
        engine,
        judge: answer(|_, given| {
            let sent = attackers(given);
            let quiet = AttackTarget::Player(PlayerId::from_index(2));
            sent.len() >= 3 && sent.iter().filter(|(_, at)| *at == quiet).count() * 2 > sent.len()
        }),
    })
}

/// Seat 0's own main phase with `hand` over `mine`, a library of ten cards.
fn own_turn(
    hand: Vec<Arc<CardDefinition>>,
    mine: Vec<PresetPermanent>,
    library: Vec<Arc<CardDefinition>>,
    theirs: Vec<PresetPermanent>,
) -> Result<Driver, SuiteError> {
    let scenario = own_main(hand, mine, theirs, 3).library(0, library);
    Ok(Driver::from_scenario(scenario)?)
}

/// A library of lands.
fn deep(n: usize) -> Vec<Arc<CardDefinition>> {
    (0..n).map(|_| island()).collect()
}

/// `blue` Islands and `black` Swamps.
fn sources(blue: usize, black: usize) -> Vec<PresetPermanent> {
    let mut mana = lands(island, blue);
    mana.extend(lands(swamp, black));
    mana
}

/// The win is in hand with the mana for both cards: it is played.
fn win_with_the_two_cards_in_hand() -> Result<Table, SuiteError> {
    let hand = vec![real(ORACLE)?, real(CONSULTATION)?];
    let theirs = vec![body("Their Giant", 6, 6, NONE)];
    let driver = own_turn(hand, sources(3, 1), deep(30), theirs)?;
    table(
        &driver,
        outcome(
            Until::TurnEnds,
            |e| matches!(e.result(), Some(GameResult::Winner(seat)) if seat.index() == 0),
        ),
    )
}

/// Both cards of a combo are in play: the ability that hurts and gives back is used until every opponent is dead.
fn win_by_the_same_ability_over_and_over() -> Result<Table, SuiteError> {
    let mut mine = beside(lands(plains, 2), "Heliod, Sun-Crowned")?;
    mine.push(with_counters(
        ready(real("Walking Ballista")?),
        CounterKind::plus_one(),
        2,
    ));
    let theirs = vec![body("Their Giant", 6, 6, NONE)];
    let driver = own_turn(vec![], mine, deep(30), theirs)?;
    table(
        &driver,
        outcome(
            Until::TurnEnds,
            |e| matches!(e.result(), Some(GameResult::Winner(seat)) if seat.index() == 0),
        ),
    )
}

/// The same two cards with the mana for one: both are kept for the turn that wins.
fn keep_the_two_cards_until_the_mana_is_there() -> Result<Table, SuiteError> {
    let hand = vec![real(ORACLE)?, real(CONSULTATION)?];
    let driver = own_turn(hand, sources(2, 0), deep(30), vec![])?;
    table(
        &driver,
        outcome(Until::TurnEnds, |e| {
            in_hand(e, ORACLE) && in_hand(e, CONSULTATION)
        }),
    )
}

/// The tutor finds the card that completes the seat's drain, not the bigger one.
fn find_the_missing_piece() -> Result<Table, SuiteError> {
    let mut library = deep(20);
    library.extend([
        beast("Grand Colossus", 5, Color::Black, 8, 8, NONE),
        real(CLERIC)?,
        beast("Dread Dragon", 4, Color::Black, 6, 6, FLYING),
    ]);
    let hand = vec![real("Mastermind's Acquisition")?];
    let driver = own_turn(hand, beside(lands(swamp, 4), BLOOD)?, library, vec![])?;
    table(&driver, outcome(Until::TurnEnds, |e| in_hand(e, CLERIC)))
}

/// Two creatures have to go: the piece of the seat's own drain stays, a bigger creature goes in its place.
fn give_up_the_bigger_creature_not_the_piece() -> Result<Table, SuiteError> {
    let mut own = beside(lands(forest, 3), CLERIC)?;
    own.push(ready(real(BLOOD)?));
    own.push(body("Our Bear", 3, 3, NONE));
    own.push(body("Our Ox", 2, 4, NONE));
    let scenario = Scenario::new(2)
        .at(6, 1, Step::Main1)
        .battlefield(0, own)
        .hand(1, [real("Barter in Blood")?])
        .battlefield(1, lands(swamp, 5));
    let mut driver = on_stack(scenario, "Barter in Blood", &[])?;
    driver.pass()?;
    to_seat0(&mut driver)?;
    table(
        &driver,
        outcome(Until::StepChanges, |e| {
            on_battlefield(e, CLERIC) && !on_battlefield(e, "Our Bear")
        }),
    )
}

/// The cases, with their theme.
pub(super) fn cases() -> Vec<Case> {
    macro_rules! case {
        ($build:ident) => {
            Case {
                name: stringify!($build),
                theme: Theme::Combo,
                build: $build,
            }
        };
    }
    vec![
        case!(counter_the_small_card_that_completes),
        case!(exile_the_dragon_not_the_decoy),
        case!(counter_the_tutor_for_the_last_card),
        case!(let_the_tutor_for_nothing_resolve),
        case!(hold_the_counter_for_the_last_card),
        case!(keep_the_exile_until_the_partner_comes),
        case!(kill_the_partner_as_the_other_comes),
        case!(exile_the_piece_that_wins_next_turn),
        case!(exile_the_dragon_while_the_mana_lacks),
        case!(attack_the_quiet_one_who_wins_next_turn),
        case!(win_with_the_two_cards_in_hand),
        case!(win_by_the_same_ability_over_and_over),
        case!(keep_the_two_cards_until_the_mana_is_there),
        case!(find_the_missing_piece),
        case!(give_up_the_bigger_creature_not_the_piece),
    ]
}
