//! cza: how many and from where: "create a number of 1/1 blue Merfolk creature tokens equal to ...", "a card in a graveyard
//! that was put there from the battlefield this turn", "as ~ enters, choose Elemental, Elf, or Faerie".

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::{Place, words_of};
use super::clx_toward::Script;

impl Script<'_> {
    /// "Create a number of 1/1 blue Merfolk creature tokens equal to the amount of mana spent to cast that spell": the
    /// tokens as the other writers word X of them.
    pub(super) fn a_number_of_tokens(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = Self::fields(body, &["who", "token", "count", "as"]).is_some();
        let Some(count) = body.get("count").filter(|count| known && count.is_object()) else {
            return found;
        };
        if who(body, "who") != you() {
            return found;
        }
        let step = json!({ "CreateToken": { "token": body["token"], "count": "X" } });
        for on in self.doing(&you(), "create", place) {
            let Some(on) = self.lit(&on, "a number of") else {
                continue;
            };
            for on in self.leaf_after(&step, &["create", "x"], &on) {
                if let Some(on) = self.lit(&on, "equal to") {
                    found.extend(self.amount(count, &on));
                }
            }
        }
        found
    }

    /// "That was put there from the battlefield this turn", said after the zone the card is in.
    pub(super) fn put_there(&self, zone: &str, many: bool, place: &Place) -> Vec<Place> {
        let were = if many { "were" } else { "was" };
        let said = &self.words[..place.at.min(self.words.len())];
        let from = match zone {
            "Battlefield" => "the battlefield",
            // A card comes from the library of the one whose graveyard it is in.
            "Library" if said.ends_with(&["your".to_owned(), "graveyard".to_owned()]) => {
                "your library"
            }
            "Library" => "their library",
            _ => return Vec::new(),
        };
        if said.last().is_none_or(|word| word != "graveyard") {
            return Vec::new();
        }
        self.lit(
            place,
            &format!("that {were} put there from {from} this turn"),
        )
        .into_iter()
        .collect()
    }

    /// "As ~ enters, choose Elemental, Elf, Faerie, or Giant".
    pub(super) fn chooses_a_word(&self, body: &Value, place: &Place) -> Vec<Place> {
        let words = list(&body["by"], "ChooseWord");
        let known = Self::fields(body, &["when", "by"]).is_some()
            && Self::fields(&body["by"], &["ChooseWord"]).is_some()
            && body["when"] == json!({ "Enters": { "what": ["This"] } });
        let ([firsts @ .., last], true) = (words, known) else {
            return Vec::new();
        };
        let firsts: Vec<&str> = firsts.iter().filter_map(Value::as_str).collect();
        let Some(last) = last.as_str() else {
            return Vec::new();
        };
        let choices = match firsts.as_slice() {
            [] => return Vec::new(),
            [one] => format!("{one} or {last}"),
            _ => format!("{}, or {last}", firsts.join(", ")),
        };
        let words = words_of(&format!("as ~ enters, choose {choices}")).join(" ");
        self.lit(place, &words).into_iter().collect()
    }

    /// What "for each" counts on one object: "counter on it", "of its colors"; and "card returned to your hand this way".
    pub(super) fn each_of_one(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(of) = amount
            .get("AnyCounters")
            .filter(|of| of.get("Each").is_none())
            && let Some(on) = self.lit(place, "counter on")
        {
            found.extend(Self::places(self.object(of, &on)));
        }
        if let Some(stat) = amount.get("Stat").filter(|stat| stat["stat"] == "Colors")
            && Self::fields(stat, &["of", "stat"]).is_some()
            && let Some(on) = self.lit(place, "of")
        {
            for on in self.owner(&stat["of"], &on) {
                found.extend(self.lit(&on, "colors"));
            }
        }
        // Of cards that went to their owners' hands those you own are in yours.
        let sel = list(amount, "Count");
        let mine = sel.contains(&json!({ "OwnedBy": "You" }));
        let known = sel.len() == 3
            && mine
            && sel
                .iter()
                .any(|item| item.get("AnyOf").is_some_and(super::clx_steps::asks_zone));
        let said = self.words[..place.at.min(self.words.len())].join(" ");
        if known
            && let Some(name) = sel.iter().find_map(|item| item.get("Is"))
            && place.find(name, false).is_some()
            && said.contains("return ")
            && said.contains(" to their owners ' hands")
        {
            found.extend(self.lit(place, "card returned to your hand this way"));
        }
        found
    }

    /// "Surveil X", "amass Orcs X", "discover X", where the print says what X is after: with the count of the steps.
    pub(super) fn keyword_by_x(&self, effects: &[Value], place: &Place) -> Vec<(usize, Place)> {
        let mut found = Vec::new();
        let Some((kind, body)) = effects.first().and_then(super::clx_steps::entry) else {
            return found;
        };
        let (steps, words, amount) = match kind {
            "Surveil" | "Scry" if Self::fields(body, &["count"]).is_some() => {
                (1, kind.to_lowercase(), &body["count"])
            }
            "Amass" if Self::fields(body, &["subtype", "count"]).is_some() => {
                let Some(army) = body["subtype"].as_str() else {
                    return found;
                };
                (1, format!("amass {}s", army.to_lowercase()), &body["count"])
            }
            "ExileUntil" => {
                let Some(amount) = discovered(effects) else {
                    return found;
                };
                (4, "discover".to_owned(), amount)
            }
            _ => return found,
        };
        // A number and a plain X are the other writers' own.
        if !amount.is_object() && amount != "Triggering" {
            return found;
        }
        let you = you();
        let mut starts: Vec<Place> = self.lit(place, &words).into_iter().collect();
        if starts.is_empty() {
            let (verb, rest) = words.split_once(' ').unwrap_or((words.as_str(), ""));
            starts.extend(
                self.doing(&you, verb, place)
                    .iter()
                    .filter_map(|on| self.lit(on, rest)),
            );
        }
        for on in starts {
            for on in self.number(amount, &on) {
                found.push((steps, Self::told(&effects[..steps], on)));
            }
        }
        found
    }
}

/// How much the steps of a discover (CR 701.57a) are for.
fn discovered(effects: &[Value]) -> Option<&Value> {
    let [until, cast, rest, done, ..] = effects else {
        return None;
    };
    let amount = &done["Performed"]["value"];
    let until = &until["ExileUntil"];
    let (card, others) = (
        json!({ "Bound": until["as"] }),
        json!({ "Bound": until["exiled_as"] }),
    );
    let nonland = json!({ "Not": { "Type": "Land" } });
    let cheap = json!({ "Compare": { "stat": "ManaValue", "op": "Le", "to": amount } });
    let fits = *until
        == json!({ "filter": [nonland, cheap], "as": until["as"], "exiled_as": until["exiled_as"] })
        && *cast
            == json!({ "CastFromZone": {
                "what": card,
                "free": true,
                "at_most": amount,
                "otherwise": [{ "Move": { "what": card, "to": "Hand" } }],
            } })
        && *rest
            == json!({ "Move": {
                "what": others,
                "to": { "Library": { "place": "Bottom", "order": "Random" } },
            } })
        && *done
            == json!({ "Performed": { "action": "Discovered", "card": card, "value": amount } });
    fits.then_some(amount)
}
