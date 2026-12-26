//! "Cast a spell with mana value 2 or less" limits the spell (`CastFromZone.spell`), "cast target card with mana value 2 or
//! less" the card. The readers and writers of both speak of cards: a reading of a text about a spell is turned into the
//! limit on the spell ([`limited`]), and a limit on the spell is written as the card with those qualities is, in the
//! wordings that say "spell" ([`texts`]).

use crate::seek::Seek as _;
use std::cell::Cell;

use serde_json::{Value, json};

use crate::ability::Ability;

/// The name a written choice gives the card picked.
const PICKED: &str = "mp1_picked";
/// The name a written repeat gives the card of a pass.
const PASS: &str = "mp1_card";
/// The name a written repeat over a whole group gives the card of a pass, as the readers name it.
const GROUP_PASS: &str = "card";

thread_local! {
    /// How many twins of [`texts`] are being written: their parts are written as the cards they speak of.
    static TWINS: Cell<u32> = const { Cell::new(0) };
}

/// Counts a twin as being written while it lives.
struct Twin;

impl Twin {
    fn begin() -> Twin {
        TWINS.set(TWINS.get() + 1);
        Twin
    }
}

impl Drop for Twin {
    fn drop(&mut self) {
        TWINS.set(TWINS.get().saturating_sub(1));
    }
}

/// What a text says the spell is limited by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    /// "cast a spell with ...", "cast an instant or sorcery spell from ...".
    cast: bool,
    /// "if that spell's mana value is ...", "if it's a spell with ...".
    condition: bool,
}

impl Said {
    fn of(text: &str) -> Said {
        let text = text.to_ascii_lowercase();
        let cast = text.match_indices("cast ").any(|(at, _)| {
            let after = &text[at..];
            let sentence = after.split_once('.').map_or(after, |(first, _)| first);
            sentence
                .place_of("spell")
                .is_some_and(|spell| !sentence[..spell].contains("card"))
        });
        let condition = text.split("if ").skip(1).any(|after| {
            let sentence = after.split_once('.').map_or(after, |(first, _)| first);
            sentence.contains("spell")
                && (sentence.contains("spell's mana value")
                    || sentence.starts_with("it's a")
                    || sentence.starts_with("the two spells"))
        });
        Said { cast, condition }
    }
}

/// The ability with every limit on a card cast that `text` states for the spell set on the spell; `None` when it holds none.
pub fn limited(ability: &Ability, text: &str) -> Option<Ability> {
    let json = serde_json::to_string(ability).ok()?;
    if !json.contains("\"CastFromZone\"") {
        return None;
    }
    let said = Said::of(text);
    if !said.cast && !said.condition {
        return None;
    }
    let whole: Value = serde_json::from_str(&json).ok()?;
    let mut changed = whole.clone();
    limit(&mut changed, &whole, said).then_some(())?;
    serde_json::from_value(changed).ok()
}

/// The wordings of an ability that limits the spell cast; `None` for any other ability.
pub(super) fn texts(
    ability: &Ability,
    written: impl Fn(&Ability) -> Vec<String>,
) -> Option<Vec<String>> {
    let json = serde_json::to_string(ability).ok()?;
    if !json.contains("\"CastFromZone\"") && !json.contains("\"P160CastWithin\"") {
        return None;
    }
    let whole: Value = serde_json::from_str(&json).ok()?;
    let limits = limits_a_spell(&whole);
    let totals = json.contains("\"P160CastWithin\"") && json.contains("\"total\":");
    if !limits && !totals {
        return None;
    }
    let mut found: Vec<String> = Vec::new();
    let mut any = false;
    let kept = format!("\"{}\"", super::library::KEPT);
    let picked = format!("\"{PICKED}\"");
    // The writers of a look at the top of a library know the card picked by its name.
    let names: &[&str] = if json.contains(&kept) {
        &[&picked]
    } else {
        &[&picked, &kept]
    };
    for style in [Style::Choice, Style::NonlandChoice, Style::Group, Style::If] {
        let mut twin = whole.clone();
        if !unlimit(&mut twin, style) {
            continue;
        }
        any = true;
        let twin = twin.to_string();
        for name in names {
            if *name != picked && !twin.contains(&picked) {
                continue;
            }
            let Ok(twin) = serde_json::from_str::<Ability>(&twin.swap_all(&picked, name)) else {
                continue;
            };
            let wordings = {
                let _writing = Twin::begin();
                written(&twin)
            };
            for text in wordings {
                // The wording speaks of a spell, or it words another rule.
                let said = limited(&twin, &text).is_some_and(|same| {
                    serde_json::to_string(&same).is_ok_and(|same| !same.contains(*name))
                });
                if said && !found.contains(&text) {
                    found.push(text);
                }
            }
        }
    }
    if limits {
        super::r119_01_wholes::r119_01_add_wholes(ability, &mut found);
        super::render::clread10_until_add(ability, &mut found);
    } else {
        found.extend(written(ability));
    }
    (any || limits).then_some(found)
}

/// Whether a cast in `value` limits the spell.
fn limits_a_spell(value: &Value) -> bool {
    match value {
        Value::Object(fields) => fields.iter().any(|(name, inner)| {
            (matches!(name.as_str(), "CastFromZone" | "P160CastWithin")
                && inner.get("spell").is_some())
                || limits_a_spell(inner)
        }),
        Value::Array(items) => items.iter().any(limits_a_spell),
        _ => false,
    }
}

/// The ability as a card whose text is `text` has it.
#[cfg(test)]
pub(crate) fn compiled(ability: &Ability, text: &str) -> Ability {
    limited(ability, text).unwrap_or_else(|| ability.clone())
}

/// Leaves out the wordings that limit the spell of an ability that limits the card.
pub(super) fn keep_cards(ability: &Ability, texts: &mut Vec<String>) {
    if TWINS.get() == 0
        && texts.iter().any(|text| {
            let said = Said::of(text);
            said.cast || said.condition
        })
    {
        texts.retain(|text| limited(ability, text).is_none());
    }
}

/// Whether the predicate says where a card is or which card it is, not what the spell is.
fn is_place(pred: &Value) -> bool {
    match pred {
        Value::String(name) => name == "TopOfLibrary",
        Value::Object(fields) => fields.iter().all(|(key, value)| match key.as_str() {
            "In" | "OwnedBy" | "Is" | "ExiledWith" | "SameCard" | "HasCounter" => true,
            "AnyOf" => value.as_array().is_some_and(|any| any.iter().all(is_place)),
            "Not" => is_place(value),
            _ => false,
        }),
        _ => false,
    }
}

/// Whether the predicate says what the spell is.
fn is_quality(pred: &Value) -> bool {
    match pred {
        Value::String(name) => matches!(name.as_str(), "Multicolored" | "Colorless" | "Historic"),
        Value::Object(fields) => fields.iter().all(|(key, value)| match key.as_str() {
            "Type" | "Subtype" | "Supertype" | "Color" | "Compare" | "SharesType" | "Test" => true,
            "AnyOf" => value
                .as_array()
                .is_some_and(|any| any.iter().all(is_quality)),
            "Not" => is_quality(value),
            _ => false,
        }),
        _ => false,
    }
}

fn nonland() -> Value {
    json!({ "Not": { "Type": "Land" } })
}

/// Splits a selector into where the cards are and what the spell is; `None` when it says nothing of the spell but that it
/// is no land, or something that is neither.
fn split(selector: &[Value]) -> Option<(Vec<Value>, Vec<Value>)> {
    let (places, qualities): (Vec<Value>, Vec<Value>) =
        selector.iter().cloned().partition(is_place);
    if !qualities.iter().all(is_quality) {
        return None;
    }
    let spell: Vec<Value> = qualities
        .into_iter()
        .filter(|pred| *pred != nonland())
        .collect();
    (!spell.is_empty() && !places.is_empty()).then_some((places, spell))
}

/// How often the ability names what `name` binds.
fn uses(value: &Value, name: &str) -> usize {
    match value {
        Value::Array(items) => items.iter().map(|item| uses(item, name)).sum(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| {
                usize::from(key == "Bound" && value.as_str() == Some(name)) + uses(value, name)
            })
            .sum(),
        _ => 0,
    }
}

/// The name `what` binds (`{"Bound": name}`).
fn bound(what: &Value) -> Option<&str> {
    let fields = what.as_object()?;
    (fields.len() == 1).then_some(())?;
    fields.get("Bound")?.as_str()
}

/// The only effect of a list, a cast of the card `name` with no limit on the spell.
fn cast_of<'a>(effects: &'a Value, name: &str) -> Option<&'a Value> {
    let [effect] = effects.as_array()?.as_slice() else {
        return None;
    };
    let cast = effect.get("CastFromZone")?;
    (bound(cast.get("what")?)? == name && cast.get("spell").is_none()).then_some(cast)
}

/// Moves the limits on the cards cast to the spells, everywhere in `value`; whether it changed anything.
fn limit(value: &mut Value, whole: &Value, said: Said) -> bool {
    let mut changed = false;
    match value {
        Value::Object(fields) => {
            for (_, inner) in fields.iter_mut() {
                changed |= limit(inner, whole, said);
            }
        }
        Value::Array(items) => {
            for item in items.iter_mut() {
                changed |= limit(item, whole, said);
            }
            if said.cast {
                while let Some((at, taken, effect)) = (0..items.len()).find_map(|at| {
                    limit_at(&items[at..], whole).map(|(taken, effect)| (at, taken, effect))
                }) {
                    items.splice(at..at + taken, [effect]);
                    changed = true;
                }
            }
            if said.condition {
                for item in items.iter_mut() {
                    // The card is cast if it fits, or it is the group of those that fit.
                    let cast = limit_if(item).or_else(|| {
                        item.get("CastFromZone")?;
                        limit_at(std::slice::from_ref(item), whole).map(|(_, cast)| cast)
                    });
                    if let Some(cast) = cast {
                        *item = cast;
                        changed = true;
                    }
                }
            }
        }
        _ => {}
    }
    changed
}

/// The effect that limits the spell in place of the first effects of a list, with how many it replaces.
fn limit_at(effects: &[Value], whole: &Value) -> Option<(usize, Value)> {
    let first = effects.first()?;
    // "Cast a spell with mana value 2 or less from your hand", as the cards of a group.
    if let Some(cast) = first.get("CastFromZone") {
        (cast.get("spell").is_none() && cast.get("transformed").is_none()).then_some(())?;
        let (places, spell) = split(cast.get("what")?.get("Each")?.as_array()?)?;
        let mut cast = cast.clone();
        cast["what"] = json!({ "Each": places });
        cast["spell"] = Value::Array(spell);
        return Some((1, json!({ "CastFromZone": cast })));
    }
    // "Cast any number of spells with mana value 5 or less from among them".
    if let Some(repeat) = first.get("RepeatEach") {
        let name = repeat.get("as")?.as_str()?;
        let cast = cast_of(repeat.get("effects")?, name)?;
        let (places, spell) = split(repeat.get("over")?.get("Each")?.as_array()?)?;
        // The player casts them in the order they choose (CR 608.2g).
        if let Some(mut within) = budget(cast) {
            within["from"] = json!({ "Each": places });
            within["spell"] = Value::Array(spell);
            return Some((1, json!({ "P160CastWithin": within })));
        }
        let mut cast = cast.clone();
        cast["spell"] = Value::Array(spell);
        let mut repeat = repeat.clone();
        repeat["over"] = json!({ "Each": places });
        repeat["effects"] = json!([{ "CastFromZone": cast }]);
        return Some((1, json!({ "RepeatEach": repeat })));
    }
    let second = effects.get(1)?;
    // "... with total mana value 10 or less from among them", as cards picked within the total and cast in turn.
    if let Some(choice) = first.get("ChooseWithin") {
        let name = choice.get("as")?.as_str()?;
        let total = choice.get("within")?.get("TotalManaValueAtMost")?;
        (choice.as_object()?.len() == 3 && uses(whole, name) == 1).then_some(())?;
        let repeat = second.get("RepeatEach")?;
        (bound(repeat.get("over")?)? == name).then_some(())?;
        let cast = cast_of(repeat.get("effects")?, repeat.get("as")?.as_str()?)?;
        let mut within = budget(cast)?;
        within["from"] = choice.get("from")?.clone();
        within["total"] = total.clone();
        return Some((2, json!({ "P160CastWithin": within })));
    }
    // A card picked among those in a zone, then cast.
    let choice = first.get("Choose")?.as_object()?;
    choice
        .keys()
        .all(|key| ["from", "count", "as", "who"].contains(&key.as_str()))
        .then_some(())?;
    let name = choice.get("as")?.as_str()?;
    (uses(whole, name) == 1).then_some(())?;
    let count = choice.get("count")?;
    (count.get("min")? == &json!(0)).then_some(())?;
    let (places, spell) = split(choice.get("from")?.get("Each")?.as_array()?)?;
    if let Some(cast) = second.get("CastFromZone") {
        (count.get("max")? == &json!(1)
            && bound(cast.get("what")?)? == name
            && cast.get("spell").is_none()
            && cast.get("who") == choice.get("who"))
        .then_some(())?;
        let mut cast = cast.clone();
        cast["what"] = json!({ "Each": places });
        cast["spell"] = Value::Array(spell);
        return Some((2, json!({ "CastFromZone": cast })));
    }
    // "Cast up to two sorcery spells with mana value 3 or less from among them".
    let repeat = second.get("RepeatEach")?;
    (bound(repeat.get("over")?)? == name).then_some(())?;
    let cast = cast_of(repeat.get("effects")?, repeat.get("as")?.as_str()?)?;
    (cast.get("who") == choice.get("who")).then_some(())?;
    let mut within = budget(cast)?;
    within["from"] = json!({ "Each": places });
    within["most"] = count.get("max")?.clone();
    within["spell"] = Value::Array(spell);
    Some((2, json!({ "P160CastWithin": within })))
}

/// The fields of a cast within a budget that a cast in each pass of a repeat has; `None` when it has others.
fn budget(cast: &Value) -> Option<Value> {
    let fields = cast.as_object()?;
    fields
        .keys()
        .all(|key| ["what", "free", "who"].contains(&key.as_str()))
        .then_some(())?;
    let mut fields = fields.clone();
    fields.remove("what");
    Some(Value::Object(fields))
}

/// "You may cast it if that spell's mana value is 4 or less", as a condition on the card.
fn limit_if(effect: &Value) -> Option<Value> {
    let when = effect.get("If")?;
    let [then] = when.get("then")?.as_array()?.as_slice() else {
        return None;
    };
    let cast = then.get("CastFromZone")?;
    (cast.get("spell").is_none() && cast.get("transformed").is_none()).then_some(())?;
    // What happens to a card not cast is the same when it did not fit.
    (when.get("otherwise") == cast.get("otherwise")).then_some(())?;
    let name = bound(cast.get("what")?)?;
    let condition = when.get("condition")?;
    let (spell, rest) = match condition.get("All").and_then(Value::as_array) {
        Some(all) => {
            let (last, before) = all.split_last()?;
            (asked_of(last, name)?, before.to_vec())
        }
        None => (asked_of(condition, name)?, Vec::new()),
    };
    let mut cast = cast.clone();
    cast["spell"] = Value::Array(spell);
    let cast = json!({ "CastFromZone": cast });
    let condition = match rest.as_slice() {
        [] => return Some(cast),
        [one] => one.clone(),
        several => json!({ "All": several }),
    };
    let mut when = when.clone();
    when["condition"] = condition;
    when["then"] = json!([cast]);
    Some(json!({ "If": when }))
}

/// What a condition asks of the card `name`.
fn asked_of(condition: &Value, name: &str) -> Option<Vec<Value>> {
    if let Some(matches) = condition.get("Matches") {
        (bound(matches.get("subject")?)? == name).then_some(())?;
        let selector = matches.get("selector")?.as_array()?;
        selector.iter().all(is_quality).then_some(())?;
        let spell: Vec<Value> = selector
            .iter()
            .filter(|pred| **pred != nonland())
            .cloned()
            .collect();
        return (!spell.is_empty()).then_some(spell);
    }
    let compare = condition.get("Compare")?;
    let stat = compare.get("left")?.get("Stat")?;
    (bound(stat.get("of")?)? == name && stat.get("stat")? == "ManaValue").then_some(())?;
    Some(vec![json!({ "Compare": {
        "stat": "ManaValue", "op": compare.get("op")?, "to": compare.get("right")?
    } })])
}

/// How a limit on the spell is written as one on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    /// A card picked, then cast.
    Choice,
    /// The same, among nonland cards.
    NonlandChoice,
    /// The cards of a group are cast.
    Group,
    /// The card is cast if it fits.
    If,
}

/// Turns the limits on the spells into limits on the cards in one style, everywhere in `value`; whether the style writes
/// any of them.
fn unlimit(value: &mut Value, style: Style) -> bool {
    let mut changed = false;
    match value {
        Value::Object(fields) => {
            for (_, inner) in fields.iter_mut() {
                changed |= unlimit(inner, style);
            }
        }
        Value::Array(items) => {
            let mut at = 0;
            while at < items.len() {
                if let Some(effects) = unlimit_at(&items[at], style) {
                    let many = effects.len();
                    items.splice(at..=at, effects);
                    at += many;
                    changed = true;
                    continue;
                }
                changed |= unlimit(&mut items[at], style);
                at += 1;
            }
        }
        _ => {}
    }
    changed
}

/// The cards in the places that have the qualities.
fn cards(places: &Value, spell: &Value, style: Style) -> Option<Value> {
    let mut selector = match places.get("Each") {
        Some(each) => each.as_array()?.clone(),
        None => vec![json!({ "Is": places })],
    };
    if style == Style::NonlandChoice {
        selector.push(nonland());
    }
    selector.extend(spell.as_array()?.iter().cloned());
    Some(json!({ "Each": selector }))
}

fn unlimit_at(effect: &Value, style: Style) -> Option<Vec<Value>> {
    if let Some(within) = effect.get("P160CastWithin") {
        return unlimit_within(within, style);
    }
    if let Some(repeat) = effect.get("RepeatEach") {
        let [only] = repeat.get("effects")?.as_array()?.as_slice() else {
            return None;
        };
        let cast = only.get("CastFromZone")?;
        let spell = cast.get("spell")?;
        (style != Style::If && bound(cast.get("what")?) == repeat.get("as")?.as_str())
            .then_some(())?;
        let mut repeat = repeat.clone();
        repeat["over"] = cards(repeat.get("over")?, spell, style)?;
        let mut cast = cast.clone();
        cast.as_object_mut()?.remove("spell");
        repeat["effects"] = json!([{ "CastFromZone": cast }]);
        return Some(vec![json!({ "RepeatEach": repeat })]);
    }
    let cast = effect.get("CastFromZone")?;
    let spell = cast.get("spell")?;
    let mut plain = cast.clone();
    plain.as_object_mut()?.remove("spell");
    let what = cast.get("what")?;
    match style {
        Style::Group => {
            plain["what"] = cards(what, spell, style)?;
            Some(vec![json!({ "CastFromZone": plain })])
        }
        Style::Choice | Style::NonlandChoice => {
            what.get("Each")?;
            plain["what"] = json!({ "Bound": PICKED });
            let mut choice = json!({
                "from": cards(what, spell, style)?, "count": { "min": 0, "max": 1 }, "as": PICKED
            });
            if let Some(who) = cast.get("who") {
                choice["who"] = who.clone();
            }
            Some(vec![
                json!({ "Choose": choice }),
                json!({ "CastFromZone": plain }),
            ])
        }
        Style::If => {
            bound(what)?;
            let mut when = json!({
                "condition": { "Matches": { "subject": what, "selector": spell } },
                "then": [{ "CastFromZone": plain }]
            });
            if let Some(otherwise) = cast.get("otherwise") {
                when["otherwise"] = otherwise.clone();
            }
            Some(vec![json!({ "If": when })])
        }
    }
}

/// A cast within a budget as cards picked and cast in turn.
fn unlimit_within(within: &Value, style: Style) -> Option<Vec<Value>> {
    let from = within.get("from")?;
    let mut cast = within.clone();
    for field in ["from", "most", "spell", "total"] {
        cast.as_object_mut()?.remove(field);
    }
    cast["what"] = json!({ "Bound": PASS });
    let from = match within.get("spell") {
        Some(spell) => cards(from, spell, style)?,
        None => from.clone(),
    };
    if within.get("most").is_none() && within.get("total").is_none() {
        cast["what"] = json!({ "Bound": GROUP_PASS });
        return (style != Style::If && within.get("spell").is_some()).then(|| {
            vec![json!({ "RepeatEach": {
                "over": from, "as": GROUP_PASS, "effects": [{ "CastFromZone": cast }]
            } })]
        });
    }
    let choice = match (within.get("most"), within.get("total")) {
        (Some(most), None) => json!({ "Choose": {
            "from": from, "count": { "min": 0, "max": most }, "as": PICKED
        } }),
        (None, Some(total)) => json!({ "ChooseWithin": {
            "from": from, "within": { "TotalManaValueAtMost": total }, "as": PICKED
        } }),
        _ => return None,
    };
    Some(vec![
        choice,
        json!({ "RepeatEach": {
            "over": { "Bound": PICKED }, "as": PASS, "effects": [{ "CastFromZone": cast }]
        } }),
    ])
}

#[cfg(test)]
mod tests {
    //! Goal: a text that says "spell" limits the spell and one that says "card" the card: the reading of the first gets the limit on the spell and is written back as the text, the reading that limits the card is never written as a text about a spell, and a text about a card keeps its limit on the card.
    use rstest::rstest;

    use super::*;
    use crate::compile::read::clause;
    use crate::compile::read::render::written_variants;
    use crate::compile::{ClauseKind, same_text};

    fn writes(ability: &Ability, text: &str) -> bool {
        written_variants(ability)
            .iter()
            .any(|written| same_text(written, text))
    }

    #[rstest]
    #[case::from_your_hand(
        "You may cast a spell with mana value 4 or less from your hand without paying its mana cost."
    )]
    fn a_text_about_a_spell_limits_the_spell(#[case] text: &str) {
        let read = clause(text, ClauseKind::Spell, false).unwrap();
        let spell = limited(&read, text).unwrap();
        assert!(
            serde_json::to_string(&spell)
                .unwrap()
                .contains("\"spell\":["),
            "{spell:?}"
        );
        assert!(writes(&spell, text), "{:?}", written_variants(&spell));
        assert!(!writes(&read, text), "{:?}", written_variants(&read));
        assert!(limited(&spell, text).is_none());
    }

    #[rstest]
    #[case::a_target_card(
        "You may cast target instant or sorcery card with mana value 3 or less from your graveyard without paying its mana cost."
    )]
    fn a_text_about_a_card_limits_the_card(#[case] text: &str) {
        let read = clause(text, ClauseKind::Spell, false).unwrap();
        assert!(limited(&read, text).is_none());
        assert!(writes(&read, text), "{:?}", written_variants(&read));
    }
}
