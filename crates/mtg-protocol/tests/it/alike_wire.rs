//! Goal: objects alike cross the wire once: whatever tokens a move makes, a batch and a snapshot read back as they were sent, only an object that equals an earlier one in all but its id is written short, and hundreds of tokens alike cost a message a small part of what as many different ones do.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::Target;
use mtg_engine::counters::CountersChanged;
use mtg_engine::object::ObjectRef;
use mtg_engine::tokens::TokenCreated;
use mtg_engine::{Engine, Event, GameState};
use mtg_protocol::{EventBatch, StateView, project_events};
use mtg_testkit::fuzz_setup;
use rstest::rstest;
use serde_json::Value;

const ME: PlayerId = PlayerId(0);
const FOE: PlayerId = PlayerId(1);

/// What a token is: its name, its power, who has it, whether it is tapped and whether it has a counter.
type Made = (&'static str, i32, PlayerId, bool, bool);

const GOBLIN: Made = ("Goblin", 1, ME, false, false);

fn game() -> GameState {
    Engine::new(fuzz_setup(2, 5)).unwrap().state().clone()
}

/// The events that make the tokens and put their counters on them.
fn events(before: &GameState, tokens: &[Made]) -> Vec<Event> {
    let ids = before.next_object().get()..;
    let made = ids
        .zip(tokens)
        .map(|(id, (name, power, controller, tapped, _))| {
            let definition = CardDefinition::new(*name)
                .with_type(CardType::Creature)
                .with_subtype(*name)
                .with_power_toughness(*power, 1);
            Event::TokenCreated(TokenCreated {
                object: ObjectId(id),
                copy_of: None,
                back_up: false,
                controller: *controller,
                name: (*name).to_owned(),
                tapped: *tapped,
                attacking: None,
                blocking: None,
                definition: Arc::new(definition),
            })
        });
    let ids = before.next_object().get()..;
    let marked = ids.zip(tokens).filter(|(_, made)| made.4).map(|(id, _)| {
        Event::CountersChanged(CountersChanged {
            on: Target::Object(ObjectRef {
                id: ObjectId(id),
                counter: 0,
            }),
            counter: CounterKind::PlusOnePlusOne,
            delta: 1,
        })
    });
    made.chain(marked).collect()
}

fn batch(tokens: &[Made]) -> EventBatch {
    let before = game();
    let events = events(&before, tokens);
    project_events(&before, &events, &[ME], 7)
        .unwrap()
        .remove(0)
}

/// How many of the objects of a message are written short.
fn short(sent: &Value) -> usize {
    let objects = sent["objects"].as_array().unwrap();
    objects
        .iter()
        .filter(|one| one.get("like").is_some())
        .count()
}

#[rstest]
#[case::all_alike(&[GOBLIN; 5], 4)]
#[case::one(&[GOBLIN], 0)]
#[case::another_seat(&[GOBLIN, ("Goblin", 1, FOE, false, false)], 0)]
#[case::another_name(&[GOBLIN, ("Kobold", 1, ME, false, false)], 0)]
#[case::another_size(&[GOBLIN, ("Goblin", 2, ME, false, false)], 0)]
#[case::one_tapped(&[GOBLIN, ("Goblin", 1, ME, true, false), GOBLIN], 1)]
#[case::one_with_a_counter(&[GOBLIN, ("Goblin", 1, ME, false, true), GOBLIN], 1)]
#[case::two_kinds_in_turn(&[GOBLIN, ("Goblin", 1, ME, true, false), GOBLIN, ("Goblin", 1, ME, true, false)], 2)]
fn what_is_sent_short_reads_back_whole(#[case] tokens: &[Made], #[case] alike: usize) {
    let batch = batch(tokens);
    assert_eq!(batch.objects.len(), tokens.len());
    let sent = serde_json::to_value(&batch).unwrap();
    assert_eq!(short(&sent), alike);
    assert_eq!(serde_json::from_value::<EventBatch>(sent).unwrap(), batch);
}

#[test]
fn a_snapshot_reads_back_as_it_was_and_shrinks_with_the_tokens_alike() {
    let mut state = game();
    for event in events(&state.clone(), &[GOBLIN; 200]) {
        mtg_engine::fold::apply_event(&mut state, &event).unwrap();
    }
    let view = StateView::for_player(&state, ME);
    let text = serde_json::to_string(&view).unwrap();
    assert_eq!(serde_json::from_str::<StateView>(&text).unwrap(), view);
    assert!(short(&serde_json::from_str(&text).unwrap()) >= 199);
}

#[test]
fn hundreds_of_tokens_alike_cost_little_more_than_a_few() {
    let bytes = |tokens: &[Made]| serde_json::to_vec(&batch(tokens)).unwrap().len();
    let (few, many) = (bytes(&[GOBLIN; 2]), bytes(&[GOBLIN; 302]));
    let each = (many - few) / 300;
    println!("{few} bytes for 2, {many} for 302: {each} each");
    assert!(each < 200, "{each} bytes for each token alike");
}

#[test]
fn an_object_like_none_before_it_is_refused() {
    let mut sent = serde_json::to_value(batch(&[GOBLIN; 2])).unwrap();
    sent["objects"][1]["like"] = Value::from(1_000_000);
    assert!(serde_json::from_value::<EventBatch>(sent).is_err());
}
