//! clread10: a hand looked at and cards chosen from it, worded as it is printed (checker only): "Look at target player's
//! hand and choose two cards from it. That player discards those cards.", "... Put that card on top of that player's
//! library." and "look at target player's hand. You may choose a nonland card from it. If you do, that player discards
//! that card, then draws a card." The steps are written as a plain discard another writer knows, which then makes way
//! for the sentences.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::clread5_idioms::times;
use super::w4d_parts::wordings;
use crate::ability::Ability;

/// What becomes of the cards chosen.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fate {
    /// Their owner discards them.
    Discarded,
    /// They go on top of their owner's library.
    OnTop,
    /// Their owner discards the card, then draws one.
    DiscardedForADraw,
    /// Their owner exiles the card, then draws one.
    ExiledForADraw,
    /// Their owner shows the card, puts it on the bottom of their library, then draws one.
    BottomedForADraw,
}

/// The steps read: who holds the hand, the cards chosen as a plain discard says them, whether fewer may be chosen and
/// what becomes of them.
struct Chosen {
    who: Value,
    count: Value,
    filter: Value,
    optional: bool,
    fate: Fate,
}

/// Adds the wordings of an ability in one of the shapes.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    if ability.effects().is_empty() {
        return;
    }
    let Ok(mut plain) = serde_json::to_value(ability) else {
        return;
    };
    if times(&plain, "LookAtHand") != 1 {
        return;
    }
    let Some(chosen) = without_the_look(&mut plain) else {
        return;
    };
    for text in wordings(&plain) {
        for said in sentences(&text, &chosen) {
            if !texts.contains(&said) {
                texts.push(said);
            }
        }
    }
}

/// Puts a plain discard in place of the look and the steps after it, and says what they were.
fn without_the_look(value: &mut Value) -> Option<Chosen> {
    match value {
        Value::Array(steps) => {
            if let Some(at) = steps
                .iter()
                .position(|step| step.get("LookAtHand").is_some())
            {
                let chosen = read(&steps[at..])?;
                let mut discard = json!({"who": chosen.who});
                if chosen.count != json!(1) {
                    discard["count"] = chosen.count.clone();
                }
                if chosen.filter != json!([]) {
                    discard["filter"] = chosen.filter.clone();
                }
                steps.truncate(at);
                steps.push(json!({"Discard": discard}));
                return Some(chosen);
            }
            steps.iter_mut().find_map(without_the_look)
        }
        Value::Object(map) => map.values_mut().find_map(without_the_look),
        _ => None,
    }
}

/// The steps from the look to the end of the list, when they are one of the shapes and nothing else.
fn read(steps: &[Value]) -> Option<Chosen> {
    let (look, rest) = steps.split_first()?;
    let who = look.pointer("/LookAtHand/of")?.clone();
    if *look != json!({"LookAtHand": {"of": who}}) {
        return None;
    }
    let (first, rest) = rest.split_first()?;
    if let Some(discard) = first.get("Discard") {
        return discarded(who, discard, rest);
    }
    let choose = first.get("Choose")?.as_object()?;
    if choose
        .keys()
        .any(|key| !matches!(key.as_str(), "from" | "count" | "as"))
    {
        return None;
    }
    let bounds = choose
        .get("count")
        .cloned()
        .unwrap_or_else(|| json!({"min": 1, "max": 1}));
    let (min, max) = (bounds.get("min")?.as_u64()?, bounds.get("max")?.clone());
    let mut filter = choose.get("from")?.get("Each")?.as_array()?.clone();
    for part in [json!({"In": "Hand"}), json!({"OwnedBy": who})] {
        let at = filter.iter().position(|pred| *pred == part)?;
        filter.remove(at);
    }
    let picked = json!({"Bound": choose.get("as")?});
    let one = max == json!(1);
    let fate = if min == 0 && one {
        traded(&who, &picked, rest)?
    } else if json!(min) == max {
        let mut place = json!({"place": "Top"});
        if !one {
            place["order"] = json!("Chosen");
        }
        let on_top = json!([{"Move": {"what": picked, "to": {"Library": place}}}]);
        (json!(rest) == on_top).then_some(Fate::OnTop)?
    } else {
        return None;
    };
    Some(Chosen {
        who,
        count: max,
        filter: Value::Array(filter),
        optional: min == 0,
        fate,
    })
}

/// A discard the looking player chooses, alone or with the card drawn for it.
fn discarded(who: Value, discard: &Value, rest: &[Value]) -> Option<Chosen> {
    let known = ["who", "count", "filter", "by", "optional", "as"];
    if (discard.as_object()?.keys()).any(|key| !known.contains(&key.as_str()))
        || discard.get("who") != Some(&who)
        || discard.get("by") != Some(&json!("You"))
    {
        return None;
    }
    let optional = discard.get("optional") == Some(&json!(true));
    let count = discard.get("count").cloned().unwrap_or_else(|| json!(1));
    let fate = if rest.is_empty() {
        Fate::Discarded
    } else {
        let bound = discard.get("as")?;
        (optional && count == json!(1) && draws_for(&who, bound, rest))
            .then_some(Fate::DiscardedForADraw)?
    };
    Some(Chosen {
        who,
        count,
        filter: discard.get("filter").cloned().unwrap_or_else(|| json!([])),
        optional,
        fate,
    })
}

/// What becomes of one card that may be chosen, when its owner then draws one for it.
fn traded(who: &Value, picked: &Value, rest: &[Value]) -> Option<Fate> {
    match rest {
        [exile, then @ ..] if exile.get("Exile").is_some() => {
            let bound = exile.pointer("/Exile/as")?;
            let whole = json!({"Exile": {"what": picked, "as": bound}});
            (*exile == whole && draws_for(who, bound, then)).then_some(Fate::ExiledForADraw)
        }
        [reveal, bottom, then @ ..] => {
            let bound = bottom.pointer("/Move/as")?;
            let to = json!({"Library": {"place": "Bottom"}});
            let whole = json!({"Move": {"what": picked, "to": to, "as": bound}});
            (*reveal == json!({"Reveal": {"what": picked}})
                && *bottom == whole
                && draws_for(who, bound, then))
            .then_some(Fate::BottomedForADraw)
        }
        _ => None,
    }
}

/// Whether the last step is "If you do, they draw a card" for the card bound to the name.
fn draws_for(who: &Value, bound: &Value, rest: &[Value]) -> bool {
    let [step] = rest else {
        return false;
    };
    ["Ge", "Eq"].into_iter().any(|op| {
        let moved =
            json!({"CountOf": {"subject": {"Bound": bound}, "selector": [], "op": op, "right": 1}});
        *step == json!({"If": {"condition": moved, "then": [{"Draw": {"who": who}}]}})
    })
}

/// The players whose hand is looked at, as a discard names them.
const HOLDERS: [&str; 4] = [
    "arget player",
    "arget opponent",
    "hat player",
    "efending player",
];

/// The wording with the look and the choice in place of its one plain discard.
fn sentences(text: &str, chosen: &Chosen) -> Vec<String> {
    let Some((before, after)) = text.cut_once(" discards ") else {
        return Vec::new();
    };
    let Some((what, limits)) = after.split_once('.') else {
        return Vec::new();
    };
    // Only when the ability may be activated stands after its steps.
    if !limits.is_empty() && !limits.starts_with(" Activate only ") {
        return Vec::new();
    }
    let Some(holder) = HOLDERS.iter().find_map(|name| before.strip_suffix(name)) else {
        return Vec::new();
    };
    let Some(first) = holder.chars().last() else {
        return Vec::new();
    };
    let head = &holder[..holder.len() - first.len_utf8()];
    let who = format!("{}{}", first.to_lowercase(), &before[holder.len()..]);
    let look = if first.is_uppercase() { "Look" } else { "look" };
    let (what, meaning) = what
        .cut_once(", where ")
        .map_or((what, String::new()), |(what, meaning)| {
            (what, format!(", where {meaning}"))
        });
    let opening = format!("{head}{look} at {who}'s hand");
    let mut said = chosen_words(&opening, what, &meaning, chosen);
    for sentence in &mut said {
        sentence.push_str(limits);
    }
    said
}

/// The sentences after the look: the choice, then what becomes of the cards.
fn chosen_words(opening: &str, what: &str, meaning: &str, chosen: &Chosen) -> Vec<String> {
    let one = chosen.count == json!(1);
    let those = if one { "that card" } else { "those cards" };
    if chosen.optional && one {
        let asked = format!("{opening}. You may choose {what} from it{meaning}.");
        let done = match chosen.fate {
            Fate::Discarded => return vec![format!("{asked} That player discards that card.")],
            Fate::OnTop => return Vec::new(),
            Fate::DiscardedForADraw => "discards that card",
            Fate::ExiledForADraw => "exiles that card",
            Fate::BottomedForADraw => {
                return vec![format!(
                    "{asked} If you do, that player reveals the chosen card, puts it on the bottom of their library, then draws a card."
                )];
            }
        };
        return vec![format!(
            "{asked} If you do, that player {done}, then draws a card."
        )];
    }
    let up_to = if chosen.optional { "up to " } else { "" };
    let asked = format!("{opening} and choose {up_to}{what} from it{meaning}.");
    match chosen.fate {
        Fate::Discarded => ["That", "The"]
            .into_iter()
            .map(|the| format!("{asked} {the} player discards {those}."))
            .collect(),
        Fate::OnTop if one => vec![format!(
            "{asked} Put that card on top of that player's library."
        )],
        Fate::OnTop => vec![format!(
            "{asked} Put them on top of that player's library in any order."
        )],
        _ => Vec::new(),
    }
}
