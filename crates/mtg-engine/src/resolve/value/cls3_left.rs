//! Goal: a fact about a permanent reads the same while it is on the battlefield and from its snapshot right after it and
//! everything around it has left (CR 608.2h), for every fact a permanent can have alone (its characteristics, status,
//! counters, what is attached to it, what happened to it this turn), over permanents that have the fact and that do not.
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::refs::Selector;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Subtype};

use mtg_core::ids::{ObjectId, PlayerId};
use rstest::rstest;

use super::Scope;
use crate::events::{Event, ZoneCause};
use crate::fixtures::{creature, setup};
use crate::fold::apply_event;
use crate::setup::PresetPermanent;
use crate::snapshot::{Snapshot, snapshot};
use crate::state::GameState;
use crate::zones::Zone;

fn attachment(name: &str, kind: CardType, subtype: &str) -> Arc<CardDefinition> {
    let mut card = CardDefinition::new(name).with_type(kind);
    card.subtypes.push(Subtype(subtype.to_owned()));
    Arc::new(card)
}

fn ruled(name: &str, json: &str) -> Arc<CardDefinition> {
    let mut card = (*creature(name, 3, 4))
        .clone()
        .with_rules(serde_json::from_str::<Ability>(json).unwrap());
    card.subtypes.push(Subtype("Bird".to_owned()));
    Arc::new(card)
}

/// Permanents that differ in what they are, what they carry and what happened to them.
fn game() -> GameState {
    let mut table = setup(vec![Vec::new(); 2], vec![Vec::new(); 2]);
    let place = |card| PresetPermanent::new(card);
    let mut tapped = place(creature("Tapped", 2, 2));
    tapped.tapped = true;
    let mut grown = place(creature("Grown", 1, 1));
    grown.counters.push((CounterKind::PlusOnePlusOne, 2));
    let mut hurt = place(creature("Hurt", 2, 5));
    hurt.damage = 2;
    let mut sword = place(attachment("Sword", CardType::Artifact, "Equipment"));
    sword.attached_to = Some((0, 4));
    let mut veil = place(attachment("Veil", CardType::Enchantment, "Aura"));
    veil.attached_to = Some((0, 5));
    table.players[0].battlefield = vec![
        place(creature("Plain", 2, 2)),
        tapped,
        grown,
        hurt,
        place(creature("Equipped", 2, 2)),
        place(creature("Enchanted", 2, 2)),
        place(ruled("Flier", r#"{"Keyword":"Flying"}"#)),
        sword,
        veil,
    ];
    table.players[1].battlefield = vec![place(creature("Theirs", 2, 2))];
    GameState::from_setup(&table).unwrap()
}

fn named(state: &GameState, name: &str) -> ObjectId {
    state
        .objects()
        .find(|object| object.card().name == name)
        .unwrap()
        .id()
}

#[rstest]
fn a_fact_is_the_same_live_and_right_after_everything_has_left(
    #[values(
        r#"[{"Type":"Creature"}]"#,
        r#"[{"Subtype":"Bird"}]"#,
        r#"["Colorless"]"#,
        r#"["Token"]"#,
        r#"["Tapped"]"#,
        r#"["Untapped"]"#,
        r#"["Modified"]"#,
        r#"["HasAnyCounter"]"#,
        r#"[{"HasCounter":"+1/+1"}]"#,
        r#"[{"HasKeyword":"Flying"}]"#,
        r#"[{"HasAttached":[]}]"#,
        r#"[{"HasAttached":[{"Subtype":"Equipment"}]}]"#,
        r#"[{"HasAttached":[{"Subtype":"Aura"},{"ControlledBy":"You"}]}]"#,
        r#"[{"ControlledBy":"You"}]"#,
        r#"[{"OwnedBy":"You"}]"#,
        r#"["EnteredThisTurn"]"#,
        r#"["SummoningSick"]"#,
        r#"["Attacking"]"#,
        r#"["Blocking"]"#,
        r#"["FaceDown"]"#,
        r#"["Transformed"]"#,
        r#"["Suspected"]"#,
        r#"["Monstrous"]"#,
        r#"["Renowned"]"#,
        r#"["Stickered"]"#,
        r#"["Goaded"]"#,
        r#"["Paired"]"#,
        r#"["Commander"]"#,
        r#"["HasName"]"#,
        r#"["DoubleFaced"]"#,
        r#"["RingBearer"]"#,
        r#"[{"HasAbility":"Any"}]"#,
        r#"[{"Named":"Plain"}]"#,
        r#"[{"Compare":{"stat":"Power","op":"Ge","to":3}}]"#,
        r#"[{"Compare":{"stat":"Toughness","op":"Le","to":2}}]"#,
        r#"[{"Compare":{"stat":"ManaValue","op":"Eq","to":0}}]"#
    )]
    fact: &str,
) {
    let selector: Selector = serde_json::from_str(fact).unwrap();
    let mut state = game();
    let source = state.object(named(&state, "Plain")).unwrap().reference();
    let ids: Vec<ObjectId> = state.zone(Zone::Battlefield).to_vec();
    let scope = Scope::announcing(&state, PlayerId(0), source);
    let live: Vec<bool> = ids
        .iter()
        .map(|id| {
            let object = state.object(*id).unwrap().reference();
            scope.selects(&selector, object).unwrap()
        })
        .collect();
    let shots: Vec<Snapshot> = ids
        .iter()
        .map(|id| snapshot(&state, *id).unwrap())
        .collect();
    for id in &ids {
        let owner = state.object(*id).unwrap().owner();
        let moved = Event::ZoneChanged {
            object: *id,
            from: Zone::Battlefield,
            to: Zone::Graveyard(owner),
            cause: ZoneCause::Destroyed,
        };
        apply_event(&mut state, &moved).unwrap();
    }
    let scope = Scope {
        snapshots: shots.iter().collect(),
        ..Scope::announcing(&state, PlayerId(0), source)
    };
    for (shot, live) in shots.iter().zip(live) {
        let name = &state.object(shot.id).unwrap().card().name;
        let left = scope.selects(&selector, shot.reference()).unwrap();
        assert_eq!(left, live, "{fact} of {name}");
    }
}
