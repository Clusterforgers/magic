//! Goal: drafts and cards a clause-by-clause reading found playing other than printed play as printed, one scenario table per cause: a card that enters as something else, combat damage of the whole turn by dealers that left, what a countered ability costs its source, free casts from exile, a look at one card of a hand, choices made before any is carried out, and conditions and numbers read as they are printed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::characteristics::{characteristics, controller_of};
use mtg_engine::choose::{CardsChoice, OptionChoice, TargetChoice, YesNoChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice};
use mtg_engine::events::Event;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_testkit::cards::{
    burn, cost, creature, forest, free_creature, island, mountain, plains, swamp,
};
use mtg_testkit::{Driver, Scenario, ScriptError, ready, with_counters};
use rstest::rstest;

use crate::fb27_reported::draft;

/// The definition of the draft or card `slug` with no fallback to the table: a resolution that fails fails the test.
fn strict(slug: &str) -> Arc<CardDefinition> {
    let mut definition = (*draft(slug)).clone();
    definition.read = false;
    Arc::new(definition)
}

fn pid(seat: usize) -> PlayerId {
    PlayerId::from_index(seat)
}

/// The cards named `name` in `zone`.
fn all(driver: &Driver, zone: Zone, name: &str) -> Vec<ObjectId> {
    let state = driver.state();
    let ids = state.zone(zone).iter().copied();
    ids.filter(|id| state.object(*id).unwrap().card().name == name)
        .collect()
}

fn named(driver: &Driver, zone: Zone, name: &str) -> usize {
    all(driver, zone, name).len()
}

/// How many permanents named `name` the seat controls.
fn held(driver: &Driver, seat: usize, name: &str) -> usize {
    all(driver, Zone::Battlefield, name)
        .into_iter()
        .filter(|id| controller_of(driver.state(), *id) == Some(pid(seat)))
        .count()
}

fn life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

fn hand(driver: &Driver, seat: usize) -> usize {
    driver.state().zone(Zone::Hand(pid(seat))).len()
}

fn counters(driver: &Driver, name: &str, kind: &CounterKind) -> u32 {
    let id = driver.id_of(name).unwrap();
    let object = driver.state().object(id).unwrap();
    object.permanent().map_or(0, |held| held.counters_of(kind))
}

/// Whether the seat holding priority may cast a card named `name` now.
fn castable(driver: &Driver, name: &str) -> bool {
    match &driver.decision().unwrap().kind {
        DecisionKind::Priority(options) => options
            .castable
            .iter()
            .any(|id| driver.state().object(*id).unwrap().card().name == name),
        _ => false,
    }
}

/// A card with this ability, as JSON.
fn with(card: &CardDefinition, ability: &str) -> Arc<CardDefinition> {
    let ability: Ability = serde_json::from_str(ability).unwrap();
    Arc::new(card.clone().with_rules(ability))
}

/// A creature of this subtype, 2/2 and free.
fn kin(name: &str, subtype: &str) -> Arc<CardDefinition> {
    let mut card = (*free_creature(name, 2, 2)).clone();
    card.subtypes = vec![mtg_core::card::Subtype(subtype.to_owned())];
    Arc::new(card)
}

/// An instant for `mana` generic mana with these steps, as JSON.
fn costly(name: &str, mana: u32, effects: &str) -> Arc<CardDefinition> {
    let card = CardDefinition::new(name)
        .with_type(CardType::Instant)
        .with_mana_cost(cost(mana, &[]));
    with(&card, &format!(r#"{{"Spell":{{"effects":[{effects}]}}}}"#))
}

/// A free instant with these steps, as JSON.
fn spell(name: &str, effects: &str) -> Arc<CardDefinition> {
    costly(name, 0, effects)
}

fn permanent(name: &str, types: &[CardType]) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new(name).with_mana_cost(cost(0, &[]));
    for kind in types {
        card = card.with_type(*kind);
    }
    Arc::new(card)
}

/// An enchantment whose controller gains 1 life for each permanent that enters matching the selector.
fn watcher(what: &str) -> Arc<CardDefinition> {
    with(
        &permanent("Watcher", &[CardType::Enchantment]),
        &format!(
            r#"{{"Triggered":{{"when":{{"ZoneChange":{{"what":[{what}],"to":"Battlefield"}}}},"effects":[{{"GainLife":{{"amount":1}}}}]}}}}"#
        ),
    )
}

fn lands() -> Vec<mtg_engine::setup::PresetPermanent> {
    [swamp, plains, forest, island, mountain]
        .into_iter()
        .flat_map(|land| (0..5).map(move |_| ready(land())))
        .collect()
}

/// A scenario of `seats` at seat 0's first main phase, with eight Islands in every library.
fn table(seats: usize) -> Scenario {
    let mut scenario = Scenario::new(seats).at(1, 0, Step::Main1);
    for seat in 0..seats {
        scenario = scenario.library(seat, (0..8).map(|_| island()).collect::<Vec<_>>());
    }
    scenario
}

/// Answers until the stack is empty at a priority: `other` first, else yes, the first legal targets, the fewest cards
/// but at least one, and the first option.
fn run_with(
    driver: &mut Driver,
    mut other: impl FnMut(&Driver, &DecisionKind) -> Option<Answer>,
) -> Result<Vec<Event>, ScriptError> {
    let mut events = Vec::new();
    for _ in 0..300 {
        let decision = driver.decision()?.clone();
        if matches!(decision.kind, DecisionKind::Priority(_)) && driver.state().stack().is_empty() {
            return Ok(events);
        }
        let answer = other(driver, &decision.kind).unwrap_or_else(|| match &decision.kind {
            DecisionKind::ChooseTargets(options) => Answer::ChooseTargets(TargetChoice::Targets(
                options.legal[..(options.min.max(1) as usize).min(options.legal.len())].to_vec(),
            )),
            DecisionKind::ChooseCards(options) => Answer::ChooseCards(CardsChoice(
                options.from[..(options.min.max(1) as usize).min(options.from.len())].to_vec(),
            )),
            DecisionKind::ChooseOption(_) => Answer::ChooseOption(OptionChoice(0)),
            DecisionKind::YesNo(_) => Answer::YesNo(YesNoChoice(true)),
            DecisionKind::PayMana(_) => Answer::PayMana(PayChoice::Auto),
            _ => Driver::passive_answer(&decision),
        });
        events.extend(driver.answer(answer)?);
    }
    panic!("the scenario did not settle at {:?}", driver.decision());
}

fn run(driver: &mut Driver) -> Result<Vec<Event>, ScriptError> {
    run_with(driver, |_, _| None)
}

/// Casts and resolves the card named `name`.
fn cast(driver: &mut Driver, name: &str) -> Result<Vec<Event>, ScriptError> {
    driver.begin_cast(name)?;
    run(driver)
}

/// "It's a Zombie in addition to its other types" is what the card is as it enters, so an ability that triggers on a
/// Zombie, a Spirit or an artifact entering sees it.
#[rstest]
#[case::rise("rise_from_the_grave", r#"{"Subtype":"Zombie"}"#, 1)]
#[case::rise_black("rise_from_the_grave", r#"{"Color":"Black"}"#, 1)]
#[case::witness("call_a_surprise_witness", r#"{"Subtype":"Spirit"}"#, 1)]
#[case::souls("storm_of_souls", r#"{"Subtype":"Spirit"}"#, 2)]
#[case::loam("afterlife_from_the_loam", r#"{"Subtype":"Zombie"}"#, 1)]
#[case::ghouls("ghouls_night_out", r#"{"Subtype":"Zombie"}"#, 2)]
#[case::selection("necromantic_selection", r#"{"Subtype":"Zombie"}"#, 1)]
#[case::schemer("path_of_the_schemer", r#"{"Type":"Artifact"}"#, 1)]
#[case::honor("honor_the_past", r#"{"Type":"Artifact"}"#, 1)]
#[case::honor_no_creature("honor_the_past", r#"{"Type":"Creature"}"#, 0)]
fn a_card_enters_as_what_the_effect_says_it_is(
    #[case] slug: &str,
    #[case] seen: &str,
    #[case] gained: i32,
) -> Result<(), ScriptError> {
    let card = strict(slug);
    let name = card.name.clone();
    let mut mine = lands();
    mine.push(ready(watcher(seen)));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .battlefield(1, [ready(creature("Ogre", 2, &[], 3, 3))])
            .graveyard(
                0,
                [
                    creature("Bear", 2, &[], 2, 2),
                    creature("Cub", 1, &[], 1, 1),
                ],
            )
            .graveyard(1, [creature("Elk", 3, &[], 3, 3)])
            .hand(0, [card]),
    )?;
    cast(&mut driver, &name)?;
    assert_eq!(life(&driver, 0), 20 + gained);
    Ok(())
}

/// Yedora's card is a face-down Forest as it enters: no creature entered, and it taps for green mana.
#[test]
fn yedoras_card_enters_as_a_forest() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("yedora_grave_gardener")),
                    ready(watcher(r#"{"Type":"Creature"}"#)),
                    ready(creature("Bear", 2, &[], 2, 2)),
                    ready(mountain()),
                ],
            )
            .hand(0, [burn("Zap", 5)]),
    )?;
    let at = driver.target_named("Bear")?;
    driver.cast_at("Zap", &[at])?;
    run(&mut driver)?;
    assert_eq!(life(&driver, 0), 20, "no creature entered");
    let state = driver.state();
    let forest = state
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .find(|id| {
            characteristics(state, *id)
                .unwrap()
                .types
                .contains(CardType::Land)
        })
        .unwrap();
    let is = characteristics(state, forest).unwrap();
    assert!(!is.types.contains(CardType::Creature));
    assert_eq!((is.power, is.toughness), (None, None));
    Ok(())
}

/// Any graveyard's card destroyed this way may be returned.
#[test]
fn necromantic_selection_takes_a_creature_of_any_owner() -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, lands())
            .battlefield(1, [ready(creature("Ogre", 2, &[], 3, 3))])
            .hand(0, [strict("necromantic_selection")]),
    )?;
    cast(&mut driver, "Necromantic Selection")?;
    assert_eq!(held(&driver, 0, "Ogre"), 1);
    Ok(())
}

/// Plays seat 0's combat: `attackers` hit seat 1 unblocked, then `dying` is destroyed by a free spell.
fn hit(driver: &mut Driver, attackers: &[&str], dying: Option<&str>) -> Result<(), ScriptError> {
    let at: Vec<(&str, usize)> = attackers.iter().map(|name| (*name, 1)).collect();
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&at)?;
    run(driver)?;
    while driver.state().turn().step() != Step::CombatDamage {
        driver.answer_passively()?;
    }
    run(driver)?;
    if let Some(name) = dying {
        let target = driver.target_named(name)?;
        driver.cast_at("Zap", &[target])?;
        run(driver)?;
        assert_eq!(named(driver, Zone::Battlefield, name), 0);
    }
    Ok(())
}

/// "Was dealt combat damage by a Zombie this turn" looks back: the Zombie may have died since.
#[rstest]
#[case::it_lives("Zed", "Zombie", None, 3)]
#[case::it_died("Zed", "Zombie", Some("Zed"), 4)]
#[case::no_zombie("Ann", "Elf", None, 0)]
fn a_dealer_of_combat_damage_that_left_still_counts(
    #[case] name: &str,
    #[case] subtype: &str,
    #[case] dying: Option<&str>,
    #[case] graveyard: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("lost_monarch_of_ifnir")),
                    ready(kin(name, subtype)),
                    ready(mountain()),
                ],
            )
            .hand(0, [burn("Zap", 5)]),
    )?;
    hit(&mut driver, &[name], dying)?;
    while driver.state().turn().step() != Step::Main2 {
        driver.answer_passively()?;
    }
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseCards(_) => Some(Answer::ChooseCards(CardsChoice(vec![]))),
        _ => None,
    })?;
    let milled = driver.state().zone(Zone::Graveyard(pid(0))).len();
    // The dead Zombie and the spell that killed it are there too.
    assert_eq!(milled, graveyard + usize::from(dying.is_some()));
    Ok(())
}

/// Three Pirates hit, whatever became of them; two are too few.
#[rstest]
#[case::three_live(3, None, true)]
#[case::one_died(3, Some("P0"), true)]
#[case::two(2, None, false)]
fn beckett_counts_the_pirates_that_hit(
    #[case] pirates: usize,
    #[case] dying: Option<&str>,
    #[case] steals: bool,
) -> Result<(), ScriptError> {
    let names = ["P0", "P1", "P2"];
    let mut mine = vec![ready(strict("admiral_beckett_brass")), ready(mountain())];
    mine.extend(names.iter().map(|name| ready(kin(name, "Pirate"))));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .battlefield(1, [ready(permanent("Orb", &[CardType::Artifact]))])
            .hand(0, [burn("Zap", 5)]),
    )?;
    hit(&mut driver, &names[..pirates], dying)?;
    while driver.state().turn().step() != Step::End {
        if matches!(driver.decision()?.kind, DecisionKind::ChooseTargets(_)) {
            break;
        }
        driver.answer_passively()?;
    }
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Orb"), usize::from(steals));
    Ok(())
}

/// Hope of Ghirapur names a player it dealt combat damage to in any combat of the turn; damage it did not deal in combat
/// names no one.
#[rstest]
#[case::hit(true, true)]
#[case::stayed_home(false, false)]
fn hope_of_ghirapur_silences_the_player_it_hit(
    #[case] attacks: bool,
    #[case] offered: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("hope_of_ghirapur"))])
            .hand(1, [spell("Trick", r#"{"GainLife":{"amount":1}}"#)]),
    )?;
    let attackers: &[&str] = if attacks { &["Hope of Ghirapur"] } else { &[] };
    if attacks {
        hit(&mut driver, attackers, None)?;
    }
    let abilities = driver.offered_abilities("Hope of Ghirapur")?;
    assert_eq!(!abilities.is_empty(), offered);
    if offered {
        driver.begin_activation("Hope of Ghirapur")?;
        run(&mut driver)?;
        driver.pass()?;
        assert!(!castable(&driver, "Trick"));
    }
    Ok(())
}

/// The permanent whose ability is countered loses its abilities while Tidebinder stays, if it is an artifact, a creature
/// or a planeswalker.
#[rstest]
#[case::artifact(CardType::Artifact, true)]
#[case::creature(CardType::Creature, true)]
#[case::enchantment(CardType::Enchantment, false)]
fn tidebinder_takes_the_abilities_of_the_source(
    #[case] kind: CardType,
    #[case] lost: bool,
) -> Result<(), ScriptError> {
    let rod = with(
        &permanent("Rod", &[kind]),
        r#"{"Activated":{"cost":[{"PayLife":1}],"effects":[{"GainLife":{"amount":5}}]}}"#,
    );
    let rod = if kind == CardType::Creature {
        with(
            &free_creature("Rod", 2, 2),
            r#"{"Activated":{"cost":[{"PayLife":1}],"effects":[{"GainLife":{"amount":5}}]}}"#,
        )
    } else {
        rod
    };
    let mut mine = lands();
    mine.push(ready(rod));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .hand(0, [strict("tishanas_tidebinder"), burn("Zap", 5)]),
    )?;
    driver.begin_activation("Rod")?;
    cast(&mut driver, "Tishana's Tidebinder")?;
    assert_eq!(life(&driver, 0), 19, "the ability was countered");
    let usable = |driver: &Driver| {
        driver
            .offered_abilities("Rod")
            .is_ok_and(|all| !all.is_empty())
    };
    assert_eq!(usable(&driver), !lost);
    let at = driver.target_named("Tishana's Tidebinder")?;
    driver.cast_at("Zap", &[at])?;
    run(&mut driver)?;
    assert!(usable(&driver), "the abilities are back");
    Ok(())
}

/// "Rather than pay the mana cost for a spell you cast from exile": only a card that may be cast from there anyway, in
/// any turn, once in each.
#[rstest]
#[case::a_card_that_may_be_cast(true, true, true)]
#[case::a_card_only_exiled(false, true, false)]
#[case::once(true, false, false)]
fn a_free_cast_from_exile_needs_leave_to_cast_it(
    #[case] allowed: bool,
    #[case] fresh: bool,
    #[case] offered: bool,
    #[values(0, 1)] turn_of: usize,
) -> Result<(), ScriptError> {
    let rule = if allowed {
        r#",{"Rule":{"rule":{"MayCast":{"from":"Exile","only":{"Bound":"c"}}},"duration":"Forever"}}"#
    } else {
        ""
    };
    let open = spell(
        "Open",
        &format!(r#"{{"ExileTop":{{"count":2,"as":"c"}}}}{rule}"#),
    );
    let gain = |name: &str| with(&creature(name, 5, &[], 1, 1), r#"{"Keyword":"Flash"}"#);
    let mut scenario = Scenario::new(2).at(1, turn_of, Step::Main1);
    scenario = scenario
        .library(0, [gain("One"), gain("Two")])
        .library(1, [island(), island()])
        .hand(0, [open]);
    let hunter = ready(strict("tlincalli_hunter_retrieve_prey"));
    let mut driver = Driver::from_scenario(scenario.battlefield(0, [hunter]))?;
    if turn_of == 1 {
        driver.pass()?;
    }
    driver.cast("Open")?;
    run(&mut driver)?;
    if turn_of == 1 {
        driver.pass()?;
    }
    if !fresh {
        cast(&mut driver, "One")?;
        assert_eq!(held(&driver, 0, "One"), 1);
        if turn_of == 1 {
            driver.pass()?;
        }
    }
    assert_eq!(castable(&driver, "Two"), offered);
    Ok(())
}

/// Kindred is no permanent type.
#[rstest]
#[case::kindred(&[CardType::Kindred, CardType::Artifact], 0)]
#[case::enchantment(&[CardType::Artifact, CardType::Enchantment], 1)]
fn curio_returns_a_permanent_of_a_shared_permanent_type(
    #[case] other: &[CardType],
    #[case] returned: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("cloudstone_curio")),
                    ready(permanent("Old", other)),
                ],
            )
            .hand(
                0,
                [permanent(
                    "New",
                    &[CardType::Kindred, CardType::Enchantment],
                )],
            ),
    )?;
    cast(&mut driver, "New")?;
    assert_eq!(hand(&driver, 0), returned);
    Ok(())
}

/// The rad counters are for the creatures declared as attackers, those that left before the ability resolves included.
#[rstest]
#[case::two(false)]
#[case::one_dies(true)]
fn the_enclave_counts_the_creatures_declared(#[case] dies: bool) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(free_creature("A", 1, 1)),
                    ready(free_creature("B", 1, 1)),
                ],
            )
            .battlefield(1, lands())
            .hand(1, [strict("struggle_for_project_purity"), burn("Zap", 5)])
            .at(1, 1, Step::Main1),
    )?;
    driver.begin_cast("Struggle for Project Purity")?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseOption(_) => Some(Answer::ChooseOption(OptionChoice(1))),
        _ => None,
    })?;
    driver.idle_until(2, Step::DeclareAttackers)?;
    driver.attack(&[("A", 1), ("B", 1)])?;
    if dies {
        driver.pass()?;
        let at = driver.target_named("A")?;
        driver.cast_at("Zap", &[at])?;
    }
    run(&mut driver)?;
    let rad = CounterKind::Other("rad".into());
    assert_eq!(driver.state().player(pid(0)).unwrap().counters_of(&rad), 4);
    Ok(())
}

/// A hexproof creature of an opponent can be targeted under Nowhere to Run, and only under it.
#[rstest]
fn nowhere_to_run_opens_hexproof_creatures(
    #[values(false, true)] there: bool,
    #[values(2, 3)] players: usize,
) -> Result<(), ScriptError> {
    let hidden = with(&free_creature("Hidden", 2, 9), r#"{"Keyword":"Hexproof"}"#);
    let mut mine = vec![ready(mountain())];
    if there {
        mine.push(ready(strict("nowhere_to_run")));
    }
    let mut driver = Driver::from_scenario(
        table(players)
            .battlefield(0, mine)
            .battlefield(1, [ready(hidden)])
            .hand(0, [burn("Zap", 5)]),
    )?;
    let at = driver.target_named("Hidden")?;
    assert_eq!(driver.cast_at("Zap", &[at]).is_ok(), there);
    Ok(())
}

/// Ward of an opponent's creature does not trigger under Nowhere to Run; that of its controller's does.
#[rstest]
#[case::theirs(1, false)]
#[case::own(0, true)]
fn nowhere_to_run_silences_ward(
    #[case] seat: usize,
    #[case] countered: bool,
) -> Result<(), ScriptError> {
    let warded = with(
        &free_creature("Warded", 2, 9),
        r#"{"Keyword":{"Ward":[{"PayLife":3}]}}"#,
    );
    let permanents = |of: usize| {
        let mut all = vec![ready(mountain())];
        if of == 0 {
            all.push(ready(strict("nowhere_to_run")));
        }
        if of == seat {
            all.push(ready(warded.clone()));
        }
        all
    };
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, permanents(0))
            .battlefield(1, permanents(1))
            .hand(1 - seat, [burn("Zap", 5)]),
    )?;
    if seat == 0 {
        driver.pass()?;
    }
    let at = driver.target_named("Warded")?;
    driver.cast_at("Zap", &[at])?;
    run_with(&mut driver, |_, kind| match kind {
        DecisionKind::YesNo(_) => Some(Answer::YesNo(YesNoChoice(false))),
        _ => None,
    })?;
    let id = driver.id_of("Warded")?;
    let damage = driver
        .state()
        .object(id)
        .unwrap()
        .permanent()
        .unwrap()
        .damage();
    assert_eq!(damage, if countered { 0 } else { 5 });
    Ok(())
}

/// The controller learns one card of the hand and no other.
#[rstest]
#[case::three(3, 1)]
#[case::empty(0, 0)]
fn urzas_bauble_shows_one_card(
    #[case] cards: usize,
    #[case] seen: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("urzas_bauble"))])
            .hand(1, (0..cards).map(|_| island()).collect::<Vec<_>>()),
    )?;
    driver.begin_activation("Urza's Bauble")?;
    let foe = driver.target_player(1);
    let events = run_with(&mut driver, |_, kind| match kind {
        DecisionKind::ChooseTargets(_) => {
            Some(Answer::ChooseTargets(TargetChoice::Targets(vec![foe])))
        }
        _ => None,
    })?;
    let looked: Vec<usize> = (events.iter())
        .filter_map(|event| match event {
            Event::HandLooked(looked) => {
                assert_eq!((looked.player, looked.of), (pid(0), pid(1)));
                Some(looked.cards.len())
            }
            _ => None,
        })
        .collect();
    assert_eq!(looked.iter().sum::<usize>(), seen);
    Ok(())
}

/// The card is seen before the choice, and a declined card does not use up the turn.
#[rstest]
#[case::declined_then_cast(&[false, true], 1)]
#[case::cast_then_no_more(&[true, true], 1)]
#[case::never(&[false, false], 0)]
fn the_planetarium_shows_the_card_before_the_choice(
    #[case] yes: &[bool],
    #[case] cast_free: i32,
) -> Result<(), ScriptError> {
    let gain = || costly("Gain", 5, r#"{"GainLife":{"amount":1}}"#);
    let scry = |name: &str| spell(name, r#"{"Scry":{"count":1}}"#);
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .library(0, (0..6).map(|_| gain()).collect::<Vec<_>>())
            .library(1, [island(), island()])
            .battlefield(0, [ready(strict("planetarium_of_wan_shi_tong"))])
            .hand(0, [scry("S0"), scry("S1")]),
    )?;
    let mut done = false;
    for (at, yes) in yes.iter().enumerate() {
        driver.cast(&format!("S{at}"))?;
        let mut looked = false;
        let mut asked = false;
        for _ in 0..60 {
            let decision = driver.decision()?.clone();
            if matches!(decision.kind, DecisionKind::Priority(_))
                && driver.state().stack().is_empty()
            {
                break;
            }
            let answer = match &decision.kind {
                DecisionKind::YesNo(_) => {
                    asked = true;
                    assert!(looked, "the card is seen first");
                    Answer::YesNo(YesNoChoice(*yes))
                }
                DecisionKind::ChooseCards(options) => {
                    Answer::ChooseCards(CardsChoice(options.from.iter().copied().take(1).collect()))
                }
                _ => Driver::passive_answer(&decision),
            };
            let events = driver.answer(answer)?;
            looked |= events
                .iter()
                .any(|event| matches!(event, Event::LibraryLooked(_)));
        }
        assert_eq!(
            asked,
            at == 0 || !done,
            "once it was done the ability is spent"
        );
        done |= *yes;
    }
    assert_eq!(life(&driver, 0), 20 + cast_free);
    Ok(())
}

/// Each owner chooses for all their creatures before any is put into a library, then orders those that go to the same end.
#[rstest]
#[case::top(0)]
#[case::bottom(1)]
fn owners_choose_top_or_bottom_before_any_creature_moves(
    #[case] end: usize,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(free_creature("A", 1, 1)),
                    ready(free_creature("B", 1, 1)),
                ],
            )
            .battlefield(1, lands())
            .hand(1, [strict("aetherspouts")]),
    )?;
    driver.pass_until(Step::DeclareAttackers)?;
    driver.attack(&[("A", 1), ("B", 1)])?;
    driver.pass()?;
    driver.begin_cast("Aetherspouts")?;
    let (mut chosen, mut ordered) = (0, 0);
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseOption(_) => {
            chosen += 1;
            assert_eq!(named(driver, Zone::Battlefield, "A"), 1);
            assert_eq!(named(driver, Zone::Battlefield, "B"), 1);
            Some(Answer::ChooseOption(OptionChoice(end)))
        }
        DecisionKind::OrderCards(_) => {
            ordered += 1;
            None
        }
        _ => None,
    })?;
    assert_eq!((chosen, ordered), (2, 1));
    assert_eq!(named(&driver, Zone::Library(pid(0)), "A"), 1);
    assert_eq!(named(&driver, Zone::Library(pid(0)), "B"), 1);
    Ok(())
}

/// The spell is countered when the revealed card has its mana value; an empty library reveals none.
#[rstest]
#[case::same(Some(2), 2, true)]
#[case::other(Some(3), 2, false)]
#[case::zero(Some(0), 0, true)]
#[case::no_library(None, 0, false)]
fn counterbalance_compares_with_the_revealed_card(
    #[case] top: Option<u32>,
    #[case] value: u32,
    #[case] countered: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(
        Scenario::new(2)
            .at(1, 0, Step::Main1)
            .library(0, [island(), island()])
            .library(1, top.map(|value| creature("Top", value, &[], 1, 1)))
            .battlefield(0, lands())
            .battlefield(1, [ready(strict("counterbalance"))])
            .hand(0, [costly("Gain", value, r#"{"GainLife":{"amount":1}}"#)]),
    )?;
    cast(&mut driver, "Gain")?;
    assert_eq!(life(&driver, 0), if countered { 20 } else { 21 });
    Ok(())
}

/// Tokens the player created count, those they created for others do not, whoever controls them now.
#[rstest]
#[case::own("You", 3, 3)]
#[case::for_an_opponent("Opponents", 3, 0)]
fn thalisse_counts_the_tokens_its_controller_created(
    #[case] who: &str,
    #[case] count: usize,
    #[case] spirits: usize,
) -> Result<(), ScriptError> {
    let made = format!(
        r#"{{"CreateToken":{{"who":"{who}","token":{{"Named":"treasure"}},"count":{count}}}}}"#
    );
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, [ready(strict("thalisse_reverent_medium"))])
            .hand(0, [spell("Gifts", &made)]),
    )?;
    cast(&mut driver, "Gifts")?;
    while driver.state().turn().step() != Step::End {
        driver.answer_passively()?;
    }
    run(&mut driver)?;
    assert_eq!(held(&driver, 0, "Spirit"), spirits);
    Ok(())
}

/// The creature is a Mutant as it enters, with counters for Biomancer's power.
#[rstest]
#[case::two(0, 2)]
#[case::a_bigger_biomancer(3, 5)]
fn biomancers_creatures_enter_as_mutants(
    #[case] on: u32,
    #[case] wanted: u32,
) -> Result<(), ScriptError> {
    let plus = CounterKind::PlusOnePlusOne;
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    with_counters(ready(strict("master_biomancer")), plus.clone(), on),
                    ready(watcher(r#"{"Subtype":"Mutant"}"#)),
                ],
            )
            .hand(0, [free_creature("Bear", 2, 2)]),
    )?;
    cast(&mut driver, "Bear")?;
    assert_eq!(counters(&driver, "Bear", &plus), wanted);
    assert_eq!(life(&driver, 0), 21);
    Ok(())
}

/// Each of X targets gets X copies.
#[rstest]
#[case::one(1, 2)]
#[case::two(2, 6)]
fn doppelgang_copies_each_target_x_times(
    #[case] x: usize,
    #[case] bears: usize,
) -> Result<(), ScriptError> {
    let mut mine = lands();
    mine.extend((0..x).map(|_| ready(creature("Bear", 2, &[], 2, 2))));
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .hand(0, [strict("doppelgang")]),
    )?;
    driver.begin_cast("Doppelgang")?;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseNumber(_) => Some(Answer::ChooseNumber(
            mtg_engine::choose::NumberChoice::Number(u32::try_from(x).unwrap()),
        )),
        DecisionKind::ChooseTargets(options) => {
            let bear = options.legal.iter().copied().filter(|target| {
                let object = target.object().unwrap();
                driver.state().object(object.id).unwrap().card().name == "Bear"
            });
            Some(Answer::ChooseTargets(TargetChoice::Targets(bear.collect())))
        }
        _ => None,
    })?;
    assert_eq!(held(&driver, 0, "Bear"), bears);
    Ok(())
}

/// No spell and no ability of any player is countered while the rule holds, whenever it was put on the stack.
#[rstest]
#[case::punk(true)]
#[case::no_punk(false)]
fn spells_and_abilities_cant_be_countered(
    #[case] punk: bool,
    #[values(true, false)] ability: bool,
) -> Result<(), ScriptError> {
    let rod = with(
        &permanent("Rod", &[CardType::Artifact]),
        r#"{"Activated":{"cost":[{"PayLife":1}],"effects":[{"GainLife":{"amount":5}}]}}"#,
    );
    let no = spell(
        "No",
        r#"{"Counter":{"what":{"Each":[{"In":"Stack"},{"Not":"This"}]}}}"#,
    );
    let mut mine = vec![ready(rod)];
    if punk {
        mine.push(ready(strict("spider_punk")));
    }
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .hand(0, [spell("Gain", r#"{"GainLife":{"amount":4}}"#), no]),
    )?;
    if ability {
        driver.begin_activation("Rod")?;
    } else {
        driver.cast("Gain")?;
    }
    driver.cast("No")?;
    run(&mut driver)?;
    let gained = if punk { 4 } else { 0 };
    let paid = i32::from(ability);
    let gained = if ability && punk { 5 } else { gained };
    assert_eq!(life(&driver, 0), 20 + gained - paid);
    Ok(())
}

/// The cost of an ability of a card in hand is reduced as well, to no less than one mana.
#[rstest]
#[case::reduced(true, 1, true)]
#[case::never_free(true, 0, false)]
#[case::without(false, 1, false)]
fn zirda_reduces_the_abilities_of_cards_in_hand(
    #[case] zirda: bool,
    #[case] mana: usize,
    #[case] offered: bool,
) -> Result<(), ScriptError> {
    let cycler = with(
        &creature("Cycler", 9, &[], 2, 2),
        r#"{"Keyword":{"Cycling":"{2}"}}"#,
    );
    let mut mine: Vec<_> = (0..mana).map(|_| ready(island())).collect();
    if zirda {
        mine.push(ready(strict("zirda_the_dawnwaker")));
    }
    let driver = Driver::from_scenario(table(2).battlefield(0, mine).hand(0, [cycler]))?;
    let found = driver
        .offered_abilities("Cycler")
        .is_ok_and(|all| !all.is_empty());
    assert_eq!(found, offered);
    Ok(())
}

/// A creature that arrives after the ability resolved can't attack the Advokist's controller either.
#[rstest]
#[case::took_the_counters(true, 0)]
#[case::declined(false, 2)]
fn a_player_who_took_the_counters_cant_attack_with_later_creatures(
    #[case] took: bool,
    #[case] attackers: usize,
) -> Result<(), ScriptError> {
    let haste = |name: &str| with(&free_creature(name, 2, 2), r#"{"Keyword":"Haste"}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .at(1, 0, Step::Main1)
            .battlefield(0, [ready(haste("Old"))])
            .hand(0, [haste("New")])
            .battlefield(1, [ready(strict("orzhov_advokist"))]),
    )?;
    driver.idle_until(2, Step::Upkeep)?;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(_) if !took || driver.decision().unwrap().player != pid(0) => {
            Some(Answer::ChooseCards(CardsChoice(Vec::new())))
        }
        _ => None,
    })?;
    driver.idle_until(3, Step::Main1)?;
    cast(&mut driver, "New")?;
    for _ in 0..20 {
        if driver.state().turn().step() == Step::DeclareAttackers {
            break;
        }
        driver.answer_passively()?;
    }
    let able = match &driver.decision()?.kind {
        DecisionKind::DeclareAttackers(options) => (options.attackers.iter())
            .filter(|attacker| !attacker.defenders.is_empty())
            .count(),
        _ => 0,
    };
    assert_eq!(able, attackers);
    Ok(())
}

/// Every opponent chooses before anything is sacrificed, and those who sacrifice nothing lose the life.
#[rstest]
#[case::both(&[1, 2], 20, 20)]
#[case::one(&[2], 16, 20)]
#[case::none(&[], 16, 16)]
fn fandaniels_opponents_choose_first(
    #[case] takers: &[usize],
    #[case] one: i32,
    #[case] two: i32,
) -> Result<(), ScriptError> {
    let bolt = || spell("Bolt", r#"{"GainLife":{"amount":1}}"#);
    let mut driver = Driver::from_scenario(
        table(3)
            .battlefield(0, [ready(strict("fandaniel_telophoroi_ascian"))])
            .battlefield(1, [ready(free_creature("A", 1, 1))])
            .battlefield(2, [ready(free_creature("B", 1, 1))])
            .graveyard(0, [bolt(), bolt()]),
    )?;
    while driver.state().turn().step() != Step::End {
        driver.answer_passively()?;
    }
    let mut asked = 0;
    run_with(&mut driver, |driver, kind| match kind {
        DecisionKind::ChooseCards(_) => {
            asked += 1;
            let both = held(driver, 1, "A") + held(driver, 2, "B");
            assert_eq!(both, 2, "nothing is sacrificed before every choice");
            let player = driver.decision().unwrap().player;
            let takes = takers.iter().any(|seat| pid(*seat) == player);
            (!takes).then(|| Answer::ChooseCards(CardsChoice(Vec::new())))
        }
        _ => None,
    })?;
    assert_eq!(asked, 2);
    assert_eq!((life(&driver, 1), life(&driver, 2)), (one, two));
    assert_eq!(
        held(&driver, 1, "A") + held(&driver, 2, "B"),
        2 - takers.len()
    );
    Ok(())
}

/// "Satoru and/or one or more other nontoken creatures": Satoru itself may be a token, the others may not.
#[rstest]
#[case::satoru(
    r#"{"CopyOf":{"of":{"Each":[{"Named":"Satoru, the Infiltrator"}]}}}"#,
    1
)]
#[case::another(r#"{"CopyOf":{"of":{"Each":[{"Named":"Bear"}]}}}"#, 0)]
fn satoru_may_be_a_token(#[case] token: &str, #[case] drawn: usize) -> Result<(), ScriptError> {
    let made = format!(r#"{{"CreateToken":{{"token":{token}}}}}"#);
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(
                0,
                [
                    ready(strict("satoru_the_infiltrator")),
                    ready(free_creature("Bear", 2, 2)),
                ],
            )
            .hand(0, [spell("Copy", &made)]),
    )?;
    cast(&mut driver, "Copy")?;
    // The legend rule leaves one Satoru; the trigger of the pair is the new token's or the old one's or both.
    assert_eq!(hand(&driver, 0) > 0, drawn > 0);
    Ok(())
}

/// Only a creature that had the counter put on it is goaded.
#[rstest]
#[case::counter(false, true)]
#[case::no_counter(true, false)]
fn the_showdown_goads_the_creature_that_got_the_counter(
    #[case] solemnity: bool,
    #[case] goaded: bool,
) -> Result<(), ScriptError> {
    let mut mine = lands();
    if solemnity {
        mine.push(ready(strict("solemnity")));
    }
    let mut driver = Driver::from_scenario(
        table(2)
            .battlefield(0, mine)
            .battlefield(1, [ready(free_creature("Bear", 2, 2))])
            .hand(
                0,
                [
                    strict("spectacular_showdown"),
                    spell(
                        "Ask",
                        r#"{"GainLife":{"amount":{"Count":[{"Type":"Creature"},"Goaded"]}}}"#,
                    ),
                ],
            ),
    )?;
    cast(&mut driver, "Spectacular Showdown")?;
    cast(&mut driver, "Ask")?;
    assert_eq!(life(&driver, 0), 20 + i32::from(goaded));
    Ok(())
}

/// "Your graveyard" is the graveyard of a card you own: a spell cast from another player's graveyard keeps its cost.
#[rstest]
fn spells_from_your_own_graveyard_are_cheaper(
    #[values(
        ("doc_aurlock_grizzled_genius", 2),
        ("emet_selch_of_the_third_seat", 2),
        ("gravebreaker_lamia", 1),
        ("patrician_geist", 1)
    )]
    card: (&str, u32),
    #[values(0, 1)] owner: usize,
) -> Result<(), ScriptError> {
    let (slug, less) = card;
    let whose = [r#"{"OwnedBy":"You"}"#, r#"{"OwnedBy":"Opponents"}"#][owner];
    let leave = with(
        &permanent("Leave", &[CardType::Enchantment]),
        &format!(r#"{{"Rule":{{"rule":{{"MayCast":{{"what":[{whose}],"from":"Graveyard"}}}}}}}}"#),
    );
    for lands in 0..=4 {
        let mut mine: Vec<_> = (0..lands).map(|_| ready(mountain())).collect();
        mine.extend([ready(strict(slug)), ready(leave.clone())]);
        let driver = Driver::from_scenario(
            table(2)
                .battlefield(0, mine)
                .graveyard(owner, [costly("Echo", 4, r#"{"Draw":{}}"#)]),
        )?;
        let price = if owner == 0 { 4 - less } else { 4 };
        assert_eq!(castable(&driver, "Echo"), lands >= price, "{slug} {lands}");
    }
    Ok(())
}
