//! Goal: helpers for the engine pack's tables (this is not a test module itself): a card played from its rules file,
//! whether the corpus holds it or it is still a draft, and a table of seats with lands and libraries.
#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use mtg_cards::card::Card;
use mtg_cards::draft::{DraftRules, ReadState};
use mtg_cards::support::read_hash;
use mtg_cards::{CardDefinition, builtin};
use mtg_core::ids::ObjectId;
use mtg_engine::PresetPermanent;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_import::scryfall::cards;
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::corpus::{self, printed_card};
use mtg_testkit::{Driver, Scenario, ScriptError, ready};

use super::pid;

fn drafts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../mtg-cli/drafts")
}

/// The card of the rules file `slug` with no fallback to the table: a step that fails fails the test.
pub fn cle_card(slug: &str) -> Arc<CardDefinition> {
    let file = format!("{slug}.json");
    let path = drafts().join(&file);
    if !path.exists() {
        let held = drafts().join("../../mtg-cards/cards").join(&file);
        let card: Card = serde_json::from_str(&fs::read_to_string(held).unwrap()).unwrap();
        return corpus::card(&card.name).unwrap();
    }
    let card: Card = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let record = fs::read_to_string(drafts().join("fixtures").join(&file)).unwrap();
    let record = cards(format!("[{record}]").as_bytes())
        .next()
        .unwrap()
        .unwrap();
    let printed = printed_card(&record);
    let row = DraftRules {
        oracle_id: printed.oracle_id.clone(),
        read_hash: read_hash(&printed, &card),
        rules: serde_json::to_value(card).unwrap(),
        read: ReadState::Approved,
        forge: false,
        proof: None,
        differs: false,
    };
    let (library, left) = builtin::library().unwrap().with_drafts(&[row]);
    assert!(left.is_empty(), "{left:?}");
    let mut definition = library
        .assemble(&printed, &mtg_engine::caps())
        .definition
        .clone();
    definition.read = false;
    Arc::new(definition)
}

/// `count` untapped lands of each basic type.
pub fn cle_lands(count: usize) -> Vec<PresetPermanent> {
    [plains, island, swamp, mountain, forest]
        .into_iter()
        .flat_map(|land| (0..count).map(move |_| ready(land())))
        .collect()
}

/// `seats` seats at seat 0's first main phase: it has `lands` lands of each basic type and `hand`, every seat a library.
pub fn cle_table(seats: usize, lands: usize, hand: Vec<Arc<CardDefinition>>) -> Scenario {
    (0..seats).fold(
        Scenario::new(seats)
            .at(1, 0, Step::Main1)
            .hand(0, hand)
            .battlefield(0, cle_lands(lands)),
        |scenario, seat| scenario.library(seat, (0..12).map(|_| island())),
    )
}

/// Answers the decision with the least it asks for; a cast or activation under way goes on and is paid for.
pub fn cle_answer(driver: &mut Driver) -> Result<(), ScriptError> {
    let mut decision = driver.decision()?.clone();
    let answer = match &mut decision.kind {
        DecisionKind::PayMana(_) => Answer::PayMana(mtg_engine::decision::PayChoice::Auto),
        kind => {
            match kind {
                DecisionKind::ChooseTargets(options) => options.can_cancel = false,
                DecisionKind::ChooseMode(options) => options.can_cancel = false,
                DecisionKind::ChooseNumber(options) => options.can_cancel = false,
                DecisionKind::ChooseCosts(options) => options.can_cancel = false,
                _ => {}
            }
            Driver::passive_answer(&decision)
        }
    };
    driver.answer(answer)?;
    Ok(())
}

/// Answers passively until the stack is empty and a player holds priority.
pub fn cle_settle(driver: &mut Driver) -> Result<(), ScriptError> {
    for _ in 0..400 {
        if matches!(driver.decision()?.kind, DecisionKind::Priority(_))
            && driver.state().stack().is_empty()
            && driver.state().resolving().is_none()
        {
            return Ok(());
        }
        cle_answer(driver)?;
    }
    Err(ScriptError::Stuck("the stack".into()))
}

/// Answers passively until a decision `wanted` picks is asked, and returns whether one was before `limit` answers.
pub fn cle_until(
    driver: &mut Driver,
    wanted: impl Fn(&DecisionKind) -> bool,
) -> Result<(), ScriptError> {
    for _ in 0..400 {
        if wanted(&driver.decision()?.kind) {
            return Ok(());
        }
        cle_answer(driver)?;
    }
    Err(ScriptError::Stuck("the decision".into()))
}

/// The objects called `name` on the battlefield, in its order.
pub fn cle_all(driver: &Driver, name: &str) -> Vec<ObjectId> {
    driver
        .state()
        .zone(Zone::Battlefield)
        .iter()
        .copied()
        .filter(|id| driver.state().object(*id).unwrap().card().name == name)
        .collect()
}

/// The life total of `seat`.
pub fn cle_life(driver: &Driver, seat: usize) -> i32 {
    driver.state().player(pid(seat)).unwrap().life()
}

/// How many cards named `name` are in `zone`.
pub fn cle_count(driver: &Driver, zone: Zone, name: &str) -> usize {
    super::names(driver.state(), zone)
        .iter()
        .filter(|found| *found == name)
        .count()
}

/// Nobody blocks when blockers are asked.
pub fn cle_no_blocks(driver: &mut Driver) -> Result<(), ScriptError> {
    if matches!(driver.decision()?.kind, DecisionKind::DeclareBlockers(_)) {
        driver.answer(Answer::DeclareBlockers(Vec::new()))?;
    }
    Ok(())
}

/// Announces the spell or ability being cast: X is `x`, each target is `target`, and the lands pay for it.
pub fn cle_announce(driver: &mut Driver, x: u32, target: &str) -> Result<(), ScriptError> {
    for _ in 0..40 {
        let kind = driver.decision()?.kind.clone();
        match kind {
            DecisionKind::Priority(_) => return Ok(()),
            DecisionKind::ChooseNumber(_) => {
                driver.answer(Answer::ChooseNumber(
                    mtg_engine::choose::NumberChoice::Number(x),
                ))?;
            }
            DecisionKind::ChooseTargets(_) => {
                let at = driver.target_named(target)?;
                driver.choose_targets(&[at])?;
            }
            _ => {
                cle_answer(driver)?;
            }
        }
    }
    Err(ScriptError::Stuck("the announcement".into()))
}

/// The seat that controls the permanent now, whatever effect gave it to them.
pub fn cle_controller(driver: &Driver, id: ObjectId) -> usize {
    mtg_engine::characteristics::controller_of(driver.state(), id)
        .unwrap()
        .index()
}
