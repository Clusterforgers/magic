//! Goal: no effect takes the memory of the server: tokens doubled past what a battlefield may hold, and cards, mana and copies multiplied past what one effect may do, are left to the table before anything is made, at any number of doublers and seats, while the same effect under the bound is done whole; either way the game goes on and its log replays.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::card::CardType;
use mtg_engine::bound::{MAX_AT_ONCE, MAX_PERMANENTS};
use mtg_engine::choose::TargetChoice;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, replay};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::cards::free_creature;
use mtg_testkit::corpus::card;
use mtg_testkit::{Driver, Scenario, ready};
use rstest::rstest;

/// A permanent that taps for `effects`, on `targets`.
fn device(effects: &str, targets: &str) -> Arc<CardDefinition> {
    let ability = format!(r#"{{"Activated":{{"cost":["Tap"],{targets}"effects":[{effects}]}}}}"#);
    let card = CardDefinition::new("Device").with_type(CardType::Artifact);
    Arc::new(card.with_rules(serde_json::from_str(&ability).unwrap()))
}

/// Uses the first device seat 0 may use and answers until the stack is empty again; the events of it all.
fn used(engine: &mut Engine) -> Vec<Event> {
    let from = engine.events().len();
    let mut activated = false;
    for _ in 0..400 {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        let done = activated && engine.state().zone(Zone::Stack).is_empty();
        let answer = match &decision.kind {
            DecisionKind::Priority(_) if done => break,
            DecisionKind::Priority(options) if !activated => {
                activated = true;
                let device = |id| engine.state().object(id).unwrap().card().name == "Device";
                let ability = options.abilities.iter().find(|a| device(a.object));
                Answer::Priority(PriorityAction::Activate(*ability.expect("a device")))
            }
            DecisionKind::ChooseTargets(options) => {
                Answer::ChooseTargets(TargetChoice::Targets(vec![options.legal[0]]))
            }
            _ => Driver::passive_answer(&decision),
        };
        apply_answer(engine, &decision, answer).unwrap();
    }
    assert_eq!(engine.state().zone(Zone::Stack).len(), 0);
    engine.events()[from..].to_vec()
}

fn left(events: &[Event]) -> usize {
    let left = |event: &&Event| matches!(event, Event::AbilityLeftToTable { .. });
    events.iter().filter(left).count()
}

fn replays(engine: &Engine) {
    let replayed = replay(engine.setup(), engine.events()).unwrap();
    assert_eq!(replayed.state_hash(), engine.state_hash());
    assert!(engine.state().result().is_none());
}

const TOKEN: &str = r#"{"CreateToken":{"token":{"Custom":{"name":"Goblin","colors":["Red"],"types":["Creature"],"subtypes":["Goblin"],"power":1,"toughness":1}},"count":1}}"#;

#[rstest]
fn tokens_past_the_bound_are_left_to_the_table(
    #[values(0, 5, 8, 15, 20, 40, 63, 64, 70)] doublers: u32,
    #[values(2, 4)] seats: usize,
) {
    let doubler = card("Parallel Lives").unwrap();
    let own = std::iter::once(ready(device(TOKEN, "")))
        .chain((0..doublers).map(|_| ready(Arc::clone(&doubler))));
    let table = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .battlefield(0, own);
    let mut engine = table.build().unwrap();
    let before = engine.state().zone(Zone::Battlefield).len();
    let events = used(&mut engine);
    let made = engine.state().zone(Zone::Battlefield).len() - before;
    match 2usize.checked_pow(doublers) {
        Some(tokens) if before + tokens <= MAX_PERMANENTS => {
            assert_eq!((made, left(&events)), (tokens, 0));
        }
        _ => assert_eq!((made, left(&events)), (0, 1)),
    }
    replays(&engine);
}

/// Each blink has Preston copy a token doubler and every doubler there double the copies: 2, then 2 to the 6th, then
/// more than any memory.
#[rstest]
fn copies_of_doublers_that_double_themselves_stop_at_the_bound(#[values(2, 3)] seats: usize) {
    let blink = || {
        device(
            r#"{"Exile":{"what":{"Target":0},"as":"exiled"}},{"Move":{"what":{"Bound":"exiled"},"to":{"Battlefield":{}}}}"#,
            r#""targets":[{"what":{"Object":[{"Type":"Creature"},{"Not":"Token"},{"Not":{"Supertype":"Legendary"}}]}}],"#,
        )
    };
    let sunborn = || ready(card("Exalted Sunborn").unwrap());
    let mut own = vec![
        ready(card("Preston, the Vanisher").unwrap()),
        sunborn(),
        sunborn(),
    ];
    own.extend((0..3).map(|_| ready(blink())));
    let table = Scenario::new(seats)
        .at(5, 0, Step::Main1)
        .battlefield(0, own);
    let mut engine = table.build().unwrap();
    let mut made = Vec::new();
    for _ in 0..3 {
        let before = engine.state().zone(Zone::Battlefield).len();
        let events = used(&mut engine);
        made.push((
            engine.state().zone(Zone::Battlefield).len() - before,
            left(&events),
        ));
    }
    assert_eq!(made, [(4, 0), (64, 0), (0, 1)]);
    replays(&engine);
}

/// What no table does a million times is not begun; the player who would draw a million cards draws out.
#[rstest]
#[case::draws(r#"{"Draw":{"count":1000000}}"#, 0)]
#[case::dice(r#"{"RollDice":{"sides":20,"count":1000000,"results":[]}}"#, 1)]
fn a_million_times_is_more_than_an_effect_does(#[case] effect: &str, #[case] refused: usize) {
    let table = Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![free_creature("Card", 1, 1); 30])
        .battlefield(0, [ready(device(effect, ""))]);
    let mut engine = table.build().unwrap();
    let events = used(&mut engine);
    assert!(events.len() < MAX_AT_ONCE + 100, "{} events", events.len());
    assert_eq!(left(&events), refused);
    let replayed = replay(engine.setup(), engine.events()).unwrap();
    assert_eq!(replayed.state_hash(), engine.state_hash());
}

/// Tokens that each ask something of every creature that comes put more triggers on the stack than one resolution has steps,
/// and the pass that led there is taken all the same.
#[rstest]
fn ten_thousand_triggers_go_on_the_stack_in_one_answer(
    #[values((20, 30), (110, 100))] (watchers, coming): (usize, usize),
) {
    let ability: mtg_cards::ability::Ability = serde_json::from_str(
        r#"{"Triggered":{"when":{"ZoneChange":{"what":["Other",{"Type":"Creature"}],"to":"Battlefield"}},"effects":[{"GainLife":{"amount":1}}]}}"#,
    )
    .unwrap();
    let watcher = CardDefinition::new("Watcher").with_type(CardType::Enchantment);
    let watcher = Arc::new(watcher.with_rules(ability));
    let crowd = TOKEN.replace(r#""count":1"#, &format!(r#""count":{coming}"#));
    let own = std::iter::once(ready(device(&crowd, "")))
        .chain((0..watchers).map(|_| ready(Arc::clone(&watcher))));
    let table = Scenario::new(2).at(5, 0, Step::Main1).battlefield(0, own);
    let mut engine = table.build().unwrap();
    for _ in 0..40 {
        let decision = engine.decision().cloned().unwrap();
        let waits = engine.state().zone(Zone::Stack).len();
        if waits >= watchers * coming {
            return replays(&engine);
        }
        let answer = match &decision.kind {
            DecisionKind::Priority(options) if waits == 0 => {
                let ability = *options.abilities.first().expect("the device");
                Answer::Priority(PriorityAction::Activate(ability))
            }
            _ => Driver::passive_answer(&decision),
        };
        apply_answer(&mut engine, &decision, answer).unwrap();
    }
    panic!("the triggers never came");
}
