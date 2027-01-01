//! What a card's rules ask of the seats of its games and no library can hold: a commander, poison counters, and the cards
//! an effect conjures.

use std::collections::BTreeSet;
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::value::CounterKind;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::ColorSet;
use mtg_engine::GameSetup;
use mtg_engine::format::{Commander, FormatRules};
use serde_json::Value;

use crate::cards::cost;

/// The life a seat with a commander begins with: that of a game without one, so that its games are as long.
const LIFE: i32 = 20;

/// The poison counters a seat begins with: enough for "corrupted", far from ten.
const POISON: u32 = 3;

/// The mana value of the plain commander: a seat casts it early.
const COMMANDER_VALUE: u32 = 2;

/// What the rules of a card say of the seats.
#[derive(Debug, Default, PartialEq, Eq)]
struct Asked {
    /// They speak of a commander.
    commander: bool,
    /// The card itself does something in the command zone.
    from_command: bool,
    /// They speak of poison counters a player has.
    poison: bool,
    /// The names of the cards they conjure.
    conjured: BTreeSet<String>,
}

impl Asked {
    fn of(card: &CardDefinition) -> Self {
        let mut asked = Asked::default();
        for face in card.each_face() {
            for ability in &face.rules {
                if let Ok(rules) = serde_json::to_value(ability) {
                    asked.read("", &rules);
                }
            }
        }
        asked
    }

    fn read(&mut self, key: &str, value: &Value) {
        match value {
            Value::Array(items) => items.iter().for_each(|item| self.read(key, item)),
            Value::Object(map) => {
                if let Some(name) = map
                    .get("Conjure")
                    .and_then(|step| step.get("name"))
                    .and_then(Value::as_str)
                {
                    self.conjured.insert(name.to_owned());
                }
                for (key, inner) in map {
                    self.commander |= key.starts_with("Commander");
                    self.from_command |= key.as_str() == "CommanderNinjutsu";
                    if key == "Counters" || key == "HighestCounters" || key == "RemoveCounters" {
                        self.poison |= inner.get("counter").is_some_and(|kind| kind == "poison");
                    }
                    self.read(key, inner);
                }
            }
            Value::String(word) => {
                self.commander |= word.contains("Commander") && word != "CanBeCommander";
                self.from_command |= word == "Command" && key == "from";
            }
            _ => {}
        }
    }
}

/// A legendary creature of `colors` for two mana, the commander of a seat whose card is not its own.
fn commander_of(colors: ColorSet) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new("Smoke Commander")
            .with_type(CardType::Creature)
            .with_supertype(Supertype::Legendary)
            .with_subtype("Soldier")
            .with_mana_cost(cost(COMMANDER_VALUE, &[]))
            .with_color_indicator(colors)
            .with_power_toughness(2, 3),
    )
}

/// Gives the seats of `setup` what the rules of `card` speak of: a commander (the card itself when it works from the
/// command zone), poison counters in the games of odd seeds, and the cards it conjures, each a plain creature of its
/// name. A setup whose card speaks of none of it stays as it is.
pub(super) fn seat(card: &Arc<CardDefinition>, colors: ColorSet, setup: &mut GameSetup) {
    let asked = Asked::of(card);
    if asked.commander || asked.from_command {
        let legend =
            card.supertypes.contains(&Supertype::Legendary) && card.is_type(CardType::Creature);
        let commander = if asked.from_command && legend {
            Arc::clone(card)
        } else {
            commander_of(colors)
        };
        let format: Arc<dyn FormatRules> = Arc::new(Commander);
        setup.format = format;
        for player in &mut setup.players {
            player.commanders = vec![Arc::clone(&commander)];
            player.life = Some(LIFE);
        }
    }
    if asked.poison && setup.seed % 2 == 1 {
        for player in &mut setup.players {
            player.counters.push((CounterKind::Poison, POISON));
        }
    }
    if !asked.conjured.is_empty() {
        let plain = |name: String| {
            let made = CardDefinition::new(name.clone())
                .with_type(CardType::Creature)
                .with_mana_cost(cost(1, &[]))
                .with_power_toughness(1, 1);
            (name, Arc::new(made))
        };
        setup.conjurable = Arc::new(asked.conjured.into_iter().map(plain).collect());
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a card's games have the commander, the poison counters and the conjured cards its rules speak of, and a card
    //! that speaks of none of them is played on the plain table.
    #![allow(clippy::unwrap_used)]
    use mtg_cards::ability::Ability;
    use rstest::rstest;

    use super::*;
    use crate::smoke::smoke_setup;

    /// A legendary creature with one rule.
    fn legend(rule: &str) -> Arc<CardDefinition> {
        let rule: Ability = serde_json::from_str(rule).unwrap();
        Arc::new(
            CardDefinition::new("Legend")
                .with_type(CardType::Creature)
                .with_supertype(Supertype::Legendary)
                .with_mana_cost(cost(2, &[]))
                .with_power_toughness(2, 2)
                .with_rules(rule),
        )
    }

    const DRAW: &str = r#"{"Activated":{"cost":"{2}","effects":[{"Draw":{}}]}}"#;
    const FROM_COMMAND: &str =
        r#"{"Activated":{"cost":"{2}","from":"Command","effects":[{"Draw":{}}]}}"#;
    const COMMANDERS: &str =
        r#"{"Static":{"affected":{"Each":["Commander"]},"mods":[{"AddKeyword":"Flying"}]}}"#;
    const POISONED: &str = r#"{"Triggered":{"when":{"ZoneChange":{"what":["This"],"to":"Battlefield"}},"if":{"Compare":{"left":{"Counters":{"on":"You","counter":"poison"}},"op":"Ge","right":3}},"effects":[{"Draw":{}}]}}"#;
    const CONJURES: &str =
        r#"{"Activated":{"cost":"{2}","effects":[{"Conjure":{"name":"Opt","zone":"Hand"}}]}}"#;

    #[rstest]
    #[case::nothing(DRAW, None, 0, &[])]
    #[case::commanders(COMMANDERS, Some("Smoke Commander"), 0, &[])]
    #[case::a_card_that_works_from_the_command_zone(FROM_COMMAND, Some("Legend"), 0, &[])]
    #[case::poison(POISONED, None, 1, &[])]
    #[case::a_conjured_card(CONJURES, None, 0, &["Opt"])]
    fn the_seats_have_what_the_rules_speak_of(
        #[case] rule: &str,
        #[case] commander: Option<&str>,
        #[case] poison: usize,
        #[case] conjured: &[&str],
        #[values(2, 4)] seats: usize,
    ) {
        let card = legend(rule);
        let setup = smoke_setup(&card, seats, 1);
        for player in &setup.players {
            let names: Vec<&str> = player.commanders.iter().map(|c| c.name.as_str()).collect();
            assert_eq!(names, commander.into_iter().collect::<Vec<_>>());
            assert_eq!(player.counters.len(), poison);
        }
        let names: Vec<&str> = setup.conjurable.keys().map(String::as_str).collect();
        assert_eq!(names, conjured);
        // Half the games are played without poison, so what a healthy player does is seen too.
        let even = smoke_setup(&card, seats, 2);
        assert!(even.players.iter().all(|player| player.counters.is_empty()));
    }
}
