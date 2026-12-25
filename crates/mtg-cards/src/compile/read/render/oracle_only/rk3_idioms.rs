//! rk3: abilities whose rules say in more steps or with more care what a proven card says shorter, worded as that card
//! (checker only). A card chosen from among the milled cards may also be one that a replacement exiled; the top card
//! revealed, put into the hand and then asked for its mana value; the source of damage named although the event names
//! it; a source on the battlefield said as "a creature". Sentences of their own: what happens when no card was put into
//! the hand, the creatures that are of the chosen type or not, two target players who each do something, all but the
//! chosen creatures, copies for each of the permanents that entered, and an owner's graveyard shuffled away.

use crate::compile::read::ability_json::value_of;
use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::super::super::selectors::{Form, phrase_text};
use super::twin_json::inner_mut;
use super::w4d_parts::{clauses, heads, parts, with_effects, wordings};
use crate::ability::Ability;
use crate::refs::{Bounds, TargetSpec, Targetable};
use crate::value::Amount;

/// The card types of permanents in the order the proven cards list them.
const RK3_PERMANENTS: [&str; 6] = [
    "Artifact",
    "Creature",
    "Enchantment",
    "Land",
    "Planeswalker",
    "Battle",
];

/// How the prints name the milled cards after "from among".
const RK3_MILLED: [&str; 2] = ["the milled cards", "the cards milled this way"];

/// Adds the wordings of an ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if matches!(ability, Ability::Static { .. }) {
        let cards: Vec<String> = texts
            .iter()
            .filter(|text| text.contains(" cards from your graveyard have "))
            .map(|text| text.swap_all(" from your graveyard have ", " in your graveyard have "))
            .collect();
        texts.extend(cards);
        return;
    }
    let effects = ability.effects();
    if effects.is_empty() || effects.len() > 8 {
        return;
    }
    let Some((value, steps)) = parts(ability) else {
        return;
    };
    texts.extend(rk3_in_plain_words(&value, &steps));
    texts.extend(rk3_another_target(&value));
    texts.extend(rk3_if_it_was(&value));
    texts.extend(rk3_returned_as(&value, &steps));
    texts.extend(rk3_top_card(&value, &steps));
    texts.extend(rk3_nothing_put(&value, &steps));
    texts.extend(rk3_dealer(&value, &steps));
    texts.extend(rk3_revealed_number(&value, &steps));
    for sentence in rk3_sentences(ability, &steps)
        .into_iter()
        .chain(rk3_if_the_top(&steps))
        .chain(rk3_may_take_the_top(&steps))
    {
        texts.extend(rk3_said(&value, &sentence));
    }
}

/// The one key of an object and what it holds.
fn step<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    let map = value.as_object()?;
    (map.len() == 1).then(|| map.get(key)).flatten()
}

/// The ability with `sentence` (no period, in lower case) for its effects, a limit or a timing after it kept.
fn rk3_said(value: &Value, sentence: &str) -> Vec<String> {
    let mut value = value.clone();
    let Some(inner) = inner_mut(&mut value).and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    inner.remove("targets");
    inner.insert("effects".to_owned(), json!([{"Draw": {}}]));
    wordings(&value)
        .iter()
        .filter_map(|text| {
            let (head, tail) = text
                .cut_once("Draw a card.")
                .or_else(|| text.cut_once("draw a card."))?;
            let opens = head.is_empty() || head.ends_with(": ") || head.ends_with(". ");
            let sentence = if opens {
                super::super::capitalize(sentence)
            } else {
                sentence.to_owned()
            };
            Some(format!("{head}{sentence}.{tail}"))
        })
        .collect()
}

/// The selector of the cards milled under `name`, as the proven cards write it: in the graveyard, whoever owns them.
fn rk3_milled_group(selector: &Value, name: &str) -> Option<Value> {
    let either = json!({"AnyOf": [{"In": "Graveyard"}, {"In": "Exile"}]});
    let milled = json!({"Is": {"Bound": name}});
    let list = selector.as_array()?;
    if !list.contains(&either) || !list.contains(&milled) {
        return None;
    }
    let mut group = vec![milled.clone(), json!({"In": "Graveyard"})];
    group.extend(
        list.iter()
            .filter(|pred| {
                **pred != either && **pred != milled && **pred != json!({"OwnedBy": "You"})
            })
            .map(rk3_types_in_order),
    );
    Some(Value::Array(group))
}

/// The wordings of the ability with each idiom said as the proven cards write it: the event of "~ or another Zombie you
/// control" as two events, a card named by a step before wherever it is now, a creature on the battlefield as "a
/// creature" (CR 109.2), and a choice that also reaches a milled card which a replacement exiled.
fn rk3_in_plain_words(value: &Value, steps: &[Value]) -> Vec<String> {
    let mut plain = value.clone();
    let two_events = rk3_two_events(&mut plain);
    let mut changed = two_events;
    changed |= rk3_on_battlefield(&mut plain);
    changed |= rk3_anywhere(&mut plain);
    // Another player's milled cards are not the choosing player's.
    let milled = steps.iter().find_map(|effect| {
        let mill = step(effect, "Mill")?;
        mill.get("who")
            .is_none()
            .then(|| mill.get("as")?.as_str())?
    });
    if let Some(name) = milled {
        changed |= rk3_from_milled(&mut plain, name);
    }
    if !changed {
        return Vec::new();
    }
    let mut found = wordings(&plain);
    if milled.is_some() {
        let again: Vec<String> = found
            .iter()
            .flat_map(|text| rk3_milled_said(text))
            .collect();
        found.extend(again);
    }
    if two_events {
        // The counters of the permanent the event names: "put +1/+1 counters on it equal to its power".
        let again: Vec<String> = found
            .iter()
            .filter(|text| {
                text.contains(" put a number of ") && text.contains(" equal to that spell's power")
            })
            .flat_map(|text| {
                let said = text
                    .swap_all(" put a number of ", " put ")
                    .swap_all(" equal to that spell's power", " equal to its power");
                [said.swap_all(" on that creature ", " on it "), said]
            })
            .collect();
        found.extend(again);
    }
    found
}

/// The other ways the prints say a choice among the milled cards that ends in the hand: ", then you may return a land
/// card from among them to your hand", "an instant card milled this way", "up to two creature and/or land cards"; a
/// choice of up to a number needs no "you may".
fn rk3_milled_said(text: &str) -> Vec<String> {
    const MAY: &str = ". You may put ";
    const AMONG: &str = " from among them";
    let mut found: Vec<String> = Vec::new();
    if text.matches(AMONG).count() != 1 {
        return found;
    }
    let mut openings = vec![text.to_owned()];
    if text.matches(MAY).count() == 1 {
        openings.push(text.replace(MAY, ", then you may put "));
        openings.push(text.replace(MAY, ". Then you may put "));
        if text.contains(". You may put up to ") {
            openings.push(text.replace(MAY, ", then put "));
            openings.push(text.replace(MAY, ". Then put "));
        }
    }
    let returned: Vec<String> = openings
        .iter()
        .filter(|text| text.contains("put ") && text.contains(" from among them into your hand"))
        .map(|text| {
            let (before, after) = text
                .cut_once(" from among them into your hand")
                .unwrap_or((text, ""));
            let (head, cards) = before.rsplit_once("put ").unwrap_or((before, ""));
            format!("{head}return {cards} from among them to your hand{after}")
        })
        .collect();
    openings.extend(returned);
    for opening in openings {
        for said in RK3_MILLED {
            found.push(opening.replace(AMONG, &format!(" from among {said}")));
        }
        found.push(opening.replace(AMONG, " milled this way"));
        found.push(opening);
    }
    found
}

/// The parts of "not (not A or not B)": A and B.
fn rk3_both(pred: &Value) -> Option<Vec<Value>> {
    step(step(pred, "Not")?, "AnyOf")?
        .as_array()?
        .iter()
        .map(|part| step(part, "Not").cloned())
        .collect()
}

/// An event of "~, or something that is A and B" as the two events; whether it was one.
fn rk3_two_events(value: &mut Value) -> bool {
    let Some(when) = value
        .get_mut("Triggered")
        .and_then(|trigger| trigger.get_mut("when"))
    else {
        return false;
    };
    let Some((name, event)) = when
        .as_object()
        .filter(|event| event.len() == 1)
        .and_then(|event| event.iter().next())
    else {
        return false;
    };
    let Some(other) = event
        .get("what")
        .and_then(Value::as_array)
        .and_then(|what| match what.as_slice() {
            [one] => step(one, "AnyOf")?.as_array(),
            _ => None,
        })
        .and_then(|either| match either.as_slice() {
            [this, other] if *this == json!("This") => rk3_both(other),
            _ => None,
        })
        .filter(|other| other.contains(&json!("Other")))
    else {
        return false;
    };
    let of = |what: Vec<Value>| {
        let mut event = event.clone();
        if let Some(fields) = event.as_object_mut() {
            fields.insert("what".to_owned(), Value::Array(what));
        }
        json!({ name: event })
    };
    let both = json!({"AnyOf": [of(vec![json!("This")]), of(other)]});
    *when = both;
    true
}

/// A creature on the battlefield as the source of damage said as "a creature"; whether it was one.
fn rk3_on_battlefield(value: &mut Value) -> bool {
    let there = json!({"In": "Battlefield"});
    let Some(source) = value
        .get_mut("Triggered")
        .and_then(|trigger| {
            trigger
                .get_mut("when")?
                .get_mut("DealsDamage")?
                .get_mut("source")
        })
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    if !source.contains(&there) || !source.contains(&json!({"Type": "Creature"})) {
        return false;
    }
    source.retain(|pred| *pred != there);
    true
}

/// "Those cards, in whatever zone they are" as those cards, in every selector; whether there was one.
fn rk3_anywhere(value: &mut Value) -> bool {
    match value {
        Value::Array(list) => {
            let mut changed = false;
            let named = list
                .iter()
                .any(|pred| step(pred, "Is").is_some_and(|of| step(of, "Bound").is_some()));
            if named {
                let before = list.len();
                list.retain(|pred| {
                    !step(pred, "AnyOf")
                        .and_then(Value::as_array)
                        .is_some_and(|zones| {
                            zones.len() == 6 && zones.iter().all(|zone| step(zone, "In").is_some())
                        })
                });
                changed = list.len() < before;
            }
            for inner in list {
                changed |= rk3_anywhere(inner);
            }
            changed
        }
        Value::Object(map) => {
            let mut changed = false;
            for inner in map.values_mut() {
                changed |= rk3_anywhere(inner);
            }
            changed
        }
        _ => false,
    }
}

/// The groups among the cards milled under `name` as the proven cards write them; whether there was one.
fn rk3_from_milled(value: &mut Value, name: &str) -> bool {
    if let Some(group) = rk3_milled_group(value, name) {
        *value = group;
        return true;
    }
    let mut changed = false;
    match value {
        Value::Array(list) => {
            for inner in list {
                changed |= rk3_from_milled(inner, name);
            }
        }
        Value::Object(map) => {
            for inner in map.values_mut() {
                changed |= rk3_from_milled(inner, name);
            }
        }
        _ => {}
    }
    changed
}

/// The six permanent types in the order of the proven cards; any other predicate as it is.
fn rk3_types_in_order(pred: &Value) -> Value {
    let ordered: Vec<Value> = RK3_PERMANENTS
        .iter()
        .map(|kind| json!({"Type": kind}))
        .collect();
    match step(pred, "AnyOf").and_then(Value::as_array) {
        Some(kinds)
            if kinds.len() == ordered.len() && ordered.iter().all(|kind| kinds.contains(kind)) =>
        {
            json!({ "AnyOf": ordered })
        }
        _ => pred.clone(),
    }
}

/// "reveal the top card of your library and put that card into your hand. You lose life equal to its mana value.": the
/// later steps ask for the mana value of the card that was put.
fn rk3_top_card(value: &Value, steps: &[Value]) -> Vec<String> {
    let [look, reveal, moved, after @ ..] = steps else {
        return Vec::new();
    };
    let Some(put) = step(moved, "Move").and_then(|put| put.get("as")?.as_str()) else {
        return Vec::new();
    };
    let top = json!({"Bound": "top"});
    if *look != json!({"LookAtTop": {"as": "top"}})
        || *reveal != json!({"Reveal": {"what": top}})
        || *moved
            != json!({"Move": {"what": {"Each": [{"In": "Library"}, {"Is": top}]}, "to": "Hand", "as": put}})
    {
        return Vec::new();
    }
    let worth = json!({"Stat": {"of": {"Bound": put}, "stat": "ManaValue"}});
    let who = match after {
        [one] if *one == json!({"LoseLife": {"amount": worth}}) => "You lose",
        [one] if *one == json!({"GainLife": {"amount": worth}}) => "You gain",
        [one] if *one == json!({"LoseLife": {"who": "Opponents", "amount": worth}}) => {
            "Each opponent loses"
        }
        _ => return Vec::new(),
    };
    ["that card", "it"]
        .iter()
        .flat_map(|put| {
            ["its", "that card's"].map(|whose| {
                format!(
                    "reveal the top card of your library and put {put} into your hand. {who} life equal to {whose} mana value"
                )
            })
        })
        .flat_map(|sentence| rk3_said(value, &sentence))
        .collect()
}

/// "If you didn't put a card into your hand this way, draw a card.": the last step, when the move into the hand that
/// binds what it moved moved nothing.
fn rk3_nothing_put(value: &Value, steps: &[Value]) -> Vec<String> {
    let Some((last, before)) = steps.split_last() else {
        return Vec::new();
    };
    let Some(when) = step(last, "If") else {
        return Vec::new();
    };
    if when.get("otherwise").is_some() {
        return Vec::new();
    }
    let Some(put) = before.iter().rev().find_map(|effect| {
        let put = step(effect, "Move")?;
        (put.get("to")? == "Hand" && put.get("who").is_none())
            .then(|| {
                put.get("as")
                    .or_else(|| step(put.get("what")?, "Bound"))?
                    .as_str()
            })
            .flatten()
    }) else {
        return Vec::new();
    };
    let nothing =
        json!({"CountOf": {"subject": {"Bound": put}, "selector": [], "op": "Eq", "right": 0}});
    if when.get("condition") != Some(&nothing) {
        return Vec::new();
    }
    let Some(then) = when.get("then").and_then(Value::as_array) else {
        return Vec::new();
    };
    // The steps before say nothing of the name the last one asked for.
    let plain: Vec<Value> = before
        .iter()
        .map(|effect| {
            let mut effect = effect.clone();
            if let Some(moved) = effect.get_mut("Move").and_then(Value::as_object_mut)
                && moved.get("as").and_then(Value::as_str) == Some(put)
            {
                moved.remove("as");
            }
            effect
        })
        .collect();
    let mut openings = vec!["If you didn't put a card into your hand this way"];
    // "You may put a land card from among them into your hand. If you don't, ...": right after the choice.
    if before.last().is_some_and(|last| {
        step(last, "Move").is_some_and(|put| put.get("to") == Some(&json!("Hand")))
    }) {
        openings.push("If you don't");
    }
    let heads: Vec<String> = with_effects(value, &plain)
        .into_iter()
        .filter(|head| !head.contains("If you do"))
        .collect();
    clauses(then)
        .iter()
        .flat_map(|said| {
            let openings = &openings;
            heads.iter().flat_map(move |head| {
                openings
                    .iter()
                    .map(move |opening| format!("{head} {opening}, {said}."))
            })
        })
        .collect()
}

/// "Whenever a commander you control deals combat damage to an opponent, it deals that much damage to each other
/// opponent.": the source the event names deals the damage.
fn rk3_dealer(value: &Value, steps: &[Value]) -> Vec<String> {
    let [only] = steps else {
        return Vec::new();
    };
    let Some(deals) = step(only, "DealDamage").and_then(Value::as_object) else {
        return Vec::new();
    };
    let source = step(value, "Triggered")
        .and_then(|trigger| step(trigger.get("when")?, "DealsDamage"))
        .and_then(|event| event.get("source"));
    if deals.get("source") != Some(&json!("Dealer")) || source.is_none_or(|s| *s == json!(["This"]))
    {
        return Vec::new();
    }
    let mut deals = deals.clone();
    deals.remove("source");
    with_effects(value, &[json!({ "DealDamage": deals })])
        .iter()
        .filter(|text| text.matches(", ~ deals ").count() == 1)
        .map(|text| text.swap_all(", ~ deals ", ", it deals "))
        .collect()
}

/// The sentences of the shapes no other writer words, without their period.
fn rk3_sentences(ability: &Ability, steps: &[Value]) -> Vec<String> {
    let targets: &[TargetSpec] = match ability {
        Ability::Spell { targets, .. }
        | Ability::Activated { targets, .. }
        | Ability::Triggered { targets, .. } => targets,
        _ => return Vec::new(),
    };
    match (targets, steps) {
        ([], [first, second]) => {
            let mut found = rk3_chosen_kind(first, second);
            found.extend(rk3_the_rest(first, second));
            found
        }
        ([], [only]) => rk3_shuffled_away(ability, only)
            .or_else(|| rk3_for_each(ability, only))
            .into_iter()
            .chain(rk3_may_then(only))
            .collect(),
        ([spec], [only]) => rk3_each_target(spec, only),
        _ => Vec::new(),
    }
}

/// "choose a creature type. Destroy all creatures that aren't of the chosen type".
fn rk3_chosen_kind(first: &Value, second: &Value) -> Vec<String> {
    let Some(name) = step(first, "ChooseValue").and_then(|asked| asked.get("as")?.as_str()) else {
        return Vec::new();
    };
    if *first != json!({"ChooseValue": {"kind": "CreatureType", "as": name}}) {
        return Vec::new();
    }
    let chosen = json!({ "ChosenAs": name });
    let not_chosen = json!({ "Not": chosen });
    let mut plain = second.clone();
    let Some(group) = ["Destroy", "Exile", "Move"]
        .iter()
        .find(|key| second.get(key).is_some())
        .and_then(|key| {
            plain
                .get_mut(key)?
                .get_mut("what")?
                .get_mut("Each")?
                .as_array_mut()
        })
    else {
        return Vec::new();
    };
    let kind = if group.contains(&chosen) {
        "of the chosen type"
    } else if group.contains(&not_chosen) {
        "that aren't of the chosen type"
    } else {
        return Vec::new();
    };
    group.retain(|pred| *pred != chosen && *pred != not_chosen);
    clauses(&[plain])
        .iter()
        .filter_map(|text| {
            let (verb, after) = text.cut_once(" all creature")?;
            let (noun, after) = ["s", " cards"]
                .iter()
                .find_map(|noun| Some((noun, after.strip_prefix(noun)?)))?;
            if !(after.is_empty() || after.starts_with(' ')) {
                return None;
            }
            let mut said = vec![format!(
                "choose a creature type. {} all creature{noun} {kind}{after}",
                super::super::capitalize(verb)
            )];
            if kind == "of the chosen type" {
                said.push(format!(
                    "{verb} all creature{noun} of the creature type of your choice{after}"
                ));
            }
            Some(said)
        })
        .flatten()
        .collect()
}

/// "choose up to two creatures, then destroy the rest".
fn rk3_the_rest(first: &Value, second: &Value) -> Vec<String> {
    let Some(choice) = step(first, "Choose") else {
        return Vec::new();
    };
    let (Some(name), Some(group)) = (
        choice.get("as").and_then(Value::as_str),
        choice
            .get("from")
            .and_then(|from| step(from, "Each"))
            .and_then(Value::as_array),
    ) else {
        return Vec::new();
    };
    let mut rest = group.clone();
    rest.push(json!({"Not": {"Is": {"Bound": name}}}));
    if *second != json!({"Destroy": {"what": {"Each": rest}}}) {
        return Vec::new();
    }
    // "Choose up to two creatures" is what a choice of that many targets says without the target.
    let count = choice.get("count").cloned().unwrap_or_else(|| json!({}));
    let known = json!({"Choose": {"from": {"Each": group}, "count": count, "as": name}});
    if *first != known {
        return Vec::new();
    }
    wordings(&json!({"Spell": {
        "targets": [{"what": {"Object": group}, "bounds": count}],
        "effects": [{"Destroy": {"what": {"Target": 0}}}],
    }}))
    .iter()
    .filter_map(|text| {
        let said = text.strip_prefix("Destroy ")?.strip_suffix('.')?;
        (said.matches("target ").count() == 1 && !said.starts_with("target ")).then(|| {
            format!(
                "choose {}, then destroy the rest",
                said.swap_all("target ", "")
            )
        })
    })
    .collect()
}

/// "its owner shuffles their graveyard into their library", of the card whose move into the graveyard is the event.
fn rk3_shuffled_away(ability: &Ability, only: &Value) -> Option<String> {
    let whole = json!({"Move": {
        "what": {"Each": [{"In": "Graveyard"}, {"OwnedBy": {"OwnerOf": "This"}}]},
        "to": {"Library": {"place": "Shuffled"}},
    }});
    (*only == whole && matches!(ability, Ability::Triggered { .. }))
        .then(|| "its owner shuffles their graveyard into their library".to_owned())
}

/// "for each of them, create a tapped token that's a copy of it", of the permanents that entered together.
fn rk3_for_each(ability: &Ability, only: &Value) -> Option<String> {
    let value = value_of(ability)?;
    step(step(&value, "Triggered")?.get("when")?, "Batch")
        .and_then(|event| step(event, "ZoneChange"))?;
    let copies = json!({"CopyOf": {"of": "Triggering"}});
    if *only == json!({"CreateToken": {"token": copies, "tapped": true}}) {
        Some("for each of them, create a tapped token that's a copy of it".to_owned())
    } else if *only == json!({"CreateToken": {"token": copies}}) {
        Some("for each of them, create a token that's a copy of it".to_owned())
    } else {
        None
    }
}

/// "two target players each draw a card": one step of a fixed amount that each of the targets does.
fn rk3_each_target(spec: &TargetSpec, only: &Value) -> Vec<String> {
    if spec.what != Targetable::Player || spec.bounds != Bounds::exactly(&Amount::Fixed(2)) {
        return Vec::new();
    }
    let Some((key, step)) = [
        ("Draw", "count"),
        ("Mill", "count"),
        ("Discard", "count"),
        ("LoseLife", "amount"),
        ("GainLife", "amount"),
    ]
    .iter()
    .find_map(|(key, amount)| {
        let step = step(only, key)?.as_object()?;
        step.get(*amount)
            .is_none_or(Value::is_number)
            .then(|| (*key, step.clone()))
    }) else {
        return Vec::new();
    };
    if step.get("who") != Some(&json!({"Target": 0})) {
        return Vec::new();
    }
    let mut all = step;
    all.insert("who".to_owned(), json!("EachPlayer"));
    clauses(&[json!({ key: all })])
        .iter()
        .filter_map(|text| {
            let (verb, rest) = text.strip_prefix("each player ")?.cut_once("s ")?;
            Some(format!("two target players each {verb} {rest}"))
        })
        .collect()
}

/// "Reveal any number of red cards in your hand. ~ deals X damage to any target, where X is the number of cards revealed
/// this way.": the later step with X for the number of cards revealed.
fn rk3_revealed_number(value: &Value, steps: &[Value]) -> Vec<String> {
    let [choice, reveal, act] = steps else {
        return Vec::new();
    };
    let Some((name, group)) = step(choice, "Choose").and_then(|choice| {
        Some((
            choice.get("as")?.as_str()?,
            step(choice.get("from")?, "Each")?,
        ))
    }) else {
        return Vec::new();
    };
    let any = json!({"min": 0, "max": null});
    if *choice != json!({"Choose": {"from": {"Each": group}, "count": any, "as": name}})
        || *reveal != json!({"Reveal": {"what": {"Bound": name}}})
        || !group.as_array().is_some_and(|preds| {
            preds.contains(&json!({"In": "Hand"})) && preds.contains(&json!({"OwnedBy": "You"}))
        })
    {
        return Vec::new();
    }
    let mut act = act.clone();
    rk3_anywhere(&mut act);
    if !rk3_swapped(
        &mut act,
        &json!({"Count": [{"Is": {"Bound": name}}]}),
        &json!("X"),
    ) || act.to_string().contains(&format!("\"{name}\""))
    {
        return Vec::new();
    }
    let Some(cards) = serde_json::from_value(group.clone())
        .ok()
        .and_then(|group| phrase_text(&group, Form::All))
        .map(|cards| cards.swap_all(" from your hand", " in your hand"))
    else {
        return Vec::new();
    };
    // The heads stand before the first sentence; the step is worded with the ability's own targets.
    let heads = heads(value);
    with_effects(value, &[act])
        .iter()
        .flat_map(|text| {
            let cards = &cards;
            heads.iter().filter_map(move |head| {
                let said = text.strip_prefix(head.as_str())?.strip_suffix('.')?;
                if let Some(said) = said.strip_suffix(" pays {X}") {
                    let opens = head.is_empty() || head.ends_with(": ");
                    return Some(format!(
                        "{head}{} any number of {cards}. {} pays {{1}} for each card revealed this way.",
                        if opens { "Reveal" } else { "reveal" },
                        super::super::capitalize(said)
                    ));
                }
                Some(format!(
                    "{head}{} any number of {cards}. {}, where X is the number of cards revealed this way.",
                    if head.is_empty() || head.ends_with(": ") { "Reveal" } else { "reveal" },
                    super::super::capitalize(said)
                ))
            })
        })
        .collect()
}

/// `old` as `new` everywhere in the value; whether it was there.
fn rk3_swapped(value: &mut Value, old: &Value, new: &Value) -> bool {
    if value == old {
        *value = new.clone();
        return true;
    }
    let mut changed = false;
    match value {
        Value::Array(list) => {
            for inner in list {
                changed |= rk3_swapped(inner, old, new);
            }
        }
        Value::Object(map) => {
            for inner in map.values_mut() {
                changed |= rk3_swapped(inner, old, new);
            }
        }
        _ => {}
    }
    changed
}

/// "a creature or planeswalker card" of the characteristics a card must have.
fn rk3_card(preds: &[Value]) -> Option<String> {
    let mut group = vec![json!({"In": "Library"}), json!({"Is": {"Bound": "top"}})];
    group.extend_from_slice(preds);
    clauses(&[
        json!({"LookAtTop": {"count": 2, "as": "top"}}),
        json!({"Choose": {"from": {"Each": group}, "count": {"min": 0, "max": 1}, "as": "kept"}}),
        json!({"Reveal": {"what": {"Bound": "kept"}}}),
        json!({"Move": {"what": {"Bound": "kept"}, "to": "Hand"}}),
        json!({"Move": {"what": {"Bound": "top"}, "to": {"Library": {"place": "Bottom", "order": "Random"}}}}),
    ])
    .iter()
    .find_map(|text| {
        let (_, after) = text.cut_once("You may reveal ")?;
        let (card, _) = after.cut_once(" from among them")?;
        Some(card.to_owned())
    })
}

/// "reveal the top card of your library. If it's a land card, this creature gets +1/+0 ...", "look at the top card of
/// your library. If it's a land card, you may put it onto the battlefield": what happens when the top card is one of
/// the named kind.
fn rk3_if_the_top(steps: &[Value]) -> Vec<String> {
    let top = json!({"Bound": "top"});
    let (verb, when) = match steps {
        [look, reveal, when] if *reveal == json!({"Reveal": {"what": top}}) && rk3_looks(look) => {
            ("reveal", when)
        }
        [look, when] if rk3_looks(look) => ("look at", when),
        _ => return Vec::new(),
    };
    let Some((condition, then)) = step(when, "If").and_then(|when| {
        let then = when.get("then")?.as_array()?;
        when.get("otherwise")
            .is_none()
            .then_some((when.get("condition")?, then))
    }) else {
        return Vec::new();
    };
    let Some(kind) = step(condition, "CountOf")
        .and_then(|count| count.get("selector")?.as_array())
        .or_else(|| step(condition, "Matches")?.get("selector")?.as_array())
    else {
        return Vec::new();
    };
    let is_one = *condition
        == json!({"CountOf": {"subject": top, "selector": kind, "op": "Ge", "right": 1}})
        || *condition == json!({"Matches": {"subject": top, "selector": kind}});
    let Some(card) = rk3_card(kind).filter(|_| is_one) else {
        return Vec::new();
    };
    let mut openings = vec![format!(
        "{verb} the top card of your library. If it's {card}, "
    )];
    if verb == "reveal" {
        openings.push(format!(
            "reveal the top card of your library. If {card} is revealed this way, "
        ));
    }
    let said = match rk3_put_top(then) {
        Some(put) => vec![put],
        // The steps name the card no more, so they are said on their own.
        None if !Value::Array(then.clone()).to_string().contains("\"top\"") => clauses(then),
        None => Vec::new(),
    };
    openings
        .iter()
        .flat_map(|opening| said.iter().map(move |said| format!("{opening}{said}")))
        .collect()
}

/// Whether the step looks at the one top card of your library under the name "top".
fn rk3_looks(look: &Value) -> bool {
    *look == json!({"LookAtTop": {"as": "top"}})
}

/// Where a step puts a card, after "put it": "into your hand", "onto the battlefield tapped".
fn rk3_place(to: &Value) -> Option<&'static str> {
    [
        (json!("Hand"), "into your hand"),
        (json!("Graveyard"), "into your graveyard"),
        (json!({"Battlefield": {}}), "onto the battlefield"),
        (
            json!({"Battlefield": {"tapped": true}}),
            "onto the battlefield tapped",
        ),
        (
            json!({"Library": {"place": "Bottom"}}),
            "on the bottom of your library",
        ),
    ]
    .into_iter()
    .find_map(|(place, said)| (*to == place).then_some(said))
}

/// "you may put it into your graveyard", "put it into your hand": the one step puts the top card there.
fn rk3_put_top(steps: &[Value]) -> Option<String> {
    let [only] = steps else {
        return None;
    };
    let (may, only) = match step(only, "May") {
        Some(may) => {
            let effects = may.get("effects")?;
            let [inner] = effects.as_array()?.as_slice() else {
                return None;
            };
            if *may != json!({ "effects": [inner] }) {
                return None;
            }
            ("you may ", inner)
        }
        None => ("", only),
    };
    let put = step(only, "Move")?;
    let what = put.get("what")?;
    let to = put.get("to")?;
    let top = [
        json!({"Bound": "top"}),
        json!({"Each": [{"In": "Library"}, {"OwnedBy": "You"}, "TopOfLibrary"]}),
    ];
    (top.contains(what) && *put == json!({"what": what, "to": to}))
        .then(|| rk3_place(to).map(|place| format!("{may}put it {place}")))
        .flatten()
}

/// "look at the top card of your library. If it's a Zombie card, you may reveal it and put it into your hand. If you
/// don't put the card into your hand, you may put it into your graveyard".
fn rk3_may_take_the_top(steps: &[Value]) -> Vec<String> {
    let [look, choice, after @ ..] = steps else {
        return Vec::new();
    };
    let Some((name, group)) = step(choice, "Choose").and_then(|choice| {
        Some((
            choice.get("as")?.as_str()?,
            step(choice.get("from")?, "Each")?.as_array()?,
        ))
    }) else {
        return Vec::new();
    };
    let from_top = [json!({"In": "Library"}), json!({"Is": {"Bound": "top"}})];
    if !rk3_looks(look)
        || !from_top.iter().all(|pred| group.contains(pred))
        || *choice
            != json!({"Choose": {"from": {"Each": group}, "count": {"min": 0, "max": 1}, "as": name}})
    {
        return Vec::new();
    }
    let kind: Vec<Value> = group
        .iter()
        .filter(|pred| !from_top.contains(pred))
        .cloned()
        .collect();
    let bound = json!({ "Bound": name });
    let (shown, after) = match after {
        [reveal, rest @ ..] if *reveal == json!({"Reveal": {"what": bound}}) => (true, rest),
        rest => (false, rest),
    };
    let [put, otherwise @ ..] = after else {
        return Vec::new();
    };
    let Some(put) = step(put, "Move").filter(|put| put.get("what") == Some(&bound)) else {
        return Vec::new();
    };
    let moved = put.get("as").and_then(Value::as_str);
    let mut plain = json!({"what": bound, "to": put.get("to")});
    if let (Some(moved), Some(fields)) = (moved, plain.as_object_mut()) {
        fields.insert("as".to_owned(), json!(moved));
    }
    let (Some(place), Some(card)) = (put.get("to").and_then(rk3_place), rk3_card(&kind)) else {
        return Vec::new();
    };
    // A card put into the hand is revealed, any other is seen where it goes.
    if *put != plain || shown != (place == "into your hand") {
        return Vec::new();
    }
    let reveal = if shown { "reveal it and " } else { "" };
    let first = format!(
        "look at the top card of your library. If it's {card}, you may {reveal}put it {place}"
    );
    match otherwise {
        [] => vec![first],
        [when] => {
            let nothing = |name: &str| json!({"CountOf": {"subject": {"Bound": name}, "selector": [], "op": "Eq", "right": 0}});
            let Some(when) = step(when, "If") else {
                return Vec::new();
            };
            let condition = when.get("condition");
            let not_put = condition == Some(&nothing(name))
                || moved.is_some_and(|moved| condition == Some(&nothing(moved)));
            let Some(other) = when
                .get("then")
                .and_then(Value::as_array)
                .and_then(|then| rk3_put_top(then))
                .filter(|_| not_put && when.get("otherwise").is_none())
            else {
                return Vec::new();
            };
            let place = place.trim_end_matches(" tapped");
            let mut found = vec![format!("{first}. If you don't, {other}")];
            for card in ["the card", "it", "that card"] {
                found.push(format!("{first}. If you don't put {card} {place}, {other}"));
            }
            found
        }
        _ => Vec::new(),
    }
}

/// "you may mill that many cards. If you do, you may put a creature card from among them into your hand": the steps of
/// one "may" said in two sentences, the second of which follows the first.
fn rk3_may_then(only: &Value) -> Vec<String> {
    let Some(may) = step(only, "May") else {
        return Vec::new();
    };
    let Some(steps) = may.get("effects").and_then(Value::as_array) else {
        return Vec::new();
    };
    if *may != json!({ "effects": steps }) {
        return Vec::new();
    }
    clauses(steps)
        .iter()
        .filter_map(|text| {
            let (first, then) = text.cut_once(". ")?;
            let two =
                !then.contains(". ") && !then.starts_with("If ") && !first.contains("you may");
            two.then(|| {
                format!(
                    "you may {first}. If you do, {}",
                    super::twin_json::lowered(then)
                )
            })
        })
        .collect()
}

/// "Move all counters from target creature onto another target creature.": the second of two targets, barred from being
/// the first, worded as the plain pair when that wording says "another target".
fn rk3_another_target(value: &Value) -> Vec<String> {
    let mut plain = value.clone();
    let Some([_, second]) = inner_mut(&mut plain)
        .and_then(|inner| inner.get_mut("targets"))
        .and_then(Value::as_array_mut)
        .map(Vec::as_mut_slice)
    else {
        return Vec::new();
    };
    let Some(what) = second.get("what").and_then(|what| step(what, "Another")) else {
        return Vec::new();
    };
    if what.get("earlier") != Some(&json!([0])) {
        return Vec::new();
    }
    let Some(what) = what.get("what").cloned() else {
        return Vec::new();
    };
    second["what"] = what;
    wordings(&plain)
        .into_iter()
        .filter(|text| text.matches("another target ").count() == 1)
        .flat_map(|text| {
            let same = text.swap_all(" its controller controls", " with the same controller");
            [text, same]
        })
        .collect()
}

/// "When ~ dies, if it was a creature, return it to the battlefield ...", "... if it had no counters on it, ...": what the
/// event asks of the permanent that died, said as a condition (CR 603.4 reads both as the permanent last existed).
fn rk3_if_it_was(value: &Value) -> Vec<String> {
    let mut plain = value.clone();
    let Some(event) = plain
        .get_mut("Triggered")
        .filter(|trigger| trigger.get("if").is_none())
        .and_then(|trigger| trigger.get_mut("when")?.get_mut("ZoneChange"))
    else {
        return Vec::new();
    };
    if event.get("from") != Some(&json!("Battlefield"))
        || event.get("to") != Some(&json!("Graveyard"))
    {
        return Vec::new();
    }
    let Some(what) = event.get_mut("what").and_then(Value::as_array_mut) else {
        return Vec::new();
    };
    let said = match what.as_slice() {
        [this, asked] if *this == json!("This") => {
            if *asked == json!({"Type": "Creature"}) {
                "it was a creature"
            } else if *asked == json!({"Not": "HasAnyCounter"}) {
                "it had no counters on it"
            } else {
                return Vec::new();
            }
        }
        _ => return Vec::new(),
    };
    what.truncate(1);
    wordings(&plain)
        .iter()
        .filter_map(|text| {
            text.strip_prefix("When ~ dies, ")
                .filter(|after| !after.starts_with("if ") && after.contains(" to the battlefield"))
        })
        .flat_map(|after| {
            let owners = after.swap_once(
                "return that card from your graveyard to the battlefield tapped",
                "return it to the battlefield tapped under its owner's control",
            );
            [after.to_owned(), owners].map(|after| format!("When ~ dies, if {said}, {after}"))
        })
        .collect()
}

/// "return it to the battlefield under its owner's control. It's an enchantment.": the card types a permanent has from
/// the time it enters, in a sentence of their own.
fn rk3_returned_as(value: &Value, steps: &[Value]) -> Vec<String> {
    let [only] = steps else {
        return Vec::new();
    };
    let Some(what) = step(only, "Move").and_then(|moved| moved.get("what")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for (kind, said) in [
        ("Enchantment", "an enchantment"),
        ("Artifact", "an artifact"),
    ] {
        let becomes = json!({"R6502BattlefieldAs": {"becomes": [{"SetTypes": [kind]}]}});
        if *only == json!({"Move": {"what": what, "to": becomes}}) {
            let plain = json!({"Move": {"what": what, "to": {"Battlefield": {}}}});
            found.extend(
                with_effects(value, &[plain])
                    .iter()
                    .map(|text| format!("{text} It's {said}.")),
            );
        }
    }
    found
}
