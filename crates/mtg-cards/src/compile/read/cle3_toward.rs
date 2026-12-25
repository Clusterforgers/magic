//! cle3: parts written toward a clause: several coins flipped at once and what each flip won does, a copy that enters
//! with counters of its own, cards ever exiled with a permanent and what crewed a Vehicle this turn.

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::you;
use super::clx_steps::list;
use super::clx_text::{Place, Said};
use super::clx_toward::Script;

/// The numbers a count of coins or cards is said by.
const WORDS: [&str; 9] = [
    "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];

impl Script<'_> {
    /// "Flip X coins. For each flip you win, create a Sheep": the flips and the one step the wins repeat.
    pub(super) fn cle3_flips(&self, effects: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [flip, next, ..] = effects else {
            return found;
        };
        let body = &flip["FlipCoin"];
        let (Some(count), Some(won)) = (body.get("count"), body.get("won_as")) else {
            return found;
        };
        if Self::fields(body, &["count", "won_as"]).is_none() {
            return found;
        }
        // One of the thing for each flip won: the step with its number taken out.
        let mut each = next.clone();
        let Some(step) = each
            .as_object_mut()
            .and_then(|step| step.values_mut().next())
            .and_then(Value::as_object_mut)
        else {
            return found;
        };
        if step.remove("count") != Some(json!({ "Bound": won })) {
            return found;
        }
        for on in self.doing(&you(), "flip", place) {
            for on in self.number(count, &on) {
                let Some(mut on) = self.lit(&on, "coins . for each flip you win ,") else {
                    continue;
                };
                on.doer = None;
                found.extend(self.inside(std::slice::from_ref(&each), &on));
            }
        }
        found
    }

    /// "Create a token that's a copy of target creature, except it enters with an additional +1/+1 counter on it".
    pub(super) fn cle3_enters_with(&self, body: &Value, place: &Place) -> Vec<Place> {
        let entering = &body["token"]["EntersWith"];
        let Some(fields) = Self::fields(entering, &["token", "counter", "count"]) else {
            return Vec::new();
        };
        let (Some(token), Some(kind)) = (fields.get("token"), fields.get("counter")) else {
            return Vec::new();
        };
        let copy = &token["CopyOf"];
        if entering["count"] != 1 || copy.is_null() || !list(copy, "except").is_empty() {
            return Vec::new();
        }
        let mut plain = body.clone();
        plain["token"] = token.clone();
        let words = format!(
            ", except it enters with an additional {} counter on it",
            counter(kind)
        );
        self.copy_tokens(&plain, place)
            .iter()
            .filter_map(|on| self.lit(on, &words))
            .collect()
    }

    /// "Three or more cards have been exiled with ~", "an Assassin crewed it this turn".
    pub(super) fn cle3_counted(
        &self,
        left: &Value,
        op: &str,
        number: i64,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        // The number of a trigger on becoming crewed is how many crewed at once.
        if op == "Eq"
            && left == "Triggering"
            && self.words[..place.at]
                .windows(3)
                .any(|words| words == ["~", "becomes", "crewed"])
            && let Some(word) = usize::try_from(number - 2)
                .ok()
                .and_then(|at| WORDS.get(at))
        {
            let words = format!("it was crewed by exactly {word} creatures");
            found.extend(self.lit(place, &words));
        }
        if op != "Ge" {
            return found;
        }
        if let Some(on) = left.get("CardsEverExiledWith") {
            let words = match number {
                1 => "a card has been exiled with".to_owned(),
                2.. => {
                    let Some(word) = usize::try_from(number - 2)
                        .ok()
                        .and_then(|at| WORDS.get(at))
                    else {
                        return found;
                    };
                    format!("{word} or more cards have been exiled with")
                }
                _ => return found,
            };
            if let Some(after) = self.lit(place, &words) {
                // "Return those cards": the ones still in exile.
                let exiled = Said {
                    now: vec![json!({ "Each": [{ "ExiledWith": on }, { "In": "Exile" }] })],
                    was: Vec::new(),
                    nouns: vec!["card".to_owned()],
                    many: true,
                    player: false,
                };
                found.extend(
                    Self::places(self.object(on, &after))
                        .into_iter()
                        .map(|on| on.saying(exiled.clone())),
                );
            }
        }
        if let Some(fields) = left
            .get("TallyTo")
            .and_then(|tally| Self::fields(tally, &["event", "to", "filter"]))
            && fields.get("event") == Some(&json!("Crewed"))
            && number == 1
            && let (Some(to), Some(crew)) = (
                fields.get("to"),
                fields.get("filter").and_then(Value::as_array),
            )
        {
            for (on, _) in self.one_of(crew, false, place) {
                let Some(on) = self.lit(&on, "crewed") else {
                    continue;
                };
                for on in Self::places(self.object(to, &on)) {
                    found.extend(self.lit(&on, "this turn"));
                }
            }
        }
        found
    }

    /// What a spell that "targets only a single creature" goes against: "that creature".
    pub(super) fn cle3_lone_target(kind: &str, what: &[Value]) -> Option<Said> {
        if kind != "SpellCast" {
            return None;
        }
        let one = what
            .iter()
            .find_map(|item| item.get("R114TargetsOnlyOne")?.as_array())?;
        let kinds = |item: &Value| -> Option<String> {
            if let Some(kind) = item.get("Type").and_then(Value::as_str) {
                return Some(kind.to_lowercase());
            }
            // "That artifact or creature".
            let each: Option<Vec<String>> = item
                .get("AnyOf")?
                .as_array()?
                .iter()
                .map(|item| Some(item.get("Type")?.as_str()?.to_lowercase()))
                .collect();
            Some(each?.join(" or "))
        };
        Some(Said {
            now: vec![json!("Against")],
            was: Vec::new(),
            nouns: one.iter().filter_map(kinds).collect(),
            many: false,
            player: false,
        })
    }

    /// "It's a creature card" of a face-down permanent that was revealed: the card under it.
    pub(super) fn cle3_is_card(
        &self,
        subject: &Value,
        card: &[Value],
        place: &Place,
    ) -> Vec<Place> {
        let Some(on) = self.lit(place, "it's") else {
            return Vec::new();
        };
        let Some(said) = Self::only(subject, place) else {
            return Vec::new();
        };
        let on = Place { at: on.at, ..said };
        let mut card = card.to_vec();
        card.push(json!({ "In": "Pile" }));
        // "It's a creature" asks the permanent, not the card.
        self.one_of(&card, false, &on)
            .into_iter()
            .map(|(end, _)| end)
            .filter(|end| self.words[on.at..end.at].iter().any(|word| word == "card"))
            .collect()
    }

    /// "The number of cards that were put into your graveyard from your hand or library this turn".
    pub(super) fn cle3_put_into_graveyard(&self, amount: &Value, place: &Place) -> Option<Place> {
        let from = |amount: &Value| -> Option<String> {
            let tallied = Self::fields(amount.get("Tallied")?, &["who", "what"])?;
            (tallied.get("who")? == "You").then_some(())?;
            let zone = tallied.get("what")?.get("CardsGravedFrom")?.as_str()?;
            Some(zone.to_lowercase())
        };
        let zones = match amount.get("Sum").and_then(Value::as_array) {
            Some(parts) => {
                let mut zones: Vec<String> = parts.iter().map(from).collect::<Option<_>>()?;
                let all = zones.len();
                zones.sort();
                zones.dedup();
                // A zone counted twice is no card counted once.
                (zones.len() == all).then_some(zones)?
            }
            None => vec![from(amount)?],
        };
        let words = format!(
            "the number of cards that were put into your graveyard from your {} this turn",
            zones.join(" or ")
        );
        self.lit(place, &words)
    }

    /// "During any turn you put a lore counter on this Saga, you may play that card": a permission for good, open on such
    /// a turn.
    pub(super) fn cle3_while_counted(&self, body: &Value, place: &Place) -> Option<Place> {
        let when = body.get("rule")?.get("MayCast")?.get("when")?;
        let compare = Self::fields(when.get("Compare")?, &["left", "op", "right"])?;
        let put = Self::fields(
            compare.get("left")?.get("CountersPutOn")?,
            &["on", "counter", "by"],
        )?;
        let once = (compare.get("op")? == "Gt" && compare.get("right")? == 0)
            || (compare.get("op")? == "Ge" && compare.get("right")? == 1);
        if !once
            || put.get("on")? != "This"
            || put.get("by")? != "You"
            || body.get("duration")? != "Forever"
        {
            return None;
        }
        let words = format!(
            "during any turn you put a {} counter on ~ ,",
            counter(put.get("counter")?)
        );
        self.lit(place, &words)
    }

    /// "Turn it face up": the only way it is turned, whatever its cost.
    pub(super) fn cle3_turned_up(&self, body: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(what) = Self::fields(body, &["what"]).and_then(|body| body.get("what")) {
            for on in self.doing(&json!("You"), "turn", place) {
                for (on, _) in self.object(what, &on) {
                    found.extend(self.lit(&on, "face up"));
                }
            }
        }
        found
    }
}
