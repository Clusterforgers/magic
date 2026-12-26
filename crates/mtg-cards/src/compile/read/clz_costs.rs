//! clz: what a spell or an ability costs more or less, whoever casts or activates it ("activated abilities of enchanted
//! creature cost {3} more to activate", "spells you cast but don't own cost {1} less to cast"), and what is counted "for
//! each" of a turn's deeds ("for each Food you've sacrificed this turn").

use serde_json::{Value, json};

use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The end of a cost change that leaves one mana to pay.
const LEAST: &str = ". this effect can't reduce the mana in that cost to less than one mana";

/// The selector without its items equal to `item`, when it had one.
fn sans(sel: &[Value], item: &Value) -> Option<Vec<Value>> {
    let rest: Vec<Value> = sel.iter().filter(|known| *known != item).cloned().collect();
    (rest.len() < sel.len()).then_some(rest)
}

/// "Instant and sorcery", "Cleric, Rogue, Warrior, and Wizard": every kind of a union, which a plural says with "and".
fn each_kind(item: &Value) -> Option<String> {
    let parts = item.get("AnyOf")?.as_array()?;
    let words: Vec<String> = parts
        .iter()
        .map(|part| {
            let fields = part.as_object().filter(|fields| fields.len() == 1)?;
            let (key, word) = fields.iter().next()?;
            ["Type", "Subtype", "Color"]
                .contains(&key.as_str())
                .then(|| word.as_str().map(str::to_lowercase))?
        })
        .collect::<Option<_>>()?;
    match words.as_slice() {
        [a, b] => Some(format!("{a} and {b}")),
        [all @ .., last] if all.len() > 1 => Some(format!("{} , and {last}", all.join(" , "))),
        _ => None,
    }
}

/// Whether the quality stands after "you cast": "with mana value 4 or greater", "that share a creature type with ~".
fn after_the_verb(item: &Value) -> bool {
    [
        "Compare",
        "SharesSubtype",
        "SharesType",
        "SharesColor",
        "AnyOf",
    ]
    .iter()
    .any(|key| item.get(key).is_some())
        && each_kind(item).is_none()
        || *item == json!({ "Not": { "OwnedBy": "You" } })
}

impl Script<'_> {
    /// The places after a cost change the other writers do not word.
    pub(super) fn more_costs(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = [
            "applies_to",
            "change",
            "mana",
            "per",
            "activating",
            "targeting",
            "least",
        ];
        let mut found = Vec::new();
        if Self::fields(body, &known).is_none() {
            return found;
        }
        let change = match body["change"].as_str() {
            Some("Reduce") => "less",
            Some("Increase") => "more",
            _ => return found,
        };
        let Some(mana) = body["mana"].as_str() else {
            return found;
        };
        let activated = body.get("activating").is_some();
        let least = match body.get("least").map(Value::as_u64) {
            None => false,
            Some(Some(1)) if activated && change == "less" => true,
            Some(_) => return found,
        };
        let starts = if activated {
            self.whose_abilities(body, place)
        } else if body.get("targeting").is_none() {
            self.whose_spells(list(body, "applies_to"), place)
        } else {
            Vec::new()
        };
        let does = if activated { "to activate" } else { "to cast" };
        for on in starts {
            let mut ends = Vec::new();
            match body.get("per") {
                None => ends.extend(self.lit(&on, &format!("{mana} {change} {does}"))),
                Some(per) if mana == "{1}" => {
                    let words = format!("{{x}} {change} {does}");
                    if let Some(on) = self.lit(&on, &words) {
                        // The sentence on the mana that must stay stands after what X is.
                        if let Some(on) = self.lit(&on, ", where x is") {
                            ends.extend(self.amount(per, &on));
                        }
                    }
                    let (by, of) = match per.get("Times") {
                        Some(times) => (times["by"].as_u64(), &times["of"]),
                        None => (Some(1), per),
                    };
                    if let Some(by) = by
                        && let Some(on) = self.lit(&on, &format!("{{{by}}} {change} {does}"))
                    {
                        ends.extend(self.for_each(std::slice::from_ref(of), &on));
                    }
                }
                // "Costs {U} less to cast for each ...".
                Some(per) => {
                    if per.get("Times").is_none()
                        && let Some(on) = self.lit(&on, &format!("{mana} {change} {does}"))
                    {
                        ends.extend(self.for_each(std::slice::from_ref(per), &on));
                    }
                }
            }
            for on in ends {
                match self.lit(&on, LEAST) {
                    Some(on) if least => found.push(on),
                    None if !least => found.push(on),
                    _ => {}
                }
            }
        }
        found
    }

    /// "Activated abilities of creatures you control cost", "enchanted artifact's activated abilities cost", "~'s equip
    /// ability costs ... if it targets ..." without what it costs.
    fn whose_abilities(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let sel = list(body, "applies_to");
        let kind = match body["activating"].as_str() {
            // Mana abilities too, as the print has no word on them.
            Some("Every") => "activated abilities",
            Some("Loyalty") => "loyalty abilities",
            _ => return found,
        };
        let ends = |on: &Place| -> Vec<Place> {
            match body.get("targeting") {
                None => self.lit(on, "cost").into_iter().collect(),
                Some(of) if *of == json!(["This"]) => {
                    self.lit(on, "that target ~ cost").into_iter().collect()
                }
                Some(_) => Vec::new(),
            }
        };
        let host = sel.contains(&json!({ "Is": "Attached" }));
        if host {
            // The host by the kind of thing it is enchanted as.
            let named = |on: &Place| -> Vec<Place> {
                let noun = match sel {
                    [_] => None,
                    [one, _] | [_, one] if one.get("Type").is_some() => one["Type"].as_str(),
                    [_, one] => one["Type"].as_str(),
                    _ => return Vec::new(),
                };
                Self::places(self.object(&json!("Attached"), on))
                    .into_iter()
                    .filter(|on| {
                        let last = on.at.checked_sub(1).and_then(|at| self.words.get(at));
                        noun.is_none_or(|noun| {
                            last.is_some_and(|word| *word == noun.to_lowercase())
                        })
                    })
                    .collect()
            };
            if let Some(on) = self.lit(place, &format!("{kind} of")) {
                found.extend(named(&on).iter().flat_map(ends));
            }
            for on in named(place) {
                found.extend(self.lit(&on, &format!("'s {kind}")).iter().flat_map(ends));
            }
            return found;
        }
        let Some(on) = self.lit(place, &format!("{kind} of")) else {
            return found;
        };
        if *sel == [json!("ChosenName")] {
            let on = self.lit(&on, "sources with the chosen name");
            found.extend(on.iter().flat_map(ends));
        } else if !sel.is_empty() {
            for (on, _) in self.group(sel, true, &on) {
                found.extend(ends(&on));
            }
        }
        found
    }

    /// "Creature spells you cast that share a creature type with ~ cost", "spells your opponents cast cost", "~ costs".
    fn whose_spells(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        if *sel == [json!("This")] {
            return self.lit(place, "~ costs").into_iter().collect();
        }
        if *sel == [json!("Commander"), json!({ "OwnedBy": "You" })] {
            let on = self.lit(place, "your commander costs");
            return on.into_iter().collect();
        }
        self.spells_of(sel, true, place)
            .iter()
            .filter_map(|on| self.lit(on, "cost"))
            .collect()
    }

    /// "Creature spells you cast", and one of them: "creature spell you cast".
    pub(super) fn spells_of(&self, sel: &[Value], many: bool, place: &Place) -> Vec<Place> {
        let whose = [
            (json!("You"), "you cast"),
            (json!("Opponents"), "your opponents cast"),
            (json!("AttachedPlayer"), "enchanted player casts"),
        ];
        let mut found = Vec::new();
        for (who, casts) in whose {
            let Some(rest) = sans(sel, &json!({ "ControlledBy": who })) else {
                continue;
            };
            let Some(rest) = sans(&rest, &json!("Spell")) else {
                continue;
            };
            let elsewhere = json!({ "AnyOf": [
                { "Not": { "WasCast": { "from": "Hand" } } },
                { "Not": { "OwnedBy": "You" } },
            ] });
            let (rest, elsewhere) = match sans(&rest, &elsewhere) {
                Some(rest) if who == "You" => (rest, true),
                _ => (rest, false),
            };
            let (rest, named) = match sans(&rest, &json!("ChosenName")) {
                Some(rest) => (rest, true),
                None => (rest, false),
            };
            let (late, before): (Vec<Value>, Vec<Value>) =
                rest.into_iter().partition(after_the_verb);
            let mut heads = Vec::new();
            let ending = if many { "s" } else { "" };
            if let [one] = before.as_slice()
                && let Some(words) = each_kind(one)
            {
                heads.extend(self.lit(place, &format!("{words} spell{ending}")));
            } else if before.is_empty() {
                heads.extend(self.lit(place, &format!("spell{ending}")));
            } else {
                let mut spells = before;
                spells.push(json!("Spell"));
                heads.extend(Self::group_places(self.group(&spells, many, place)));
            }
            for on in heads {
                let on = if named {
                    self.lit(&on, "with the chosen name")
                } else {
                    Some(on)
                };
                let Some(on) = on.and_then(|on| self.lit(&on, casts)) else {
                    continue;
                };
                let on = if elsewhere {
                    self.lit(&on, "from anywhere other than your hand")
                } else {
                    Some(on)
                };
                if let Some(on) = on {
                    found.extend(self.said_late(&late, &on));
                }
            }
        }
        found
    }

    /// The qualities after the verb, one at most of those that are no plain clause.
    fn said_late(&self, late: &[Value], place: &Place) -> Vec<Place> {
        match late {
            [] => vec![place.clone()],
            [one] if *one == json!({ "Not": { "OwnedBy": "You" } }) => {
                self.lit(place, "but don't own").into_iter().collect()
            }
            _ => self.clauses(late, true, place),
        }
    }

    /// The places of groups alone.
    fn group_places(found: Vec<(Place, Vec<String>)>) -> Vec<Place> {
        found.into_iter().map(|(on, _)| on).collect()
    }

    /// What is counted after "for each" of what was done this turn: "creature you attacked with this turn", "Food you've
    /// sacrificed this turn", "spell your opponents have cast this turn", "opponent you're attacking".
    pub(super) fn deeds(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if *amount == json!({ "Players": "Ce6Attacking" }) {
            found.extend(self.lit(place, "opponent you're attacking"));
        }
        if *amount == json!({ "Tallied": { "who": "You", "what": "Attackers" } }) {
            found.extend(self.lit(place, "creature you attacked with this turn"));
        }
        // To cycle a card is to discard it (CR 702.29a).
        if *amount == json!({ "Tallied": { "who": "You", "what": "Discarded" } }) {
            for did in ["discarded", "cycled or discarded"] {
                found.extend(self.lit(place, &format!("card you've {did} this turn")));
            }
        }
        let Some(tally) = amount.get("Tally") else {
            return found;
        };
        if Self::fields(tally, &["event", "who", "filter"]).is_none() {
            return found;
        }
        let filter = list(tally, "filter");
        let mut who = tally["who"].clone();
        let mut rest = filter.to_vec();
        if who == "EachPlayer" {
            for holder in ["You", "Opponents"] {
                if let Some(left) = sans(filter, &json!({ "ControlledBy": holder })) {
                    who = json!(holder);
                    rest = left;
                }
            }
        }
        let (spell, tail) = match (tally["event"].as_str(), who.as_str()) {
            (Some("SpellCast"), Some("You")) => (true, "you've cast this turn"),
            (Some("SpellCast"), Some("Opponents")) => (true, "your opponents have cast this turn"),
            (Some("Sacrificed"), Some("You")) => (false, "you've sacrificed this turn"),
            (Some("Sacrificed"), Some("EachPlayer")) => (false, "sacrificed this turn"),
            _ => return found,
        };
        let mut heads = Vec::new();
        if spell {
            if let [one] = rest.as_slice()
                && let Some(words) = each_kind(one)
            {
                heads.extend(self.lit(place, &format!("{words} spell")));
            }
            rest.push(json!("Spell"));
        }
        heads.extend(Self::group_places(self.group(&rest, false, place)));
        found.extend(heads.iter().filter_map(|on| self.lit(on, tail)));
        found
    }
}
