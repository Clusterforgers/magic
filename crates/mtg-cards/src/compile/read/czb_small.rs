//! czb: short passages several cards share: "the difference" of two amounts just compared, what the controller of a thing
//! controls besides it, a discarded card that leaves the graveyard, the cards of some kinds in a revealed hand, and how
//! far from the top of a library a card goes.

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The marker of two amounts just compared, the greater first.
const COMPARED: &str = "?compared";
/// The marker of a trigger of a card its controller discarded.
pub(super) const THREW: &str = "?threw";

/// The words of a trigger's event for a number the event has, without "the number of".
pub(super) const SCRIED: &str = "looked at while scrying this way";

/// `amount` less `other`, whichever of the two stands first.
fn less(amount: &Value) -> Option<(&Value, &Value)> {
    let [one, two] = amount.get("Sum")?.as_array()?.as_slice() else {
        return None;
    };
    let taken = |part: &'_ Value| -> bool {
        part["Times"]["by"] == json!(-1)
            && part["Times"]
                .as_object()
                .is_some_and(|times| times.len() == 2)
    };
    match (taken(one), taken(two)) {
        (false, true) => Some((one, &two["Times"]["of"])),
        (true, false) => Some((two, &one["Times"]["of"])),
        _ => None,
    }
}

/// "Protection from each of its colors", "hexproof from each color among permanents you control".
pub(super) fn from_colors(keyword: &Value) -> Option<String> {
    let (name, from) = entry(keyword)?;
    let name = match name {
        "Protection" => "protection",
        "HexproofFrom" => "hexproof",
        _ => return None,
    };
    let [one] = from.as_array()?.as_slice() else {
        return None;
    };
    let of = one.get("SharesColor")?;
    if *of == json!("Affected") {
        return Some(format!("{name} from each of its colors"));
    }
    let mine = json!({ "Each": [{ "ControlledBy": "You" }] });
    (*of == mine).then(|| format!("{name} from each color among permanents you control"))
}

/// "Exile ~, then return it to the battlefield": whoever returns it controls it (CR 110.2a), so the print leaves "under
/// your control" out as often as not.
pub(super) fn back_under_you(texts: &mut Vec<String>) {
    const RETURNED: &str = "xile ~, then return it to the battlefield";
    let long = format!("{RETURNED} under your control");
    let short: Vec<String> = (texts.iter())
        .filter(|text| text.contains(&long))
        .map(|text| text.replace(&long, RETURNED))
        .collect();
    texts.extend(short);
}

/// The places after a card put to a place, by the words for the cards and for the place.
type Landing<'a> = &'a dyn Fn(&[&str], &str) -> Vec<(Place, bool)>;

impl Script<'_> {
    /// "Protection from each of that spell's colors", of the spell that triggered the ability.
    pub(super) fn its_colors(&self, keyword: &Value) -> Option<String> {
        let (name, from) = entry(keyword)?;
        let cast = self.words.windows(2).any(|words| {
            matches!(words[0].as_str(), "cast" | "casts") && matches!(words[1].as_str(), "a" | "an")
        });
        let of = json!([{ "SharesColor": "Triggering" }]);
        (name == "Protection" && cast && *from == of)
            .then(|| "protection from each of that spell 's colors".to_owned())
    }

    /// "For every seven cards in your graveyard": how often a number goes into a count, what is left over aside.
    pub(super) fn for_every(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let amount = match amount.get("Times") {
            Some(times) => &times["of"],
            None => amount,
        };
        let parts = &amount["Quotient"];
        if Self::fields(parts, &["of", "by", "up"]).is_none()
            || parts["up"] != json!(false)
            || !parts["by"].is_u64()
        {
            return Vec::new();
        }
        let of = list(&parts["of"], "Count");
        let Some(on) = self.lit(place, "for every") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for on in self.number(&parts["by"], &on) {
            found.extend(self.group(of, true, &on).into_iter().map(|(on, _)| on));
        }
        found
    }

    /// "Choose new targets for that spell".
    pub(super) fn chooses_new_targets(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["what", "to"]).is_none() || body["to"] != "Choose" {
            return Vec::new();
        }
        let you = json!("You");
        // Whoever chooses new targets may leave each as it is (CR 115.7d).
        let mut starts = self.doing(&you, "choose", place);
        for on in self.may(&you, place) {
            starts.extend(self.doing(&you, "choose", &on));
        }
        let mut found = Vec::new();
        for on in starts {
            let Some(on) = self.lit(&on, "new targets for") else {
                continue;
            };
            found.extend(Self::places(self.object(&body["what"], &on)));
            let spell = |at: usize| place.said[at].nouns.iter().any(|noun| noun == "spell");
            if place.find(&body["what"], true).is_some_and(spell) {
                found.extend(self.lit(&on, "the spell"));
            }
        }
        found
    }

    /// The place once the clause said that one amount is greater or less than another.
    pub(super) fn compared_so(left: &Value, op: &str, right: &Value, mut on: Place) -> Place {
        let pair = match op {
            "Gt" => json!([left, right]),
            "Lt" => json!([right, left]),
            _ => return on,
        };
        on.lets.retain(|(name, _)| name != COMPARED);
        on.lets.push((COMPARED.to_owned(), pair));
        on
    }

    /// "The difference", of the two amounts the clause compared just before.
    pub(super) fn difference(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let Some((more, fewer)) = less(amount) else {
            return Vec::new();
        };
        let pair = json!([more, fewer]);
        let told = |(name, value): &(String, Value)| name == COMPARED && *value == pair;
        if !place.lets.iter().any(told) {
            return Vec::new();
        }
        self.lit(place, "the difference").into_iter().collect()
    }

    /// "The difference between its power and toughness", whichever of the two is greater.
    pub(super) fn two_sides(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let [one, two] = list(amount, "Difference") else {
            return Vec::new();
        };
        let (one, two) = (&one["Stat"], &two["Stat"]);
        let sides = [&one["stat"], &two["stat"]];
        if one["of"].is_null()
            || one["of"] != two["of"]
            || !sides.contains(&&json!("Power"))
            || !sides.contains(&&json!("Toughness"))
        {
            return Vec::new();
        }
        let Some(on) = self.lit(place, "the difference between") else {
            return Vec::new();
        };
        self.owner(&one["of"], &on)
            .iter()
            .filter_map(|on| self.lit(on, "power and toughness"))
            .collect()
    }

    /// The qualities of what a thing's controller controls besides the thing, "other" standing for it.
    pub(super) fn besides(sel: &[Value]) -> Option<Vec<Value>> {
        let of = sel
            .iter()
            .find_map(|item| item.get("ControlledBy")?.get("ControllerOf"))?;
        let not = json!({ "Not": { "Is": of } });
        let at = sel.iter().position(|item| *item == not)?;
        let mut rest = sel.to_vec();
        rest[at] = json!("Other");
        Some(rest)
    }

    /// "Exile that card from your graveyard", of the cards whose discard triggered the ability.
    pub(super) fn exiles_discarded(&self, step: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if !place.lets.iter().any(|(name, _)| name == THREW) {
            return found;
        }
        let lies = json!({ "Matches": {
            "subject": "Triggering", "selector": [{ "In": "Graveyard" }]
        } });
        let arrived = json!({ "Arrived": { "of": "Triggering", "zone": "Graveyard" } });
        let exile = match entry(step) {
            Some(("Exile", body)) if body["what"] == arrived => body,
            Some(("If", body))
                if body["condition"] == lies
                    && Self::fields(body, &["condition", "then"]).is_some() =>
            {
                let [then] = list(body, "then") else {
                    return found;
                };
                match entry(then) {
                    Some(("Exile", exile)) if exile["what"] == json!("Triggering") => exile,
                    _ => return found,
                }
            }
            _ => return found,
        };
        if Self::fields(exile, &["what"]).is_none() {
            return found;
        }
        for on in self.doing(&json!("You"), "exile", place) {
            for (on, _) in self.object(&json!("Triggering"), &on) {
                found.extend(self.lit(&on, "from your graveyard"));
            }
        }
        found
    }

    /// "Mountain and red card in it", of the hand a player just revealed.
    pub(super) fn in_the_hand(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let sel = list(amount, "Count");
        let hand = json!({ "In": "Hand" });
        let owner = sel.iter().find(|item| item.get("OwnedBy").is_some());
        let shown = self.words[..place.at]
            .join(" ")
            .contains("reveals their hand");
        let (Some(owner), true, true) = (owner, sel.contains(&hand), shown) else {
            return Vec::new();
        };
        // The hand is of the one target the clause names.
        if owner["OwnedBy"] != json!({ "Target": 0 }) {
            return Vec::new();
        }
        let rest: Vec<&Value> = sel
            .iter()
            .filter(|item| **item != hand && *item != owner)
            .collect();
        let [kinds] = rest.as_slice() else {
            return Vec::new();
        };
        let word = |kind: &Value| -> Option<String> {
            let (_, name) =
                entry(kind).filter(|(what, _)| matches!(*what, "Subtype" | "Color" | "Type"))?;
            Some(name.as_str()?.to_lowercase())
        };
        let [one, two] = list(kinds, "AnyOf") else {
            return Vec::new();
        };
        let (Some(one), Some(two)) = (word(one), word(two)) else {
            return Vec::new();
        };
        let words = [(&one, &two), (&two, &one)];
        let said = words
            .iter()
            .filter_map(|(a, b)| self.lit(place, &format!("{a} and {b} card in it")));
        said.collect()
    }

    /// "Into your library third from the top", "third from the top" of a library just shuffled.
    pub(super) fn below_the_top(
        &self,
        place: &Place,
        below: &Value,
        into: Landing<'_>,
        shuffled: bool,
    ) -> Vec<(Place, bool)> {
        let words = match below.get("Below").and_then(Value::as_u64) {
            Some(1) => "second from the top",
            Some(2) => "third from the top",
            Some(6) => "seventh from the top",
            _ => return Vec::new(),
        };
        let mut found: Vec<(Place, bool)> = into(&["into"], "library")
            .into_iter()
            .filter_map(|(on, attacks)| Some((self.lit(&on, words)?, attacks)))
            .collect();
        let before = self.words[..place.at].join(" ");
        if shuffled && (before.contains("shuffle and put") || before.contains("shuffles and puts"))
        {
            found.extend(self.lit(place, words).map(|on| (on, false)));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    //! Goal: a return under your control is also worded without its player, and any other return keeps its words.
    use rstest::rstest;

    use super::back_under_you;

    #[rstest]
    #[case::yours(
        "III \u{2014} Exile ~, then return it to the battlefield under your control.",
        Some("III \u{2014} Exile ~, then return it to the battlefield.")
    )]
    #[case::its_owners(
        "Exile ~, then return it to the battlefield under its owner's control.",
        None
    )]
    #[case::transformed(
        "Exile ~, then return it to the battlefield transformed under your control.",
        None
    )]
    #[case::another_zone("Exile ~, then return it to your hand.", None)]
    fn only_your_return_loses_its_player(#[case] text: &str, #[case] short: Option<&str>) {
        let mut texts = vec![text.to_owned()];
        back_under_you(&mut texts);
        assert_eq!(texts[0], text);
        assert_eq!(texts.get(1).map(String::as_str), short);
    }
}
