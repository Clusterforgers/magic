//! What a card's own rules speak of, put into the libraries of its games: the types, supertypes, keywords and counters it
//! names stand on other cards there, so that a step looking for an Equipment or a legendary creature has one to find.

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_core::card::{CardType, LAND_TYPES, Subtype, Supertype};
use mtg_core::color::Color;
use serde_json::{Value, json};

use crate::cards::{cost, land, walker};

/// Creature types given to creatures of the library at most: a card that lists more (a party, "of any of these") finds
/// enough among them.
const MOST_KINDS: usize = 6;

/// Creatures of the library that give way to the other cards at most: the rest still attack, block and are targeted.
const MOST_SWAPPED: usize = 8;

/// Copies of each such card.
const EACH: usize = 2;

/// The words of a card's rules that name what another card has to be.
#[derive(Debug, Default)]
struct Words {
    creature_types: BTreeSet<String>,
    other_types: BTreeSet<String>,
    supertypes: BTreeSet<Supertype>,
    keywords: Vec<Keyword>,
    counters: Vec<Value>,
    types: BTreeSet<CardType>,
    /// A nonbasic land is told from a basic one.
    nonbasic: bool,
}

impl Words {
    /// The words `card` filters other cards by.
    fn of(card: &CardDefinition) -> Self {
        let mut words = Words::default();
        for face in card.each_face() {
            for ability in &face.rules {
                if let Ok(rules) = serde_json::to_value(ability) {
                    words.read(&rules);
                }
            }
        }
        words
    }

    fn read(&mut self, value: &Value) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| self.read(item)),
            Value::Object(map) => {
                for (key, inner) in map {
                    self.word(key, inner);
                    self.read(inner);
                }
            }
            _ => {}
        }
    }

    fn word(&mut self, key: &str, named: &Value) {
        match key {
            "Subtype" => {
                if let Some(name) = named.as_str() {
                    let kinds = if Subtype(name.to_owned()).is_creature_type() {
                        &mut self.creature_types
                    } else {
                        &mut self.other_types
                    };
                    kinds.insert(name.to_owned());
                }
            }
            "Supertype" => {
                if let Ok(supertype) = serde_json::from_value(named.clone()) {
                    self.nonbasic |= supertype == Supertype::Basic;
                    self.supertypes.insert(supertype);
                }
            }
            "HasKeyword" if named.is_string() => {
                if let Ok(keyword) = serde_json::from_value(named.clone())
                    && !self.keywords.contains(&keyword)
                {
                    self.keywords.push(keyword);
                }
            }
            // A type to share: one is enough.
            "SharesSubtype" => {
                self.creature_types.insert("Soldier".to_owned());
            }
            "HasCounter" if !self.counters.contains(named) => self.counters.push(named.clone()),
            "Type" => {
                if let Ok(kind) = serde_json::from_value(named.clone()) {
                    self.types.insert(kind);
                }
            }
            _ => {}
        }
    }
}

/// The definition with the rules `text` when they read as an ability.
fn with(card: CardDefinition, text: Value) -> CardDefinition {
    match serde_json::from_value::<Ability>(text) {
        Ok(rules) => card.with_rules(rules),
        Err(_) => card,
    }
}

/// A land that is no basic land, with the land type `kind` when one is given, for mana of `color`.
fn odd_land(kind: Option<&str>, color: Color) -> CardDefinition {
    let name = format!("Smoke {} Land", kind.unwrap_or("Nonbasic"));
    let card = CardDefinition::new(name).with_type(CardType::Land);
    let card = kind.map_or(card.clone(), |kind| card.with_subtype(kind));
    with(
        card,
        json!({"Activated": {"cost": ["Tap"], "effects": [{"AddMana": {"mana": {"Fixed": [color]}}}]}}),
    )
}

/// The land `kind` names: the basic land of that type, or one that is no basic land.
fn land_of(kind: &str, color: Color) -> Arc<CardDefinition> {
    let basic = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    match basic.iter().position(|name| *name == kind) {
        Some(at) => land(Color::ALL[at]),
        None => Arc::new(odd_land(Some(kind), color)),
    }
}

/// A permanent for one or two mana with the subtype `kind`, which is no creature type and no land type.
fn permanent_of(kind: &str) -> Option<Arc<CardDefinition>> {
    let subtype = Subtype(kind.to_owned());
    let name = format!("Smoke {kind}");
    let base = |ty| {
        CardDefinition::new(name.clone())
            .with_type(ty)
            .with_subtype(kind)
            .with_mana_cost(cost(1, &[]))
    };
    let made = match kind {
        "Equipment" => with(
            with(
                base(CardType::Artifact),
                json!({"Static": {"affected": "Attached", "mods": [{"ModifyPT": {"power": 1, "toughness": 1}}]}}),
            ),
            json!({"Keyword": {"Equip": "{1}"}}),
        ),
        "Vehicle" => with(
            base(CardType::Artifact).with_power_toughness(3, 3),
            json!({"Keyword": {"Crew": 1}}),
        ),
        "Aura" => with(
            with(
                base(CardType::Enchantment),
                json!({"Keyword": {"Enchant": [{"Type": "Creature"}]}}),
            ),
            json!({"Static": {"affected": "Attached", "mods": [{"ModifyPT": {"power": 1, "toughness": 1}}]}}),
        ),
        _ if subtype.is_artifact_type() => base(CardType::Artifact),
        _ if subtype.is_enchantment_type() => base(CardType::Enchantment),
        _ if subtype.is_planeswalker_type() => planeswalker(&name).with_subtype(kind),
        _ => return None,
    };
    Some(Arc::new(made))
}

/// A planeswalker for two mana that can add a loyalty counter to itself and gain its player a life.
fn planeswalker(name: &str) -> CardDefinition {
    let card = CardDefinition::clone(&walker(name, 2));
    with(
        card,
        json!({"Loyalty": {"cost": {"Plus": 1}, "effects": [{"GainLife": {"amount": 1}}]}}),
    )
}

/// The cards beside creatures and lands that `words` ask for.
fn others(words: &Words) -> Vec<Arc<CardDefinition>> {
    let mut cards: Vec<Arc<CardDefinition>> = words
        .other_types
        .iter()
        .filter(|kind| !LAND_TYPES.contains(&kind.as_str()))
        .filter_map(|kind| permanent_of(kind))
        .collect();
    let walks = |card: &Arc<CardDefinition>| card.types.contains(&CardType::Planeswalker);
    if words.types.contains(&CardType::Planeswalker) && !cards.iter().any(walks) {
        cards.push(Arc::new(planeswalker("Smoke Planeswalker")));
    }
    for kind in [CardType::Instant, CardType::Sorcery] {
        if words.types.contains(&kind) {
            let card = CardDefinition::new(format!("Smoke {kind:?}"))
                .with_type(kind)
                .with_mana_cost(cost(1, &[]));
            let life = json!({"Spell": {"effects": [{"GainLife": {"amount": 1}}]}});
            cards.push(Arc::new(with(card, life)));
        }
    }
    cards
}

/// Gives the lands and the creatures of a library, both of which any card finds there, what the rules of `card` ask for:
/// every second creature has the creature types they name, the others in turn are legendary, snow, have a keyword or a
/// counter, and lands and creatures give way to cards of the other types. A card whose rules name nothing keeps the
/// library as it is.
pub(super) fn furnish(
    card: &CardDefinition,
    lands: &mut [Arc<CardDefinition>],
    creatures: &mut [Arc<CardDefinition>],
) {
    let words = Words::of(card);
    let kinds: Vec<&String> = words.creature_types.iter().take(MOST_KINDS).collect();
    for creature in creatures.iter_mut().step_by(2) {
        for kind in &kinds {
            Arc::make_mut(creature)
                .subtypes
                .push(Subtype((*kind).clone()));
        }
    }
    let mut marks: Vec<Box<dyn Fn(CardDefinition) -> CardDefinition + '_>> = Vec::new();
    for supertype in words.supertypes.iter().copied() {
        if matches!(supertype, Supertype::Legendary | Supertype::Snow) {
            marks.push(Box::new(move |card| card.with_supertype(supertype)));
        }
    }
    for keyword in &words.keywords {
        marks.push(Box::new(move |card| {
            card.with_rules(Ability::Keyword(keyword.clone()))
        }));
    }
    for counter in &words.counters {
        marks.push(Box::new(move |card| {
            let enters = json!({"ZoneChange": {"what": ["This"], "to": "Battlefield"}});
            let put = json!({"PutCounters": {"on": "This", "counter": counter}});
            with(
                card,
                json!({"Triggered": {"when": enters, "effects": [put]}}),
            )
        }));
    }
    let odd = creatures.iter_mut().skip(1).step_by(2);
    for (creature, mark) in odd.zip(marks.iter().cycle()) {
        *creature = Arc::new(mark(CardDefinition::clone(creature)));
    }
    let swapped = others(&words);
    let places = creatures.iter_mut().rev().take(MOST_SWAPPED);
    for (place, other) in places.zip(swapped.iter().flat_map(|card| [card; EACH])) {
        *place = Arc::clone(other);
    }
    let color = lands
        .first()
        .and_then(|land| {
            Color::ALL
                .into_iter()
                .find(|color| **land == *self::land(*color))
        })
        .unwrap_or(Color::Green);
    let mut kinds: Vec<Arc<CardDefinition>> = words
        .other_types
        .iter()
        .filter(|kind| LAND_TYPES.contains(&kind.as_str()))
        .map(|kind| land_of(kind, color))
        .collect();
    if words.nonbasic {
        kinds.push(Arc::new(odd_land(None, color)));
    }
    if words.supertypes.contains(&Supertype::Snow) {
        kinds.push(Arc::new(
            CardDefinition::clone(&land(color)).with_supertype(Supertype::Snow),
        ));
    }
    let places = lands.iter_mut().rev().take(MOST_SWAPPED);
    for (place, other) in places.zip(kinds.iter().flat_map(|card| [card; EACH])) {
        *place = Arc::clone(other);
    }
}

#[cfg(test)]
mod tests {
    //! Goal: the libraries of a card's games hold what its rules name (creature types, permanents of other types, supertypes, keywords, counters, lands, spells), keep their size and their count of the card, and stay as they are for a card that names nothing.
    use rstest::rstest;

    use super::super::{SEATS, smoke_setup};
    use super::*;
    use crate::cards::creature;

    fn library(filter: &Value) -> Vec<Arc<CardDefinition>> {
        let rules = json!({"Spell": {"effects": [{"Destroy": {"what": {"Each": filter}}}]}});
        let rules: Ability = serde_json::from_value(rules).unwrap();
        let card = CardDefinition::clone(&creature("Tested", 2, &[], 2, 2)).with_rules(rules);
        smoke_setup(&Arc::new(card), SEATS[0], 1).players[0]
            .library
            .clone()
    }

    #[rstest]
    #[case::creature_type(json!([{"Subtype": "Elf"}]), "Elf", 6)]
    #[case::two_creature_types(json!([{"AnyOf": [{"Subtype": "Elf"}, {"Subtype": "Goblin"}]}]), "Goblin", 6)]
    #[case::equipment(json!([{"Subtype": "Equipment"}]), "Equipment", 2)]
    #[case::vehicle(json!([{"Subtype": "Vehicle"}]), "Vehicle", 2)]
    #[case::aura(json!([{"Subtype": "Aura"}]), "Aura", 2)]
    #[case::food(json!([{"Subtype": "Food"}]), "Food", 2)]
    #[case::walker_type(json!([{"Subtype": "Jace"}]), "Jace", 2)]
    #[case::planeswalker(json!([{"Type": "Planeswalker"}]), "Planeswalker", 2)]
    #[case::instant(json!([{"Type": "Instant"}]), "Instant", 2)]
    #[case::legendary(json!([{"Supertype": "Legendary"}]), "Legendary", 4)]
    #[case::keyword(json!([{"HasKeyword": "Flying"}]), "Flying", 4)]
    #[case::counter(json!([{"HasCounter": "+1/+1"}]), "PutCounters", 4)]
    #[case::cave(json!([{"Subtype": "Cave"}]), "Cave", 2)]
    #[case::snow(json!([{"Supertype": "Snow"}]), "Snow", 4)]
    #[case::nonbasic(json!([{"Not": {"Supertype": "Basic"}}]), "Smoke Nonbasic Land", 2)]
    fn a_library_holds_what_the_rules_name(
        #[case] filter: Value,
        #[case] word: &str,
        #[case] least: usize,
    ) {
        let library = library(&filter);
        assert_eq!(library.len(), super::super::LIBRARY);
        let (tested, others): (Vec<_>, Vec<_>) =
            library.iter().partition(|card| card.name == "Tested");
        assert_eq!(tested.len(), super::super::COPIES);
        let holds = |card: &&&Arc<CardDefinition>| {
            serde_json::to_string(card).is_ok_and(|text| text.contains(&format!("\"{word}\"")))
        };
        let found = others.iter().filter(holds).count();
        assert!(found >= least, "{found} of {word}");
    }

    #[test]
    fn a_card_that_names_nothing_keeps_the_library() {
        let plain = creature("Tested", 2, &[], 2, 2);
        let there = smoke_setup(&plain, SEATS[0], 1).players[0].library.clone();
        let mut lands: Vec<_> = there[4..20].to_vec();
        let mut creatures: Vec<_> = there[24..].to_vec();
        furnish(&plain, &mut lands, &mut creatures);
        assert_eq!(
            (lands, creatures),
            (there[4..20].to_vec(), there[24..].to_vec())
        );
    }
}
