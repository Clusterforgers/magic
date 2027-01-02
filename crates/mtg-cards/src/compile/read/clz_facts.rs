//! clz: more facts a condition asks: what was cast from where this turn ("you haven't cast a spell from your hand this
//! turn"), counters among a group, a poisoned player, players out of the game, and what an Aura's host is ("if enchanted
//! creature has flying").

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::you;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The items without the first that is this one, when it is there.
fn sans(sel: &[Value], item: &Value) -> Option<Vec<Value>> {
    let at = sel.iter().position(|known| known == item)?;
    let mut rest = sel.to_vec();
    rest.remove(at);
    Some(rest)
}

/// The five types of an outlaw (CR 700.12).
const OUTLAWS: [&str; 5] = ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"];

/// The one word for a union of kinds: "outlaw", "historic".
pub(super) fn kind_word(parts: &[Value]) -> Option<&'static str> {
    let is = |part: &Value| parts.contains(part);
    if parts.len() == OUTLAWS.len() && OUTLAWS.iter().all(|kind| is(&json!({ "Subtype": kind }))) {
        return Some("outlaw");
    }
    // CR 700.6.
    let historic = [
        json!({ "Type": "Artifact" }),
        json!({ "Supertype": "Legendary" }),
        json!({ "Subtype": "Saga" }),
    ];
    (parts.len() == historic.len() && historic.iter().all(is)).then_some("historic")
}

impl Script<'_> {
    /// The places after a comparison the other writers of conditions do not word.
    pub(super) fn facts(&self, compare: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (left, right) = (&compare["left"], &compare["right"]);
        let (Some(op), Some(number)) = (compare["op"].as_str(), right.as_i64()) else {
            return found;
        };
        let any = matches!((op, number), ("Ge", 1) | ("Gt", 0));
        if let Some(sel) = left.get("Count").and_then(Value::as_array) {
            // "Enchanted creature has flying": the one host, whatever counts it.
            if (any || (op, number) == ("Eq", 1))
                && let Some(rest) = sans(sel, &json!({ "Is": "Attached" }))
                && !rest.is_empty()
            {
                let host = json!({ "Matches": { "subject": "Attached", "selector": rest } });
                found.extend(self.condition(&host, place));
            }
            // "You own a card in exile that has an adventure".
            if any
                && let Some(rest) = sans(sel, &json!({ "OwnedBy": "You" }))
                && rest.contains(&json!({ "In": "Exile" }))
                && let Some(on) = self.lit(place, "you own")
            {
                found.extend(self.one_of(&rest, false, &on).into_iter().map(|(on, _)| on));
            }
        }
        if left == "PlayersLost" && op == "Ge" && number > 1 {
            for on in self.number(right, place) {
                found.extend(self.lit(&on, "or more players have lost the game"));
            }
        }
        if any
            && let Some(counters) = left.get("Counters")
            && counters["counter"] == "poison"
        {
            for (on, bare) in self.player(&counters["on"], place) {
                found.extend(self.lit(&on, if bare { "are poisoned" } else { "is poisoned" }));
            }
        }
        // "There are thirty or more counters among artifacts and creatures you control".
        if let Some(sel) = left["AnyCounters"].get("Each").and_then(Value::as_array)
            && op == "Ge"
            && number > 1
            && let Some(on) = self.lit(place, "there are")
        {
            for on in self.number(right, &on) {
                if let Some(on) = self.lit(&on, "or more counters among") {
                    found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
                }
            }
        }
        if left["Players"]["PlayersWhere"] == json!({ "who": "You", "test": { "MaxSpeed": "You" } })
        {
            match (op, number) {
                ("Eq" | "Ge", 1) => found.extend(self.lit(place, "you have max speed")),
                ("Ne", 1) | ("Eq", 0) => found.extend(self.lit(place, "you don't have max speed")),
                _ => {}
            }
        }
        if any
            && let Some(taken) = left.get("Tallied")
            && taken["what"] == "DamageTaken"
        {
            let who = &taken["who"];
            if who == "Opponents" {
                for words in ["has been", "was"] {
                    let words = format!("an opponent {words} dealt damage this turn");
                    found.extend(self.lit(place, &words));
                }
            }
        }
        // "You were dealt 4 or more damage this turn".
        if left["Tallied"] == json!({ "who": "You", "what": "DamageTaken" })
            && op == "Ge"
            && number > 1
            && let Some(on) = self.lit(place, "you were dealt")
        {
            for on in self.number(right, &on) {
                found.extend(self.lit(&on, "or more damage this turn"));
            }
        }
        if let Some(tally) = left.get("Tally")
            && Self::fields(tally, &["event", "who", "filter"]).is_some()
        {
            found.extend(self.fact_told(tally, op, right, place));
        }
        found
    }

    /// "You haven't cast a spell from your hand this turn", "you've cast three or more instant and sorcery spells this
    /// turn", "you had two or more creatures enter the battlefield under your control this turn".
    fn fact_told(&self, tally: &Value, op: &str, right: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let filter = list(tally, "filter");
        let who = &tally["who"];
        let held = sans(filter, &json!({ "ControlledBy": "You" }));
        let mine = match held {
            Some(rest) if who == "EachPlayer" || *who == you() => rest,
            None if *who == you() => filter.to_vec(),
            _ => return found,
        };
        let number = right.as_i64().unwrap_or(-1);
        let several = op == "Ge" && number > 1;
        match tally["event"].as_str() {
            Some("SpellCast") => {
                let mut rest = mine;
                // From the hand of the one who casts it.
                let hand = [
                    json!({ "WasCast": { "from": "Hand" } }),
                    json!({ "WasCast": { "by": "You", "from": "Hand" } }),
                ];
                let from = hand.iter().find_map(|from| sans(&rest, from));
                let from_hand = from.is_some();
                if let Some(left) = from {
                    // Named by who cast it, the hand is that player's own.
                    let named = rest.contains(&hand[1]);
                    rest = match sans(&left, &json!({ "OwnedBy": "You" })) {
                        Some(left) => left,
                        None if named => left,
                        None => return found,
                    };
                }
                rest.push(json!("Spell"));
                let ends: Vec<Place> = if (op, number) == ("Eq", 0) {
                    let on = self.lit(place, "you haven't cast");
                    on.map_or_else(Vec::new, |on| Self::places(self.one_of_these(&rest, &on)))
                } else if several && let Some(on) = self.lit(place, "you've cast") {
                    let mut ends = Vec::new();
                    for on in self.number(right, &on) {
                        if let Some(on) = self.lit(&on, "or more") {
                            ends.extend(self.and_spells(&rest, &on));
                        }
                    }
                    ends
                } else if (op, number) == ("Ge", 1) && from_hand {
                    let on = self.lit(place, "you've cast");
                    on.map_or_else(Vec::new, |on| Self::places(self.one_of_these(&rest, &on)))
                } else {
                    Vec::new()
                };
                for on in ends {
                    let tail = if from_hand {
                        "from your hand this turn"
                    } else {
                        "this turn"
                    };
                    found.extend(self.lit(&on, tail));
                }
            }
            Some("Entered") if several => {
                if let Some(on) = self.lit(place, "you had") {
                    for on in self.number(right, &on) {
                        let Some(on) = self.lit(&on, "or more") else {
                            continue;
                        };
                        for (on, _) in self.group(&mine, true, &on) {
                            let words = "enter the battlefield under your control this turn";
                            found.extend(self.lit(&on, words));
                        }
                    }
                }
            }
            Some("CountersPut")
                if (op, number) == ("Ge", 1) && *who == you() && filter == [json!("This")] =>
            {
                found.extend(self.lit(place, "you put a counter on ~ this turn"));
                found.extend(self.lit(place, "you put one or more counters on ~ this turn"));
            }
            _ => {}
        }
        found
    }

    /// One of a group, said with an article, as a place and whether it is several.
    fn one_of_these(&self, sel: &[Value], place: &Place) -> Vec<(Place, bool)> {
        self.one_of(sel, false, place)
            .into_iter()
            .map(|(on, _)| (on, false))
            .collect()
    }

    /// "Instant and sorcery spells" of what is either one.
    fn and_spells(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        let [both, spell] = sel else {
            return Vec::new();
        };
        let kinds: Vec<&str> = list(both, "AnyOf")
            .iter()
            .filter_map(|part| part.get("Type").and_then(Value::as_str))
            .collect();
        let known = list(both, "AnyOf").len() == 2 && kinds == ["Instant", "Sorcery"];
        if !known || spell != "Spell" {
            return Vec::new();
        }
        [
            "instant and sorcery spells",
            "instant and/or sorcery spells",
        ]
        .iter()
        .filter_map(|words| self.lit(place, words))
        .collect()
    }

    /// Qualities said by a clause of their own: "with three or more level counters on it", "but don't own".
    pub(super) fn held_by_clause(
        &self,
        item: &Value,
        many: bool,
        place: &Place,
    ) -> Option<Vec<Place>> {
        if *item == json!({ "Not": { "OwnedBy": "You" } }) {
            let after = place.at.checked_sub(2)?;
            let words = &self.words[after..place.at];
            let on = self.lit(place, "but don't own");
            return on
                .filter(|_| words == ["you", "control"])
                .map(|on| vec![on]);
        }
        let count = Self::fields(item.get("CounterCount")?, &["kind", "op", "to"])?;
        let words = match count.get("op")?.as_str()? {
            "Ge" => "or more",
            "Le" => "or fewer",
            _ => return None,
        };
        let kind = counter(count.get("kind")?);
        let number = count.get("to")?;
        if number.as_i64()? < 2 {
            return None;
        }
        let on = self.lit(place, "with")?;
        let it = if many { "them" } else { "it" };
        Some(
            self.number(number, &on)
                .iter()
                .filter_map(|on| self.lit(on, &format!("{words} {kind} counters on {it}")))
                .collect(),
        )
    }
}
