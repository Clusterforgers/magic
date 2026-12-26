//! The colour identity of a card definition (CR 903.4) and whether it can be a commander (CR 903.3).
//!
//! A definition does not store Scryfall's `color_identity`: it derives it from what it holds, so a hand-made card,
//! a compiled card and a stored one answer the same way. The sources are the colors of the card and of the symbols
//! in its mana cost, the symbols in its rules text (the cost and the mana of every ability the engine runs, and the
//! text of the clauses it leaves to the table, reminder text excluded), and the mana ability a basic land type gives.
//! The identity of a card with several faces is that of all its faces.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use mtg_core::card::{CardType, Supertype};
use mtg_core::color::{Color, ColorSet};
use mtg_core::mana::ManaType;
use serde_json::Value;

use crate::ability::Ability;
use crate::companion::DeckCondition;
use crate::compile::{read_keyword, split_items};
use crate::definition::{AbilityDef, CardDefinition};
use crate::keyword::Keyword;
use crate::modify::GameRule;
use crate::support::PrintedCard;

/// The numbers a card says its deck can hold up to, in words.
const NUMBER_WORDS: [&str; 10] = [
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

/// Basic land types and the color of the mana each one gives.
const BASIC_TYPES: [(&str, Color); 5] = [
    ("Plains", Color::White),
    ("Island", Color::Blue),
    ("Swamp", Color::Black),
    ("Mountain", Color::Red),
    ("Forest", Color::Green),
];

impl CardDefinition {
    /// The card's color identity (CR 903.4): its colors, the colors of every mana symbol in its cost and rules
    /// text, and those of its basic land types, over all its faces, and for a meld result those of the cards it melds from.
    pub fn color_identity(&self) -> ColorSet {
        self.each_face().fold(self.meld_identity.0, |all, face| {
            face.face_identity().iter().fold(all, ColorSet::with)
        })
    }

    fn face_identity(&self) -> ColorSet {
        let mut set = self.color_indicator.unwrap_or(ColorSet::EMPTY);
        if let Some(cost) = &self.mana_cost {
            set = cost.colors().iter().fold(set, ColorSet::with);
        }
        for subtype in &self.subtypes {
            if let Some((_, color)) = BASIC_TYPES.iter().find(|(name, _)| *name == subtype.0) {
                set = set.with(*color);
            }
        }
        for ability in &self.abilities {
            let AbilityDef::Mana(mana) = ability;
            if let Some(color) = color_of(mana.produces) {
                set = set.with(color);
            }
        }
        for rule in &self.rules {
            if let Ok(value) = serde_json::to_value(&**rule) {
                scan(&value, &mut set);
            }
        }
        for clause in &self.manual {
            symbols(&without_reminders(&clause.text), &mut set);
        }
        set
    }

    /// Whether the card can be a player's commander (CR 903.3): a legendary creature, a legendary Vehicle or
    /// Spacecraft with a power, or a card that says it can be.
    pub fn can_be_commander(&self) -> bool {
        self.each_face().next().is_some_and(|front| {
            let legendary = front.supertypes.contains(&Supertype::Legendary);
            let body = front.types.contains(&CardType::Creature)
                || (front.power.is_some()
                    && front
                        .subtypes
                        .iter()
                        .any(|s| matches!(s.0.as_str(), "Vehicle" | "Spacecraft")));
            let by_hand = self
                .each_face()
                .flat_map(|face| face.manual.iter())
                .any(|clause| text_says_commander(&clause.text));
            (legendary && body) || self.rules.iter().any(|rule| says_it_can(rule)) || by_hand
        })
    }

    /// The copies of the card a singleton deck may hold: `None` for any number (a basic land, or a card that says
    /// "A deck can have any number of cards named ~"), else one, or the number a card that says "up to N" names.
    pub fn singleton_limit(&self) -> Option<u32> {
        if self.supertypes.contains(&Supertype::Basic) {
            return None;
        }
        let text = self
            .each_face()
            .flat_map(|face| face.manual.iter().map(|clause| clause.text.to_lowercase()))
            .collect::<Vec<_>>()
            .join("\n");
        let any_number = self.rules.iter().any(|rule| {
            matches!(
                **rule,
                Ability::Rule {
                    rule: GameRule::AnyNumberInDeck,
                    ..
                }
            )
        });
        if any_number || text.contains("a deck can have any number of cards named") {
            return None;
        }
        let ruled = self.rules.iter().find_map(|rule| match **rule {
            Ability::Rule {
                rule: GameRule::UpToInDeck(most),
                ..
            } => Some(most),
            _ => None,
        });
        if ruled.is_some() {
            return ruled;
        }
        let marker = "a deck can have up to ";
        let up_to = text.find(marker).and_then(|at| {
            let word = text[at + marker.len()..].split_whitespace().next()?;
            let at = NUMBER_WORDS.iter().position(|w| word.starts_with(w))?;
            u32::try_from(at + 1).ok()
        });
        Some(up_to.unwrap_or(1))
    }

    /// Whether the card is a Background: an enchantment with that subtype, which can be a commander beside a card
    /// with Choose a Background (CR 702.124).
    pub fn is_background(&self) -> bool {
        self.each_face().next().is_some_and(|front| {
            front.types.contains(&CardType::Enchantment)
                && front.subtypes.iter().any(|s| s.0 == "Background")
        })
    }

    /// Whether the card is a legendary Time Lord Doctor creature, the commander a Doctor's companion pairs with.
    pub fn is_the_doctor(&self) -> bool {
        self.each_face().next().is_some_and(|front| {
            front.supertypes.contains(&Supertype::Legendary)
                && front.types.contains(&CardType::Creature)
                && ["Time Lord", "Doctor"]
                    .iter()
                    .all(|word| front.subtypes.iter().any(|s| s.0 == *word))
        })
    }

    /// Whether the card can be a commander next to `other`: on its own, or as a Background beside a card with
    /// Choose a Background (CR 903.3, 702.124).
    pub fn can_be_commander_beside(&self, other: &CardDefinition) -> bool {
        self.can_be_commander()
            || (self.is_background() && other.has_keyword(&Keyword::ChooseABackground))
    }

    /// Whether two cards can be commanders together (CR 702.124): both have Partner, both have the same
    /// "Partner—text", each names the other with "Partner with", a Doctor's companion and the Doctor, or a card
    /// with Choose a Background and a Background.
    pub fn partners_with(&self, other: &CardDefinition) -> bool {
        let names = |card: &CardDefinition, other: &CardDefinition| {
            card.has_keyword(&Keyword::PartnerWith(other.name.clone()))
        };
        let shares_a_group = self.keywords().any(|keyword| {
            matches!(keyword, Keyword::PartnerGroup(text) if other.keywords().any(
                |theirs| matches!(theirs, Keyword::PartnerGroup(same) if same.eq_ignore_ascii_case(text))))
        });
        let beside = |card: &CardDefinition, other: &CardDefinition| {
            (card.has_keyword(&Keyword::DoctorsCompanion) && other.is_the_doctor())
                || (card.has_keyword(&Keyword::ChooseABackground) && other.is_background())
        };
        (self.has_keyword(&Keyword::Partner) && other.has_keyword(&Keyword::Partner))
            || shares_a_group
            || (names(self, other) && names(other, self))
            || beside(self, other)
            || beside(other, self)
    }

    /// The condition of the card's companion ability (CR 702.139), when its rules have one.
    pub fn companion_condition(&self) -> Option<&DeckCondition> {
        self.keywords().find_map(|keyword| match keyword {
            Keyword::Companion(condition) => Some(&**condition),
            _ => None,
        })
    }

    /// The keyword abilities among the card's rules, and its pairing keywords.
    fn keywords(&self) -> impl Iterator<Item = &Keyword> {
        self.rules
            .iter()
            .filter_map(|rule| match &**rule {
                Ability::Keyword(keyword) => Some(keyword),
                _ => None,
            })
            .chain(&self.pairing)
    }

    /// Whether the card's rules or its pairing keywords have the keyword.
    fn has_keyword(&self, wanted: &Keyword) -> bool {
        self.keywords().any(|keyword| keyword == wanted)
    }
}

/// The keywords of a printed card that let it be a commander beside another (CR 702.124): Partner, Partner with, a
/// partner group, Choose a Background and Doctor's companion, read from the keyword lines of its front face.
pub fn pairing_keywords(printed: &PrintedCard) -> Vec<Keyword> {
    let text = printed
        .faces
        .first()
        .map_or("", |face| face.oracle_text.as_str());
    let mut found = Vec::new();
    for line in text.lines() {
        let line = without_reminders(line);
        let line = line.trim();
        let chars: Vec<char> = line.chars().collect();
        for range in split_items(line).unwrap_or_default() {
            let item: String = chars[range].iter().collect();
            found.extend(read_keyword(&item).filter(|keyword| {
                matches!(
                    keyword,
                    Keyword::Partner
                        | Keyword::PartnerWith(_)
                        | Keyword::PartnerGroup(_)
                        | Keyword::ChooseABackground
                        | Keyword::DoctorsCompanion
                )
            }));
        }
    }
    found
}

/// Keyword abilities that are activated abilities (CR 702), as Scryfall names them; a `...cycling` keyword is one too.
const ACTIVATED_KEYWORDS: [&str; 20] = [
    "auraswap",
    "bloodrush",
    "commander ninjutsu",
    "craft",
    "crew",
    "embalm",
    "encore",
    "equip",
    "eternalize",
    "forecast",
    "fortify",
    "level up",
    "ninjutsu",
    "outlast",
    "reconfigure",
    "reinforce",
    "saddle",
    "scavenge",
    "station",
    "transmute",
];

/// Whether the printed card has an activated ability (CR 602.1): a line `[Cost]: [Effect]` of its own (a loyalty
/// ability among them), an activated keyword, or the mana ability of a basic land type (CR 305.6). A card in a deck has
/// the characteristics of its front face, or of both halves of a split card.
pub fn has_activated_ability(printed: &PrintedCard) -> bool {
    let faces = if printed.layout == "split" {
        &printed.faces[..]
    } else {
        printed.faces.get(..1).unwrap_or_default()
    };
    let keyword = printed.keywords.iter().any(|keyword| {
        let keyword = keyword.to_lowercase();
        keyword.ends_with("cycling") || ACTIVATED_KEYWORDS.contains(&keyword.as_str())
    });
    keyword
        || faces.iter().any(|face| {
            let basic = ["Plains", "Island", "Swamp", "Mountain", "Forest"]
                .iter()
                .any(|land| face.type_line.split_whitespace().any(|word| word == *land));
            basic || face.oracle_text.lines().any(line_is_activated)
        })
}

/// Whether a line of rules text is an activated ability of the card: a colon ends its cost, outside quoted text and
/// not inside a triggered, static or replacement sentence.
fn line_is_activated(line: &str) -> bool {
    let line = without_reminders(line);
    let Some((cost, _)) = line.split_once(':') else {
        return false;
    };
    let lower = cost.trim().to_lowercase();
    !cost.contains('"')
        && !["when", "whenever", "at ", "as ", "if ", "each ", "choose"]
            .iter()
            .any(|head| lower.starts_with(head))
}

/// Whether rules text says the card can be a commander, the rule the deck check and game start share.
pub fn text_says_commander(text: &str) -> bool {
    text.to_lowercase().contains("can be your commander")
}

fn says_it_can(rule: &Ability) -> bool {
    matches!(
        rule,
        Ability::Rule {
            rule: GameRule::CanBeCommander,
            ..
        }
    )
}

fn color_of(mana: ManaType) -> Option<Color> {
    match mana {
        ManaType::White => Some(Color::White),
        ManaType::Blue => Some(Color::Blue),
        ManaType::Black => Some(Color::Black),
        ManaType::Red => Some(Color::Red),
        ManaType::Green => Some(Color::Green),
        ManaType::Colorless => None,
    }
}

/// "Two mana of any one color and two mana of any other color" as serialized, which prints no mana symbol: read once,
/// since every object of every ability's serialized form is compared with it.
static TWO_PAIRS: LazyLock<Option<Value>> =
    LazyLock::new(|| serde_json::to_value(crate::effect::Produce::two_pairs_of_colors()).ok());

/// Whether a condition asks for a number of mana "of the same color", which prints no mana symbol: the five colors one
/// beside the other, each asked about the mana spent.
fn of_the_same_color(value: &Value) -> bool {
    let Some(ways) = value.get("Any").and_then(Value::as_array) else {
        return false;
    };
    let mut asked = BTreeSet::new();
    ways.len() == 5
        && ways.iter().all(|way| {
            way.pointer("/Compare/left/ManaSpent/of")
                .and_then(Value::as_str)
                .is_some_and(|color| color != "Colorless" && asked.insert(color))
        })
}

/// Adds the colors of the mana symbols in the strings of an ability's serialized form, and of the mana an effect
/// names by type (`Fixed`, `OneOf`, `OneOfLists`, `OrChosenColor`), a tap gives instead (`ManaProduced`), a rule asks
/// about or counts (`ManaSpent`,
/// `R119SpentOnTriggering`: "for each {R} spent" names {R}, CR 903.4).
fn scan(value: &Value, set: &mut ColorSet) {
    match value {
        Value::String(text) => symbols(text, set),
        Value::Array(items) => items.iter().for_each(|item| scan(item, set)),
        Value::Object(fields) => {
            // "Two mana of any one color and two mana of any other color" prints no mana symbol.
            if TWO_PAIRS.as_ref().is_some_and(|any| any == value) || of_the_same_color(value) {
                return;
            }
            for (key, inner) in fields {
                // A token named by the text and defined by its reminder text adds no color (CR 903.4).
                if key == "Custom" && crate::compile::r116_is_reminder_token(inner) {
                    continue;
                }
                // A token's mana cost is printed only in reminder text, which adds no color (CR 903.4).
                if key == "mana_cost" {
                    continue;
                }
                if matches!(
                    key.as_str(),
                    "Fixed"
                        | "OneOf"
                        | "OneOfLists"
                        | "OrChosenColor"
                        | "ManaSpent"
                        | "R119SpentOnTriggering"
                ) {
                    named(inner, set);
                }
                // The amount `ManaSpent { of }` names the type it counts in a field.
                if key == "ManaSpent"
                    && let Some(of) = inner.get("of")
                {
                    named(of, set);
                }
                // "in any combination of {U}, {B}, and/or {R}" names the types it picks from.
                if key == "AnyCombination"
                    && let Some(among) = inner.get("among")
                {
                    named(among, set);
                }
                // "Plains produce {R} instead of any other type" names the type a tap gives; "instead of white mana"
                // prints no symbol.
                if key == "ManaProduced"
                    && let Some(change) = inner.get("change")
                {
                    match change {
                        Value::Object(kinds) => kinds.values().for_each(|kind| match kind {
                            Value::Object(ends) => ends
                                .iter()
                                .filter(|(end, _)| *end != "from")
                                .for_each(|(_, end)| named(end, set)),
                            kind => named(kind, set),
                        }),
                        change => named(change, set),
                    }
                }
                scan(inner, set);
            }
        }
        _ => {}
    }
}

/// Adds the colors of the types of mana named in `value`, a list of names or a list of such lists.
fn named(value: &Value, set: &mut ColorSet) {
    match value {
        Value::String(name) => {
            if let Some(color) = Color::ALL.iter().find(|c| format!("{c:?}") == *name) {
                *set = set.with(*color);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| named(item, set)),
        _ => {}
    }
}

/// Adds the colors of every `{...}` symbol in `text`: `{W}`, `{G/U}`, `{2/W}`, `{B/P}`.
fn symbols(text: &str, set: &mut ColorSet) {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        let Some(len) = rest[open..].find('}') else {
            return;
        };
        for part in rest[open + 1..open + len].split('/') {
            let mut letters = part.chars();
            if let (Some(letter), None) = (letters.next(), letters.next())
                && let Some(color) = Color::from_symbol(letter)
            {
                *set = set.with(color);
            }
        }
        rest = &rest[open + len + 1..];
    }
}

/// `text` without the parenthesized reminder text (CR 207.2), which gives no color identity.
fn without_reminders(text: &str) -> String {
    let mut depth = 0u32;
    text.chars()
        .filter(|c| match c {
            '(' => {
                depth += 1;
                false
            }
            ')' => {
                depth = depth.saturating_sub(1);
                false
            }
            _ => depth == 0,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    //! Goal: the color identity of a definition counts every color its cost, indicator, rules text and basic land types name (hybrid, Phyrexian and activated-ability symbols included, reminder text and generic mana not), over all its faces; a card can be a commander when it is a legendary creature (or a Vehicle with a power) or says so; partners pair by Partner or by name; and the copies a deck may hold follow the card's own text.
    use rstest::rstest;

    use super::*;
    use crate::definition::{Layout, ManaAbility};
    use mtg_core::mana::ManaCost;

    fn rules(json: &str) -> Ability {
        serde_json::from_str(json).unwrap()
    }

    /// A trigger that asks whether three mana of one of the colors was spent.
    fn asked_of(colors: &[&str]) -> Ability {
        let ways: Vec<Value> = colors
            .iter()
            .map(|color| serde_json::json!({ "Compare": { "left": { "ManaSpent": { "of": color } }, "op": "Ge", "right": 3 } }))
            .collect();
        serde_json::from_value(serde_json::json!({ "Triggered": {
            "when": { "ZoneChange": { "what": ["This"], "to": "Battlefield" } },
            "if": { "Any": ways },
            "effects": [{ "Draw": {} }]
        } }))
        .unwrap()
    }

    fn colors(letters: &str) -> ColorSet {
        letters
            .chars()
            .filter_map(Color::from_symbol)
            .fold(ColorSet::EMPTY, ColorSet::with)
    }

    fn costing(cost: &str) -> CardDefinition {
        CardDefinition::new("Card").with_mana_cost(ManaCost::parse(cost).unwrap())
    }

    fn mana(produces: ManaType) -> AbilityDef {
        AbilityDef::Mana(ManaAbility { produces })
    }

    #[rstest]
    #[case::two_colors(costing("{1}{R}{G}"), "RG")]
    #[case::generic_only(costing("{5}"), "")]
    #[case::colorless_symbol(costing("{C}{C}"), "")]
    #[case::hybrid(costing("{W/U}"), "WU")]
    #[case::mono_hybrid(costing("{2/B}"), "B")]
    #[case::phyrexian(costing("{G/P}"), "G")]
    #[case::hybrid_phyrexian(costing("{R/G/P}"), "RG")]
    #[case::colorless_hybrid(costing("{C/W}"), "W")]
    #[case::indicator(CardDefinition::new("Dryad").with_color_indicator(colors("G")), "G")]
    #[case::indicator_and_cost(costing("{U}").with_color_indicator(colors("R")), "UR")]
    #[case::land_type(CardDefinition::basic_land(Some(Color::Green)), "G")]
    #[case::wastes(CardDefinition::basic_land(None), "")]
    #[case::mana_ability(CardDefinition::new("Land").with_ability(mana(ManaType::Red)), "R")]
    #[case::colorless_mana_ability(CardDefinition::new("Land").with_ability(mana(ManaType::Colorless)), "")]
    #[case::activated_cost(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":"{2}{U}","effects":[{"Draw":{}}]}}"#)), "U")]
    #[case::activated_hybrid_cost(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":"{B/G}","effects":[{"Draw":{}}]}}"#)), "BG")]
    #[case::added_mana(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Green","Colorless"]}}}]}}"#)), "G")]
    #[case::added_a_type_or_the_chosen_color(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OrChosenColor":"Red"}}}]}}"#)), "R")]
    #[case::added_lists_of_mana(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OneOfLists":[["Red","Red"],["Red","Black"],["Black","Colorless"]]}}}]}}"#)), "BR")]
    #[case::a_combination_of_listed_types(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyCombination":{"count":2,"among":["Blue","Black","Red"]}}}}]}}"#)), "BRU")]
    #[case::a_combination_of_any_color_adds_none(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyCombination":{"count":2}}}}]}}"#)), "")]
    #[case::a_token_mana_cost_adds_none(costing("{R}").with_rules(rules(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Angel","colors":["White"],"types":["Creature"],"power":5,"toughness":5,"mana_cost":"{3}{W}{W}"}}}}]}}"#)), "R")]
    #[case::a_token_its_reminder_text_defines_adds_none(costing("{G}").with_rules(rules(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Heartwood","colors":["Red","Green"],"types":["Artifact"],"subtypes":["Heartwood"],"abilities":[{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OneOf":["Red","Green"]}}}]}}]}}}}]}}"#)), "G")]
    #[case::a_token_with_a_quoted_ability_adds_its_colors(costing("{G}").with_rules(rules(r#"{"Spell":{"effects":[{"CreateToken":{"token":{"Custom":{"name":"Rootwood","colors":["Red","Green"],"types":["Artifact"],"abilities":[{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"OneOf":["Red","Green"]}}}]}}]}}}}]}}"#)), "GR")]
    #[case::two_pairs_of_any_colors_add_none(costing("{2}{R}").with_rules(rules(&format!(r#"{{"Spell":{{"effects":[{{"AddMana":{{"mana":{}}}}}]}}}}"#, serde_json::to_string(&crate::effect::Produce::two_pairs_of_colors()).unwrap()))), "R")]
    #[case::any_color_adds_none(costing("{1}").with_rules(rules(r#"{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}"#)), "")]
    #[case::mana_spent_to_cast(costing("{1}").with_rules(rules(r#"{"Triggered":{"when":{"ZoneChange":{"to":"Battlefield","what":["This"]}},"effects":[{"If":{"condition":{"Not":{"ManaSpent":"Green"}},"then":[{"Sacrifice":{"filter":["This"]}}]}}]}}"#)), "G")]
    #[case::mana_spent_counted(costing("{1}").with_rules(rules(r#"{"Spell":{"effects":[{"Draw":{"count":{"ManaSpent":{"of":"Red"}}}}]}}"#)), "R")]
    #[case::three_mana_of_the_same_color(costing("{3}").with_rules(asked_of(&["White", "Blue", "Black", "Red", "Green"])), "")]
    #[case::mana_of_some_colors(costing("{3}").with_rules(asked_of(&["White", "Blue"])), "WU")]
    #[case::mana_spent_on_the_trigger_counted(costing("{1}").with_rules(rules(r#"{"Spell":{"effects":[{"Draw":{"count":{"R119SpentOnTriggering":["Black","Red"]}}}]}}"#)), "BR")]
    #[case::a_tap_gives_another_type(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":{"OnlyType":"Red"}}}}}"#)), "R")]
    #[case::a_tap_gives_one_mana_of_a_type(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":{"One":"Black"}}}}}"#)), "B")]
    #[case::one_type_becomes_another(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":{"Convert":{"from":"White","to":"Blue"}}}}}}"#)), "U")]
    #[case::a_tap_gives_colorless(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":{"OnlyType":"Colorless"}}}}}"#)), "")]
    #[case::a_tap_gives_a_chosen_color(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":"OnlyChosenColor"}}}}"#)), "")]
    #[case::a_tap_gives_twice_as_much(costing("{1}").with_rules(rules(r#"{"Rule":{"rule":{"ManaProduced":{"what":[{"Subtype":"Plains"}],"who":"EachPlayer","change":{"Times":2}}}}}"#)), "")]
    #[case::rules_text_clause(costing("{1}").with_manual("{W}, {T}: Draw a card.", "not run"), "W")]
    #[case::reminder_text_is_no_rules_text(costing("{1}").with_manual("Flash (You may cast this for {W}.)", "not run"), "")]
    #[case::devoid_keeps_the_identity_of_its_cost(costing("{3}{U}{R}").with_rules(rules(r#"{"Keyword":"Devoid"}"#)), "UR")]
    #[case::hybrid_phyrexian_and_a_cost_together(costing("{1}{G/W}{B/P}").with_rules(rules(r#"{"Keyword":"Devoid"}"#)), "WBG")]
    fn a_definition_names_its_color_identity(#[case] card: CardDefinition, #[case] expected: &str) {
        assert_eq!(card.color_identity(), colors(expected));
    }

    #[test]
    fn a_card_with_two_faces_has_the_identity_of_both() {
        let front = costing("{1}{G}");
        let back = CardDefinition::new("Back").with_color_indicator(colors("B"));
        let card = CardDefinition::new("Both").with_faces(Layout::Transform, vec![front, back]);
        assert_eq!(card.color_identity(), colors("GB"));
    }

    fn legendary(types: &[CardType]) -> CardDefinition {
        types
            .iter()
            .fold(CardDefinition::new("Legend"), |card, ty| {
                card.with_type(*ty)
            })
            .with_supertype(Supertype::Legendary)
    }

    #[rstest]
    #[case::legendary_creature(legendary(&[CardType::Creature]), true)]
    #[case::legendary_artifact_creature(legendary(&[CardType::Artifact, CardType::Creature]), true)]
    #[case::plain_creature(CardDefinition::new("Bear").with_type(CardType::Creature), false)]
    #[case::legendary_artifact(legendary(&[CardType::Artifact]), false)]
    #[case::legendary_planeswalker(legendary(&[CardType::Planeswalker]), false)]
    #[case::legendary_vehicle_with_power(legendary(&[CardType::Artifact]).with_subtype("Vehicle").with_power_toughness(3, 3), true)]
    #[case::legendary_vehicle_without_power(legendary(&[CardType::Artifact]).with_subtype("Vehicle"), false)]
    #[case::by_hand_clause(CardDefinition::new("Walker").with_type(CardType::Planeswalker).with_manual("Walker can be your commander.", "by hand"), true)]
    #[case::by_hand_other(CardDefinition::new("Walker").with_type(CardType::Planeswalker).with_manual("Draw a card.", "by hand"), false)]
    #[case::by_hand_grist(CardDefinition::new("Grist").with_type(CardType::Planeswalker).with_manual("Grist, the Hunger Tide can be your commander.", "by hand"), true)]
    #[case::says_it_can(CardDefinition::new("Walker").with_type(CardType::Planeswalker).with_rules(rules(r#"{"Rule":{"rule":"CanBeCommander"}}"#)), true)]
    fn a_card_can_be_a_commander(#[case] card: CardDefinition, #[case] can: bool) {
        assert_eq!(card.can_be_commander(), can);
    }

    fn with(name: &str, ability: &str) -> CardDefinition {
        CardDefinition::new(name).with_rules(rules(ability))
    }

    /// A legendary Time Lord Doctor.
    fn doctor() -> CardDefinition {
        legendary(&[CardType::Creature])
            .with_subtype("Time Lord")
            .with_subtype("Doctor")
    }

    /// A legendary enchantment, a Background.
    fn background() -> CardDefinition {
        legendary(&[CardType::Enchantment]).with_subtype("Background")
    }

    #[rstest]
    #[case::a_background_beside_a_chooser(
        background(),
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        true
    )]
    #[case::a_background_beside_a_creature(background(), legendary(&[CardType::Creature]), false)]
    #[case::a_background_beside_a_background(background(), background(), false)]
    #[case::a_creature_beside_anything(legendary(&[CardType::Creature]), background(), true)]
    #[case::a_plain_enchantment_beside_a_chooser(
        legendary(&[CardType::Enchantment]),
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        false
    )]
    fn a_background_is_a_commander_only_beside_a_chooser(
        #[case] card: CardDefinition,
        #[case] other: CardDefinition,
        #[case] can: bool,
    ) {
        assert_eq!(card.can_be_commander_beside(&other), can);
    }

    #[rstest]
    #[case::both_have_partner(
        with("A", r#"{"Keyword":"Partner"}"#),
        with("B", r#"{"Keyword":"Partner"}"#),
        true
    )]
    #[case::only_one(with("A", r#"{"Keyword":"Partner"}"#), CardDefinition::new("B"), false)]
    #[case::neither(CardDefinition::new("A"), CardDefinition::new("B"), false)]
    #[case::each_names_the_other(
        with("A", r#"{"Keyword":{"PartnerWith":"B"}}"#),
        with("B", r#"{"Keyword":{"PartnerWith":"A"}}"#),
        true
    )]
    #[case::one_names_the_other(
        with("A", r#"{"Keyword":{"PartnerWith":"B"}}"#),
        with("B", r#"{"Keyword":"Partner"}"#),
        false
    )]
    #[case::names_someone_else(
        with("A", r#"{"Keyword":{"PartnerWith":"C"}}"#),
        with("B", r#"{"Keyword":{"PartnerWith":"A"}}"#),
        false
    )]
    #[case::the_same_group(
        with("A", r#"{"Keyword":{"PartnerGroup":"Friends forever"}}"#),
        with("B", r#"{"Keyword":{"PartnerGroup":"friends forever"}}"#),
        true
    )]
    #[case::another_group(
        with("A", r#"{"Keyword":{"PartnerGroup":"Friends forever"}}"#),
        with("B", r#"{"Keyword":{"PartnerGroup":"Character select"}}"#),
        false
    )]
    #[case::a_group_and_plain_partner(
        with("A", r#"{"Keyword":{"PartnerGroup":"Friends forever"}}"#),
        with("B", r#"{"Keyword":"Partner"}"#),
        false
    )]
    #[case::a_companion_and_the_doctor(
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        doctor(),
        true
    )]
    #[case::the_doctor_and_a_companion(
        doctor(),
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        true
    )]
    #[case::a_companion_and_a_human(
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        legendary(&[CardType::Creature]).with_subtype("Human"),
        false
    )]
    #[case::a_companion_and_a_time_lord_who_is_no_doctor(
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        legendary(&[CardType::Creature]).with_subtype("Time Lord"),
        false
    )]
    #[case::a_companion_and_a_doctor_who_is_not_legendary(
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        CardDefinition::new("Doctor").with_type(CardType::Creature).with_subtype("Time Lord").with_subtype("Doctor"),
        false
    )]
    #[case::two_companions(
        with("A", r#"{"Keyword":"DoctorsCompanion"}"#),
        with("B", r#"{"Keyword":"DoctorsCompanion"}"#),
        false
    )]
    #[case::a_chooser_and_a_background(
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        background(),
        true
    )]
    #[case::a_background_and_a_chooser(
        background(),
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        true
    )]
    #[case::a_background_and_a_plain_creature(background(), legendary(&[CardType::Creature]), false)]
    #[case::a_chooser_and_a_creature(
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        legendary(&[CardType::Creature]),
        false
    )]
    #[case::two_choosers(
        with("A", r#"{"Keyword":"ChooseABackground"}"#),
        with("B", r#"{"Keyword":"ChooseABackground"}"#),
        false
    )]
    fn partners_pair(#[case] a: CardDefinition, #[case] b: CardDefinition, #[case] pair: bool) {
        assert_eq!(a.partners_with(&b), pair);
    }

    #[rstest]
    #[case::ordinary(CardDefinition::new("Bear"), Some(1))]
    #[case::basic(CardDefinition::basic_land(Some(Color::Red)), None)]
    #[case::any_number(CardDefinition::new("Rats").with_manual("A deck can have any number of cards named Rats.", ""), None)]
    #[case::r5g_any_number_by_rule(CardDefinition::new("Rats").with_rules(serde_json::from_str::<Ability>(r#"{"Rule":{"rule":"AnyNumberInDeck"}}"#).unwrap()), None)]
    #[case::up_to_seven(CardDefinition::new("Dwarves").with_manual("A deck can have up to seven cards named Dwarves.", ""), Some(7))]
    #[case::fb27_up_to_nine_by_rule(CardDefinition::new("Nazgul").with_rules(serde_json::from_str::<Ability>(r#"{"Rule":{"rule":{"UpToInDeck":9}}}"#).unwrap()), Some(9))]
    fn a_singleton_deck_holds_the_copies_a_card_allows(
        #[case] card: CardDefinition,
        #[case] limit: Option<u32>,
    ) {
        assert_eq!(card.singleton_limit(), limit);
    }
}
