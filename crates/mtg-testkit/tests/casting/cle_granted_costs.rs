//! Goal: replicate and emerge given by a static ability at each card's mana cost (CR 702.56, 702.119) are the keywords
//! themselves: a replicated Saga or Sliver becomes tokens whose chapters and own abilities go on, a replicate cost with X
//! takes the X of the spell, a printed and a given replicate of different costs are both paid and each payment copies the
//! spell, another player's spells get nothing, the permanent that gives emerge may itself be sacrificed for it, and the
//! giver gone after the cast changes nothing; at two and four seats, and the log replays.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::ObjectId;
use mtg_core::mana::ManaCost;
use mtg_engine::choose::{CardsChoice, NumberChoice};
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::replay;
use mtg_engine::zones::Zone;
use mtg_testkit::{Driver, Scenario, ScriptError, corpus, ready};
use rstest::rstest;

use crate::common::casting::choose_way;
use crate::common::cle_cards::{cle_all, cle_answer, cle_card, cle_life, cle_settle, cle_table};
use crate::common::pid;

/// A sorcery of the mana cost that gains its controller `gain` life, with these keywords printed.
fn chant(mana: &str, gain: &str, keywords: &str) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new("Chant")
        .with_type(CardType::Sorcery)
        .with_x_in_cost(u8::from(mana.starts_with("{X}")))
        .with_mana_cost(ManaCost::parse(mana.trim_start_matches("{X}")).unwrap());
    let printed: Vec<Ability> = serde_json::from_str(keywords).unwrap();
    for ability in printed {
        card = card.with_rules(ability);
    }
    let gains = format!(r#"{{"Spell":{{"effects":[{{"GainLife":{{"amount":{gain}}}}}]}}}}"#);
    Arc::new(card.with_rules(serde_json::from_str::<Ability>(&gains).unwrap()))
}

fn table(seats: usize, giver: &str, lands: usize, card: Arc<CardDefinition>) -> Scenario {
    cle_table(seats, lands, vec![card]).battlefield(0, [ready(cle_card(giver))])
}

/// Casts `name`, answering each number asked with the next of `numbers`, until its controller has priority again.
/// Returns how many numbers were asked.
fn cast(driver: &mut Driver, name: &str, numbers: &[u32]) -> Result<usize, ScriptError> {
    driver.begin_cast(name)?;
    let mut asked = 0;
    for _ in 0..40 {
        match driver.decision()?.kind {
            DecisionKind::Priority(_) => return Ok(asked),
            DecisionKind::ChooseNumber(_) => {
                let number = numbers.get(asked).copied().unwrap_or(0);
                asked += 1;
                driver.answer(Answer::ChooseNumber(NumberChoice::Number(number)))?;
            }
            _ => {
                cle_answer(driver)?;
            }
        }
    }
    Err(ScriptError::Stuck("the cast".into()))
}

fn assert_replays(driver: &Driver) {
    let state = replay(driver.engine().setup(), driver.engine().events()).unwrap();
    assert_eq!(state.state_hash(), driver.state().state_hash());
}

#[rstest]
#[case::a_saga("ian_chesterton", "History of Benalia", Some("Knight"))]
#[case::a_sliver("hatchery_sliver", "Muscle Sliver", None)]
fn cle_a_replicated_permanent_spell_becomes_tokens(
    #[case] giver: &str,
    #[case] name: &str,
    #[case] made: Option<&str>,
    #[values(0, 1, 2)] times: u32,
    #[values(2, 4)] seats: usize,
    #[values(false, true)] giver_leaves: bool,
) -> Result<(), ScriptError> {
    let mut driver = Driver::from_scenario(table(seats, giver, 6, corpus::card(name).unwrap()))?;
    let source = driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .find(|id| {
            let card = driver.state().object(*id).unwrap().card();
            card.is_type(CardType::Creature)
        })
        .unwrap();
    assert_eq!(cast(&mut driver, name, &[times])?, 1, "one replicate cost");
    if giver_leaves {
        // The replicate abilities triggered as the spell was cast.
        driver.manual(ManualAction::Move {
            object: source,
            to: ManualZone::Hand,
        })?;
    }
    cle_settle(&mut driver)?;
    let copies = usize::try_from(times).unwrap() + 1;
    assert_eq!(cle_all(&driver, name).len(), copies);
    if let Some(token) = made {
        assert_eq!(cle_all(&driver, token).len(), copies, "each first chapter");
    }
    assert_replays(&driver);
    Ok(())
}

#[rstest]
// The X of the replicate cost is the X of the spell, announced once for both after the times it is paid.
#[case::x_spell("{X}{U}", "\"X\"", "[]", &[2, 2], 2, 6)]
#[case::x_is_zero("{X}{U}", "\"X\"", "[]", &[2, 0], 2, 0)]
#[case::printed_and_given_apart("{U}", "1", r#"[{"Keyword":{"Replicate":"{R}"}}]"#, &[1, 2], 2, 4)]
#[case::only_the_printed("{U}", "1", r#"[{"Keyword":{"Replicate":"{R}"}}]"#, &[1, 0], 2, 2)]
#[case::only_the_given("{U}", "1", r#"[{"Keyword":{"Replicate":"{R}"}}]"#, &[0, 1], 2, 2)]
#[case::neither("{U}", "1", r#"[{"Keyword":{"Replicate":"{R}"}}]"#, &[0, 0], 2, 1)]
fn cle_each_replicate_payment_copies_the_spell(
    #[case] mana: &str,
    #[case] gain: &str,
    #[case] printed: &str,
    #[case] numbers: &[u32],
    #[case] asked: usize,
    #[case] gained: i32,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let card = chant(mana, gain, printed);
    let mut driver = Driver::from_scenario(table(seats, "djinn_illuminatus", 9, card))?;
    let before = cle_life(&driver, 0);
    assert_eq!(cast(&mut driver, "Chant", numbers)?, asked);
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 0) - before, gained);
    assert_replays(&driver);
    Ok(())
}

/// Flashback {U} has no {X}, so the X of the mana cost and of each replicate payment is 0 (CR 107.3b).
#[rstest]
fn cle_a_way_without_x_leaves_the_replicate_x_at_zero(
    #[values(0, 2)] times: u32,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let card = chant("{X}{U}", "\"X\"", r#"[{"Keyword":{"Flashback":"{U}"}}]"#);
    let scenario = cle_table(seats, 9, Vec::new())
        .battlefield(0, [ready(cle_card("djinn_illuminatus"))])
        .graveyard(0, [card]);
    let mut driver = Driver::from_scenario(scenario)?;
    let before = cle_life(&driver, 0);
    assert_eq!(cast(&mut driver, "Chant", &[times, 3])?, 1);
    let copies = driver.state().stack().len();
    assert_eq!(
        copies,
        if times == 0 { 1 } else { 2 },
        "the spell and its replicate"
    );
    cle_settle(&mut driver)?;
    assert_eq!(cle_life(&driver, 0), before);
    assert_replays(&driver);
    Ok(())
}

#[rstest]
fn cle_another_players_spell_gets_no_replicate(
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let scenario = cle_table(seats, 4, vec![chant("{U}", "1", "[]")])
        .battlefield(1, [ready(cle_card("djinn_illuminatus"))]);
    let mut driver = Driver::from_scenario(scenario)?;
    assert_eq!(cast(&mut driver, "Chant", &[])?, 0);
    Ok(())
}

/// {5}{G}{G} less the nine of Herigast leaves {G}{G}; less the two of the Bears leaves {3}{G}{G}.
#[rstest]
#[case::the_giver_itself("Herigast, Erupting Nullkite", 2)]
#[case::another_creature("Grizzly Bears", 5)]
fn cle_the_giver_of_emerge_may_be_sacrificed_for_it(
    #[case] sacrificed: &str,
    #[case] mana: usize,
    #[values(2, 4)] seats: usize,
) -> Result<(), ScriptError> {
    let forests = (0..mana).map(|_| ready(mtg_testkit::cards::forest()));
    let scenario = table(
        seats,
        "herigast_erupting_nullkite",
        0,
        corpus::card("Thorn Elemental").unwrap(),
    )
    .battlefield(0, [ready(corpus::card("Grizzly Bears").unwrap())])
    .battlefield(0, forests);
    let mut driver = Driver::from_scenario(scenario)?;
    let picked: ObjectId = driver.id_of(sacrificed)?;
    driver.begin_cast("Thorn Elemental")?;
    for _ in 0..20 {
        match driver.decision()?.kind.clone() {
            DecisionKind::Priority(_) => break,
            DecisionKind::ChooseOption(_) => choose_way(&mut driver, "Emerge")?,
            DecisionKind::ChooseCards(options) => {
                assert!(options.from.contains(&picked), "{sacrificed} may be chosen");
                driver.answer(Answer::ChooseCards(CardsChoice(vec![picked])))?;
            }
            _ => {
                cle_answer(&mut driver)?;
            }
        }
    }
    cle_settle(&mut driver)?;
    assert_eq!(cle_all(&driver, "Thorn Elemental").len(), 1);
    assert_eq!(cle_all(&driver, sacrificed), []);
    let buried = crate::common::names(driver.state(), Zone::Graveyard(pid(0)));
    assert_eq!(buried, [sacrificed]);
    assert_replays(&driver);
    Ok(())
}
