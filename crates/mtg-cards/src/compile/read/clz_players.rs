//! clz: players told by what is true of them: "each player who controls a white creature", "the number of opponents who
//! control an artifact", "each other player", "each player other than its controller".

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::{someone, you};
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The group without who controls it, where the player asked about does.
fn theirs(sel: &[Value]) -> Option<Vec<Value>> {
    let held = json!({ "ControlledBy": "You" });
    let rest: Vec<Value> = sel.iter().filter(|item| **item != held).cloned().collect();
    (rest.len() + 1 == sel.len() && !rest.is_empty()).then_some(rest)
}

/// Whether two groups are one, told of the player asked about and of the one who asks.
fn same_of_both(theirs: &[Value], mine: &[Value], key: &str) -> bool {
    let of = |who: &str| json!({ key: who });
    let swapped: Vec<Value> = mine
        .iter()
        .map(|item| {
            if *item == of("Asker") {
                of("You")
            } else {
                item.clone()
            }
        })
        .collect();
    mine.contains(&of("Asker"))
        && swapped.len() == theirs.len()
        && swapped.iter().all(|item| theirs.contains(item))
}

impl Script<'_> {
    /// The places after a name of the players a test picks out, with whether verbs after it have no "s".
    pub(super) fn players_where(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found: Vec<(Place, bool)> = Vec::new();
        let mut told: Vec<Place> = Vec::new();
        let picked = &name["PlayersWhere"];
        if Self::fields(picked, &["who", "test"]).is_none() {
            return found;
        }
        let Some(noun) = Self::player_noun(&picked["who"]) else {
            return found;
        };
        let test = &picked["test"];
        if let Some(but) = test.get("Not").and_then(|not| not.get("Among")) {
            let last = place.said.iter().rev().find(|said| said.player);
            let named = last.map_or(*but == you(), |said| said.is(but, false));
            if named {
                told.extend(self.lit(place, &format!("each other {noun}")));
            }
            if noun == "player"
                && let Some(on) = self.lit(place, "each player other than")
            {
                told.extend(Self::places(self.player(but, &on)));
            }
        } else if let Some(on) = self.lit(place, &format!("each {noun} who")) {
            told.extend(self.who(test, false, &on));
        }
        found.extend(
            told.into_iter()
                .map(|on| (on.saying(someone(name, noun, false)), false)),
        );
        found
    }

    /// "That player or that planeswalker's controller", of a target that is either.
    pub(super) fn or_its_controller(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let of = &name["OrController"];
        let Some(index) = of.get("Target").and_then(Value::as_u64) else {
            return Vec::new();
        };
        let spec = usize::try_from(index)
            .ok()
            .and_then(|at| self.targets.get(at));
        let kinds = spec.map(|spec| list(&spec["what"], "Either"));
        let [player, other] = kinds.unwrap_or_default() else {
            return Vec::new();
        };
        let noun = match player.as_str() {
            Some("Player") => "player",
            Some("Opponent") => "opponent",
            _ => return Vec::new(),
        };
        if *other != json!({ "Object": [{ "Type": "Planeswalker" }] })
            || place.find(of, false).is_none()
        {
            return Vec::new();
        }
        ["player", noun]
            .iter()
            .take(if noun == "player" { 1 } else { 2 })
            .filter_map(|word| {
                self.lit(
                    place,
                    &format!("that {word} or that planeswalker 's controller"),
                )
            })
            .map(|on| (on.saying(someone(name, noun, false)), false))
            .collect()
    }

    /// "Attacking you", "attacking your opponents", "attacking that player": whom a creature attacks.
    pub(super) fn attacking_whom(&self, who: &Value, place: &Place) -> Vec<Place> {
        let heads = ["attacking", "that's attacking", "that are attacking"];
        let Some(on) = heads.iter().find_map(|words| self.lit(place, words)) else {
            return Vec::new();
        };
        if *who == "Opponents" {
            return ["your opponents", "one of your opponents", "an opponent"]
                .iter()
                .filter_map(|words| self.lit(&on, words))
                .collect();
        }
        if *who == "EachPlayer" || *who == "OtherPlayers" {
            return Vec::new();
        }
        Self::places(self.player(who, &on))
    }

    /// "Opponents who control an artifact", "opponent who has three or more poison counters": players counted.
    pub(super) fn counted_players(&self, amount: &Value, many: bool, place: &Place) -> Vec<Place> {
        let picked = &amount["Players"]["PlayersWhere"];
        let Some(noun) = Self::player_noun(&picked["who"]) else {
            return Vec::new();
        };
        if Self::fields(picked, &["who", "test"]).is_none() {
            return Vec::new();
        }
        let ending = if many { "s" } else { "" };
        let mut heads = vec![format!("{noun}{ending} who")];
        if noun == "opponent" {
            heads.push("of your opponents who".to_owned());
        }
        heads
            .iter()
            .filter_map(|head| self.lit(place, head))
            .flat_map(|on| self.who(&picked["test"], many, &on))
            .collect()
    }

    /// The word of the players a test chooses among.
    fn player_noun(who: &Value) -> Option<&'static str> {
        match who.as_str()? {
            "EachPlayer" => Some("player"),
            "Opponents" => Some("opponent"),
            _ => None,
        }
    }

    /// What is true of the player, after "who"; `many` when verbs have no "s".
    #[allow(clippy::too_many_lines)]
    fn who(&self, test: &Value, many: bool, place: &Place) -> Vec<Place> {
        let has = if many { "have" } else { "has" };
        let controls = if many { "control" } else { "controls" };
        let not = if many { "don't" } else { "doesn't" };
        let mut found = Vec::new();
        if *test == json!({ "Not": { "MaxSpeed": "You" } }) {
            found.extend(self.lit(place, &format!("{not} have max speed")));
            return found;
        }
        // One or more of what the player controls, whichever way the data asks.
        if let Some(count) = test.get("CountOf") {
            let sel = list(&count["subject"], "Each");
            let asked = list(count, "selector");
            let whole = asked.is_empty() || asked == sel;
            if whole
                && Self::fields(count, &["subject", "selector", "op", "right"]).is_some()
                && (count["op"] == "Ge" || (count["op"] == "Eq" && count["right"] == json!(0)))
                && let Some(rest) = theirs(sel)
            {
                let test = json!({ "Compare": {
                    "left": { "Count": sel }, "op": count["op"], "right": count["right"],
                } });
                if !rest.is_empty() {
                    return self.who(&test, many, place);
                }
            }
            return found;
        }
        let compare = &test["Compare"];
        if Self::fields(compare, &["left", "op", "right"]).is_none() {
            return found;
        }
        let (left, right) = (&compare["left"], &compare["right"]);
        let op = compare["op"].as_str().unwrap_or_default();
        let so_many = |on: &Place| -> Vec<Place> {
            let words = match op {
                "Ge" => "or more",
                "Le" => "or fewer",
                _ => return Vec::new(),
            };
            if !right.is_u64() {
                return Vec::new();
            }
            self.number(right, on)
                .iter()
                .filter_map(|on| self.lit(on, words))
                .collect()
        };
        if let Some(sel) = left.get("Count").and_then(Value::as_array) {
            let mine = list(right, "Count");
            if op == "Gt" && same_of_both(sel, mine, "OwnedBy") {
                let hand = sel.len() == 2 && sel.contains(&json!({ "In": "Hand" }));
                if hand {
                    for words in [
                        "more cards in hand than you",
                        "more cards in their hand than you",
                    ] {
                        found.extend(self.lit(place, &format!("{has} {words}")));
                    }
                }
                return found;
            }
            let Some(rest) = theirs(sel) else {
                return found;
            };
            if op == "Gt" && same_of_both(sel, mine, "ControlledBy") {
                if let Some(on) = self.lit(place, &format!("{controls} more")) {
                    for (on, _) in self.group(&rest, true, &on) {
                        found.extend(self.lit(&on, "than you"));
                    }
                }
            } else if op == "Ge" && *right == json!(1) {
                if let Some(on) = self.lit(place, controls) {
                    found.extend(self.one_of(&rest, false, &on).into_iter().map(|(on, _)| on));
                }
            } else if op == "Eq" && *right == json!(0) {
                if let Some(on) = self.lit(place, &format!("{not} control")) {
                    found.extend(self.one_of(&rest, false, &on).into_iter().map(|(on, _)| on));
                }
            } else if let Some(on) = self.lit(place, controls) {
                for on in so_many(&on) {
                    found.extend(self.group(&rest, true, &on).into_iter().map(|(on, _)| on));
                }
            }
        } else if let Some(counters) = left.get("Counters") {
            if Self::fields(counters, &["on", "counter"]).is_some()
                && counters["on"] == you()
                && let Some(on) = self.lit(place, has)
            {
                let kind = counter(&counters["counter"]);
                for on in so_many(&on) {
                    found.extend(self.lit(&on, &format!("{kind} counters")));
                }
            }
        } else if *left == json!({ "Life": "You" }) {
            if op == "Gt" && *right == json!({ "Life": "Asker" }) {
                found.extend(self.lit(place, &format!("{has} more life than you")));
            }
        } else if let Some(tallied) = left.get("Tallied")
            && Self::fields(tallied, &["who", "what"]).is_some()
            && tallied["who"] == you()
            && op == "Ge"
        {
            let one = *right == json!(1);
            match tallied["what"].as_str() {
                Some("LifeLost") if one => found.extend(self.lit(place, "lost life this turn")),
                Some("Discarded") if one => {
                    found.extend(self.lit(place, "discarded a card this turn"));
                }
                Some("LifeLost") => {
                    if let Some(on) = self.lit(place, "lost") {
                        for on in so_many(&on) {
                            found.extend(self.lit(&on, "life this turn"));
                        }
                    }
                }
                _ => {}
            }
        }
        found
    }
}
