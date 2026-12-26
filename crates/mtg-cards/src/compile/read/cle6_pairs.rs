//! "As an additional cost to cast this spell, you may sacrifice one or more creatures. When you do, copy this spell for
//! each creature sacrificed this way.": an additional cost paid any number of times and the trigger that copies the spell
//! for each time (CR 603.12a), one clause of two abilities in order. "As this creature enters or is turned face up, it
//! becomes your choice of 5/1 or 1/5.": one choice of forms for either event, two replacements of the same forms.
//! "Remove a +1/+1 counter or a charge counter from a permanent you control": two activated abilities that differ in the
//! kind of counter alone.

use crate::ability::Ability;
use crate::cost::{Cost, CostItem};
use crate::modify::Modification;
use crate::refs::{Pred, Selector};
use crate::seek::Seek as _;
use crate::trigger::{ReplaceBy, ReplaceWhen};
use crate::value::{Amount, CounterKind};
use mtg_core::card::CardType;

/// The trigger that copies the spell once for each time its additional cost was paid.
const COPIES: &str = r#"{"Triggered":{"when":{"SpellCast":{"what":["This"],"by":"You"}},"if":{"Compare":{"left":"AdditionalPaid","op":"Ge","right":1}},"from":"Stack","effects":[{"CopySpell":{"what":"This","count":"AdditionalPaid"}}]}}"#;

/// The types a cost of the clause may name, with their noun.
const NOUNS: [(CardType, &str); 4] = [
    (CardType::Creature, "creature"),
    (CardType::Artifact, "artifact"),
    (CardType::Enchantment, "enchantment"),
    (CardType::Land, "land"),
];

fn written(noun: &str) -> String {
    format!(
        "As an additional cost to cast ~, you may sacrifice one or more {noun}s. When you do, copy ~ for each {noun} sacrificed this way."
    )
}

/// The choice of forms as the permanent enters written for either event, when the second ability is the same choice as it
/// is turned face up.
fn either_event(first: &Ability, second: &Ability) -> Vec<String> {
    let turned = match first {
        Ability::Replacement {
            when: ReplaceWhen::Enters { what, .. },
            by: by @ ReplaceBy::BecomesChoice(_),
            ..
        } if *what == Selector::this() => turned_up(by),
        _ => return Vec::new(),
    };
    if turned.as_ref() != Some(second) {
        return Vec::new();
    }
    crate::compile::written_variants(first)
        .iter()
        .filter_map(|text| text.strip_prefix(ENTERS))
        .map(|rest| format!("{EITHER}{rest}"))
        .collect()
}

/// The start of the clause for a permanent that enters, and for either event.
const ENTERS: &str = "As ~ enters, it becomes your choice of ";
const EITHER: &str = "As ~ enters or is turned face up, it becomes your choice of ";

fn turned_up(by: &ReplaceBy) -> Option<Ability> {
    replacement(r#"{"TurnedFaceUp":{"what":["This"]}}"#, by)
}

fn replacement(when: &str, by: &ReplaceBy) -> Option<Ability> {
    let when: serde_json::Value = serde_json::from_str(when).ok()?;
    serde_json::from_value(serde_json::json!({"Replacement": {"when": when, "by": by}})).ok()
}

/// The two choices of sizes of the clause for either event.
fn read_either(text: &str) -> Option<Vec<Ability>> {
    let sizes = text.strip_prefix(EITHER)?.strip_suffix('.')?;
    let forms = sizes
        .split(" or ")
        .map(|size| {
            let (power, toughness) = size.split_once('/')?;
            Some(vec![Modification::SetPT {
                power: Amount::Fixed(power.parse().ok()?),
                toughness: Amount::Fixed(toughness.parse().ok()?),
            }])
        })
        .collect::<Option<Vec<_>>>()?;
    let by = ReplaceBy::BecomesChoice(forms);
    Some(vec![
        replacement(r#"{"Enters":{"what":["This"]}}"#, &by)?,
        turned_up(&by)?,
    ])
}

/// The kind of counter the one part of the ability's cost that removes a counter takes, taken out of the ability.
fn without_counter(ability: &Ability) -> Option<(CounterKind, serde_json::Value)> {
    let Ability::Activated { cost, .. } = ability else {
        return None;
    };
    let mut kinds = cost
        .0
        .iter()
        .enumerate()
        .filter_map(|(at, item)| match item {
            CostItem::RemoveCounters {
                counter: Some(kind),
                count: Amount::Fixed(1),
                ..
            } => Some((at, kind.clone())),
            _ => None,
        });
    let (at, kind) = kinds.next().filter(|_| kinds.next().is_none())?;
    let mut json = serde_json::to_value(ability).ok()?;
    json.pointer_mut(&format!("/Activated/cost/{at}/RemoveCounters"))?
        .as_object_mut()?
        .remove("counter");
    Some((kind, json))
}

/// "a +1/+1 counter", "an oil counter"; `None` for a kind that is no plain name.
fn counter_noun(kind: &CounterKind) -> Option<String> {
    let json = serde_json::to_value(kind).ok()?;
    let name = json.as_str().or_else(|| json.get("Other")?.as_str())?;
    let article = if name.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    };
    Some(format!("{article} {name} counter"))
}

/// Two activated abilities alike but for the kind of counter their cost removes, as the one ability they stand for.
fn either_counter(first: &Ability, second: &Ability) -> Vec<String> {
    let (Some((one, alike)), Some((other, same))) =
        (without_counter(first), without_counter(second))
    else {
        return Vec::new();
    };
    if alike != same || one == other {
        return Vec::new();
    }
    let (Some(one), Some(other)) = (counter_noun(&one), counter_noun(&other)) else {
        return Vec::new();
    };
    let one = format!("emove {one} from ");
    crate::compile::written_variants(first)
        .iter()
        .filter(|text| text.matches(&one).count() == 1)
        .map(|text| {
            let both = one.replace(" from ", &format!(" or {other} from "));
            text.replace(&one, &both)
        })
        .collect()
}

/// Every wording of the two abilities as one clause; empty for any other two.
pub(super) fn texts(first: &Ability, second: &Ability) -> Vec<String> {
    if matches!(first, Ability::Replacement { .. }) {
        return either_event(first, second);
    }
    if matches!(first, Ability::Activated { .. }) {
        return either_counter(first, second);
    }
    let Ability::AdditionalCost {
        cost,
        required: false,
        repeatable: true,
    } = first
    else {
        return Vec::new();
    };
    let [
        CostItem::Sacrifice {
            filter,
            count: Amount::Fixed(1),
        },
    ] = cost.0.as_slice()
    else {
        return Vec::new();
    };
    if serde_json::from_str::<Ability>(COPIES).ok().as_ref() != Some(second) {
        return Vec::new();
    }
    NOUNS
        .iter()
        .filter(|(kind, _)| filter.0.as_slice() == [Pred::Type(*kind)])
        .map(|(_, noun)| written(noun))
        .collect()
}

/// The two abilities of the clause, or `None` for another text; the caller checks that they write back as the text.
pub(super) fn read(text: &str) -> Option<Vec<Ability>> {
    if text.starts_with(EITHER) {
        return read_either(text);
    }
    let (_, rest) = text.cut_once(", you may sacrifice one or more ")?;
    let (nouns, _) = rest.cut_once("s. When you do, copy ")?;
    let (kind, _) = NOUNS.iter().find(|(_, noun)| *noun == nouns)?;
    let cost = CostItem::Sacrifice {
        filter: Selector(vec![Pred::Type(*kind)]),
        count: Amount::Fixed(1),
    };
    Some(vec![
        Ability::AdditionalCost {
            cost: Cost(vec![cost]),
            required: false,
            repeatable: true,
        },
        serde_json::from_str(COPIES).ok()?,
    ])
}
