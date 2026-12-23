//! Goal: the general pieces of en1 play as the Oracle text, the rulings and the CR say on every card that needs them, with near misses beside them: a player who can't lose life takes damage without a loss and pays none (CR 119.8; Courageous Resolve, Everybody Lives!), one spell with several targets is one event (Leyline of Combustion against Rayne, one trigger for each), a land played through a permission enters tapped (Kaldring; Lightstall Inquisitor, only the land), gained abilities are activated once each turn one by one (Locus of Enlightenment, Mairsil), colorless mana pays colored symbols (Abstruse Appropriation), an ability already had is not gained again (Musician), the controller of the target amasses (Azog), a kind of counter goes on each other creature (Contractual Safeguard), and Doom Foretold and Inventive Iteration do their "can't" part only when it can't be done.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::characteristics::{characteristics, controller_of};
use mtg_engine::choose::{CardsChoice, OptionChoice, Target, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{
    bear, burn, cost, creature, forest, free_creature, island, mountain, plains, swamp, wastes,
};
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

/// The face at `at` of the draft `slug` as a card of its own.
fn face(slug: &str, at: usize) -> Arc<CardDefinition> {
    let mut face = strict(slug).faces[at].clone();
    face.read = false;
    Arc::new(face)
}

fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

/// A free card of the type with the rules of the JSON.
fn custom(name: &str, kind: CardType, rules: &[&str]) -> Arc<CardDefinition> {
    let base = CardDefinition::new(name)
        .with_type(kind)
        .with_mana_cost(cost(0, &[]));
    Arc::new(rules.iter().fold(base, |card, json| {
        card.with_rules(serde_json::from_str(json).unwrap())
    }))
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

fn held(driver: &Driver, name: &str, kind: &CounterKind) -> u32 {
    let id = driver.id_of(name).unwrap();
    let object = driver.state().object(id).unwrap();
    object
        .permanent()
        .and_then(|permanent| permanent.counters().find(|(held, _)| *held == kind))
        .map_or(0, |(_, count)| count)
}

fn is_tapped(driver: &Driver, name: &str) -> bool {
    let id = driver.id_of(name).unwrap();
    let object = driver.state().object(id).unwrap();
    assert_eq!(object.zone(), Zone::Battlefield, "{name}");
    object.permanent().unwrap().tapped()
}

fn count(driver: &Driver, zone: Zone, name: &str) -> usize {
    let state = driver.state();
    let cards = state.zone(zone).iter();
    cards
        .filter(|id| state.object(**id).unwrap().card().name == name)
        .count()
}

fn aim(driver: &Driver, name: &str) -> Target {
    let id = driver.id_of(name).unwrap();
    Target::Object(driver.state().object(id).unwrap().reference())
}

/// Every seat holds eight Islands in its library.
fn libraries(mut scenario: Scenario, seats: usize) -> Scenario {
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

fn settled(driver: &Driver) -> bool {
    matches!(
        driver.decision().map(|decision| &decision.kind),
        Ok(DecisionKind::Priority(_))
    ) && driver.state().stack().is_empty()
}

/// Answers until the stack is empty at a priority: the first legal choices, yes to every question, mana paid
/// automatically and priority passed.
fn run_out(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..80 {
        if driver.decision().is_err() || settled(driver) {
            return Ok(());
        }
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::ChooseTargets(options) => {
                let some = options.legal.iter().copied();
                Answer::ChooseTargets(TargetChoice::Targets(
                    some.take(options.min.max(1) as usize).collect(),
                ))
            }
            DecisionKind::ChooseCards(options) => {
                let some = options.from.iter().copied();
                Answer::ChooseCards(CardsChoice(
                    some.take(options.min.max(1) as usize).collect(),
                ))
            }
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    panic!("the scenario did not settle");
}

/// Whether the player with priority may cast `name` now.
fn castable(driver: &Driver, name: &str) -> bool {
    let Ok(DecisionKind::Priority(options)) = driver.decision().map(|decision| &decision.kind)
    else {
        return false;
    };
    let mut cards = options.castable.iter();
    cards.any(|id| driver.state().object(*id).unwrap().card().name == name)
}

const LOSS: &str = r#"{"Spell":{"effects":[{"LoseLife":{"who":"EachPlayer","amount":2}}]}}"#;
const HIT: &str = r#"{"Spell":{"effects":[{"DealDamage":{"to":"EachPlayer","amount":2}}]}}"#;
const FALL: &str = r#"{"Spell":{"effects":[{"SetLife":{"who":"EachPlayer","amount":1}}]}}"#;
const RISE: &str = r#"{"Spell":{"effects":[{"GainLife":{"who":"EachPlayer","amount":2}}]}}"#;
const SWAP: &str = r#"{"Spell":{"effects":[{"ExchangeLife":{"who":"You","with":"Opponents"}}]}}"#;

/// Life of seats 0 and 1 after seat 0, at `mine` life, casts the shield and then the spell with `rules`.
#[rstest]
#[case::resolve_loss("courageous_resolve", 5, LOSS, (5, 1))]
#[case::resolve_too_much_life("courageous_resolve", 6, LOSS, (4, 1))]
#[case::resolve_damage("courageous_resolve", 2, HIT, (2, 1))]
#[case::resolve_gain("courageous_resolve", 2, RISE, (4, 5))]
#[case::resolve_set_lower("courageous_resolve", 5, FALL, (5, 1))]
#[case::resolve_exchange_for_less("courageous_resolve", 5, SWAP, (5, 3))]
#[case::resolve_exchange_for_more("courageous_resolve", 2, SWAP, (3, 2))]
#[case::everybody_loss("everybody_lives", 5, LOSS, (5, 3))]
#[case::everybody_damage("everybody_lives", 6, HIT, (6, 3))]
#[case::everybody_gain("everybody_lives", 6, RISE, (8, 5))]
fn a_player_who_cant_lose_life_only_gains_it(
    #[case] slug: &str,
    #[case] mine: i32,
    #[case] rules: &str,
    #[case] left: (i32, i32),
) -> Result<(), ScriptError> {
    for seats in [2, 4] {
        let shield = strict(slug);
        let name = shield.name.clone();
        let mut driver = Driver::from_scenario(
            libraries(Scenario::new(seats), seats)
                .at(1, 0, Step::Main1)
                .life(0, mine)
                .life(1, 3)
                .hand(
                    0,
                    [shield, custom("Test Spell", CardType::Sorcery, &[rules])],
                )
                .battlefield(0, (0..4).map(|_| ready(plains()))),
        )?;
        driver.begin_cast(&name)?;
        run_out(&mut driver)?;
        driver.begin_cast("Test Spell")?;
        run_out(&mut driver)?;
        assert_eq!((life(&driver, 0), life(&driver, 1)), left, "{seats} seats");
    }
    Ok(())
}

/// A player who can't lose life pays none: neither as a cost of an ability nor for a Phyrexian symbol (CR 119.8).
#[rstest]
#[case::shielded(5, false)]
#[case::plain(6, true)]
fn a_player_who_cant_lose_life_pays_none(
    #[case] mine: i32,
    #[case] pays: bool,
) -> Result<(), ScriptError> {
    let payer = r#"{"Activated":{"cost":[{"PayLife":1}],"effects":[{"Draw":{}}]}}"#;
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .life(0, mine)
            .hand(
                0,
                [
                    strict("courageous_resolve"),
                    mtg_testkit::cards::phyrexian_bear(),
                ],
            )
            .battlefield(
                0,
                [
                    ready(custom("Payer", CardType::Artifact, &[payer])),
                    ready(plains()),
                    ready(plains()),
                    ready(plains()),
                    ready(plains()),
                    ready(plains()),
                ],
            ),
    )?;
    let bear = mtg_testkit::cards::phyrexian_bear().name.clone();
    driver.begin_cast("Courageous Resolve")?;
    run_out(&mut driver)?;
    assert_eq!(!driver.offered_abilities("Payer")?.is_empty(), pays);
    assert_eq!(castable(&driver, &bear), pays);
    Ok(())
}

const AT_YOU: &str = r#"{"what":"Player"}"#;
const AT_CREATURE: &str = r#"{"what":{"Object":[{"Type":"Creature"}]}}"#;

/// Life of the caster after a spell with the targets given is cast by seat `caster` and what triggers resolves, and the
/// cards drawn by Rayne beside it.
#[rstest]
#[case::you(1, &[AT_YOU], &["you"], 18, 1)]
#[case::you_and_a_permanent(1, &[AT_YOU, AT_CREATURE], &["you", "Grizzly Bears"], 18, 2)]
#[case::two_permanents(1, &[AT_CREATURE, AT_CREATURE], &["Grizzly Bears", "Rayne, Academy Chancellor"], 18, 2)]
#[case::your_own_spell(0, &[AT_YOU, AT_CREATURE], &["you", "Grizzly Bears"], 20, 0)]
fn one_spell_with_several_targets_is_one_event_for_leyline_of_combustion(
    #[case] caster: usize,
    #[case] specs: &[&str],
    #[case] at: &[&str],
    #[case] left: i32,
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    for seats in [2, 4] {
        let targets = specs.join(",");
        let spell = format!(
            r#"{{"Spell":{{"targets":[{targets}],"effects":[{{"Draw":{{"count":0}}}}]}}}}"#
        );
        let mut driver = Driver::from_scenario(
            libraries(Scenario::new(seats), seats)
                .at(1, caster, Step::Main1)
                .battlefield(
                    0,
                    [
                        ready(strict("leyline_of_combustion")),
                        ready(card("Rayne, Academy Chancellor").unwrap()),
                        ready(bear()),
                    ],
                )
                .hand(caster, [custom("Pointer", CardType::Sorcery, &[&spell])]),
        )?;
        let before = driver.state().zone(Zone::Hand(pid(0))).len();
        driver.begin_cast("Pointer")?;
        for name in at {
            let target = if *name == "you" {
                Target::Player(pid(0))
            } else {
                aim(&driver, name)
            };
            driver.choose_targets(&[target])?;
        }
        run_out(&mut driver)?;
        assert_eq!(life(&driver, caster), left, "{seats} seats");
        let own_spell = usize::from(caster == 0);
        let now = driver.state().zone(Zone::Hand(pid(0))).len();
        assert_eq!(now + own_spell - before, drawn, "{seats} seats");
    }
    Ok(())
}

fn snow(name: &str, kind: CardType) -> Arc<CardDefinition> {
    let base = CardDefinition::new(name)
        .with_type(kind)
        .with_supertype(Supertype::Snow);
    Arc::new(match kind {
        CardType::Creature => base.with_mana_cost(cost(0, &[])).with_power_toughness(1, 1),
        _ => base,
    })
}

#[rstest]
#[case::land("Snow Field", CardType::Land)]
#[case::creature("Snow Toy", CardType::Creature)]
fn a_snow_card_played_through_kaldring_enters_tapped(
    #[case] name: &str,
    #[case] kind: CardType,
    #[values(true, false)] graveyard: bool,
) -> Result<(), ScriptError> {
    let kaldring = face("jorn_god_of_winter_kaldring_the_rimestaff", 1);
    let scenario = libraries(Scenario::new(2), 2)
        .at(1, 0, Step::Main1)
        .battlefield(0, [ready(kaldring)]);
    let mut driver = Driver::from_scenario(if graveyard {
        scenario.graveyard(0, [snow(name, kind)])
    } else {
        scenario.hand(0, [snow(name, kind)])
    })?;
    if graveyard {
        driver.begin_activation("Kaldring, the Rimestaff")?;
        run_out(&mut driver)?;
    }
    if kind == CardType::Land {
        driver.play_land(name)?;
    } else {
        driver.begin_cast(name)?;
        run_out(&mut driver)?;
    }
    assert_eq!(is_tapped(&driver, name), graveyard);
    Ok(())
}

/// The card an opponent exiled for Lightstall Inquisitor is theirs to play: a land enters tapped, a spell costs {1} more
/// and its permanent enters untapped.
#[rstest]
#[case::land(forest(), true)]
#[case::creature(free_creature("Free Toy", 1, 1), false)]
fn lightstall_inquisitor_taps_the_land_and_taxes_the_spell(
    #[case] exiled: Arc<CardDefinition>,
    #[case] tapped: bool,
    #[values(0, 1)] lands: usize,
) -> Result<(), ScriptError> {
    let name = exiled.name.clone();
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(plains())])
            .hand(0, [strict("lightstall_inquisitor")])
            .battlefield(1, (0..lands).map(|_| ready(swamp())))
            .hand(1, [exiled]),
    )?;
    driver.begin_cast("Lightstall Inquisitor")?;
    run_out(&mut driver)?;
    assert_eq!(count(&driver, Zone::Exile, &name), 1);
    driver.idle_until(2, Step::Main1)?;
    if tapped {
        driver.play_land(&name)?;
    } else {
        assert_eq!(castable(&driver, &name), lands == 1);
        if lands == 0 {
            return Ok(());
        }
        driver.begin_cast(&name)?;
        run_out(&mut driver)?;
    }
    assert_eq!(is_tapped(&driver, &name), tapped);
    Ok(())
}

const FREE_LIFE: &str = r#"{"Activated":{"cost":"{0}","effects":[{"GainLife":{"amount":1}}]}}"#;
const LENT: &str = r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOf":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}]}}"#;
const LENT_ONCE: &str = r#"{"Static":{"affected":"This","mods":[{"GainAbilitiesOfOnceEachTurn":{"Each":[{"In":"Graveyard"},{"OwnedBy":"You"}]}}]}}"#;

/// How often `name` activates its abilities now, up to four times.
fn activations(driver: &mut Driver, name: &str) -> Result<usize, ScriptError> {
    for done in 0..4 {
        if driver.offered_abilities(name)?.is_empty() {
            return Ok(done);
        }
        driver.begin_activation(name)?;
        run_out(driver)?;
    }
    Ok(4)
}

#[rstest]
#[case::once_of_one(LENT_ONCE, 1, 1)]
#[case::once_of_each_of_two(LENT_ONCE, 2, 2)]
#[case::without_the_limit(LENT, 1, 4)]
fn each_gained_ability_is_activated_once_each_turn(
    #[case] rules: &str,
    #[case] donors: usize,
    #[case] times: usize,
) -> Result<(), ScriptError> {
    let donor = || custom("Donor", CardType::Artifact, &[FREE_LIFE]);
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(custom("Taker", CardType::Artifact, &[rules]))])
            .graveyard(0, (0..donors).map(|_| donor()).collect::<Vec<_>>()),
    )?;
    assert_eq!(activations(&mut driver, "Taker")?, times);
    driver.idle_until(3, Step::Main1)?;
    assert_eq!(activations(&mut driver, "Taker")?, times, "a new turn");
    Ok(())
}

/// Mairsil cages a card from the graveyard and has its ability once each turn.
#[test]
fn mairsil_activates_the_ability_of_a_caged_card_once_each_turn() -> Result<(), ScriptError> {
    let lands = [island(), swamp(), mountain(), mountain()];
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, lands.map(ready))
            .hand(0, [strict("mairsil_the_pretender")])
            .graveyard(0, [custom("Donor", CardType::Artifact, &[FREE_LIFE])]),
    )?;
    driver.begin_cast("Mairsil, the Pretender")?;
    run_out(&mut driver)?;
    assert_eq!(count(&driver, Zone::Exile, "Donor"), 1);
    assert_eq!(activations(&mut driver, "Mairsil, the Pretender")?, 1);
    assert_eq!(life(&driver, 0), 21);
    Ok(())
}

/// The Enigma Jewel crafted with four artifacts: each of their abilities once each turn, and each activation copied.
#[test]
fn locus_of_enlightenment_activates_and_copies_each_ability_once_each_turn()
-> Result<(), ScriptError> {
    let mut mine = vec![ready(strict("the_enigma_jewel_locus_of_enlightenment"))];
    mine.extend((0..9).map(|_| ready(island())));
    mine.extend((0..4).map(|_| ready(custom("Donor", CardType::Artifact, &[FREE_LIFE]))));
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, mine),
    )?;
    let jewel = |driver: &Driver| {
        let names = [
            "The Enigma Jewel // Locus of Enlightenment",
            "The Enigma Jewel",
            "Locus of Enlightenment",
        ];
        let active = |name: &&str| {
            driver
                .offered_abilities(name)
                .is_ok_and(|all| !all.is_empty())
        };
        names.into_iter().find(active)
    };
    let front = jewel(&driver).unwrap();
    driver.begin_activation(front)?;
    run_out(&mut driver)?;
    assert_eq!(count(&driver, Zone::Exile, "Donor"), 4);
    for _ in 0..4 {
        let locus = jewel(&driver).unwrap();
        driver.begin_activation(locus)?;
        run_out(&mut driver)?;
    }
    assert_eq!(jewel(&driver), None);
    assert_eq!(life(&driver, 0), 28, "four abilities, each with a copy");
    Ok(())
}

/// The spell exiles a {R}{R} creature; it is cast again from exile with the lands left.
#[rstest]
#[case::colorless_mana(wastes(), true)]
#[case::mana_of_another_color(island(), false)]
#[case::mana_of_its_color(mountain(), true)]
fn abstruse_appropriation_lets_colorless_mana_pay_the_colored_symbols(
    #[case] land: Arc<CardDefinition>,
    #[case] cast: bool,
) -> Result<(), ScriptError> {
    let theirs = creature("Red Ogre", 0, &[Color::Red, Color::Red], 3, 3);
    let own = creature("Own Ogre", 0, &[Color::Red, Color::Red], 3, 3);
    let mut mine = vec![
        ready(plains()),
        ready(plains()),
        ready(swamp()),
        ready(swamp()),
    ];
    mine.extend((0..2).map(|_| ready(land.clone())));
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, mine)
            .battlefield(1, [ready(theirs)])
            .hand(0, [strict("abstruse_appropriation"), own]),
    )?;
    driver.begin_cast("Abstruse Appropriation")?;
    let target = aim(&driver, "Red Ogre");
    driver.choose_targets(&[target])?;
    driver.pay_tapping(&["Plains", "Plains", "Swamp", "Swamp"], 0)?;
    run_out(&mut driver)?;
    assert_eq!(castable(&driver, "Red Ogre"), cast);
    assert_eq!(
        castable(&driver, "Own Ogre"),
        land.name == "Mountain",
        "only the exiled card is cast that way"
    );
    if cast {
        driver.begin_cast("Red Ogre")?;
        run_out(&mut driver)?;
        let ogre = driver.id_of("Red Ogre")?;
        assert_eq!(controller_of(driver.state(), ogre), Some(pid(0)));
    }
    Ok(())
}

/// Each activation puts a counter; the ability is gained once, so its controller is asked for one payment for all.
#[rstest]
#[case::one_musician(1)]
#[case::two_musicians(2)]
fn musician_gives_its_ability_only_to_a_creature_without_it(
    #[case] musicians: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(0, (0..musicians).map(|_| ready(strict("musician"))))
            .battlefield(1, [ready(bear())]),
    )?;
    for _ in 0..musicians {
        driver.begin_activation("Musician")?;
        let target = aim(&driver, "Grizzly Bears");
        driver.choose_targets(&[target])?;
        run_out(&mut driver)?;
    }
    let music = CounterKind::Other("music".into());
    assert_eq!(
        held(&driver, "Grizzly Bears", &music) as usize,
        musicians,
        "a counter each time"
    );
    let bear = driver.id_of("Grizzly Bears")?;
    let had = mtg_engine::ability_reader::abilities_of(driver.state(), bear);
    assert_eq!(had.len(), 1);
    driver.idle_until(2, Step::Main1)?;
    assert_eq!(count(&driver, Zone::Battlefield, "Grizzly Bears"), 0);
    Ok(())
}

/// Azog destroys a 3/3 of `victim` (none: no target): the Goblin Army of each seat and the cards seat 0 drew.
#[rstest]
#[case::theirs(Some(1), [0, 3], 0)]
#[case::your_own(Some(0), [3, 0], 1)]
#[case::no_target(None, [0, 0], 0)]
fn the_controller_of_the_creature_azog_destroys_amasses(
    #[case] victim: Option<usize>,
    #[case] armies: [u32; 2],
    #[case] drawn: usize,
) -> Result<(), ScriptError> {
    for seats in [2, 4] {
        let azog = strict("azog_morias_ruin");
        let mut lands: Vec<_> = (0..6).map(|_| ready(swamp())).collect();
        let mut scenario = libraries(Scenario::new(seats), seats).at(1, 0, Step::Main1);
        let ogre = ready(free_creature("Ogre", 3, 3));
        match victim {
            Some(0) => lands.push(ogre),
            Some(seat) => scenario = scenario.battlefield(seat, [ogre]),
            None => {}
        }
        let mut driver =
            Driver::from_scenario(scenario.battlefield(0, lands).hand(0, [azog.clone()]))?;
        driver.begin_cast(&azog.name)?;
        run_out(&mut driver)?;
        let state = driver.state();
        assert_eq!(count(&driver, Zone::Battlefield, "Ogre"), 0);
        for (seat, size) in armies.iter().enumerate() {
            let army = state.zone(Zone::Battlefield).iter().find(|id| {
                state.object(**id).unwrap().card().name == "Goblin Army"
                    && controller_of(state, **id) == Some(pid(seat))
            });
            let power = army.map_or(0, |id| characteristics(state, *id).unwrap().power.unwrap());
            assert_eq!(
                u32::try_from(power).unwrap(),
                *size,
                "seat {seat} of {seats}"
            );
        }
        assert_eq!(state.zone(Zone::Hand(pid(0))).len(), drawn);
    }
    Ok(())
}

/// Seat 0 controls a creature with two +1/+1 counters and two without counters, seat 1 one: cast in the main phase the
/// first gets a shield counter, then the other two get one counter of the kind picked.
#[rstest]
#[case::first_kind(0)]
#[case::second_kind(1)]
fn contractual_safeguard_puts_one_counter_of_a_kind_on_each_other_creature(
    #[case] picked: usize,
) -> Result<(), ScriptError> {
    let shield = CounterKind::Other("shield".into());
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(
                0,
                [
                    with_counters(
                        ready(free_creature("One", 1, 1)),
                        CounterKind::PlusOnePlusOne,
                        2,
                    ),
                    ready(free_creature("Two", 1, 1)),
                    ready(free_creature("Three", 1, 1)),
                    ready(plains()),
                    ready(plains()),
                    ready(plains()),
                ],
            )
            .battlefield(1, [ready(free_creature("Theirs", 1, 1))])
            .hand(0, [strict("contractual_safeguard")]),
    )?;
    driver.begin_cast("Contractual Safeguard")?;
    let one = driver.id_of("One")?;
    let mut kinds = None;
    for _ in 0..30 {
        if settled(&driver) {
            break;
        }
        let decision = driver.decision()?.clone();
        let answer = match &decision.kind {
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            DecisionKind::ChooseCards(_) => Answer::ChooseCards(CardsChoice(vec![one])),
            DecisionKind::ChooseOption(options) => {
                kinds = Some(options.options.len());
                Answer::ChooseOption(OptionChoice(picked))
            }
            _ => Driver::passive_answer(&decision),
        };
        driver.answer(answer)?;
    }
    assert_eq!(kinds, Some(2));
    let plus = CounterKind::PlusOnePlusOne;
    let got = |name| (held(&driver, name, &plus), held(&driver, name, &shield));
    assert_eq!(got("One"), (2, 1));
    let new = [(1, 0), (0, 1)][picked];
    assert_eq!(got("Two"), new);
    assert_eq!(got("Three"), new);
    assert_eq!(got("Theirs"), (0, 0));
    Ok(())
}

/// Seat 1's upkeep under seat 0's Doom Foretold.
#[rstest]
#[case::a_permanent(true, 1, (20, 20), 0, true)]
#[case::only_a_land(false, 1, (22, 18), 1, false)]
#[case::nothing_to_discard(false, 0, (22, 18), 0, false)]
fn doom_foretold_does_the_rest_only_when_the_player_cant_sacrifice(
    #[case] permanent: bool,
    #[case] cards: usize,
    #[case] lives: (i32, i32),
    #[case] discarded: usize,
    #[case] stays: bool,
) -> Result<(), ScriptError> {
    let mut theirs = vec![ready(forest())];
    theirs.extend(permanent.then(|| ready(bear())));
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::End)
            .battlefield(0, [ready(strict("doom_foretold"))])
            .battlefield(1, theirs)
            .hand(1, (0..cards).map(|_| mountain()).collect::<Vec<_>>()),
    )?;
    while driver.state().turn().number() < 2 || driver.state().turn().step() != Step::Draw {
        if settled(&driver) {
            driver.pass()?;
        } else {
            run_out(&mut driver)?;
        }
    }
    assert_eq!((life(&driver, 0), life(&driver, 1)), lives);
    assert_eq!(count(&driver, Zone::Battlefield, "Grizzly Bears"), 0);
    assert_eq!(
        count(&driver, Zone::Battlefield, "Knight"),
        usize::from(!stays)
    );
    assert_eq!(
        count(&driver, Zone::Battlefield, "Doom Foretold"),
        usize::from(stays)
    );
    assert_eq!(
        count(&driver, Zone::Graveyard(pid(1)), "Mountain"),
        discarded
    );
    Ok(())
}

/// The second chapter returns an artifact card, or draws when there is none.
#[rstest]
#[case::an_artifact(true)]
#[case::none(false)]
fn inventive_iteration_draws_only_when_no_artifact_returns(
    #[case] artifact: bool,
) -> Result<(), ScriptError> {
    let lore = CounterKind::lore();
    let saga = strict("inventive_iteration_living_breakthrough");
    let scenario = libraries(Scenario::new(2), 2)
        .at(1, 0, Step::Draw)
        .battlefield(0, [with_counters(ready(saga), lore, 1)]);
    let mut driver = Driver::from_scenario(if artifact {
        scenario.graveyard(0, [custom("Toy", CardType::Artifact, &[]), forest()])
    } else {
        scenario.graveyard(0, [forest()])
    })?;
    driver.pass_until(Step::Main1)?;
    run_out(&mut driver)?;
    let hand = Zone::Hand(pid(0));
    assert_eq!(count(&driver, hand, "Toy"), usize::from(artifact));
    assert_eq!(count(&driver, hand, "Island"), usize::from(!artifact));
    Ok(())
}

/// Seat 0 casts a spell of mana value 1: until its next turn an opponent can't cast one of that value, but any other.
#[rstest]
#[case::the_same_value(1, false)]
#[case::another_value(0, true)]
fn living_breakthrough_bars_spells_of_the_mana_value_until_your_next_turn(
    #[case] value: u32,
    #[case] free: bool,
) -> Result<(), ScriptError> {
    let theirs = creature("Theirs", value, &[], 1, 1);
    let mut driver = Driver::from_scenario(
        libraries(Scenario::new(2), 2)
            .at(1, 0, Step::Main1)
            .battlefield(
                0,
                [
                    ready(face("inventive_iteration_living_breakthrough", 1)),
                    ready(mountain()),
                ],
            )
            .hand(0, [burn("Spark", 1)])
            .battlefield(1, [ready(mountain())])
            .hand(1, [theirs]),
    )?;
    driver.cast_at("Spark", &[Target::Player(pid(1))])?;
    run_out(&mut driver)?;
    driver.idle_until(2, Step::Main1)?;
    assert_eq!(castable(&driver, "Theirs"), free);
    driver.idle_until(4, Step::Main1)?;
    assert!(castable(&driver, "Theirs"), "the ban ended");
    Ok(())
}
