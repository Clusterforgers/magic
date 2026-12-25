//! czb: short wordings a few cards share: "a number of cards from the top of your library equal to", "target creature and
//! each other creature that shares a color with it", "put two of those cards into your hand instead", what is sacrificed as
//! a permanent enters, "until end of turn, ~ becomes a Dragon, gets +5/+3, and gains flying", and a statement whose
//! quality or time is told apart from its subject.

use serde_json::{Value, json};

use super::clx_amounts::NUMBERS;
use super::clx_groups::stat_word;
use super::clx_names::you;
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// "The rest on the bottom of your library in any order", for where they are put.
fn to_the_bottom(step: &Value) -> Option<(&Value, &'static str)> {
    let body = &step["Move"];
    let library = &body["to"]["Library"];
    let fits = Script::fields(body, &["what", "to"]).is_some()
        && Script::fields(library, &["place", "order"]).is_some()
        && library["place"] == "Bottom";
    let order = match library["order"].as_str().filter(|_| fits)? {
        "Chosen" => "in any order",
        "Random" => "in a random order",
        _ => return None,
    };
    Some((&body["what"], order))
}

impl Script<'_> {
    /// "Scry a number of cards equal to the result", "exile a number of cards from the top of your library equal to its
    /// power".
    pub(super) fn a_number_of_cards(
        &self,
        kind: &str,
        body: &Value,
        place: &Place,
    ) -> Option<Vec<Place>> {
        let (verb, known, words): (_, &[&str], _) = match kind {
            "Scry" => ("scry", &["count"], "a number of cards equal to"),
            "Surveil" => ("surveil", &["count"], "a number of cards equal to"),
            "Manifest" => (
                "manifest",
                &["count"],
                "a number of cards from the top of your library equal to",
            ),
            "ExileTop" => (
                "exile",
                &["count", "as"],
                "a number of cards from the top of your library equal to",
            ),
            _ => return None,
        };
        Self::fields(body, known)?;
        let count = body.get("count")?;
        if count.is_number() || count == "X" {
            return None;
        }
        let mut found = Vec::new();
        for on in self.doing(&you(), verb, place) {
            if let Some(on) = self.lit(&on, words) {
                found.extend(self.amount(count, &on));
            }
        }
        Some(found)
    }

    /// "~ deals 1 damage to target creature and each other creature that shares a color with it."
    pub(super) fn hurts_its_like(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(&body["to"], "Each");
        let creature = json!({ "Type": "Creature" });
        let [one, other] = sel else {
            return Vec::new();
        };
        let both = if *other == creature { one } else { other };
        let [Some(it), Some(like)] = [0, 1].map(|at| list(both, "AnyOf").get(at)) else {
            return Vec::new();
        };
        let fits = sel.contains(&creature)
            && Self::fields(body, &["to", "amount"]).is_some()
            && list(both, "AnyOf").len() == 2
            && it["Is"].get("Target").is_some()
            && like["SharesColor"] == it["Is"];
        if !fits {
            return Vec::new();
        }
        let alone = json!({ "DealDamage": { "to": it["Is"], "amount": body["amount"] } });
        self.steps(&[alone], place)
            .iter()
            .filter(|on| {
                self.words[..on.at].ends_with(&["target".to_owned(), "creature".to_owned()])
            })
            .filter_map(|on| self.lit(on, "and each other creature that shares a color with it"))
            .collect()
    }

    /// "Put one of those cards into your hand and the rest on the bottom of your library in any order. If ..., put each of
    /// those cards into your hand instead."
    pub(super) fn more_kept_instead(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let [choose, keep, rest, ..] = effects else {
            return Vec::new();
        };
        let choose = &choose["Choose"];
        let when = &choose["count"]["min"]["When"];
        let to_hand = json!({ "Move": { "what": { "Bound": choose["as"] }, "to": "Hand" } });
        let Some((left, order)) = to_the_bottom(rest) else {
            return Vec::new();
        };
        let Some(more) = when["then"].as_u64().filter(|more| *more > 1) else {
            return Vec::new();
        };
        let fits = Self::fields(choose, &["from", "count", "as", "rest_as"]).is_some()
            && Self::fields(&choose["count"], &["min", "max"]).is_some()
            && choose["count"]["min"] == choose["count"]["max"]
            && Self::fields(when, &["condition", "then", "otherwise"]).is_some()
            && when["otherwise"] == json!(1)
            && *keep == to_hand
            && *left == json!({ "Bound": choose["rest_as"] })
            && (place.find(&choose["from"], true)).is_some_and(|at| place.said[at].many);
        let word = usize::try_from(more).ok().and_then(|at| NUMBERS.get(at));
        let Some(word) = word.filter(|_| fits) else {
            return Vec::new();
        };
        // "Each of those cards" are as many as were looked at.
        let all = ["top", word, "cards"];
        let mut whole = vec![format!("put {word} of those cards into your hand instead")];
        if self.words[..place.at].windows(3).any(|words| words == all) {
            whole.push("put each of those cards into your hand instead".to_owned());
        }
        let the_rest = format!("the rest on the bottom of your library {order}");
        let Some(on) = self.lit(place, "put one of those cards into your hand") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        let condition = &when["condition"];
        // The condition before the change, and after it.
        let changed = |on: &Place| -> Vec<Place> {
            let mut after = Vec::new();
            if let Some(on) = self.lit(on, ". if") {
                for on in self.condition(condition, &on) {
                    let ends = whole.iter();
                    after.extend(ends.filter_map(|words| self.lit(&on, &format!(", {words}"))));
                }
            }
            for words in &whole {
                if let Some(on) = self.lit(on, &format!(". {words} if")) {
                    after.extend(self.condition(condition, &on));
                }
            }
            after
        };
        if let Some(on) = self.lit(&on, &format!("and {the_rest}")) {
            found.extend(changed(&on));
        }
        for on in changed(&on) {
            found.extend(self.lit(&on, &format!(". put {the_rest}")));
        }
        found.into_iter().map(|on| (3, on)).collect()
    }

    /// "As ~ enters, sacrifice any number of permanents. ~ enters with that many +1/+1 counters on it."
    pub(super) fn devours(&self, body: &Value, place: &Place) -> Vec<Place> {
        let devour = &body["by"]["Devour"];
        let fits = Self::fields(body, &["when", "by"]).is_some()
            && Self::fields(&body["by"], &["Devour"]).is_some()
            && Self::fields(devour, &["counters", "of"]).is_some()
            && devour["of"].is_array()
            && body["when"] == json!({ "Enters": { "what": ["This"] } });
        let many = match devour["counters"].as_u64().filter(|_| fits) {
            Some(1) => "that many",
            Some(2) => "twice that many",
            Some(3) => "three times that many",
            _ => return Vec::new(),
        };
        let mut found = Vec::new();
        for (head, joints) in [
            ("as ~ enters , sacrifice any number of", &[". ~"][..]),
            (
                "as ~ enters , you may sacrifice any number of",
                &[". if you do , it", ". if you do , ~", ". ~"][..],
            ),
        ] {
            let Some(on) = self.lit(place, head) else {
                continue;
            };
            for (on, _) in self.group(list(devour, "of"), true, &on) {
                for joint in joints {
                    let words = format!("{joint} enters with {many} +1/+1 counters on it");
                    found.extend(self.lit(&on, &words));
                }
            }
        }
        found
    }

    /// "Until end of turn, ~ becomes a Dragon, gets +5/+3, and gains flying and trample": a change of its type and its
    /// keywords, and one of its size.
    pub(super) fn becomes_and_gets(&self, effects: &[Value], place: &Place) -> Option<Place> {
        let [first, second, ..] = effects else {
            return None;
        };
        let (first, second) = (&first["Continuous"], &second["Continuous"]);
        let fits = [first, second].iter().all(|body| {
            Self::fields(body, &["affected", "mods", "duration"]).is_some()
                && body["affected"] == "This"
                && body["duration"] == "UntilEndOfTurn"
        });
        let ([kind, gained @ ..], [size]) = (list(first, "mods"), list(second, "mods")) else {
            return None;
        };
        let [kind] = list(kind, "SetCreatureTypes") else {
            return None;
        };
        let size = &size["ModifyPT"];
        let (Some(kind), Some(power), Some(tough)) = (
            kind.as_str().filter(|_| fits),
            size["power"].as_u64(),
            size["toughness"].as_u64(),
        ) else {
            return None;
        };
        let article = if kind.starts_with(['A', 'E', 'I', 'O', 'U']) {
            "an"
        } else {
            "a"
        };
        let head = format!(
            "until end of turn , ~ becomes {article} {} , gets +{power}/+{tough} , and gains",
            kind.to_lowercase()
        );
        let mut ends: Vec<Place> = self.lit(place, &head).into_iter().collect();
        for (at, gain) in gained.iter().enumerate() {
            let words = self.keyword(gain.get("AddKeyword")?);
            let joint = if at == 0 { "" } else { "and " };
            ends = ends
                .iter()
                .flat_map(|on| {
                    let words = words.iter();
                    words.filter_map(|word| self.lit(on, &format!("{joint}{word}")))
                })
                .collect();
        }
        // Three keywords are a list with commas, which no card of this shape has.
        (1..=2).contains(&gained.len()).then_some(())?;
        ends.pop()
    }

    /// "Tap enchanted creature", "sacrifice enchanted creature" as a cost.
    pub(super) fn host_paid(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(body, "filter");
        let host = json!({ "Is": "Attached" });
        let creature = json!({ "Type": "Creature" });
        let fits = Self::fields(body, &["filter"]).is_some()
            && sel.contains(&host)
            && sel.iter().all(|item| *item == host || *item == creature);
        if !fits {
            return Vec::new();
        }
        ["enchanted creature", "equipped creature"]
            .iter()
            .filter_map(|words| self.lit(place, words))
            .collect()
    }

    /// "With the highest mana value among cards in your library with mana value X or less".
    pub(super) fn the_most_among(&self, item: &Value, place: &Place) -> Option<Vec<Place>> {
        let compare = Self::fields(item, &["Compare"]).map(|_| &item["Compare"])?;
        let most = &compare["to"]["Greatest"];
        let stat = most.get("stat").filter(|stat| {
            **stat == compare["stat"]
                && compare["op"] == "Eq"
                && Self::fields(compare, &["stat", "op", "to"]).is_some()
                && Self::fields(most, &["of", "stat"]).is_some()
        })?;
        let word = stat_word(stat)?;
        let mut found = Vec::new();
        for most_word in ["highest", "greatest"] {
            if let Some(on) = self.lit(place, &format!("with the {most_word} {word} among")) {
                let ends = self.group(list(most, "of"), true, &on).into_iter();
                found.extend(ends.map(|(on, _)| on));
            }
        }
        (!found.is_empty()).then_some(found)
    }

    /// The places after "during your turn, as long as ...," or "during your turn, if ...," for a condition that is both.
    pub(super) fn in_your_turn(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let [one, two] = list(condition, "All") else {
            return Vec::new();
        };
        let other = match (one == "YourTurn", two == "YourTurn") {
            (true, false) => two,
            (false, true) => one,
            _ => return Vec::new(),
        };
        let Some(on) = self.lit(place, "during your turn ,") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for words in ["as long as", "if"] {
            if let Some(on) = self.lit(&on, words) {
                let ends = self.condition(other, &on);
                found.extend(ends.iter().filter_map(|on| self.lit(on, ",")));
            }
        }
        found
    }

    /// "Each land gets +2/+2 as long as it's a creature": a quality of each of them said after what the statement does.
    pub(super) fn while_each_is(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(&body["affected"], "Each");
        if Self::fields(body, &["affected", "mods"]).is_none()
            || sel.len() < 2
            || self.lit(place, "each").is_none()
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        for (at, quality) in sel.iter().enumerate() {
            let mut others = sel.to_vec();
            others.remove(at);
            let rest = json!({ "affected": { "Each": others }, "mods": body["mods"] });
            let mut ends = self.whole_leaf(&json!({ "Static": rest }), place);
            ends.extend(self.static_changes(&rest, place));
            let asked = json!({ "Matches": { "subject": "Affected", "selector": [quality] } });
            for on in ends {
                let one = Said {
                    now: vec![json!("Affected")],
                    was: Vec::new(),
                    nouns: Vec::new(),
                    many: false,
                    player: false,
                };
                if let Some(on) = self.lit(&on.saying(one), "as long as") {
                    found.extend(self.condition(&asked, &on));
                }
            }
        }
        found
    }
}
