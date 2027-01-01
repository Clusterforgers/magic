//! Goal: an engine answer and a pass for a seat make no more allocations than the Profile of `docs/performance.md` holds
//! them to: the first answers of a seeded four-seat bot game of fixed synthetic decks, which no corpus card changes, each
//! counted as the engine applies it. On boards of many permanents alike one more of them adds no more than its bound to an
//! answer over a hoard of mana sources, to a move that makes tokens, to one that destroys creatures and to each trigger of a crowd. dhat counts the
//! whole process, so this family is a binary of its own with this one test (`docs/testing.md`).

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_core::house::HouseRules;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::DecisionKind;
use mtg_engine::decision::{Answer, PriorityAction};
use mtg_engine::format::Normal;
use mtg_engine::rng::GameRng;
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, GameSetup};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::cards::free_creature;
use mtg_testkit::crowd::Crowd;
use mtg_testkit::decks::{keyword_deck, random_deck, spell_deck, trigger_deck};
use mtg_testkit::harness::{PlayOptions, bots_for};
use mtg_testkit::scenario::{Scenario, ready};

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

/// Seats at the table.
const SEATS: usize = 4;

/// The answers counted: the first turns of the game, few enough for dhat, which records where each allocation is made.
const ANSWERS: u64 = 600;

/// The most allocations an answer may make on average.
const PER_ANSWER: u64 = 140;

/// The most allocations a priority pass may make on average.
const PER_PASS: u64 = 135;

/// The seed of the game and of its decks.
const SEED: u64 = 0;

/// The table: one seat each with the synthetic trigger, spell, keyword and plain decks of `mtg-testkit`, built from
/// `SEED` alone, so the count moves only with the engine.
fn table() -> GameSetup {
    let builders: [fn(&mut GameRng) -> Vec<_>; SEATS] =
        [trigger_deck, spell_deck, keyword_deck, random_deck];
    let decks = (0u64..)
        .zip(builders)
        .map(|(seat, deck)| deck(&mut GameRng::substream(SEED, 9_000 + seat)))
        .collect();
    // The game the bounds were measured on: no hand of it is mulliganed for free.
    let house = HouseRules {
        free_mulligans: Some(0),
        ..HouseRules::default()
    };
    GameSetup::new(Arc::new(Normal), SEED, decks).with_house_rules(house)
}

/// The most allocations one more source of a hoard of mana may add to an answer; a debug build also works out each source
/// alone, beside those alike.
const PER_SOURCE: u64 = 22;

/// The most allocations one more token may add to the answers that make many.
const PER_TOKEN: u64 = 55;

/// The most allocations one more creature may add to the answers that destroy them all.
const PER_DEATH: u64 = 8;

/// The most allocations one more permanent alike may add to each trigger of a crowd, over the three answers that resolve it.
const PER_TRIGGER: u64 = 42;

/// A small and a greater crowd whose triggers are all played.
const CROWDS: (u64, u64) = (15, 45);

/// Few and many permanents alike: what one more costs is judged between them, where each cost of the board itself is out.
const FEW: u64 = 40;
const MANY: u64 = 240;

/// The first seat's device, whose one ability is free and does `effect`.
fn device(effect: &str) -> Arc<CardDefinition> {
    let ability = format!(r#"{{"Activated":{{"cost":["Tap"],"effects":[{effect}]}}}}"#);
    let card = CardDefinition::new("Device").with_type(CardType::Artifact);
    Arc::new(card.with_rules(serde_json::from_str(&ability).unwrap()))
}

/// The allocations of every answer until the device's ability has resolved, and how many answers those were. The first
/// seat has the device and `count` of `alike`.
fn used(device: Arc<CardDefinition>, alike: &Arc<CardDefinition>, count: u64) -> (u64, u64) {
    let own = (0..count).map(|_| ready(Arc::clone(alike)));
    let setup = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .battlefield(0, std::iter::once(ready(device)).chain(own))
        .battlefield(1, vec![ready(free_creature("Watcher", 2, 2)); 3])
        .setup()
        .unwrap();
    let mut engine = Engine::new(setup).unwrap();
    let (mut made, mut answers, mut activated) = (0, 0, false);
    loop {
        let decision = engine.decision().cloned().unwrap();
        let DecisionKind::Priority(options) = &decision.kind else {
            panic!("asked {:?}", decision.kind);
        };
        let state = engine.state();
        if activated && state.zone(Zone::Stack).is_empty() {
            return (made, answers);
        }
        let of_device = |id| state.object(id).is_some_and(|o| o.card().name == "Device");
        let first = decision.player == PlayerId::from_index(0) && !activated;
        let ability = options
            .abilities
            .iter()
            .find(|a| first && of_device(a.object));
        activated |= ability.is_some();
        let action = ability.map_or(PriorityAction::Pass, |a| PriorityAction::Activate(*a));
        assert!(activated, "the device is not offered");
        let before = dhat::HeapStats::get().total_blocks;
        apply_answer(&mut engine, &decision, Answer::Priority(action)).unwrap();
        made += dhat::HeapStats::get().total_blocks - before;
        answers += 1;
    }
}

/// What `blocks` counts more over the answers that put the triggers of `count` tokens on the stack and resolve them.
fn triggers_of(count: u64, blocks: fn() -> u64) -> u64 {
    let crowd = Crowd::Triggers;
    let mut engine = Engine::new(crowd.setup(usize::try_from(count).unwrap()).unwrap()).unwrap();
    let (mut made, mut given) = (0, 0);
    while !crowd.is_over(&engine, given) {
        let decision = engine.decision().cloned().unwrap();
        let answer = crowd.answer(&engine, &decision);
        let before = blocks();
        apply_answer(&mut engine, &decision, answer).unwrap();
        made += blocks() - before;
        given += 1;
    }
    made
}

/// What one more permanent alike adds on the boards of many.
fn assert_permanents_alike_stay_within_their_allocations() {
    const TREASURE: &str = r#"{"Activated":{"cost":["Tap","SacrificeSelf"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#;
    const GAIN: &str = r#"{"GainLife":{"who":"You","amount":1}}"#;
    const WRATH: &str = r#"{"Destroy":{"what":{"Each":[{"Type":"Creature"}]}}}"#;
    let tokens = |count: u64| {
        let token = r#"{"Custom":{"name":"Goblin","colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}}"#;
        format!(r#"{{"CreateToken":{{"token":{token},"count":{count}}}}}"#)
    };
    let treasure = CardDefinition::new("Treasure").with_type(CardType::Artifact);
    let treasure = Arc::new(treasure.with_rules(serde_json::from_str(TREASURE).unwrap()));
    let goblin = free_creature("Goblin", 1, 1);
    let more = MANY - FEW;

    let hoard = |count| {
        let (made, answers) = used(device(GAIN), &treasure, count);
        made / answers
    };
    let source = (hoard(MANY) - hoard(FEW)).div_ceil(more);
    let makes = |count: u64| used(device(&tokens(count)), &goblin, 1).0;
    let token = (makes(MANY) - makes(FEW)).div_ceil(more);
    let dies = |count| used(device(WRATH), &goblin, count).0;
    let death = (dies(MANY) - dies(FEW)).div_ceil(more);
    // A trigger of each costs the same however many wait, but for what each permanent adds to it.
    let blocks = || dhat::HeapStats::get().total_blocks;
    let each = |count: u64| triggers_of(count, blocks) / count;
    let more = CROWDS.1 - CROWDS.0;
    let trigger = each(CROWDS.1).saturating_sub(each(CROWDS.0)).div_ceil(more);
    println!("one more: {trigger} allocations to a trigger");
    assert!(
        trigger <= PER_TRIGGER,
        "a permanent alike adds {trigger} to each trigger"
    );
    println!("one more: a source {source}, a token {token}, a death {death} allocations");
    assert!(
        source <= PER_SOURCE,
        "a source alike adds {source} to an answer"
    );
    assert!(token <= PER_TOKEN, "a token alike adds {token}");
    assert!(
        death <= PER_DEATH,
        "a creature alike that dies adds {death}"
    );
}

#[test]
fn an_answer_and_a_pass_stay_within_their_allocations() {
    let setup = table();
    let mut bots = bots_for(SEATS, SEED, PlayOptions::default());
    let mut engine = Engine::new(setup).unwrap();
    // Reads what the words of a trigger are made from, which dhat would take minutes to follow.
    triggers_of(CROWDS.0, || 0);
    let _profiler = dhat::Profiler::builder().testing().build();
    assert_permanents_alike_stay_within_their_allocations();
    let pass = Answer::Priority(PriorityAction::Pass);
    let (mut answers, mut made, mut passes, mut passing) = (0u64, 0u64, 0u64, 0u64);
    while answers < ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let answer = bots[decision.player.index()].choose_in(&decision, engine.state());
        let declines = answer == pass;
        let before = dhat::HeapStats::get().total_blocks;
        apply_answer(&mut engine, &decision, answer).unwrap();
        let blocks = dhat::HeapStats::get().total_blocks - before;
        answers += 1;
        made += blocks;
        if declines {
            passes += 1;
            passing += blocks;
        }
    }
    assert!(passes > 0, "no seat passed in {answers} answers");
    let (per_answer, per_pass) = (made / answers, passing / passes);
    println!("{answers} answers: {per_answer} allocations each; {passes} passes: {per_pass} each");
    assert!(
        per_answer <= PER_ANSWER,
        "an answer makes {per_answer} allocations on average, more than {PER_ANSWER}"
    );
    assert!(
        per_pass <= PER_PASS,
        "a pass makes {per_pass} allocations on average, more than {PER_PASS}"
    );
}
