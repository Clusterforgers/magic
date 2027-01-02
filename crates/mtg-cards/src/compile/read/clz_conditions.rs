//! clz: more conditions and qualities as the print says them: where the card is ("if ~ is in your graveyard"), one
//! player ahead of all others, another thing you control, and qualities that hold two characteristics of one object
//! together ("with power greater than its base power").

use serde_json::{Value, json};

use super::clx_groups::{counter, stat_word};
use super::clx_names::you;
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The items without the first that has this key, and what it said.
fn taken(sel: &[Value], key: &str) -> Option<(Value, Vec<Value>)> {
    let at = sel.iter().position(|item| item.get(key).is_some())?;
    let mut rest = sel.to_vec();
    let out = rest.remove(at);
    Some((out.get(key)?.clone(), rest))
}

/// Whether the comparison asks for one at least.
fn some(op: &Value, right: &Value) -> bool {
    (op == "Ge" && *right == json!(1)) || (op == "Gt" && *right == json!(0))
}

impl Script<'_> {
    /// The places after a condition the other writers of conditions do not word.
    pub(super) fn more_conditions(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if *condition == json!({ "Monarch": "You" }) {
            found.extend(self.lit(place, "you're the monarch"));
        }
        if let Some(not) = condition.get("Not").and_then(|not| not.get("Matches"))
            && *not == json!({ "subject": not["subject"], "selector": ["AttackedThisTurn"] })
        {
            for (on, _) in self.object(&not["subject"], place) {
                found.extend(self.lit(&on, "didn't attack this turn"));
            }
        }
        if let Some(matches) = condition.get("Matches")
            && Self::fields(matches, &["subject", "selector"]).is_some()
            && let [one] = list(matches, "selector")
        {
            let subject = &matches["subject"];
            if let Some(not) = one.get("Not") {
                // "It wasn't a Demon".
                let other =
                    json!({ "Not": { "Matches": { "subject": subject, "selector": [not] } } });
                found.extend(self.condition(&other, place));
            }
            if let Some(cast) = one.get("WasCast")
                && cast["by"] == you()
                && let Some(on) = self.lit(place, "you cast")
            {
                for (on, _) in self.object(subject, &on) {
                    match cast.get("from").map(Value::as_str) {
                        None => found.push(on),
                        Some(Some("Hand")) => found.extend(self.lit(&on, "from your hand")),
                        Some(Some("Exile")) => found.extend(self.lit(&on, "from exile")),
                        _ => {}
                    }
                }
            }
        }
        let Some(compare) = condition.get("Compare") else {
            return found;
        };
        let (left, op, right) = (&compare["left"], &compare["op"], &compare["right"]);
        let one = some(op, right);
        let excess = |(known, what): &(String, Value)| {
            known == super::clz_amounts::EXCESS && *left == json!({ "Bound": what })
        };
        if one && place.lets.iter().any(excess) {
            found.extend(self.lit(place, "excess damage was dealt this way"));
        }
        if let Some(sel) = left.get("Count").and_then(Value::as_array) {
            if one || (op == "Eq" && *right == json!(1)) {
                found.extend(self.where_it_is(sel, place));
            }
            if one
                && let Some((who, rest)) = taken(sel, "ControlledBy")
                && who == you()
                && let Some(at) = rest.iter().position(|item| item == "Other")
                && let Some(on) = self.lit(place, "you control another")
            {
                let mut rest = rest;
                rest.remove(at);
                found.extend(self.group(&rest, false, &on).into_iter().map(|(on, _)| on));
            }
        }
        if let Some(who) = left.get("LowestHand")
            && op == "Eq"
            && *right == json!(0)
        {
            let words = match who.as_str() {
                Some("Opponents") => "an opponent has no cards in hand",
                Some("EachPlayer") => "a player has no cards in hand",
                _ => "?",
            };
            found.extend(self.lit(place, words));
        }
        if one
            && let Some(tally) = left.get("Tally")
            && tally["event"] == "Died"
            && tally["who"] == "EachPlayer"
            && Self::fields(tally, &["event", "who", "filter"]).is_some()
            && let Some((owner, rest)) = taken(list(tally, "filter"), "OwnedBy")
            && owner == you()
            && !rest.is_empty()
        {
            for (on, _) in self.one_of(&rest, false, place) {
                let words = "was put into your graveyard from the battlefield this turn";
                found.extend(self.lit(&on, words));
            }
        }
        found.extend(self.ahead(left, op, right, place));
        found.extend(self.facts(compare, place));
        found
    }

    /// "~ is in your graveyard", "it's on the battlefield", "~ is suspended", "~ attacked or blocked this combat".
    fn where_it_is(&self, sel: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(at) = sel.iter().position(|item| item == "This") else {
            return found;
        };
        let mut rest = sel.to_vec();
        rest.remove(at);
        let did = |event: &str| json!({ "DidThisTurn": { "event": event, "combat": true } });
        if let [one] = rest.as_slice()
            && let [a, b] = list(one, "AnyOf")
            && [a, b].contains(&&did("Attacked"))
            && [a, b].contains(&&did("Blocked"))
        {
            for (on, _) in self.object(&json!("This"), place) {
                found.extend(self.lit(&on, "attacked or blocked this combat"));
            }
        }
        let mut words = String::new();
        let zone = taken(&rest, "In");
        if let Some((zone, left)) = zone {
            let mine = json!({ "OwnedBy": "You" });
            rest = left;
            match zone.as_str() {
                Some("Graveyard") => {
                    // The card is in its owner's graveyard, and its owner has the ability there.
                    rest.retain(|item| *item != mine);
                    words.push_str("in your graveyard");
                }
                Some("Exile") => {
                    if let Some(at) = rest.iter().position(|item| item == "Suspended") {
                        rest.remove(at);
                        words.push_str("suspended");
                    } else {
                        words.push_str("exiled");
                    }
                }
                _ => return found,
            }
            if words != "suspended"
                && let Some((kind, left)) = taken(&rest, "HasCounter")
            {
                rest = left;
                let kind = counter(&kind);
                let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                words.extend([" with ", article, " ", &kind, " counter on it"]);
            }
        } else if rest.is_empty() {
            words.push_str("on the battlefield");
        } else {
            return found;
        }
        if !rest.is_empty() {
            return found;
        }
        for (on, many) in self.object(&json!("This"), place) {
            let verb = if many { "are" } else { "is" };
            found.extend(self.lit(&on, &format!("{verb} {words}")));
        }
        found.extend(self.lit(place, &format!("it's {words}")));
        found
    }

    /// "That player controls more lands than each other player", "a player has more life than each other player", "an
    /// opponent has more cards in hand than you".
    fn ahead(&self, left: &Value, op: &Value, right: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let tail = "than each other player";
        let kinds = |sel: &[Value], who: &Value| -> Option<Vec<Value>> {
            let (held, rest) = taken(sel, "ControlledBy")?;
            (held == *who).then_some(rest)
        };
        // One player named before.
        if op == "Gt"
            && let Some(sel) = left.get("Count").and_then(Value::as_array)
            && let Some((who, rest)) = taken(sel, "ControlledBy")
            && *right
                == json!({ "Largest": {
                    "who": { "PlayersWhere": {
                        "who": "EachPlayer",
                        "test": { "Not": { "Among": who } },
                    } },
                    "of": rest,
                } })
        {
            for (on, bare) in self.player(&who, place) {
                let verb = if bare {
                    "control more"
                } else {
                    "controls more"
                };
                if let Some(on) = self.lit(&on, verb) {
                    for (on, _) in self.group(&rest, true, &on) {
                        found.extend(self.lit(&on, tail));
                    }
                }
            }
        }
        // Any player at all.
        let Some(players) = left.get("Players") else {
            return found;
        };
        if !(some(op, right) || op == "Eq" && *right == json!(1)) {
            return found;
        }
        // Two with the most life tie, and neither has more than the other.
        if players == "MostLife" && op == "Eq" {
            found.extend(self.lit(place, &format!("a player has more life {tail}")));
        }
        let Some(among) = players.get("PlayersWhere") else {
            return found;
        };
        let test = &among["test"]["Compare"];
        if test["op"] != "Gt" {
            return found;
        }
        let Some(mine) = test["left"].get("Count").and_then(Value::as_array) else {
            return found;
        };
        if among["who"] == "EachPlayer"
            && let Some(rest) = kinds(mine, &you())
            && test["right"] == json!({ "Largest": { "who": "OtherPlayers", "of": rest } })
            && let Some(on) = self.lit(place, "a player controls more")
        {
            for (on, _) in self.group(&rest, true, &on) {
                found.extend(self.lit(&on, tail));
            }
        }
        let hand = |who: &str| json!([{ "In": "Hand" }, { "OwnedBy": who }]);
        if among["who"] == "Opponents"
            && some(op, right)
            && json!(mine) == hand("You")
            && test["right"] == json!({ "Count": hand("Asker") })
        {
            found.extend(self.lit(place, "an opponent has more cards in hand than you"));
        }
        found
    }

    /// Qualities as a clause after the noun the plainer writers have no words for; `None` for those they have.
    pub(super) fn more_clauses(
        &self,
        item: &Value,
        many: bool,
        place: &Place,
    ) -> Option<Vec<Place>> {
        if let Some(found) = self.held_by_clause(item, many, place) {
            return Some(found);
        }
        if let Some(found) = self.shared(item, many, place) {
            return Some(found);
        }
        if let Some(found) = self.done_or_shared(item, many, place) {
            return Some(found);
        }
        let that = if many { "that are" } else { "that's" };
        if let Some([held]) = item
            .get("HasAttached")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            let word = match held.get("Subtype").and_then(Value::as_str) {
                Some("Aura") => "enchanted",
                Some("Equipment") => "equipped",
                _ => return None,
            };
            return Some(
                self.lit(place, &format!("{that} {word}"))
                    .into_iter()
                    .collect(),
            );
        }
        if item == "DamagedThisWay" {
            return Some(
                self.lit(place, "dealt damage this way")
                    .into_iter()
                    .collect(),
            );
        }
        if let Some(by) = item.get("DamagedBy") {
            // "Dealt damage by ~ this turn", "dealt damage this turn by a Spider you controlled".
            let mut found = Vec::new();
            for head in ["dealt damage", "that was dealt damage"] {
                if let Some(on) = self.lit(place, &format!("{head} by")) {
                    for (on, _) in self.object(by, &on) {
                        found.extend(self.lit(&on, "this turn"));
                    }
                }
                if let Some(on) = self.lit(place, &format!("{head} this turn by")) {
                    found.extend(Self::places(self.object(by, &on)));
                }
            }
            return Some(found);
        }
        for key in ["R114TargetsOnlyOne", "Targeting"] {
            let Some(sel) = item.get(key).and_then(Value::as_array) else {
                continue;
            };
            if sel.is_empty() {
                return None;
            }
            let mut found = Vec::new();
            let targets = if many { "that target" } else { "that targets" };
            if key == "R114TargetsOnlyOne" {
                if let Some(on) = self.lit(place, &format!("{targets} only a single")) {
                    found.extend(self.group(sel, false, &on).into_iter().map(|(on, _)| on));
                }
                return Some(found);
            }
            if let Some(on) = self.lit(place, targets) {
                found.extend(self.a_group(sel, &on));
                if let Some(on) = self.lit(&on, "one or more") {
                    found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
                }
            }
            return Some(found);
        }
        self.stats_together(item, many, place)
    }

    /// "With power greater than its base power", "that each have toughness greater than their power".
    fn stats_together(&self, item: &Value, many: bool, place: &Place) -> Option<Vec<Place>> {
        let test = Self::fields(item.get("Test")?, &["left", "op", "right"])?;
        let stat = |key: &str| {
            let stat = Self::fields(test.get(key)?.get("Stat")?, &["of", "stat"])?;
            (*stat.get("of")? == json!("Candidate"))
                .then(|| stat.get("stat").and_then(|stat| stat_word(stat)))?
        };
        let (left, right) = (stat("left")?, stat("right")?);
        let op = test.get("op")?.as_str()?;
        let turned = match op {
            "Gt" => "Lt",
            "Lt" => "Gt",
            "Eq" => "Eq",
            _ => return None,
        };
        let mut found = Vec::new();
        for (first, op, second) in [(left, op, right), (right, turned, left)] {
            let than = match op {
                "Gt" => "greater than",
                "Lt" => "less than",
                _ => "equal to",
            };
            let heads: &[(&str, &str)] = if many {
                &[
                    ("each with", "its"),
                    ("with", "their"),
                    ("that each have", "their"),
                    ("that each have", "its"),
                ]
            } else {
                &[("with", "its")]
            };
            for (head, whose) in heads {
                found.extend(self.lit(place, &format!("{head} {first} {than} {whose} {second}")));
            }
        }
        Some(found)
    }
}
