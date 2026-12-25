//! A group of creatures told by what it leaves out (checker only): "can't be blocked except by creatures with flying or
//! reach", "can't be blocked except by Walls and/or creatures with flying", "damage that would be dealt by creatures
//! other than Werewolves and Wolves". The data holds the creatures that are none of these.

use crate::seek::Seek as _;
use serde_json::{Value, json};

use super::w4d_parts::wordings;
use crate::ability::Ability;
use crate::compile::read::ability_json::value_of;
use crate::compile::read::subtypes::plural_subtype;

/// The keyword that stands for the group while the rest of the sentence is written.
const MARKER: &str = "Shadow";
/// How the group of the marker is written.
const MARKED: &str = "creatures with shadow";

/// Adds the wordings of an ability with one group of creatures that are none of several kinds.
pub(super) fn add(ability: &Ability, texts: &mut Vec<String>) {
    let Some(mut value) = value_of(ability) else {
        return;
    };
    if value.to_string().contains(MARKER) {
        return;
    }
    let mut groups = Vec::new();
    mark(&mut value, &mut groups);
    let [left_out] = groups.as_slice() else {
        return;
    };
    let blocked = format!("can't be blocked by {MARKED}");
    for text in wordings(&value) {
        if text.matches(MARKED).count() != 1 {
            continue;
        }
        if text.contains(&blocked) {
            texts.extend(left_out.allowed().iter().map(|allowed| {
                text.swap_all(&blocked, &format!("can't be blocked except by {allowed}"))
            }));
        } else if let Some(others) = left_out.others() {
            texts.push(text.replace(MARKED, &others));
        }
    }
}

/// What a group leaves out: creature types and keywords, in the order of the data.
#[derive(Default)]
struct LeftOut {
    subtypes: Vec<String>,
    keywords: Vec<String>,
}

impl LeftOut {
    /// "creatures with flying or reach", "Krakens and Serpents", "Walls and/or creatures with flying".
    fn allowed(&self) -> Vec<String> {
        let with = (!self.keywords.is_empty())
            .then(|| format!("creatures with {}", listed(&self.keywords, "or")));
        let joints = ["and", "or", "and/or"];
        match (with, self.subtypes.as_slice()) {
            (Some(with), []) => vec![with],
            (Some(with), [one]) => joints
                .iter()
                .map(|joint| format!("{one} {joint} {with}"))
                .collect(),
            (Some(_), _) => Vec::new(),
            (None, several) => joints.iter().map(|joint| listed(several, joint)).collect(),
        }
    }

    /// "creatures other than Werewolves and Wolves"; `None` when a keyword is left out too.
    fn others(&self) -> Option<String> {
        self.keywords
            .is_empty()
            .then(|| format!("creatures other than {}", listed(&self.subtypes, "and")))
    }
}

/// "flying", "flying or reach", "Krakens, Leviathans, and Serpents".
fn listed(words: &[String], joint: &str) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [one, other] => format!("{one} {joint} {other}"),
        [before @ .., last] => format!("{}, {joint} {last}", before.join(", ")),
    }
}

/// Replaces every group of creatures that are none of some kinds by the marker, and keeps what each leaves out.
fn mark(value: &mut Value, groups: &mut Vec<LeftOut>) {
    match value {
        Value::Array(items) => {
            if let Some(left_out) = left_out(items) {
                groups.push(left_out);
                *items = vec![json!({"Type": "Creature"}), json!({"HasKeyword": MARKER})];
            } else {
                for item in items {
                    mark(item, groups);
                }
            }
        }
        Value::Object(map) => map.values_mut().for_each(|item| mark(item, groups)),
        _ => {}
    }
}

/// What a selector leaves out, when it is "creature" and nothing but one or more kinds it is not.
fn left_out(items: &[Value]) -> Option<LeftOut> {
    let (creature, nots) = items.split_first()?;
    if *creature != json!({"Type": "Creature"}) || nots.is_empty() {
        return None;
    }
    let mut found = LeftOut::default();
    for not in nots {
        let kind = not.as_object().filter(|map| map.len() == 1)?.get("Not")?;
        if let Some(subtype) = kind.get("Subtype").and_then(Value::as_str) {
            found.subtypes.push(plural_subtype(subtype));
        } else {
            let keyword = kind.get("HasKeyword")?.as_str()?;
            // A keyword of two words is written apart: no wording is given for it here.
            if keyword.chars().skip(1).any(char::is_uppercase) {
                return None;
            }
            found.keywords.push(keyword.to_lowercase());
        }
    }
    Some(found)
}
