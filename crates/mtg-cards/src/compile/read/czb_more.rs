//! czb: a target a player chooses among their opponents ("target player who has more life than they do and is their
//! opponent"), what an opponent may have you do, the abilities of a token in a sentence of their own, and small wordings
//! of conditions and moves that a few cards share.

use serde_json::{Value, json};

use super::clx_names::someone;
use super::clx_steps::{entry, list};
use super::clx_text::{MOVED, Place, Said};
use super::clx_toward::Script;

/// "Creatures", "lands": the plural of a card type.
pub(super) fn kinds(item: &Value) -> Option<String> {
    Some(format!("{}s", item.get("Type")?.as_str()?.to_lowercase()))
}

/// The same data with one player's name in place of another's.
pub(super) fn renamed(value: &Value, from: &Value, to: &Value) -> Value {
    match value {
        value if value == from => to.clone(),
        Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| (key.clone(), renamed(value, from, to)))
            .collect::<serde_json::Map<_, _>>()
            .into(),
        Value::Array(items) => items
            .iter()
            .map(|value| renamed(value, from, to))
            .collect::<Vec<_>>()
            .into(),
        value => value.clone(),
    }
}

/// How a player differs from the one who chooses them: "who controls more lands than they do".
fn compared_with(chooser: &Value, test: &Value) -> Option<String> {
    let compare = test.get("Compare")?;
    let (left, right) = (&compare["left"], &compare["right"]);
    if compare.as_object()?.len() != 3
        || test.as_object()?.len() != 1
        || renamed(left, &json!("You"), chooser) != *right
        || left == right
    {
        return None;
    }
    if *left == json!({ "Life": "You" }) && compare["op"] == "Gt" {
        return Some("who has more life than they do".to_owned());
    }
    let count = left.get("Count")?.as_array()?;
    let (owned, held) = (
        json!({ "OwnedBy": "You" }),
        json!({ "ControlledBy": "You" }),
    );
    let but = |known: &[Value]| {
        let mut rest = count.iter().filter(|item| !known.contains(item));
        let one = rest.next();
        (count.len() == known.len() + usize::from(one.is_some())
            && rest.next().is_none()
            && known.iter().all(|item| count.contains(item)))
        .then_some(one)
    };
    match compare["op"].as_str()? {
        "Gt" if but(&[owned.clone(), json!({ "In": "Hand" })]) == Some(None) => {
            Some("who has more cards in hand than they do".to_owned())
        }
        "Gt" => {
            let kinds = kinds(but(&[held])??)?;
            Some(format!("who controls more {kinds} than they do"))
        }
        "Lt" => {
            let kind = kinds(but(&[owned, json!({ "In": "Graveyard" })])??)?;
            let kind = kind.trim_end_matches('s');
            Some(format!(
                "whose graveyard has fewer {kind} cards in it than their graveyard does"
            ))
        }
        _ => None,
    }
}

impl Script<'_> {
    /// "That player chooses target player who controls more creatures than they do and is their opponent.": the player whose
    /// step it is is the first player from there on, the target the second.
    pub(super) fn chooses_their_opponent(&self, body: &Value, place: &Place) -> Option<Place> {
        let [target] = list(body, "targets") else {
            return None;
        };
        let by = target["what"].get("ChosenBy")?;
        let chooser = &by["who"];
        let among = by["what"]["PlayerAmong"].get("PlayersWhere")?;
        let known = Self::fields(target, &["what"]).is_some()
            && Self::fields(by, &["who", "what"]).is_some()
            && Self::fields(&by["what"], &["PlayerAmong"]).is_some()
            && Self::fields(among, &["who", "test"]).is_some()
            && chooser == "TriggeringPlayer"
            && body["when"] == json!({ "StepBegins": { "step": "Upkeep" } })
            && among["who"] == json!({ "OpponentsOf": chooser });
        if !known {
            return None;
        }
        let how = compared_with(chooser, &among["test"])?;
        let words = format!("that player chooses target player {how} and is their opponent .");
        let mut on = self.lit(place, &words)?;
        // From here on the two are told apart by their numbers.
        on.said.retain(|said| !said.is(chooser, false));
        let mut first = someone(chooser, "player", false);
        first.nouns = vec!["first player".to_owned()];
        first
            .now
            .extend([json!("Triggering"), json!("ActivePlayer")]);
        let mut second = someone(&json!({ "Target": 0 }), "player", false);
        second.nouns = vec!["second player".to_owned()];
        Some(on.saying(second).saying(first))
    }

    /// "Target opponent may have you draw three cards. If they don't, ...": they pick the first way or the second.
    pub(super) fn may_have_you(&self, body: &Value, place: &Place) -> Vec<Place> {
        let [one, two] = list(body, "options") else {
            return Vec::new();
        };
        let (Some(one), Some(two)) = (one.as_array(), two.as_array()) else {
            return Vec::new();
        };
        let chooser = &body["who"];
        if Self::fields(body, &["who", "options"]).is_none()
            || chooser.get("Target").is_none()
            || one.is_empty()
            || two.is_empty()
        {
            return Vec::new();
        }
        let mut found = Vec::new();
        for on in self.may(chooser, place) {
            // Only what they have someone else do is told apart from what they do.
            if on.at == 0 || self.words.get(on.at - 1).is_none_or(|word| word != "have") {
                continue;
            }
            for on in self.inside(one, &on) {
                for end in [". if they don't,", ". if the player doesn't,"] {
                    if let Some(on) = self.lit(&on, end) {
                        found.extend(self.inside(two, &on));
                    }
                }
            }
        }
        found
    }

    /// "Create a 1/1 blue Faerie creature token named Cloud Sprite. It has flying and "..."": the abilities of the token in
    /// the sentence after it.
    pub(super) fn token_then_has(&self, body: &Value, place: &Place) -> Vec<Place> {
        let abilities = list(&body["token"]["Custom"], "abilities");
        if abilities.is_empty() || body.get("count").is_some() {
            return Vec::new();
        }
        let mut plain = body.clone();
        if let Some(custom) = plain["token"]["Custom"].as_object_mut() {
            custom.remove("abilities");
            // What it has gives it its size, which then stands in the second sentence alone.
            if abilities.iter().any(super::cze_tokens::sizes) {
                for size in ["power", "toughness"] {
                    if custom.remove(size) != Some(json!(0)) {
                        return Vec::new();
                    }
                }
            }
        }
        let mut places: Vec<Place> = self
            .steps(&[json!({ "CreateToken": plain })], place)
            .iter()
            .filter_map(|on| self.lit(on, ". it has"))
            .collect();
        for (index, ability) in abilities.iter().enumerate() {
            let last = index + 1 == abilities.len();
            let joints: &[&str] = match index {
                0 => &[""],
                1 if last => &["and"],
                _ if last => &[", and", "and"],
                _ => &[",", ""],
            };
            let mut next = Vec::new();
            for on in &places {
                for joint in joints {
                    let on = if joint.is_empty() {
                        Some(on.clone())
                    } else {
                        self.lit(on, joint)
                    };
                    let Some(on) = on else { continue };
                    if let Some(keyword) = ability.get("Keyword") {
                        let words = self.keyword(keyword);
                        next.extend(words.iter().filter_map(|word| self.lit(&on, word)));
                    } else if let Some(on) = self.lit(&on, "\"") {
                        let ends = self.quoted(ability, &on);
                        next.extend(ends.iter().filter_map(|on| self.lit(on, "\"")));
                    }
                }
            }
            places = next;
        }
        places
    }

    /// "If that card has the chosen name".
    pub(super) fn has_the_chosen_name(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let of = match entry(condition) {
            Some(("Matches", of)) if Self::fields(of, &["subject", "selector"]).is_some() => of,
            Some(("CountOf", of))
                if Self::fields(of, &["subject", "selector", "op", "right"]).is_some()
                    && of["op"] == "Ge"
                    && of["right"] == json!(1) =>
            {
                of
            }
            _ => return Vec::new(),
        };
        let [item] = list(of, "selector") else {
            return Vec::new();
        };
        let before = self.words[..place.at.min(self.words.len())].join(" ");
        let names = before.matches("card name").count() == 1 && !before.contains("chooses a color");
        let one = place
            .find(&of["subject"], true)
            .is_some_and(|at| !place.said[at].many);
        if item.get("ChosenAs").is_none() || !names || !one {
            return Vec::new();
        }
        self.lit(place, "that card has the chosen name")
            .into_iter()
            .collect()
    }

    /// "~ is attached to a creature".
    pub(super) fn on_a_creature(&self, condition: &Value, place: &Place) -> Vec<Place> {
        let on = json!({ "AttachedTo": { "Each": [{ "Type": "Creature" }] } });
        let count = json!({ "Count": ["This", on] });
        let whole = json!({ "Compare": { "left": count, "op": "Ge", "right": 1 } });
        if *condition != whole {
            return Vec::new();
        }
        self.lit(place, "~ is attached to a creature")
            .into_iter()
            .collect()
    }

    /// "Return the top creature card of your graveyard to the battlefield".
    pub(super) fn top_creature_returns(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(&body["what"], "Each");
        let known = [
            json!({ "Type": "Creature" }),
            json!({ "OwnedBy": "You" }),
            json!("TopCreatureOfGraveyard"),
            json!({ "In": "Graveyard" }),
        ];
        if Self::fields(body, &["what", "to", "as"]).is_none()
            || body["to"] != json!({ "Battlefield": {} })
            || sel.len() != known.len()
            || !known.iter().all(|item| sel.contains(item))
        {
            return Vec::new();
        }
        let mut now = vec![body["what"].clone()];
        now.extend(body.get("as").map(|name| json!({ "Bound": name })));
        let nouns = ["creature", "card"].map(str::to_owned).to_vec();
        let said = Said {
            now,
            was: Vec::new(),
            nouns,
            many: false,
            player: false,
        };
        let words = "return the top creature card of your graveyard to the battlefield";
        self.lit(place, words)
            .map(|on| on.saying(said))
            .into_iter()
            .collect()
    }

    /// "The total mana value of those cards", of several cards named before.
    pub(super) fn total_of_those(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let stat = &amount["Stat"];
        let many = stat["of"].get("Bound").is_some()
            && place.find(&stat["of"], true).is_some_and(|at| {
                place.said[at].many
                    && place.said[at]
                        .nouns
                        .iter()
                        .any(|noun| noun.contains("card"))
            });
        if Self::fields(stat, &["of", "stat"]).is_none() || stat["stat"] != "ManaValue" || !many {
            return Vec::new();
        }
        self.lit(place, "the total mana value of those cards")
            .into_iter()
            .collect()
    }

    /// "Return to their owners' hands all creatures with toughness less than ...".
    pub(super) fn to_their_hands_all(&self, body: &Value, place: &Place) -> Vec<Place> {
        let sel = list(&body["what"], "Each");
        if Self::fields(body, &["what", "to"]).is_none() || body["to"] != "Hand" || sel.is_empty() {
            return Vec::new();
        }
        self.lit(place, "return to their owners ' hands all")
            .map_or_else(Vec::new, |on| {
                self.group(sel, true, &on)
                    .into_iter()
                    .map(|(on, _)| on)
                    .collect()
            })
    }

    /// "The next instant or sorcery spell you cast this turn costs {X} less to cast, where X is ... as this ability
    /// resolves": the amount is taken before the lasting change is made.
    pub(super) fn next_spell_for_less(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let [amount, rule, ..] = effects else {
            return Vec::new();
        };
        let (amount, rule) = (&amount["Let"], &rule["Rule"]);
        let next = &rule["rule"]["NextSpell"];
        let less = json!({ "Cost": {
            "change": "Reduce", "mana": "{1}", "per": { "Bound": amount["as"] },
        } });
        let kinds = json!([{ "AnyOf": [{ "Type": "Instant" }, { "Type": "Sorcery" }] }]);
        let fits = Self::fields(amount, &["as", "amount"]).is_some()
            && Self::fields(rule, &["rule", "duration"]).is_some()
            && Self::fields(next, &["what", "benefit"]).is_some()
            && rule["duration"] == "UntilEndOfTurn"
            && next["what"] == kinds
            && next["benefit"] == less;
        let words = "the next instant or sorcery spell you cast this turn costs {x} less to cast, where x is";
        let Some(on) = fits.then(|| self.lit(place, words)).flatten() else {
            return Vec::new();
        };
        self.amount(&amount["amount"], &on)
            .iter()
            .filter_map(|on| self.lit(on, "as this ability resolves"))
            .map(|on| (2, on))
            .collect()
    }

    /// "You may discard up to two cards. If you do, draw that many cards": the steps after count what was discarded, so they
    /// do nothing when nothing was.
    pub(super) fn discards_for_as_many(
        &self,
        effects: &[Value],
        place: &Place,
    ) -> Vec<(usize, Place)> {
        let [first, rest @ ..] = effects else {
            return Vec::new();
        };
        let discard = &first["Discard"];
        let Some(name) = discard["as"].as_str() else {
            return Vec::new();
        };
        let count = json!({ "Bound": format!("{name}{MOVED}") });
        let hangs = |step: &Value| {
            entry(step).is_some_and(|(kind, body)| match kind {
                "Draw" => body["count"] == count,
                "AddMana" => body["times"] == count,
                _ => false,
            })
        };
        if discard["optional"] != true || rest.is_empty() || !rest.iter().all(hangs) {
            return Vec::new();
        }
        let mut words = Vec::new();
        for step in rest {
            let said = match entry(step) {
                Some(("Draw", body)) if Self::fields(body, &["count"]).is_some() => {
                    "draw that many cards".to_owned()
                }
                Some(("AddMana", body))
                    if Self::fields(body, &["mana", "times", "lasts"]).is_some() =>
                {
                    let symbol = match body["mana"] {
                        ref mana if *mana == json!({ "Fixed": ["Red"] }) => "{r}",
                        ref mana if *mana == json!({ "Fixed": ["Green"] }) => "{g}",
                        _ => return Vec::new(),
                    };
                    let lasts = match body.get("lasts").map(|lasts| lasts == "Turn") {
                        None => "",
                        Some(true) => {
                            " . until end of turn, you don't lose this mana as steps and phases end"
                        }
                        Some(false) => return Vec::new(),
                    };
                    format!("add that much {symbol}{lasts}")
                }
                _ => return Vec::new(),
            };
            words.push(said);
        }
        let words = format!(". if you do, {}", words.join(" and "));
        self.steps(std::slice::from_ref(first), place)
            .iter()
            .filter_map(|on| self.lit(on, &words))
            .map(|on| (effects.len(), on))
            .collect()
    }
}
