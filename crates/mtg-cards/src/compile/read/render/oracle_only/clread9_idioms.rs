//! clread9: idioms that several cards share, worded as they are printed (checker only). A life total that becomes a number
//! ("Target player's life total becomes 10.", "Count the number of ... Your life total becomes that number."), life
//! totals exchanged, the Ring that tempts you as a trigger, a card put from your hand "tapped and attacking", a state that
//! triggers ("When there are four or more page counters on ~"), what happened this turn or is so now as a condition
//! anywhere ("if you've drawn two or more cards this turn", `clread9_facts`), one number for two steps ("you draw X cards
//! and lose X life, where X is your speed"), a search "for any number of" cards, a card chosen "from that player's graveyard or hand", and spells "that target a
//! creature you control". Each is written with a stand-in another writer knows, which then makes way for the idiom.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clread5_idioms::{first_step, times};
use super::twin_json::{inner, inner_mut};
use super::w4d_parts::wordings;
use super::{clread9_facts, clread9_names, clread9_targeted, clread9_unblocked};
use crate::ability::Ability;

/// A number no card prints: the life lost in place of the idiom.
const STAND_IN: u64 = 777;

/// Adds the wordings of an ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Ok(value) = serde_json::to_value(ability) else {
        return;
    };
    let mut found = clread9_facts::worded(&value);
    found.extend(clread9_unblocked::worded(&value));
    found.extend(clread9_targeted::worded(&value));
    found.extend(clread9_names::worded(&value));
    if value.get("CostModifier").is_some() || value.get("Static").is_some() {
        found.extend(that_target(&value));
        found.extend(texts.iter().filter_map(|text| spells_that_target(text)));
    }
    if !ability.effects().is_empty() {
        found.extend(life_becomes(&value));
        found.extend(life_exchanged(&value));
        found.extend(ring_tempts(&value));
        found.extend(joins_the_attack(&value));
        found.extend(state_reached(&value));
        found.extend(one_number(&value));
        found.extend(any_number(&value));
        found.extend(token_with_a_rule(&value));
        found.extend(graveyard_or_hand(&value));
    }
    for text in found {
        if !texts.contains(&text) {
            texts.push(text);
        }
    }
}

/// Gives the one step named `from` the name `to`; whether there was one.
fn renamed(value: &mut Value, from: &str, to: &str) -> bool {
    match value {
        Value::Array(all) => all.iter_mut().any(|each| renamed(each, from, to)),
        Value::Object(map) => {
            if map.len() == 1
                && let Some(step) = map.remove(from)
            {
                map.insert(to.to_owned(), step);
                return true;
            }
            map.values_mut().any(|each| renamed(each, from, to))
        }
        _ => false,
    }
}

/// The words of a number no writer says as a loss of life.
fn number_words(amount: &Value) -> Option<&'static str> {
    let library = [json!({"OwnedBy": "You"}), json!({"In": "Library"})];
    let cards = amount.get("Count").and_then(Value::as_array);
    if *amount == json!({"HighestLife": "EachPlayer"}) {
        Some("the highest life total among all players")
    } else if *amount == json!({"LowestLife": "EachPlayer"}) {
        Some("the lowest life total among all players")
    } else if *amount == json!({"StartingLife": "You"}) {
        Some("equal to your starting life total")
    } else if *amount == json!({"AnyCounters": "This"}) {
        Some("the number of counters on ~")
    } else if cards.is_some_and(|c| c.len() == 2 && library.iter().all(|pred| c.contains(pred))) {
        Some("the number of cards in your library")
    } else {
        None
    }
}

/// "Each player's life total becomes the number of creatures they control.": written as a loss of that much life.
fn life_becomes(value: &Value) -> Vec<String> {
    if times(value, "SetLife") != 1 || times(value, "LoseLife") != 0 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut words = None;
    if !renamed(&mut plain, "SetLife", "LoseLife") {
        return Vec::new();
    }
    first_step(&mut plain, "LoseLife", &mut |step| {
        words = step.get("amount").and_then(number_words);
        if words.is_some() {
            step["amount"] = json!(STAND_IN);
        }
        true
    });
    let mut found = Vec::new();
    for text in wordings(&plain) {
        let Some(text) = becomes(&text, words) else {
            continue;
        };
        found.extend(counted_first(&text));
        found.push(text);
    }
    found
}

/// "Target player loses 10 life" as "Target player's life total becomes 10", and "you may lose life equal to ..." as "you
/// may have your life total become ...".
fn becomes(text: &str, words: Option<&str>) -> Option<String> {
    let (head, tail, others) = match text.cut_once(" loses ") {
        Some((head, tail)) => (head, tail, true),
        None => text.cut_once(" lose ").map(|(h, t)| (h, t, false))?,
    };
    if tail.contains(" loses ") || tail.contains(" lose ") {
        return None;
    }
    let amount = match (words, tail.strip_prefix("life equal to ")) {
        (None, Some(amount)) => amount.to_owned(),
        (_, None) => {
            let (number, rest) = tail.cut_once(" life")?;
            if number.is_empty() || !number.bytes().all(|digit| digit.is_ascii_digit()) {
                return None;
            }
            format!("{}{rest}", words.unwrap_or(number))
        }
        (Some(_), Some(_)) => return None,
    };
    if others {
        let known = head.ends_with("player") || head.ends_with("opponent");
        return known.then(|| format!("{head}'s life total becomes {amount}"));
    }
    if head.ends_with("you may") {
        return Some(format!("{head} have your life total become {amount}"));
    }
    (head.ends_with("you") || head.ends_with("You"))
        .then(|| format!("{head}r life total becomes {amount}"))
}

/// "Your life total becomes the number of ..." as "Count the number of ... Your life total becomes that number."
fn counted_first(text: &str) -> Option<String> {
    let (head, counted) = text.cut_once("our life total becomes the number of ")?;
    let counted = counted.strip_suffix('.').filter(|c| !c.contains('.'))?;
    let (head, first) = head.split_at(head.len().checked_sub(1)?);
    let count = if first == "Y" { "Count" } else { "count" };
    Some(format!(
        "{head}{count} the number of {counted}. Your life total becomes that number."
    ))
}

/// "Exchange life totals with target opponent." and "Two target players exchange life totals."
fn life_exchanged(value: &Value) -> Vec<String> {
    if times(value, "ExchangeLife") != 1 || times(value, "Draw") != 0 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let targets = inner_mut(&mut plain)
        .and_then(Value::as_object_mut)
        .and_then(|body| body.remove("targets"));
    let mut step = Value::Null;
    if !renamed(&mut plain, "ExchangeLife", "Draw") {
        return Vec::new();
    }
    first_step(&mut plain, "Draw", &mut |draw| {
        step = std::mem::replace(draw, json!({}));
        true
    });
    let another = json!({"what": {"Another": {"what": "Player", "earlier": [0]}}});
    let two = json!({"who": {"Target": 0}, "with": {"Target": 1}});
    let with_you = step == json!({"with": {"Target": 0}});
    let said: [(&str, &str); 4] = if with_you && targets == Some(json!([{"what": "Opponent"}])) {
        [
            ("Draw a card", "Exchange life totals with target opponent"),
            (
                "You may draw a card",
                "You may exchange life totals with target opponent",
            ),
            (
                "may draw a card",
                "may exchange life totals with target opponent",
            ),
            ("draw a card", "exchange life totals with target opponent"),
        ]
    } else if step == two && targets == Some(json!([{"what": "Player"}, another])) {
        [
            ("Draw a card", "Two target players exchange life totals"),
            (
                "You may draw a card",
                "You may have two target players exchange life totals",
            ),
            (
                "you may draw a card",
                "you may have two target players exchange life totals",
            ),
            ("draw a card", "two target players exchange life totals"),
        ]
    } else {
        return Vec::new();
    };
    wordings(&plain)
        .iter()
        .filter(|text| !text.contains("ou draw a card"))
        .filter_map(|text| {
            let (from, to) = said.iter().find(|(from, _)| text.contains(from))?;
            Some(text.replacen(from, to, 1))
        })
        .collect()
}

/// "Whenever the Ring tempts you, ...", with the choice of another Ring-bearer as its condition: written at a step first,
/// where no "it" can mean the creature that did something.
fn ring_tempts(value: &Value) -> Vec<String> {
    let Some(tempts) = value.pointer("/Triggered/when/RingTempts") else {
        return Vec::new();
    };
    let another = json!([{"Type": "Creature"}, {"ControlledBy": "You"}, "Other"]);
    let chosen = match (tempts.get("bearer"), tempts.get("who")) {
        (None, Some(who)) if who == "You" => "",
        (Some(bearer), Some(who)) if *bearer == another && who == "You" => {
            "if you chose a creature other than ~ as your Ring-bearer, "
        }
        _ => return Vec::new(),
    };
    if value.to_string().contains("\"Triggering") {
        return Vec::new();
    }
    let mut plain = value.clone();
    plain["Triggered"]["when"] = json!({"StepBegins": {"step": "Upkeep", "whose": "You"}});
    wordings(&plain)
        .iter()
        .filter_map(|text| text.strip_prefix("At the beginning of your upkeep, "))
        .flat_map(|body| [Some(body.to_owned()), counter_from_among(body)])
        .flatten()
        .flat_map(|body| {
            ["When", "Whenever"].map(|when| format!("{when} the Ring tempts you, {chosen}{body}"))
        })
        .collect()
}

/// "put a flying counter on ~ or put a haste counter on ~ or put a reach counter on ~." as "put your choice of a counter
/// from among flying, haste, and reach on ~.": three kinds or more on one thing.
fn counter_from_among(text: &str) -> Option<String> {
    let steps = text.strip_prefix("put ")?.strip_suffix('.')?;
    let mut kinds = Vec::new();
    let mut on = None;
    for step in steps.split(" or put ") {
        let (counter, target) = step.cut_once(" counter on ")?;
        let kind = counter
            .strip_prefix("an ")
            .or_else(|| counter.strip_prefix("a "))?;
        if *on.get_or_insert(target) != target {
            return None;
        }
        kinds.push(kind);
    }
    let (last, first) = kinds.split_last().filter(|(_, first)| first.len() > 1)?;
    Some(format!(
        "put your choice of a counter from among {}, and {last} on {}.",
        first.join(", "),
        on?
    ))
}

/// "You may put a creature card from your hand onto the battlefield tapped and attacking.": the card put there joins the
/// attack, against whomever you choose.
fn joins_the_attack(value: &Value) -> Vec<String> {
    if times(value, "JoinAttack") != 1 || times(value, "Move") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let Some(steps) = inner_mut(&mut plain)
        .and_then(|body| body.get_mut("effects"))
        .and_then(Value::as_array_mut)
    else {
        return Vec::new();
    };
    let Some(at) = steps
        .iter()
        .position(|step| step.get("JoinAttack").is_some())
    else {
        return Vec::new();
    };
    let joined = steps.remove(at);
    let Some(moved) = at.checked_sub(1).and_then(|at| steps[at].get("Move")) else {
        return Vec::new();
    };
    let names = [
        moved.get("as").map(|name| json!({"Bound": name})),
        moved.get("what").cloned(),
    ];
    let same = names
        .iter()
        .flatten()
        .any(|name| joined == json!({"JoinAttack": {"what": name}}));
    if !same || moved.get("to") != Some(&json!({"Battlefield": {"tapped": true}})) {
        return Vec::new();
    }
    let put = " from your hand onto the battlefield tapped";
    wordings(&plain)
        .iter()
        .filter(|text| text.matches(put).count() == 1)
        .map(|text| text.replacen(put, &format!("{put} and attacking"), 1))
        .collect()
}

/// "When there are four or more page counters on ~, exile it.": a state trigger, written as an attack trigger that asks
/// for the state.
fn state_reached(value: &Value) -> Vec<String> {
    let Some(state) = value.pointer("/Triggered/when/State/condition").cloned() else {
        return Vec::new();
    };
    let mut plain = value.clone();
    let Some(trigger) = plain.get_mut("Triggered").and_then(Value::as_object_mut) else {
        return Vec::new();
    };
    if trigger.contains_key("if") {
        return Vec::new();
    }
    trigger.insert("when".to_owned(), json!({"Attacks": {"what": ["This"]}}));
    trigger.insert("if".to_owned(), state);
    wordings(&plain)
        .iter()
        .filter_map(|text| text.strip_prefix("Whenever ~ attacks, if "))
        .map(|text| format!("When {text}"))
        .collect()
}

/// The words of a number: "your speed", "half the number of artifacts you control, rounded down".
fn amount_words(amount: &Value) -> Option<String> {
    if let Some(words) = number_words(amount).filter(|words| !words.starts_with("equal")) {
        return Some(words.to_owned());
    }
    if let Some(half) = amount.get("Half") {
        let whole = amount_words(half.get("of")?)?;
        let up = half.get("up").and_then(Value::as_bool).unwrap_or_default();
        let way = if up { "up" } else { "down" };
        return Some(format!("half {whole}, rounded {way}"));
    }
    wordings(&json!({"Spell": {"effects": [{"LoseLife": {"amount": amount}}]}}))
        .iter()
        .find_map(|text| {
            let words = text.strip_prefix("You lose life equal to ")?;
            let words = words.strip_suffix('.')?;
            (!words.contains('.')).then(|| words.to_owned())
        })
}

/// "You draw X cards and you lose X life, where X is your speed.": one number for both steps.
fn one_number(value: &Value) -> Vec<String> {
    if times(value, "Draw") != 1 || times(value, "LoseLife") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let Some(steps) = inner_mut(&mut plain)
        .and_then(|body| body.get_mut("effects"))
        .and_then(Value::as_array_mut)
    else {
        return Vec::new();
    };
    let Some(at) = steps.iter().position(|step| step.get("Draw").is_some()) else {
        return Vec::new();
    };
    let Some(amount) = steps[at].pointer("/Draw/count").cloned() else {
        return Vec::new();
    };
    let loses = json!({"LoseLife": {"amount": amount}});
    if amount.is_number()
        || steps[at] != json!({"Draw": {"count": amount}})
        || steps.get(at + 1) != Some(&loses)
    {
        return Vec::new();
    }
    let Some(words) = amount_words(&amount) else {
        return Vec::new();
    };
    steps[at] = json!({"Draw": {"count": 7}});
    steps[at + 1] = json!({"LoseLife": {"amount": STAND_IN}});
    let mut found = Vec::new();
    for text in wordings(&plain) {
        for you in ["", "you "] {
            let said = format!("you draw seven cards and {you}lose {STAND_IN} life.");
            let meant = format!("you draw X cards and {you}lose X life, where X is {words}.");
            if text.matches(&said).count() == 1 {
                found.push(text.swap_once(&said, &meant));
            }
            let (said, meant) = (said.replacen('y', "Y", 1), meant.replacen('y', "Y", 1));
            if text.matches(&said).count() == 1 {
                found.push(text.swap_once(&said, &meant));
            }
        }
    }
    found
}

/// "Search your library for any number of Dragon creature cards, put them onto the battlefield, then shuffle.": as many as
/// the library holds, written as up to nine; "exile them" as if they were put onto the battlefield; and "reveal them, then
/// shuffle and put those cards on top in any order" as one card.
fn any_number(value: &Value) -> Vec<String> {
    if times(value, "Search") != 1 || times(value, "Shuffle") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut found = None;
    first_step(&mut plain, "Search", &mut |search| {
        found = search.get("as").cloned().filter(|_| whole_library(search));
        true
    });
    let Some(found) = found else {
        return Vec::new();
    };
    let cards = json!({"Bound": found});
    let on_top = json!({"Move": {"what": cards, "to": {"Library": {"place": "Top"}}}});
    let one = inner(value)
        .and_then(|body| body.get("effects")?.as_array()?.last())
        .is_some_and(|last| *last == on_top);
    let exiled = !one && put_in_place_of_exile(&mut plain, &cards);
    first_step(&mut plain, "Search", &mut |search| {
        if one {
            search.as_object_mut().map(|search| search.remove("count"));
        } else {
            search["count"] = json!({"min": 0, "max": 9});
        }
        true
    });
    wordings(&plain)
        .iter()
        .flat_map(|text| {
            if one {
                return on_top_in_any_order(text);
            }
            Vec::from_iter(any_number_said(text, exiled))
        })
        .collect()
}

/// "up to nine land cards" as any number of them, exiled where the plain text puts them onto the battlefield.
fn any_number_said(text: &str, exiled: bool) -> Option<String> {
    let (before, after) = once(text, "up to nine ")?;
    if !exiled {
        return Some(format!("{before}any number of {after}"));
    }
    let (kind, after) = once(after, "put them onto the battlefield")?;
    Some(format!("{before}any number of {kind}exile them{after}"))
}

/// What stands before and after the words, when they stand once in the text.
fn once<'a>(text: &'a str, words: &str) -> Option<(&'a str, &'a str)> {
    text.split_once(words)
        .filter(|(_, after)| !after.contains(words))
}

/// Puts the cards onto the battlefield in place of their exile, whose name no later step reads; whether they were exiled.
fn put_in_place_of_exile(value: &mut Value, cards: &Value) -> bool {
    let exile = json!({"Exile": {"what": cards}});
    let Some(steps) = inner_mut(value)
        .and_then(|body| body.get_mut("effects"))
        .and_then(Value::as_array_mut)
    else {
        return false;
    };
    let Some(step) = steps.iter_mut().find(|step| **step == exile) else {
        return false;
    };
    *step = json!({"Move": {"what": cards, "to": {"Battlefield": {}}}});
    true
}

/// "a Goblin card, reveal it, then shuffle and put that card on top" as any number of them. Their owner orders them
/// whether the card says so or not (CR 401.4).
fn on_top_in_any_order(text: &str) -> Vec<String> {
    let Some((before, after)) = once(text, "earch your library for a") else {
        return Vec::new();
    };
    let after = after.strip_prefix("n ").or(after.strip_prefix(' '));
    let kind = ["the", "that"].iter().find_map(|which| {
        after?.strip_suffix(&format!(
            " card, reveal it, then shuffle and put {which} card on top."
        ))
    });
    let Some(kind) = kind else {
        return Vec::new();
    };
    [
        "reveal them, then shuffle and put those cards on top in any order.",
        "reveal those cards, then shuffle and put them on top.",
    ]
    .map(|rest| format!("{before}earch your library for any number of {kind} cards, {rest}"))
    .to_vec()
}

/// Whether the search of your library may find every card there its filter names.
fn whole_library(search: &Value) -> bool {
    let yours = [json!({"OwnedBy": "You"}), json!({"In": "Library"})];
    let (Some(filter), Some(counted)) = (
        search.get("filter").and_then(Value::as_array),
        search.pointer("/count/max/Count").and_then(Value::as_array),
    ) else {
        return false;
    };
    let named = |pred: &Value| filter.contains(pred) || yours.contains(pred);
    search.pointer("/count/min") == Some(&json!(0))
        && search.get("who").is_none_or(|who| *who == json!("You"))
        && filter
            .iter()
            .chain(&yours)
            .all(|pred| counted.contains(pred))
        && counted.iter().all(named)
}

/// "Create a 1/1 colorless Pilot creature token with "This token saddles Mounts ..."": a rule of the token, written in the
/// place of one the token writer quotes.
fn token_with_a_rule(value: &Value) -> Vec<String> {
    if times(value, "CreateToken") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut rule = None;
    first_step(&mut plain, "CreateToken", &mut |step| {
        if let Some([one]) = step
            .pointer_mut("/token/Custom/abilities")
            .and_then(Value::as_array_mut)
            .map(Vec::as_mut_slice)
            && one.get("Rule").is_some()
        {
            let quoted = json!({"Static": {"affected": "This", "mods": ["CantBlock"]}});
            rule = Some(std::mem::replace(one, quoted));
        }
        true
    });
    let Some(rule) = rule else {
        return Vec::new();
    };
    let said: Vec<String> = wordings(&rule)
        .iter()
        .filter_map(|text| Some(format!("This token {}", text.strip_prefix("~ ")?)))
        .collect();
    let quoted = "This token can't block.";
    wordings(&plain)
        .iter()
        .filter(|text| text.matches(quoted).count() == 1)
        .flat_map(|text| said.iter().map(move |said| text.replacen(quoted, said, 1)))
        .collect()
}

/// "You choose a nonland card from that player's graveyard or hand and exile it.": the hand was revealed first.
fn graveyard_or_hand(value: &Value) -> Vec<String> {
    let owner = json!({"OwnedBy": {"Target": 0}});
    let hand = json!({"In": "Hand"});
    let revealed = json!({"Reveal": {"what": {"Each": [owner, hand]}}});
    let first = inner(value).and_then(|body| body.pointer("/effects/0"));
    if first != Some(&revealed) || times(value, "Choose") != 1 {
        return Vec::new();
    }
    let graveyard = json!({"In": "Graveyard"});
    let both = [
        json!({"AnyOf": [hand, graveyard]}),
        json!({"AnyOf": [graveyard, hand]}),
    ];
    let mut plain = value.clone();
    let swapped = first_step(&mut plain, "Choose", &mut |choose| {
        let Some(from) = choose
            .pointer_mut("/from/Each")
            .and_then(Value::as_array_mut)
        else {
            return false;
        };
        let of_target = from.contains(&owner);
        let zones = from.iter_mut().find(|pred| both.contains(pred));
        zones.filter(|_| of_target).is_some_and(|zones| {
            *zones = hand.clone();
            true
        })
    });
    if !swapped {
        return Vec::new();
    }
    let said = " card from it and exile that card.";
    wordings(&plain)
        .iter()
        .filter(|text| text.matches(said).count() == 1)
        .map(|text| {
            text.replacen(
                said,
                " card from that player's graveyard or hand and exile it.",
                1,
            )
        })
        .collect()
}

/// "Spells your opponents cast that target a creature or planeswalker you control cost {2} more to cast."
fn that_target(value: &Value) -> Vec<String> {
    if times(value, "Targeting") != 1 {
        return Vec::new();
    }
    let mut plain = value.clone();
    let mut targeted = Value::Null;
    let swapped = first_step(&mut plain, "Targeting", &mut |what| {
        targeted = std::mem::replace(what, json!(["This"]));
        true
    });
    if !swapped {
        return Vec::new();
    }
    let creature = json!({"Type": "Creature"});
    let creatures = value
        .pointer("/Static/affected/Each")
        .and_then(Value::as_array)
        .is_some_and(|all| all.contains(&creature));
    // "This creature" of a creature that has the ability is itself.
    if creatures && targeted == json!(["This", creature]) {
        return wordings(&plain);
    }
    let Some(kinds) = targeted.as_array_mut() else {
        return Vec::new();
    };
    kinds.retain(|pred| *pred != json!({"In": "Battlefield"}));
    if kinds.contains(&json!("This")) {
        return Vec::new();
    }
    let destroy = json!({"Spell": {
        "targets": [{"what": {"Object": targeted}}],
        "effects": [{"Destroy": {"what": {"Target": 0}}}],
    }});
    let mut phrases = Vec::new();
    for text in wordings(&destroy) {
        let phrase = text.strip_prefix("Destroy target ");
        let Some(phrase) = phrase.and_then(|text| text.strip_suffix('.')) else {
            continue;
        };
        let article = if phrase.starts_with(['a', 'e', 'i', 'o', 'u']) {
            "an"
        } else {
            "a"
        };
        phrases.push(format!("{article} {phrase}"));
        if let Some((noun, rest)) = phrase.cut_once(" you control")
            && !noun.contains(' ')
        {
            phrases.push(format!("one or more {noun}s you control{rest}"));
        }
    }
    let said = "that target ~ ";
    wordings(&plain)
        .iter()
        .filter(|text| text.matches(said).count() == 1)
        .flat_map(|text| {
            phrases
                .iter()
                .map(|phrase| text.replacen(said, &format!("that target {phrase} "), 1))
        })
        .collect()
}

/// The words that name who casts before what is targeted, with the verb of several spells: "Spells your opponents cast
/// that target ~ cost {2} more to cast.", "Spells that target ~ cost {2} less to cast."
fn spells_that_target(text: &str) -> Option<String> {
    let several = text.swap_all("pells that targets ~ ", "pells that target ~ ");
    let placed = several.swap_all(
        "pells that target ~ your opponents cast ",
        "pells your opponents cast that target ~ ",
    );
    (placed != text).then_some(placed)
}
