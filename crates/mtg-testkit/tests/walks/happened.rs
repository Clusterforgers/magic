//! Goal: what a card says happened is what happened with something in the way (CR 614.6, 608.2h): every card is played by
//! random answers under every invariant on two tables, one where creatures regenerate, an opponent takes the draws,
//! nobody gains life and no counter is put, and one where each player controls creatures the other owns and what dies is exiled;
//! and on a third, the owner of the permanent leaves the game in the middle of it (CR 800.4a).

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::decision::{Answer, DecisionKind, PayChoice, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::{PresetPermanent, zones::Zone};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Driver, RandomBot, Scenario, ScriptError, ready};
use rstest::rstest;

use crate::boards::{artifacts, cards_of_each_kind, creatures, is_permanent, plain};
use crate::pool::{PARTS, part, report};

/// How many answers a game goes on for once the card is on its way.
const ANSWERS: usize = 90;

/// What stands in the way on a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// Every creature regenerates this turn, the opponent draws in the player's place, nobody gains life and no counter is put.
    Kept,
    /// Each player controls creatures the other owns, and what would die is exiled.
    Crossed,
    /// The first player controls what a third one owns, the card with it, and gave that player creatures; the third one leaves.
    Left,
}

/// The permanents that put it there, each for its seat; the first ability of the first one is activated before the card.
fn hindrances(way: Way) -> [Vec<PresetPermanent>; 2] {
    // The third seat's permanents are taken and the white and blue creatures of the first given to it.
    let parted = r#"[{"Activated":{"cost":[],"targets":[{"what":"Opponent"}],"effects":[
        {"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},
            {"AnyOf":[{"Color":"White"},{"Color":"Blue"}]}]},
            "mods":[{"SetController":{"Target":0}}],"duration":"Forever"}},
        {"Continuous":{"affected":{"Each":[{"OwnedBy":{"Target":0}}]},
            "mods":[{"SetController":"You"}],"duration":"Forever"}}]}}]"#;
    let made = |rules: &str| {
        let mut card = plain("Plain Hindrance", "", &[CardType::Enchantment], &[]);
        for rule in serde_json::from_str::<Vec<Ability>>(rules).unwrap() {
            card = card.with_rules(rule);
        }
        ready(Arc::new(card))
    };
    let real = |name: &str| ready(mtg_testkit::corpus::card(name).unwrap());
    match way {
        Way::Kept => [
            vec![made(
                r#"[{"Activated":{"cost":[],"effects":[{"Regenerate":{"what":{"Each":[{"Type":"Creature"}]}}}]}},
                    {"Rule":{"rule":{"CantGainLife":"EachPlayer"}}}]"#,
            )],
            vec![real("Notion Thief"), real("Solemnity")],
        ],
        Way::Left => [vec![made(parted)], Vec::new()],
        Way::Crossed => [
            vec![
                made(
                    r#"[{"Activated":{"cost":[],"targets":[{"what":"Opponent"}],"effects":[
                        {"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"You"},
                            {"AnyOf":[{"Color":"White"},{"Color":"Blue"}]}]},
                            "mods":[{"SetController":{"Target":0}}],"duration":"Forever"}},
                        {"Continuous":{"affected":{"Each":[{"Type":"Creature"},{"OwnedBy":"Opponents"},
                            {"AnyOf":[{"Color":"Red"},{"Color":"Green"}]}]},
                            "mods":[{"SetController":"You"}],"duration":"Forever"}}]}}]"#,
                ),
                real("Rest in Peace"),
            ],
            Vec::new(),
        ],
    }
}

/// The table `card` is played on: in the hand of seat 0, or in play with it.
fn table(card: &Arc<CardDefinition>, cast: bool, way: Way) -> Option<Driver> {
    let filler = || (0..4).flat_map(|_| cards_of_each_kind());
    let lands = |each: usize| {
        [plains, island, swamp, mountain, forest]
            .into_iter()
            .flat_map(move |land| (0..each).map(move |_| ready(land())))
    };
    let mut hand: Vec<Arc<CardDefinition>> = cards_of_each_kind().into_iter().take(5).collect();
    let (mut mine, mut third) = (creatures(), Vec::new());
    if cast || !is_permanent(card) {
        hand.insert(0, Arc::clone(card));
    } else {
        let aura = card.subtypes.iter().any(|subtype| subtype.0 == "Aura");
        let own = ready(Arc::clone(card));
        let own = if aura { attached_to(own, 0, 0) } else { own };
        if way == Way::Left {
            third.push(own);
        } else {
            mine.push(own);
        }
    }
    let [ours, theirs] = hindrances(way);
    let seats = if way == Way::Left { 3 } else { 2 };
    let mut scenario = Scenario::new(seats)
        .seed(5)
        .hand(0, hand)
        .hand(1, cards_of_each_kind().into_iter().take(4))
        .life(0, 30)
        .life(1, 30)
        .library(0, filler())
        .library(1, filler())
        .graveyard(0, cards_of_each_kind())
        .graveyard(1, cards_of_each_kind())
        .battlefield(0, mine)
        .battlefield(0, artifacts().into_iter().take(4))
        .battlefield(0, lands(4))
        .battlefield(0, ours)
        .battlefield(1, creatures())
        .battlefield(1, artifacts().into_iter().take(4))
        .battlefield(1, lands(2))
        .battlefield(1, theirs)
        .at(6, 0, Step::Main1);
    if way == Way::Left {
        scenario = scenario
            .hand(2, cards_of_each_kind().into_iter().take(4))
            .library(2, filler())
            .graveyard(2, cards_of_each_kind())
            .battlefield(2, creatures())
            .battlefield(2, third);
    }
    Driver::from_scenario(scenario).ok()
}

/// Answers the question of the game: a pass with the stack full, the least payment, else what `bot` picks.
fn answer(driver: &mut Driver, bot: &mut RandomBot, free: bool) -> Result<bool, String> {
    let Ok(decision) = driver.decision().cloned() else {
        return Ok(false);
    };
    let given = match &decision.kind {
        DecisionKind::Priority(_) if !free => Answer::Priority(PriorityAction::Pass),
        DecisionKind::PayMana(options) if options.auto_available => {
            Answer::PayMana(PayChoice::Auto)
        }
        _ => bot.choose_in(&decision, driver.state()),
    };
    let broken = |error: ScriptError| match error {
        ScriptError::Invariant(broken) => Some(broken.to_string()),
        _ => None,
    };
    if let Err(error) = driver.answer(given) {
        if let Some(broken) = broken(error) {
            return Err(broken);
        }
        // A cost a random choice cannot meet: the least answer goes on.
        return match driver.answer(Driver::passive_answer(&decision)) {
            Ok(_) => Ok(true),
            Err(error) => broken(error).map_or(Ok(false), Err),
        };
    }
    Ok(true)
}

/// Answers until the stack is empty and seat 0 holds priority.
fn settle(driver: &mut Driver, bot: &mut RandomBot) -> Result<bool, String> {
    for _ in 0..ANSWERS {
        let idle = driver.state().stack().is_empty()
            && driver.state().resolving().is_none()
            && driver.decision().is_ok_and(|asked| {
                asked.player == PlayerId(0) && matches!(asked.kind, DecisionKind::Priority(_))
            });
        if idle {
            return Ok(true);
        }
        if !answer(driver, bot, false)? {
            return Ok(false);
        }
    }
    Ok(false)
}

/// Nothing of the player who left is anywhere, and nobody waits for them (CR 800.4a).
fn remains(driver: &Driver) -> Result<(), String> {
    let (state, gone) = (driver.state(), PlayerId(2));
    let zones = [Zone::Battlefield, Zone::Stack, Zone::Exile];
    let left = zones
        .iter()
        .flat_map(|zone| state.zone(*zone))
        .filter_map(|id| state.object(*id))
        .find(|object| object.owner() == gone || object.controller() == gone);
    if let Some(object) = left {
        return Err(format!("{} stays behind", object.card().name));
    }
    let asked = driver.decision().is_ok_and(|asked| asked.player == gone);
    if asked {
        Err("the player who left is asked".to_owned())
    } else {
        Ok(())
    }
}

/// The game of `card` on the table of `way`: what stands in the way, then the card, then whatever `bot` does.
fn play(card: &Arc<CardDefinition>, cast: bool, way: Way) -> Result<usize, String> {
    let Some(mut driver) = table(card, cast, way) else {
        return Ok(0);
    };
    let mut bot = RandomBot::new(23, 1);
    if !settle(&mut driver, &mut bot)? {
        return Ok(0);
    }
    if driver.begin_activation("Plain Hindrance").is_ok() {
        if way == Way::Left {
            let third = vec![Target::Player(PlayerId(2))];
            let targets = Answer::ChooseTargets(TargetChoice::Targets(third));
            match driver.answer(targets) {
                // The card itself keeps its player from being a target.
                Err(ScriptError::Engine(_)) => return Ok(0),
                given => given.map_err(|wrong| wrong.to_string())?,
            };
        }
        settle(&mut driver, &mut bot)?;
    }
    if (cast || !is_permanent(card))
        && let Some(own) = driver
            .state()
            .zone(Zone::Hand(PlayerId(0)))
            .first()
            .copied()
    {
        let action = if card.is_type(CardType::Land) {
            PriorityAction::PlayLand(own)
        } else {
            PriorityAction::CastSpell(own)
        };
        if let Err(ScriptError::Invariant(broken)) = driver.answer(Answer::Priority(action)) {
            return Err(broken.to_string());
        }
        settle(&mut driver, &mut bot)?;
    }
    let mut answers = 0;
    // The owner leaves once something of the card is under way: while an ability waits or a question is open.
    let busy = |driver: &Driver| {
        !driver.state().stack().is_empty()
            || (driver.decision())
                .is_ok_and(|asked| !matches!(asked.kind, DecisionKind::Priority(_)))
    };
    let mut leaves = way == Way::Left;
    while answers < ANSWERS && answer(&mut driver, &mut bot, true)? {
        answers += 1;
        if leaves && (answers > 12 && busy(&driver) || answers > 30) {
            leaves = false;
            match driver.concede(PlayerId(2)) {
                Err(ScriptError::Invariant(broken)) => return Err(broken.to_string()),
                Err(_) => return Ok(answers),
                Ok(_) => {}
            }
            // A game that ends with them has nothing left to clear.
            if driver.state().result().is_none() {
                remains(&driver)?;
            }
        }
    }
    Ok(answers)
}

#[rstest]
fn a_card_says_what_happened(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
    #[values(true, false)] cast: bool,
    #[values(Way::Kept, Way::Crossed, Way::Left)] way: Way,
) {
    let at = tens * 6 + ones;
    assert!(at < PARTS);
    let cards = part(at);
    let (mut games, mut answers) = (0_usize, 0_usize);
    let mut found = Vec::new();
    for card in &cards {
        if !cast && !is_permanent(card) {
            continue;
        }
        match play(card, cast, way) {
            Ok(given) => {
                games += usize::from(given > 0);
                answers += given;
            }
            Err(wrong) => found.push(format!("{}\t{cast}\t{way:?}\t{wrong}", card.name)),
        }
    }
    println!("happened {at} {cast} {way:?}: {games} games, {answers} answers");
    report(&format!("happened.{cast}.{way:?}"), at, cards.len(), &found);
}
