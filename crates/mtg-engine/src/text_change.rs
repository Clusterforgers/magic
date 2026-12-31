//! Text-changing effects (CR 612): "change the text of target spell or permanent by replacing all instances of one color
//! word with another" (Sleight of Mind, Mind Bend, Magical Hack, Artificial Evolution), and every color word changed to the
//! chosen one (Swirl the Mists).
//!
//! A text change is a modification of layer 3 (`Modification::ChangeText`): the layers rewrite the abilities and the
//! keywords an object has and the subtypes of its type line before any later layer reads them, so a static ability, a
//! trigger, a protection or a landwalk reads the new word. A word is a color word, a basic land type or a creature type,
//! changed only where the rules use it as one: a value of the rules that names that color or subtype. Mana symbols
//! are not words (CR 612.2): what lies under a mana or cost entry of the rules stays as it is, and so does a card name.

use std::sync::Arc;

use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::modify::Modification as Wanted;
use mtg_core::card::Subtype;
use mtg_core::color::Color;
use mtg_core::ids::ObjectId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::abilities::{AbilityRef, AbilitySource};
use crate::ability_reader::AsItWas;
use crate::effects::Modification;
use crate::object::{Chosen, GameObject};
use crate::state::GameState;
use crate::zones::Zone;

/// One word a text change replaces or writes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum TextWord {
    /// A color word ("black").
    Color(Color),
    /// A basic land type or a creature type ("Swamp", "Goblin").
    Subtype(Subtype),
    /// Every color word, as the word replaced: "all instances of color words ... are changed to the chosen color word".
    Lc4EveryColor,
}

impl TextWord {
    /// The value the rules hold for the word.
    fn value(&self) -> Value {
        match self {
            TextWord::Color(color) => serde_json::to_value(color).unwrap_or(Value::Null),
            TextWord::Subtype(subtype) => Value::String(subtype.0.clone()),
            TextWord::Lc4EveryColor => Value::Null,
        }
    }

    /// Whether both words are of one kind: two colors, two subtypes (CR 612.2 replaces a word with one of its kind).
    pub fn same_kind(&self, other: &TextWord) -> bool {
        matches!(
            (self, other),
            (
                TextWord::Color(_) | TextWord::Lc4EveryColor,
                TextWord::Color(_)
            ) | (TextWord::Subtype(_), TextWord::Subtype(_))
        )
    }
}

/// The keys of the rules whose values are no words: mana, costs and names.
fn is_no_word(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains("mana") || lower.contains("cost") || lower.contains("name") || lower == "produce"
}

/// Replaces every value equal to `from` with `to` in the tree, outside the entries that hold no words.
fn rewrite(value: &mut Value, from: &Value, to: &Value) -> bool {
    match value {
        Value::String(_) if value == from => {
            *value = to.clone();
            true
        }
        Value::Array(items) => {
            // Every item is rewritten, so the changes are gathered before they are asked about.
            let changed: Vec<bool> = items
                .iter_mut()
                .map(|item| rewrite(item, from, to))
                .collect();
            changed.contains(&true)
        }
        Value::Object(entries) => entries
            .iter_mut()
            .filter(|(key, _)| !is_no_word(key))
            .map(|(_, item)| rewrite(item, from, to))
            .collect::<Vec<bool>>()
            .contains(&true),
        _ => false,
    }
}

/// `item` with every instance of `from` replaced by `to`, or `None` when it has no such instance (or does not read back).
fn changed<T: Serialize + for<'de> Deserialize<'de>>(
    item: &T,
    from: &TextWord,
    to: &TextWord,
) -> Option<T> {
    if !from.same_kind(to) || from == to {
        return None;
    }
    let mut tree = serde_json::to_value(item).ok()?;
    let froms: Vec<TextWord> = match from {
        TextWord::Lc4EveryColor => Color::ALL
            .into_iter()
            .map(TextWord::Color)
            .filter(|word| word != to)
            .collect(),
        word => vec![word.clone()],
    };
    // Each word is rewritten, so the changes are gathered before they are asked about.
    let rewritten: Vec<bool> = froms
        .iter()
        .map(|word| rewrite(&mut tree, &word.value(), &to.value()))
        .collect();
    if !rewritten.contains(&true) {
        return None;
    }
    serde_json::from_value(tree).ok()
}

/// The ability with `from` replaced by `to`; the same `Arc` when the word does not occur in it.
pub(crate) fn ability(body: &Arc<Ability>, from: &TextWord, to: &TextWord) -> Arc<Ability> {
    changed(&**body, from, to).map_or_else(|| Arc::clone(body), Arc::new)
}

/// The spell ability `rules` of the card `id` as it reads once the card is a spell: a card being cast is put on the stack
/// before its targets are chosen (CR 601.2a, 601.2c), so what changes the color words of spells changes its own already
/// (CR 612.1). A spell on the stack has them changed by the layers.
pub(crate) fn cls2_of_spell(state: &GameState, id: ObjectId, rules: Arc<Ability>) -> Arc<Ability> {
    if !state.possible.cls2_spell_words
        || state
            .object(id)
            .is_none_or(|card| card.zone() == Zone::Stack)
    {
        return rules;
    }
    let changes = |object: &GameObject| {
        crate::ability_reader::abilities_of(state, object.id())
            .iter()
            .any(|(_, held)| {
                matches!(&**held, Ability::Static { mods, .. }
                    if mods.contains(&Wanted::Lc4ChosenColorWords))
            })
    };
    // The latest change is applied last (CR 613.7), and writes over the others.
    let latest = (state.zone(Zone::Battlefield).iter())
        .filter_map(|other| state.object(*other))
        .filter_map(|object| match object.permanent()?.chosen() {
            Some(Chosen::Color(color)) => Some((object, *color)),
            _ => None,
        })
        .filter(|(object, _)| changes(object))
        .max_by_key(|(object, _)| {
            (object.permanent()).map_or(0, crate::object::PermanentState::timestamp)
        });
    match latest {
        Some((_, color)) => ability(&rules, &TextWord::Lc4EveryColor, &TextWord::Color(color)),
        None => rules,
    }
}

/// The printed ability `rules` at `address` with the text its object has now: an ability on the stack says what its source
/// said as it was put there (CR 113.7a, 612.1).
pub(crate) fn clj4b_now(
    state: &GameState,
    address: AbilityRef,
    rules: Arc<Ability>,
) -> Arc<Ability> {
    let changes = address.source == AbilitySource::Printed
        && (state.possible.cls2_spell_words
            || (state.effects().iter())
                .any(|effect| matches!(effect.modification, Modification::ChangeText { .. })));
    if changes {
        crate::r111_lent::held(state, address).unwrap_or(rules)
    } else {
        rules
    }
}

/// [`clj4b_now`] for the ability of a source that may have left since `was` was taken: a permanent that left had the color
/// words changed that a card has changed as a spell.
pub(crate) fn clj4b_as_changed(
    state: &GameState,
    address: AbilityRef,
    was: AsItWas<'_>,
) -> Option<Arc<Ability>> {
    let rules = crate::ability_reader::ability_as_it_was(state, address, was)?;
    let shot = was.source();
    let left = state
        .source_object(address.object)
        .is_some_and(|object| object.counter() != shot.counter);
    Some(match (left, shot.zone) {
        (false, _) => clj4b_now(state, address, rules),
        (true, Zone::Battlefield) if address.source == AbilitySource::Printed => {
            cls2_of_spell(state, address.object, rules)
        }
        _ => rules,
    })
}

/// The keyword with `from` replaced by `to` ("swampwalk" to "islandwalk", "protection from black" to "from green").
pub(crate) fn keyword(keyword: &Keyword, from: &TextWord, to: &TextWord) -> Keyword {
    changed(keyword, from, to).unwrap_or_else(|| keyword.clone())
}

/// The subtypes of a type line with `from` replaced by `to`, each once.
pub(crate) fn subtypes(subtypes: &mut Vec<Subtype>, from: &TextWord, to: &TextWord) {
    let (TextWord::Subtype(from), TextWord::Subtype(to)) = (from, to) else {
        return;
    };
    if from == to || !subtypes.contains(from) {
        return;
    }
    subtypes.retain(|held| held != from && held != to);
    subtypes.push(to.clone());
}

#[cfg(test)]
mod tests {
    //! Goal: a text change replaces a color word, a basic land type or a creature type wherever the rules use it as one (a selector, a protection, a landwalk, a type line) and nowhere else (a mana symbol, a cost, a name), only with a word of its own kind, and leaves an ability without the word as the very same rules.
    use rstest::rstest;

    use super::*;

    fn rules(json: &str) -> Arc<Ability> {
        Arc::new(serde_json::from_str(json).unwrap())
    }

    const BLACK: TextWord = TextWord::Color(Color::Black);
    const GREEN: TextWord = TextWord::Color(Color::Green);

    fn land(name: &str) -> TextWord {
        TextWord::Subtype(Subtype(name.into()))
    }

    #[rstest]
    #[case::a_selector_color(
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"Color":"Black"}}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        BLACK, GREEN,
        r#"{"Static":{"affected":{"Each":[{"Type":"Creature"},{"Not":{"Color":"Green"}}]},"mods":[{"AddKeyword":"Flying"}]}}"#
    )]
    #[case::a_land_type_selector(
        r#"{"Static":{"affected":{"Each":[{"Subtype":"Swamp"}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        land("Swamp"), land("Island"),
        r#"{"Static":{"affected":{"Each":[{"Subtype":"Island"}]},"mods":[{"AddKeyword":"Flying"}]}}"#
    )]
    fn the_word_is_replaced_where_the_rules_use_it(
        #[case] before: &str,
        #[case] from: TextWord,
        #[case] to: TextWord,
        #[case] after: &str,
    ) {
        assert_eq!(ability(&rules(before), &from, &to), rules(after));
    }

    #[rstest]
    #[case::mana_is_no_word(r#"{"Activated":{"cost":[{"Mana":"{B}"}, "Tap"],"effects":[{"AddMana":{"mana":{"Fixed":["Black"]}}}]}}"#, BLACK, GREEN)]
    #[case::another_kind(
        r#"{"Static":{"affected":{"Each":[{"Color":"Black"}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        BLACK,
        land("Island")
    )]
    #[case::the_same_word(
        r#"{"Static":{"affected":{"Each":[{"Color":"Black"}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        BLACK,
        BLACK
    )]
    #[case::no_instance(r#"{"Keyword":"Flying"}"#, BLACK, GREEN)]
    fn nothing_else_changes(#[case] before: &str, #[case] from: TextWord, #[case] to: TextWord) {
        let body = rules(before);
        assert!(Arc::ptr_eq(&ability(&body, &from, &to), &body));
    }

    #[rstest]
    #[case::landwalk(
        r#"{"Landwalk":[{"Subtype":"Swamp"}]}"#,
        land("Swamp"),
        land("Island"),
        r#"{"Landwalk":[{"Subtype":"Island"}]}"#
    )]
    #[case::protection(
        r#"{"Protection":[{"Color":"Black"}]}"#,
        BLACK,
        GREEN,
        r#"{"Protection":[{"Color":"Green"}]}"#
    )]
    fn a_keyword_reads_the_new_word(
        #[case] before: &str,
        #[case] from: TextWord,
        #[case] to: TextWord,
        #[case] after: &str,
    ) {
        let before: Keyword = serde_json::from_str(before).unwrap();
        let after: Keyword = serde_json::from_str(after).unwrap();
        assert_eq!(keyword(&before, &from, &to), after);
    }

    #[rstest]
    #[case::two_colors_to_one(
        r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Color":"Black"},{"Color":"White"}]}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"AnyOf":[{"Color":"Green"},{"Color":"Green"}]}]},"mods":[{"AddKeyword":"Flying"}]}}"#
    )]
    #[case::the_chosen_word_stays(
        r#"{"Static":{"affected":{"Each":[{"Color":"Green"},{"Not":{"Color":"Red"}}]},"mods":[{"AddKeyword":"Flying"}]}}"#,
        r#"{"Static":{"affected":{"Each":[{"Color":"Green"},{"Not":{"Color":"Green"}}]},"mods":[{"AddKeyword":"Flying"}]}}"#
    )]
    fn every_color_word_becomes_the_chosen_one(#[case] before: &str, #[case] after: &str) {
        assert_eq!(
            ability(&rules(before), &TextWord::Lc4EveryColor, &GREEN),
            rules(after)
        );
    }

    #[rstest]
    #[case::only_the_chosen_word(r#"{"Protection":[{"Color":"Green"}]}"#)]
    #[case::a_land_type(r#"{"Landwalk":[{"Subtype":"Swamp"}]}"#)]
    fn every_color_word_leaves_the_rest(#[case] before: &str) {
        let before: Keyword = serde_json::from_str(before).unwrap();
        assert_eq!(keyword(&before, &TextWord::Lc4EveryColor, &GREEN), before);
        assert_eq!(
            keyword(&before, &TextWord::Lc4EveryColor, &land("Island")),
            before
        );
    }

    #[test]
    fn a_type_line_changes_its_subtype_once() {
        let mut held = vec![Subtype("Goblin".into()), Subtype("Elf".into())];
        subtypes(&mut held, &land("Goblin"), &land("Elf"));
        assert_eq!(held, vec![Subtype("Elf".into())]);
        subtypes(&mut held, &BLACK, &GREEN);
        assert_eq!(held, vec![Subtype("Elf".into())]);
    }
}
