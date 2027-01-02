//! Goal: the boards a walk plays a card on (this is not a test module itself): an open purse beside nothing, creatures,
//! artifacts, full graveyards, a spell on the stack, or the card in the hands of an opponent.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::ids::PlayerId;
use mtg_core::mana::ManaCost;
use mtg_engine::PresetPermanent;
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_testkit::cards::{forest, island, mountain, plains, swamp, wastes};
use mtg_testkit::corpus::card;
use mtg_testkit::scenario::{attached_to, tapped, with_counters};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};

/// The board a card is played on; the acting player is seat 0 and has mana for nearly every cost on each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Board {
    /// Lands alone.
    Empty,
    /// Creatures of many kinds on both sides.
    Creatures,
    /// Artifacts, enchantments and a planeswalker on both sides.
    Artifacts,
    /// A graveyard with a card of each type for both players, and a full hand.
    Graveyard,
    /// An opponent's turn, with a creature spell of theirs on the stack.
    Stack,
    /// The permanent is an opponent's.
    Held,
    /// Creatures and artifacts, and only this many lands, each for any color; with the least of them the player has 1
    /// life and no energy.
    Poor(u8),
    /// Three players with one or two creatures and few other cards each, so that a second target is hard to find.
    Few,
}

impl Board {
    /// Every board.
    pub const ALL: [Board; 11] = [
        Board::Empty,
        Board::Creatures,
        Board::Artifacts,
        Board::Graveyard,
        Board::Stack,
        Board::Held,
        Board::Poor(0),
        Board::Poor(1),
        Board::Poor(2),
        Board::Poor(4),
        Board::Few,
    ];
}

/// A card that does nothing: its types and what it costs.
pub fn plain(name: &str, cost: &str, types: &[CardType], subtypes: &[&str]) -> CardDefinition {
    let mut made = CardDefinition::new(name);
    if !cost.is_empty() {
        made = made.with_mana_cost(ManaCost::parse(cost).unwrap());
    }
    let made = types.iter().fold(made, |made, ty| made.with_type(*ty));
    subtypes
        .iter()
        .fold(made, |made, subtype| made.with_subtype(*subtype))
}

/// A creature that does nothing, `size` by `size`.
pub fn body(name: &str, cost: &str, subtypes: &[&str], size: i32) -> CardDefinition {
    plain(name, cost, &[CardType::Creature], subtypes).with_power_toughness(size, size)
}

/// The creatures of a side: small and large, of each color, tapped, legendary, flying, an artifact, one with counters, one
/// equipped, one of every creature type.
pub fn creatures() -> Vec<PresetPermanent> {
    let made = |card: CardDefinition| ready(Arc::new(card));
    vec![
        made(body("Plain Soldier", "{W}", &["Human", "Soldier"], 1)),
        made(body("Plain Wizard", "{1}{U}", &["Merfolk", "Wizard"], 2)),
        tapped(Arc::new(body(
            "Plain Zombie",
            "{2}{B}",
            &["Zombie", "Warrior"],
            3,
        ))),
        made(body("Plain Goblin", "{1}{R}", &["Goblin", "Rogue"], 2)),
        made(body("Plain Beast", "{4}{G}{G}", &["Beast"], 6)),
        made(
            body("Plain Captain", "{2}{W}{B}", &["Vampire", "Knight"], 4)
                .with_supertype(Supertype::Legendary)
                .with_rules(Ability::Keyword(Keyword::Flying)),
        ),
        with_counters(
            made(body("Plain Hydra", "{G}", &["Hydra"], 1)),
            CounterKind::PlusOnePlusOne,
            3,
        ),
        made(body("Plain Myr", "{2}", &["Myr"], 2).with_type(CardType::Artifact)),
        ready(card("Universal Automaton").unwrap()),
        ready(card("Llanowar Elves").unwrap()),
    ]
}

/// The noncreature permanents of a side, the Equipment on the creature at `host` when there is one.
pub fn artifacts() -> Vec<PresetPermanent> {
    let made = |card: CardDefinition| ready(Arc::new(card));
    vec![
        ready(card("Mind Stone").unwrap()),
        ready(card("Mind Stone").unwrap()),
        made(plain("Plain Relic", "{4}", &[CardType::Artifact], &[])),
        made(plain(
            "Plain Treasure",
            "",
            &[CardType::Artifact],
            &["Treasure"],
        )),
        made(plain("Plain Clue", "", &[CardType::Artifact], &["Clue"])),
        made(plain("Plain Food", "", &[CardType::Artifact], &["Food"])),
        made(plain("Plain Blood", "", &[CardType::Artifact], &["Blood"])),
        ready(card("Bonesplitter").unwrap()),
        ready(card("Smuggler's Copter").unwrap()),
        made(plain(
            "Plain Shrine",
            "{1}{W}",
            &[CardType::Enchantment],
            &["Shrine"],
        )),
        ready(card("Liliana Vess").unwrap()),
    ]
}

/// One card of each kind, for a graveyard or a hand.
pub fn cards_of_each_kind() -> Vec<Arc<CardDefinition>> {
    vec![
        Arc::new(body("Plain Bear", "{1}{G}", &["Bear"], 2)),
        Arc::new(body("Plain Dragon", "{4}{R}{R}", &["Dragon"], 5)),
        Arc::new(plain("Plain Prayer", "{W}", &[CardType::Instant], &[])),
        Arc::new(plain("Plain Study", "{2}{U}", &[CardType::Sorcery], &[])),
        Arc::new(plain("Plain Idol", "{3}", &[CardType::Artifact], &[])),
        Arc::new(plain("Plain Omen", "{1}{B}", &[CardType::Enchantment], &[])),
        plains(),
        forest(),
        Arc::new(body("Plain Imp", "{B}", &["Imp"], 1)),
        Arc::new(body("Plain Drake", "{2}{U}", &["Drake"], 2)),
    ]
}

/// What the players of [`Board::Few`] have in play.
fn few() -> [Vec<PresetPermanent>; 3] {
    let made = |card: CardDefinition| ready(Arc::new(card));
    let relic = plain("Plain Relic", "{4}", &[CardType::Artifact], &[]);
    let shrine = plain(
        "Plain Shrine",
        "{1}{W}",
        &[CardType::Enchantment],
        &["Shrine"],
    );
    [
        vec![
            made(body("Plain Soldier", "{W}", &["Human", "Soldier"], 1)),
            made(relic),
        ],
        vec![made(body("Plain Goblin", "{1}{R}", &["Goblin"], 2))],
        vec![
            tapped(Arc::new(body("Plain Zombie", "{2}{B}", &["Zombie"], 3))),
            made(
                body("Plain Drake", "{3}{U}", &["Drake"], 4)
                    .with_rules(Ability::Keyword(Keyword::Flying)),
            ),
            made(shrine),
        ],
    ]
}

/// The open purse: five lands of each basic type and four Wastes.
pub fn purse() -> Vec<PresetPermanent> {
    [plains, island, swamp, mountain, forest, wastes]
        .into_iter()
        .flat_map(|land| (0..5).map(move |_| ready(land())))
        .collect()
}

/// `lands` lands that tap for one mana of any color.
fn small_purse(lands: u8) -> Vec<PresetPermanent> {
    let any = r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#;
    let land = plain("Plain Harbor", "", &[CardType::Land], &[]);
    let land = Arc::new(land.with_rules(serde_json::from_str::<Ability>(any).unwrap()));
    (0..lands).map(|_| ready(Arc::clone(&land))).collect()
}

/// Whether `card` can lie on the battlefield by itself.
pub fn is_permanent(card: &CardDefinition) -> bool {
    [
        CardType::Creature,
        CardType::Artifact,
        CardType::Enchantment,
        CardType::Land,
        CardType::Planeswalker,
        CardType::Battle,
    ]
    .iter()
    .any(|ty| card.types.contains(ty))
}

/// `card` as a permanent already in play: with its loyalty or defense, and on a creature of seat 0 when it is an Aura.
pub fn in_play(card: &Arc<CardDefinition>) -> PresetPermanent {
    ready(Arc::clone(card))
}

/// The board `board` with `card` in the hand of seat 0, in play when it is a permanent, and in seat 0's graveyard on
/// [`Board::Graveyard`]; seat 0 holds priority.
pub fn deal(board: Board, card: &Arc<CardDefinition>, seed: u64) -> Result<Driver, ScriptError> {
    let filler = || (0..5).flat_map(|_| cards_of_each_kind());
    let mut hand = vec![Arc::clone(card)];
    if board == Board::Graveyard {
        hand.extend(cards_of_each_kind());
    }
    let destitute = board == Board::Poor(0);
    let energy = CounterKind::Other("energy".to_owned());
    let sparse = board == Board::Few;
    let mut scenario = Scenario::new(if sparse { 3 } else { 2 })
        .seed(seed)
        .hand(0, hand)
        .hand(1, cards_of_each_kind().into_iter().take(4))
        .life(0, if destitute { 1 } else { 40 })
        .life(1, 40)
        .counters(0, energy, if destitute { 0 } else { 10 })
        .library(0, filler())
        .library(1, filler());
    // An Aura needs something to lie on: the first permanent of seat 0.
    let (mine, theirs) = match board {
        Board::Creatures | Board::Stack | Board::Held => (creatures(), creatures()),
        Board::Artifacts => (artifacts(), artifacts()),
        Board::Poor(_) => ([creatures(), artifacts()].concat(), creatures()),
        Board::Empty | Board::Graveyard => (Vec::new(), Vec::new()),
        Board::Few => {
            let [mine, theirs, third] = few();
            scenario = scenario
                .life(2, 40)
                .library(2, filler())
                .battlefield(2, third)
                .graveyard(0, cards_of_each_kind().into_iter().take(1))
                .graveyard(1, cards_of_each_kind().into_iter().skip(1).take(2));
            (mine, theirs)
        }
    };
    let aura = card.subtypes.iter().any(|subtype| subtype.0 == "Aura");
    let holder = usize::from(board == Board::Held);
    if is_permanent(card) && !(aura && mine.is_empty()) {
        let mut own = in_play(card);
        if aura {
            own = attached_to(own, 0, 1);
        }
        // Seat 0's others come first, so the Aura's host is at place 0.
        scenario = if aura && holder == 0 {
            scenario.battlefield(0, mine).battlefield(0, [own])
        } else {
            scenario.battlefield(0, mine).battlefield(holder, [own])
        };
    } else {
        scenario = scenario.battlefield(0, mine);
    }
    let lands = match board {
        Board::Poor(lands) => small_purse(lands),
        _ => purse(),
    };
    scenario = scenario.battlefield(1, theirs).battlefield(0, lands);
    scenario = scenario.battlefield(1, purse());
    if board == Board::Graveyard {
        let mut mine = cards_of_each_kind();
        mine.push(Arc::clone(card));
        scenario = scenario
            .graveyard(0, mine)
            .graveyard(1, cards_of_each_kind());
    }
    if board != Board::Stack {
        return Driver::from_scenario(scenario.at(6, 0, Step::Main1));
    }
    let mut driver = Driver::from_scenario(scenario.at(6, 1, Step::Main1))?;
    // What the card itself asks as the game begins comes first; one that keeps the other from casting leaves it at that.
    pass_until(&mut driver, |driver| {
        driver.state().stack().is_empty() && asks(driver, PlayerId(1))
    })?;
    let bear = driver
        .state()
        .zone(mtg_engine::zones::Zone::Hand(PlayerId(1)))[0];
    let cast = Answer::Priority(PriorityAction::CastSpell(bear));
    let _ = driver.answer(cast);
    pass_until(&mut driver, |driver| asks(driver, PlayerId(0)))?;
    Ok(driver)
}

/// Whether `player` has priority.
fn asks(driver: &Driver, player: PlayerId) -> bool {
    driver.decision().is_ok_and(|asked| {
        asked.player == player && matches!(asked.kind, DecisionKind::Priority(_))
    })
}

/// Passes and answers with as little as can be until `there`, for a dozen questions.
fn pass_until(driver: &mut Driver, there: impl Fn(&Driver) -> bool) -> Result<(), ScriptError> {
    for _ in 0..12 {
        if there(driver) {
            break;
        }
        let decision = driver.decision()?.clone();
        driver.answer(match &decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::Priority(_) => Answer::Priority(PriorityAction::Pass),
            _ => Driver::passive_answer(&decision),
        })?;
    }
    Ok(())
}

/// What a walk puts into play to see tokens doubled; it waits in seat 0's graveyard on [`busy_table`].
pub const DOUBLER: &str = "Anointed Procession";

/// The board of a busy turn: creatures, artifacts and graveyards on both sides, a smaller purse, and `card` in play, or
/// first in the hand of seat 0 when it is to be `cast`.
pub fn busy_table(
    card: &Arc<CardDefinition>,
    cast: bool,
) -> Result<mtg_engine::Engine, mtg_testkit::ScenarioError> {
    busy_scenario(card, cast).build()
}

/// [`busy_table`] where both players also control a permanent of each type that can't be sacrificed.
pub fn bound_table(
    card: &Arc<CardDefinition>,
    cast: bool,
) -> Result<mtg_engine::Engine, mtg_testkit::ScenarioError> {
    let rule = r#"{"Rule":{"rule":{"Cant":{"who":"This","action":"Sacrifice"}}}}"#;
    let bound = || {
        [
            body("Plain Bound Ogre", "{2}{B}", &["Human", "Ogre"], 3),
            plain("Plain Bound Anvil", "{2}", &[CardType::Artifact], &[]),
            plain("Plain Bound Oath", "{1}{W}", &[CardType::Enchantment], &[]),
            plain(
                "Plain Bound Isle",
                "",
                &[CardType::Land],
                &["Island", "Swamp", "Forest"],
            ),
        ]
        .map(|card| {
            ready(Arc::new(
                card.with_rules(serde_json::from_str::<Ability>(rule).unwrap()),
            ))
        })
    };
    busy_scenario(card, cast)
        .battlefield(0, bound())
        .battlefield(1, bound())
        .build()
}

fn busy_scenario(card: &Arc<CardDefinition>, cast: bool) -> Scenario {
    let filler = || (0..5).flat_map(|_| cards_of_each_kind());
    let lands = |each: usize| {
        [plains, island, swamp, mountain, forest]
            .into_iter()
            .flat_map(move |land| (0..each).map(move |_| ready(land())))
            .collect::<Vec<_>>()
    };
    let mut hand: Vec<Arc<CardDefinition>> = cards_of_each_kind().into_iter().take(7).collect();
    let mut mine = creatures();
    if cast {
        hand.insert(0, Arc::clone(card));
    } else if is_permanent(card) {
        let aura = card.subtypes.iter().any(|subtype| subtype.0 == "Aura");
        let own = in_play(card);
        mine.push(if aura { attached_to(own, 0, 1) } else { own });
    }
    let doubler = mtg_testkit::corpus::card(DOUBLER).unwrap();
    let artifacts_of = |some: usize| artifacts().into_iter().take(some);
    Scenario::new(2)
        .seed(3)
        .hand(0, hand)
        .hand(1, cards_of_each_kind().into_iter().take(4))
        .life(0, 40)
        .life(1, 40)
        .counters(0, CounterKind::Other("energy".to_owned()), 10)
        .library(0, filler())
        .library(1, filler())
        .graveyard(0, cards_of_each_kind().into_iter().chain([doubler]))
        .graveyard(1, cards_of_each_kind())
        .battlefield(0, mine)
        .battlefield(0, artifacts_of(6))
        .battlefield(0, lands(4))
        .battlefield(1, creatures())
        .battlefield(1, artifacts_of(4))
        .battlefield(1, lands(2))
        .at(6, 0, Step::Main1)
}

/// The board a permission is tried on: creatures, artifacts and graveyards on both sides, the open purse, and in play what
/// lets seat 0 play cards from the top of the library and, with `graves`,
/// the graveyard; the card walked is there when it is `buried`, else first in the hand; `free` puts
/// Omniscience and tapped lands in the place of the purse.
pub fn permitted_table(
    walked: &Arc<CardDefinition>,
    graves: bool,
    buried: bool,
    free: bool,
) -> Result<mtg_engine::Engine, mtg_testkit::ScenarioError> {
    let filler = || (0..5).flat_map(|_| cards_of_each_kind());
    let mut hand = vec![card("Reckless Impulse").unwrap()];
    let mut grave = cards_of_each_kind();
    if buried { &mut grave } else { &mut hand }.push(Arc::clone(walked));
    hand.extend(cards_of_each_kind().into_iter().take(5));
    let ways: &[&str] = if graves {
        &["Future Sight", "Yawgmoth's Agenda"]
    } else {
        &["Future Sight"]
    };
    let ways: Vec<PresetPermanent> = ways.iter().map(|name| ready(card(name).unwrap())).collect();
    let mut paid = purse();
    // What Reckless Impulse costs, so that the card it exiles finds the same purse the one in the hand does.
    paid.extend((0..2).map(|_| ready(card("Mountain").unwrap())));
    if free {
        for land in &mut paid {
            land.tapped = true;
        }
        paid.push(ready(card("Omniscience").unwrap()));
    }
    Scenario::new(2)
        .seed(3)
        .hand(0, hand)
        .hand(1, cards_of_each_kind().into_iter().take(4))
        .life(0, 40)
        .life(1, 40)
        .counters(0, CounterKind::Other("energy".to_owned()), 10)
        .library(0, filler())
        .library(1, filler())
        .graveyard(0, grave)
        .graveyard(1, cards_of_each_kind())
        .battlefield(0, creatures())
        .battlefield(0, artifacts())
        .battlefield(0, ways)
        .battlefield(0, paid)
        .battlefield(1, creatures())
        .battlefield(1, artifacts())
        .at(6, 0, Step::Main1)
        .build()
}
