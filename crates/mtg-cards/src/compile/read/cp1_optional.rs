//! cp1: the optional steps and payments of a trigger in every form their data keeps them, around the words mp1 writes.
//! A payment is said in the words of the cost part it pays ("remove a counter from a permanent you control", "put a
//! card from your graveyard on the bottom of your library", "tap two untapped creatures and/or Treasures you control",
//! "sacrifice an artifact, enchantment, or token") or, where the part is also a step, in that step's words ("draw cards
//! equal to its power"); another player's payment of damage is "have ~ deal 4 damage to them". "If you do" asks whether
//! the optional steps were done in each form a translation keeps it: the objects a step bound are one or more (CR
//! 603.12, 608.2c). A step after a payment that counts the same number as the payment says "that many".

use crate::ability::Ability;
use crate::compile::read::ability_json::{ability_of, value_of};
use crate::compile::read::distinct::Distinct as _;
use crate::cost::{Cost, CostItem};
use crate::effect::Effect;
use crate::refs::{Pred, Ref, Selector, ZoneKind};
use crate::seek::Seek as _;
use crate::trigger::TriggerPattern;
use crate::value::{Amount, Cmp, Condition, CounterKind};

use super::selectors::{Form, phrase_text, type_name};
use super::triggers::article;

/// The words of a payment no cost writer words, as said after "you may" or "unless you": every wording of a cost of
/// one part, or of two parts joined by "and" when one of them is worded here.
pub(super) fn cp1_cost_phrases(cost: &Cost, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    match cost.0.as_slice() {
        [one] => cp1_item_phrases(one, written),
        [first, second] => {
            let (ours, theirs) = (
                cp1_item_phrases(first, written),
                cp1_item_phrases(second, written),
            );
            if ours.is_empty() && theirs.is_empty() {
                return Vec::new();
            }
            let or_mp1 = |phrases: Vec<String>, item: &CostItem| {
                if phrases.is_empty() {
                    super::mp1_optional::mp1_item_phrase(item)
                        .into_iter()
                        .collect()
                } else {
                    phrases
                }
            };
            let (firsts, seconds): (Vec<String>, Vec<String>) =
                (or_mp1(ours, first), or_mp1(theirs, second));
            let mut found = Vec::new();
            for one in &firsts {
                for two in &seconds {
                    found.push(format!("{one} and {two}"));
                }
            }
            found
        }
        _ => Vec::new(),
    }
}

/// The wordings of one cost part as a payment, when the cost writers have none.
fn cp1_item_phrases(item: &CostItem, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let one = match item {
        CostItem::RemoveCountersAmong {
            counter,
            count,
            from,
        } => cp1_among(counter.as_ref(), count, from),
        CostItem::ToLibrary {
            from,
            filter,
            count,
            bottom,
        } => cp1_to_library(*from, filter, count, *bottom),
        CostItem::Sacrifice { filter, count } if count.is_one() => {
            cp1_kinds(filter).map(|kinds| format!("sacrifice {kinds}"))
        }
        CostItem::TapPermanents { filter, count } => cp1_tap_kinds(filter, count),
        CostItem::Behold {
            filter,
            count,
            exile: false,
        } if count.is_one() => phrase_text(filter, Form::Subject)
            .map(|noun| format!("behold {} {noun}", article(&noun))),
        CostItem::DamageToYou(amount) => return cp1_damage(amount),
        CostItem::Draw(count) => {
            return cp1_as_step(
                Effect::Draw {
                    who: Ref::You,
                    count: count.clone(),
                    bind: None,
                },
                written,
            );
        }
        CostItem::Discard { count, filter } => {
            return cp1_as_step(
                Effect::Discard {
                    who: Ref::You,
                    count: count.clone(),
                    random: false,
                    filter: filter.clone(),
                    by: None,
                    optional: false,
                    bind: None,
                },
                written,
            );
        }
        _ => None,
    };
    one.into_iter().collect()
}

/// "remove a counter from a permanent you control", "remove a counter from a creature or planeswalker you control",
/// "remove three quest counters from among permanents you control": counters the payer picks among their permanents.
fn cp1_among(counter: Option<&CounterKind>, count: &Amount, from: &Selector) -> Option<String> {
    let mut said = from.clone();
    if !said.0.contains(&Pred::ControlledBy(Ref::You)) {
        said.0.push(Pred::ControlledBy(Ref::You));
    }
    let counters = super::w2f_any_counters::w2f_text(counter, count)?;
    if count.is_one() {
        let noun = cp1_permanent_phrase(&said, Form::Subject)?;
        return Some(format!("remove {counters} from {} {noun}", article(&noun)));
    }
    let noun = cp1_permanent_phrase(&said, Form::All)?;
    Some(format!("remove {counters} from among {noun}"))
}

/// The phrase of permanents a player controls, "permanent you control" when nothing else is asked of them.
fn cp1_permanent_phrase(said: &Selector, form: Form) -> Option<String> {
    if said.0 == [Pred::ControlledBy(Ref::You)] {
        let noun = if form.plural() {
            "permanents you control"
        } else {
            "permanent you control"
        };
        return Some(noun.to_owned());
    }
    phrase_text(said, form)
}

/// "put a card from your graveyard on the bottom of your library": cards of the payer's zone put into their library.
fn cp1_to_library(
    from: ZoneKind,
    filter: &Selector,
    count: &Amount,
    bottom: bool,
) -> Option<String> {
    let zone = match from {
        ZoneKind::Graveyard => "graveyard",
        ZoneKind::Hand => "hand",
        _ => return None,
    };
    let cards = if filter.0.is_empty() {
        super::amounts::cards_text(count)?
    } else if count.is_one() {
        let noun = phrase_text(filter, Form::Subject)?;
        format!("{} {noun} card", article(&noun))
    } else {
        return None;
    };
    let end = if bottom { "bottom" } else { "top" };
    Some(format!(
        "put {cards} from your {zone} on the {end} of your library"
    ))
}

/// "an artifact, enchantment, or token", "a creature or token": one permanent of several kinds, a token among them.
fn cp1_kinds(filter: &Selector) -> Option<String> {
    let [Pred::AnyOf(sides)] = filter.0.as_slice() else {
        return None;
    };
    // The cost writers word the kinds without a token; this adds only the ones with it.
    if !sides.contains(&Pred::Token) || sides.len() < 2 {
        return None;
    }
    let mut words = sides
        .iter()
        .map(|side| match side {
            Pred::Token => Some("token".to_owned()),
            Pred::Type(kind) => Some(type_name(*kind).to_owned()),
            Pred::Subtype(kind) => Some(kind.0.clone()),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    // Cards list the token last: "an artifact, enchantment, or token".
    words.sort_by_key(|word| word == "token");
    let listed = cp1_or_list(&words)?;
    Some(format!("{} {listed}", article(&listed)))
}

/// "A or B", "A, B, or C".
fn cp1_or_list(words: &[String]) -> Option<String> {
    match words {
        [] => None,
        [one] => Some(one.clone()),
        [first, second] => Some(format!("{first} or {second}")),
        [rest @ .., last] => Some(format!("{}, or {last}", rest.join(", "))),
    }
}

/// "tap two untapped creatures and/or Treasures you control": permanents of either of two kinds, as many as asked.
fn cp1_tap_kinds(filter: &Selector, count: &Amount) -> Option<String> {
    let [Pred::AnyOf(sides)] = filter.0.as_slice() else {
        return None;
    };
    let plurals = sides
        .iter()
        .map(|side| match side {
            Pred::Type(kind) => Some(format!("{}s", type_name(*kind))),
            Pred::Subtype(kind) => Some(format!("{}s", kind.0)),
            _ => None,
        })
        .collect::<Option<Vec<String>>>()?;
    let [first, second] = plurals.as_slice() else {
        return None;
    };
    // "And/or" joins kinds only for two or more permanents.
    let Amount::Fixed(number @ 2..) = count else {
        return None;
    };
    let number = super::amounts::count_word(u32::try_from(*number).ok()?)?;
    Some(format!(
        "tap {number} untapped {first} and/or {second} you control"
    ))
}

/// "have ~ deal 4 damage to them", "have it deal damage to them equal to its power": another player's payment of
/// damage the card deals them.
fn cp1_damage(amount: &Amount) -> Vec<String> {
    let deals: Vec<String> = match amount {
        Amount::Fixed(number) if *number > 0 => vec![format!("{number} damage to them")],
        // The card's own power: "damage to them equal to its power".
        Amount::Stat {
            of: Ref::This,
            stat,
        } => super::amounts::stat_name(*stat)
            .map(|name| format!("damage to them equal to its {name}"))
            .into_iter()
            .collect(),
        _ => super::defining::value_texts(amount)
            .into_iter()
            .map(|value| format!("damage to them equal to {}", value.swap_all("~'s", "its")))
            .collect(),
    };
    let mut found = Vec::new();
    for source in ["~", "it"] {
        for dealt in &deals {
            found.push(format!("have {source} deal {dealt}"));
        }
    }
    found
}

/// The words of a step a cost part also is, as its payment: "draw cards equal to its power", "discard two cards".
fn cp1_as_step(step: Effect, written: fn(&Ability) -> Vec<String>) -> Vec<String> {
    let probe = Ability::Triggered {
        when: TriggerPattern::ZoneChange {
            what: Selector(vec![Pred::This]),
            from: None,
            to: Some(ZoneKind::Battlefield),
        },
        intervening_if: None,
        limit: None,
        from: ZoneKind::Battlefield,
        targets: Vec::new(),
        effects: vec![step],
    };
    let mut found = Vec::new();
    for text in written(&probe) {
        let Some(words) = text
            .strip_prefix("When ~ enters, ")
            .and_then(|rest| rest.strip_suffix('.'))
        else {
            continue;
        };
        if words.contains(". ") {
            continue;
        }
        let words = words.swap_all("~'s", "its");
        if !found.contains(&words) {
            found.push(words);
        }
    }
    found
}

/// Whether the condition asks whether the optional steps were done in a form translations keep it: the objects one of
/// the steps bound are at least one (`CountOf`), exactly one of a step that takes one, or counted in their zones.
pub(super) fn cp1_did(condition: &Condition, steps: &[Effect]) -> bool {
    let binds = |name: &str| {
        serde_json::to_string(steps).is_ok_and(|json| json.contains(&format!("\"as\":\"{name}\"")))
    };
    match condition {
        Condition::CountOf {
            subject: Ref::Bound(name),
            selector,
            op,
            right,
        } if selector.0.is_empty() => {
            matches!(
                (op, right),
                (Cmp::Ge | Cmp::Eq, Amount::Fixed(1)) | (Cmp::Gt, Amount::Fixed(0))
            ) && binds(name)
        }
        Condition::Compare {
            left: Amount::Count(counted),
            op: Cmp::Ge | Cmp::Eq,
            right: Amount::Fixed(1),
        } => match counted.0.as_slice() {
            [Pred::Is(Ref::Bound(name)), Pred::AnyOf(_)] | [Pred::Is(Ref::Bound(name))] => {
                binds(name)
            }
            _ => false,
        },
        _ => false,
    }
}

/// The steps a payment buys with the payment's number said again as "that many" ("you may draw cards equal to its
/// power. If you do, discard that many cards."); `None` when no step counts that number.
pub(super) fn cp1_that_many(cost: &Cost, steps: &[Effect]) -> Option<Vec<Effect>> {
    let [item] = cost.0.as_slice() else {
        return None;
    };
    let (CostItem::Draw(counted)
    | CostItem::Mill(counted)
    | CostItem::Discard { count: counted, .. }) = item
    else {
        return None;
    };
    if matches!(counted, Amount::Fixed(_)) {
        return None;
    }
    let number = serde_json::to_string(counted).ok()?;
    let json = serde_json::to_string(steps).ok()?;
    let said = json.swap_all(&format!(":{number}"), ":\"Triggering\"");
    (said != json)
        .then(|| serde_json::from_str(&said).ok())
        .flatten()
}

/// The wordings of a trigger whose search of the searcher's own zones names its cards with their owner, as the cards
/// say it: a card in your library, hand or graveyard is yours (CR 400.3), so "search your library for an enchantment
/// card" is the same search with the owner left out.
pub(super) fn cp1_wordings(
    ability: &Ability,
    written: fn(&Ability) -> Vec<String>,
    texts: &mut Vec<String>,
) {
    let Some(plain) = cp1_unowned(ability) else {
        return;
    };
    texts.add_new(written(&plain));
}

/// The ability with "owned by you" left out of each search of your own zones; `None` when no search names it.
fn cp1_unowned(ability: &Ability) -> Option<Ability> {
    let mut value = value_of(ability)?;
    let mut changed = false;
    cp1_unown(&mut value, &mut changed);
    changed.then(|| ability_of(&value).ok()).flatten()
}

/// Leaves `{"OwnedBy":"You"}` out of the filter of every search the payer makes of their own zones in the value.
fn cp1_unown(value: &mut serde_json::Value, changed: &mut bool) {
    use serde_json::{Value, json};
    match value {
        Value::Object(map) => {
            if let Some(Value::Object(search)) = map.get_mut("Search") {
                let own = |key: &str| search.get(key).is_none_or(|who| *who == json!("You"));
                if own("who")
                    && own("of")
                    && let Some(Value::Array(filter)) = search.get_mut("filter")
                {
                    let before = filter.len();
                    filter.retain(|pred| *pred != json!({ "OwnedBy": "You" }));
                    *changed |= filter.len() != before;
                }
            }
            for inner in map.values_mut() {
                cp1_unown(inner, changed);
            }
        }
        Value::Array(items) => {
            for inner in items {
                cp1_unown(inner, changed);
            }
        }
        _ => {}
    }
}
