//! clread20: what a clause says of a target another sentence chose: "that permanent or player" after "Choose any
//! target.", and a cost that is less "if it targets" a card in a graveyard, a creature whose controller has so many cards
//! in a zone, or, for an equip ability, a creature of a quality.

use serde_json::{Value, json};

use super::amounts::count_word;
use super::clx_text::Place;
use super::clx_toward::Script;

/// What the clause says before it names the target again as "that permanent or player".
const CHOSEN: &str = "choose any target";

/// How the words of a card in a graveyard end; a target of a spell says the zone once, where it is chosen.
const IN_A_GRAVEYARD: [&str; 2] = ["from a graveyard", "in a graveyard"];

/// How many cards the controller of the object asked for has in a zone, and the words for the zone.
fn cards_of_its_controller(item: &Value) -> Option<(u32, &'static str)> {
    let test = item.get("Test")?;
    Script::fields(test, &["left", "op", "right"])?;
    let [zone, owner] = test["left"].get("Count")?.as_array()?.as_slice() else {
        return None;
    };
    let words = match zone.get("In")?.as_str()? {
        "Graveyard" => "in their graveyard",
        "Hand" => "in hand",
        _ => return None,
    };
    let theirs = *owner == json!({ "OwnedBy": { "ControllerOf": "Candidate" } });
    (theirs && test["op"] == "Ge").then_some(())?;
    Some((u32::try_from(test["right"].as_u64()?).ok()?, words))
}

impl Script<'_> {
    /// "That permanent or player": the one target of the ability, chosen in the clause as "any target".
    pub(super) fn that_permanent_or_player(&self, to: &Value, place: &Place) -> Option<Place> {
        let [only] = self.targets else {
            return None;
        };
        let chosen = self.words[..place.at].join(" ").contains(CHOSEN);
        let any = *only == json!({ "what": "AnyTarget" }) && *to == json!({ "Target": 0 });
        (chosen && any)
            .then(|| self.lit(place, "that permanent or player"))
            .flatten()
    }

    /// The places after what a spell or ability must target for its cost to change.
    pub(super) fn aimed_at(&self, targets: &[Value], place: &Place) -> Vec<Place> {
        let mut found: Vec<Place> = Self::places_of(self.one_of(targets, false, place));
        if let Some((at, (many, zone))) = targets
            .iter()
            .enumerate()
            .find_map(|(at, item)| Some((at, cards_of_its_controller(item)?)))
            && let Some(many) = count_word(many)
        {
            let mut rest = targets.to_vec();
            rest.remove(at);
            let words = format!("whose controller has {many} or more cards {zone}");
            for on in Self::places_of(self.one_of(&rest, false, place)) {
                found.extend(self.lit(&on, &words));
            }
        }
        if targets.contains(&json!({ "In": "Graveyard" })) {
            found.extend(self.card_of_a_graveyard(targets, place));
        }
        found
    }

    /// "A creature card with mana value 3 or less" as the last words of the clause, for such a card in a graveyard.
    fn card_of_a_graveyard(&self, targets: &[Value], place: &Place) -> Vec<Place> {
        let end = self.words.len();
        let mut found = Vec::new();
        for zone in IN_A_GRAVEYARD {
            let mut words = self.words.to_vec();
            words.extend(zone.split(' ').map(str::to_owned));
            let whole = words.len();
            let longer = self.with_words(&words);
            for mut on in Self::places_of(longer.one_of(targets, false, place)) {
                if on.at == whole {
                    on.at = end;
                    found.push(on);
                }
            }
        }
        found
    }

    /// "~'s equip ability costs {2} less to activate if it targets a colorless creature".
    pub(super) fn equips_for_less(&self, body: &Value, place: &Place) -> Vec<Place> {
        let known = ["applies_to", "change", "mana", "activating", "targeting"];
        let own = Self::fields(body, &known).is_some()
            && body["applies_to"] == json!(["This"])
            && body["activating"] == "Equip";
        let change = match body["change"].as_str() {
            Some("Reduce") => "less",
            Some("Increase") => "more",
            _ => return Vec::new(),
        };
        let (Some(mana), Some(targets)) = (body["mana"].as_str(), body["targeting"].as_array())
        else {
            return Vec::new();
        };
        let words = format!("~ 's equip ability costs {mana} {change} to activate if it targets");
        match self.lit(place, &words) {
            Some(on) if own => self.aimed_at(targets, &on),
            _ => Vec::new(),
        }
    }

    /// The places alone.
    fn places_of(found: Vec<(Place, Vec<String>)>) -> Vec<Place> {
        found.into_iter().map(|(on, _)| on).collect()
    }
}
