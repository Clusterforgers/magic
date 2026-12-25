//! clz: more amounts as the print counts them: a group in two zones at once ("creatures you control and creature cards
//! in your graveyard"), colors among a group, the most that share a type, and what an event was about ("the amount of
//! life you gained").

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The five colors.
const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// The parts of a selector whose one item is "not (not A or not B)" for each of two groups: those groups, each with the
/// items around.
fn two_groups(sel: &[Value]) -> Option<[Vec<Value>; 2]> {
    let both = |part: &Value| -> Option<Vec<Value>> {
        part.get("Not")?
            .get("AnyOf")?
            .as_array()?
            .iter()
            .map(|item| item.get("Not").cloned())
            .collect()
    };
    let at = sel.iter().position(|item| {
        let parts = list(item, "AnyOf");
        parts.len() == 2 && parts.iter().all(|part| both(part).is_some())
    })?;
    let [first, second] = list(&sel[at], "AnyOf") else {
        return None;
    };
    let whole = |part: &Value| -> Option<Vec<Value>> {
        let mut group: Vec<Value> = sel.to_vec();
        group.remove(at);
        group.extend(both(part)?);
        Some(group)
    };
    Some([whole(first)?, whole(second)?])
}

/// The group a sum over the five colors asks about, when each color counts one if any of the group has it.
fn of_colors(amount: &Value) -> Option<Vec<Value>> {
    fn parts<'v>(amount: &'v Value, all: &mut Vec<&'v Value>) {
        match amount.get("Sum").and_then(Value::as_array) {
            Some(sum) => sum.iter().for_each(|part| parts(part, all)),
            None => all.push(amount),
        }
    }
    let mut all = Vec::new();
    parts(amount, &mut all);
    if all.len() != COLORS.len() {
        return None;
    }
    let mut group: Option<Vec<Value>> = None;
    for color in COLORS {
        let color = json!({ "Color": color });
        let one = all.iter().find_map(|part| {
            let when = part.get("When")?;
            let compare = when["condition"].get("Compare")?;
            let some = (compare["op"] == "Gt" && compare["right"] == json!(0))
                || (compare["op"] == "Ge" && compare["right"] == json!(1));
            if !some || when["then"] != json!(1) || when["otherwise"] != json!(0) {
                return None;
            }
            let mut sel = compare["left"].get("Count")?.as_array()?.clone();
            let at = sel.iter().position(|item| *item == color)?;
            sel.remove(at);
            Some(sel)
        })?;
        match &group {
            Some(known) if *known != one => return None,
            _ => group = Some(one),
        }
    }
    group
}

/// The words for what an event was about: the kind of the event, the words, and what they count.
pub(super) fn event_amount(when: &Value) -> Option<Vec<String>> {
    if let Some(gained) = when.get("LifeGained")
        && gained["who"] == "You"
    {
        return Some(vec!["the amount of life you gained".to_owned()]);
    }
    if let Some(lost) = when.get("LifeLost")
        && lost["who"] == "You"
    {
        return Some(vec!["the amount of life you lost".to_owned()]);
    }
    if *when == serde_json::json!({ "Did": { "action": "Scried", "who": "You" } }) {
        let words = super::czb_small::SCRIED;
        return Some(vec![format!("the number of cards {words}")]);
    }
    if when.get("DealsDamage").is_some() || when["Batch"].get("DealsDamage").is_some() {
        let mut words = vec!["the amount of damage dealt".to_owned()];
        words.push("the damage dealt".to_owned());
        let hits = &when["DealsDamage"];
        if hits["source"] == serde_json::json!(["This"]) && hits["to"] == "EachPlayer" {
            words.push("the amount of damage it dealt to that player".to_owned());
        }
        return Some(words);
    }
    None
}

impl Script<'_> {
    /// Two groups in one: "caves you control and cave cards in your graveyard", with `joint` between them.
    fn paired(&self, sel: &[Value], joint: &str, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some([first, second]) = two_groups(sel) else {
            return found;
        };
        for (one, two) in [(&first, &second), (&second, &first)] {
            for (on, _) in self.group(one, true, place) {
                if let Some(on) = self.lit(&on, joint) {
                    found.extend(self.group(two, true, &on).into_iter().map(|(on, _)| on));
                }
            }
        }
        found
    }

    /// "Instant and sorcery cards you own in exile and in your graveyard".
    fn both_zones(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        let mine = json!({ "OwnedBy": "You" });
        let zones = |item: &Value| {
            list(item, "AnyOf").len() == 2
                && ["Exile", "Graveyard"]
                    .iter()
                    .all(|zone| list(item, "AnyOf").contains(&json!({ "In": zone })))
        };
        let mut rest = sel.to_vec();
        rest.retain(|item| *item != mine && !zones(item));
        if rest.len() + 2 != sel.len() {
            return Vec::new();
        }
        rest.push(json!({ "In": "Pile" }));
        self.group(&rest, true, place)
            .into_iter()
            .filter_map(|(on, _)| self.lit(&on, "you own in exile and in your graveyard"))
            .collect()
    }

    /// The places after an amount the other writers of amounts do not word.
    pub(super) fn more_amounts(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(sel) = amount.get("Count").and_then(Value::as_array) {
            // All a step revealed, counted before any of them left the library.
            if let [one, zone] = sel.as_slice()
                && *zone == json!({ "In": "Library" })
                && let [shown] = place
                    .lets
                    .iter()
                    .filter(|(known, _)| known == REVEALED)
                    .collect::<Vec<_>>()[..]
                && one.get("Is") == Some(&shown.1)
            {
                found.extend(self.lit(place, "the number of cards revealed this way"));
            }
            for head in ["the number of", "the total number of"] {
                if let Some(on) = self.lit(place, head) {
                    found.extend(self.paired(sel, "and", &on));
                    found.extend(self.paired(sel, "plus the number of", &on));
                    found.extend(self.both_zones(sel, &on));
                    if head == "the total number of" {
                        found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
                    }
                }
            }
        }
        if let Some(most) = amount.get("Greatest")
            && Self::fields(most, &["of", "stat"]).is_some()
            && let Some(stat) = super::clx_groups::stat_word(&most["stat"])
            && let Some(on) = self.lit(place, &format!("the greatest {stat} among"))
        {
            found.extend(self.paired(list(most, "of"), "and", &on));
        }
        let colors = of_colors(amount).or_else(|| {
            let distinct = amount.get("Distinct")?;
            (Self::fields(distinct, &["of", "stat"]).is_some() && distinct["stat"] == "Colors")
                .then(|| list(distinct, "of").to_vec())
        });
        if let Some(sel) = colors
            && let Some(on) = self.lit(place, "the number of colors among")
        {
            found.extend(self.group(&sel, true, &on).into_iter().map(|(on, _)| on));
        }
        if let Some(most) = amount.get("MostCommon")
            && Self::fields(most, &["of", "stat"]).is_some()
            && most["stat"] == "CreatureType"
            && let Some(on) = self.lit(place, "the greatest number of")
        {
            for (on, _) in self.group(list(most, "of"), true, &on) {
                found.extend(self.lit(&on, "that have a creature type in common"));
            }
        }
        if let Some(name) = amount.get("Bound").and_then(Value::as_str)
            && place
                .lets
                .iter()
                .any(|(known, what)| known == EXCESS && *what == json!(name))
        {
            for words in [
                "that excess damage",
                "the excess damage dealt this way",
                "the amount of excess damage dealt this way",
            ] {
                found.extend(self.lit(place, words));
            }
        }
        if amount == "Triggering" {
            for (_, words) in place.lets.iter().filter(|(known, _)| known == ABOUT) {
                found.extend(words.as_str().and_then(|words| self.lit(place, words)));
            }
        }
        found
    }
}

/// Stands for the damage beyond what was lethal among the amounts bound to a name.
pub(super) const EXCESS: &str = "?excess";

/// Stands for all the cards a step revealed until one was found.
pub(super) const REVEALED: &str = "?revealed";

/// Stands for the words of what the event was about.
pub(super) const ABOUT: &str = "?about";
