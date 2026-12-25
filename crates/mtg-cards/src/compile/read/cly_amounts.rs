//! cly: what an amount counts, said alike after "the number of" and after "for each": spells cast and permanents that
//! entered this turn, counters among permanents, basic land types, mana symbols, and the amounts of life lost or mana
//! spent.

use serde_json::{Value, json};

use super::clx_groups::counter;
use super::clx_names::{plain, you};
use super::clx_steps::list;
use super::clx_text::Place;
use super::clx_toward::Script;

/// Where the engine counts a group that one player is asked about as "you".
fn asked_of(of: &[Value], who: &Value) -> Vec<Value> {
    let mut of = of.to_vec();
    for item in &mut of {
        for key in ["ControlledBy", "OwnedBy"] {
            if item.get(key) == Some(&you()) {
                item[key] = who.clone();
            }
        }
    }
    of
}

/// Whether the player is one alone: "for each creature target opponent controls" adds up nothing.
fn alone(who: &Value) -> bool {
    who.is_object()
        || matches!(
            who.as_str(),
            Some("Triggering" | "TriggeringPlayer" | "Defending")
        )
}

impl Script<'_> {
    /// The places after the thing counted, one ("spell you've cast this turn") or many.
    pub(super) fn things(&self, amount: &Value, many: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let ending = if many { "s" } else { "" };
        found.extend(self.counted_players(amount, many, place));
        if let Some(tally) = amount.get("Tally") {
            found.extend(self.tally(tally, many, place));
        } else if let Some(tallied) = amount.get("Tallied") {
            found.extend(self.tallied_things(tallied, ending, place));
        } else if let Some(counters) = amount.get("Counters") {
            if Self::fields(counters, &["on", "counter"]).is_none() {
                return found;
            }
            let kind = counter(&counters["counter"]);
            if let Some(on) = self.lit(place, &format!("{kind} counter{ending}")) {
                if counters["on"] == you() {
                    found.extend(self.lit(&on, "you have"));
                } else if let Some(group) = counters["on"].get("Each").and_then(Value::as_array)
                    && let Some(on) = self.lit(&on, "among")
                {
                    found.extend(self.those(group, true, &on));
                }
            }
        } else if let Some(group) = amount
            .get("AnyCounters")
            .and_then(|on| on.get("Each"))
            .and_then(Value::as_array)
        {
            if let Some(on) = self.lit(place, &format!("counter{ending} among")) {
                found.extend(self.those(group, true, &on));
            }
        } else if let Some(distinct) = amount.get("Distinct") {
            if Self::fields(distinct, &["of", "stat"]).is_none() {
                return found;
            }
            let words = match (distinct["stat"].as_str(), many) {
                (Some("BasicLandTypes"), _) => format!("basic land type{ending} among"),
                (Some("CounterKinds"), _) => {
                    format!("different kind{ending} of counters among")
                }
                (Some("ManaValue"), _) => format!("different mana value{ending} among"),
                (Some("Power"), _) => format!("different power{ending} among"),
                _ => return found,
            };
            if let Some(on) = self.lit(place, &words) {
                found.extend(self.those(list(distinct, "of"), true, &on));
            }
        } else if let Some([color]) = amount
            .get("Devotion")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            if let Some(color) = color.as_str().map(str::to_lowercase) {
                found.extend(self.lit(
                    place,
                    &format!(
                        "{color} mana symbol{ending} in the mana costs of permanents you control"
                    ),
                ));
            }
        } else if let Some(largest) = amount.get("Largest") {
            if Self::fields(largest, &["who", "of"]).is_some() && alone(&largest["who"]) {
                let group = asked_of(list(largest, "of"), &largest["who"]);
                found.extend(self.those(&group, many, place));
            }
        } else if amount == "Kicks" {
            for name in ["it", "~"] {
                found.extend(self.lit(place, &format!("time{ending} {name} was kicked")));
            }
        } else if *amount == json!({ "Players": "Attacked" }) {
            found.extend(self.lit(place, &format!("player{ending} you attacked this combat")));
        } else if let Some(who) = Self::left_out(amount, place) {
            // "For each opponent who can't".
            if who == "Opponents" && !many {
                found.extend(self.lit(place, "opponent who can't"));
            }
        } else if let Some(named) = amount.get("CountOf")
            && Self::fields(named, &["of", "filter"]).is_some()
            && list(named, "filter").is_empty()
        {
            if named["of"] == "Convoked" {
                found.extend(self.lit(place, &format!("creature{ending} that convoked ~")));
            }
            if let Some(index) = place.find(&named["of"], false) {
                for noun in &place.said[index].nouns {
                    if let Some((done, noun)) = noun.split_once(' ')
                        && place.alone(index, done)
                    {
                        found.extend(self.lit(place, &format!("{noun}{ending} {done} this way")));
                    }
                }
            }
        }
        found
    }

    /// Everyone asked less those who did it: who could not.
    fn left_out(amount: &Value, place: &Place) -> Option<String> {
        let [all, less] = amount.get("Sum")?.as_array()?.as_slice() else {
            return None;
        };
        let who = all.get("Players")?.as_str()?;
        let times = less.get("Times").filter(|times| times["by"] == -1)?;
        let sel = times["of"].get("Count")?.as_array()?;
        let name = sel.first()?.get("Is")?;
        let zones = sel.get(1)?.get("AnyOf")?.as_array()?;
        let index = place.find(name, false)?;
        let discarded = place.said[index]
            .nouns
            .iter()
            .any(|noun| noun == "discarded card");
        (sel.len() == 2 && zones.len() >= 5 && discarded).then(|| who.to_owned())
    }

    /// A group with nothing more to say of it.
    fn those(&self, group: &[Value], many: bool, place: &Place) -> Vec<Place> {
        let group = self.group(group, many, place);
        group.into_iter().map(|(on, _)| on).collect()
    }

    /// Events of this turn counted by their objects.
    fn tally(&self, tally: &Value, many: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(tally, &["event", "who", "filter"]).is_none() {
            return found;
        }
        let mut filter = list(tally, "filter").to_vec();
        let all = tally["who"] == "EachPlayer";
        let whose = |filter: &mut Vec<Value>| {
            let at = filter
                .iter()
                .position(|item| *item == json!({ "ControlledBy": "You" }));
            at.map(|at| filter.remove(at)).is_some()
        };
        match tally["event"].as_str() {
            Some("SpellCast") => {
                let mine = whose(&mut filter) || tally["who"] == "You";
                if !mine && !all {
                    return found;
                }
                let mut starts = vec![place.clone()];
                if let Some(at) = filter.iter().position(|item| item == "Other") {
                    filter.remove(at);
                    starts = self.lit(place, "other").into_iter().collect();
                }
                filter.push(json!("Spell"));
                let tail = if mine {
                    "you've cast this turn"
                } else {
                    "cast this turn"
                };
                for on in &starts {
                    for on in self.those(&filter, many, on) {
                        found.extend(self.lit(&on, tail));
                    }
                }
            }
            Some("Entered") if all && whose(&mut filter) => {
                for on in self.those(&filter, many, place) {
                    found.extend(self.lit(
                        &on,
                        "that entered the battlefield under your control this turn",
                    ));
                }
            }
            Some("Died") if all => {
                for on in self.those(&filter, many, place) {
                    found.extend(self.lit(&on, "that died this turn"));
                }
            }
            Some("TokenCreated") if tally["who"] == "You" && filter.is_empty() => {
                let word = if many { "tokens" } else { "token" };
                found.extend(self.lit(place, &format!("{word} you created this turn")));
            }
            _ => {}
        }
        found
    }

    /// What the engine keeps count of for a player, by its things.
    fn tallied_things(&self, tallied: &Value, ending: &str, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if Self::fields(tallied, &["who", "what"]).is_none() {
            return found;
        }
        let who = &tallied["who"];
        let mine = *who == you();
        match tallied["what"].as_str() {
            Some("Sacrificed") if mine => {
                let words = format!("permanent{ending} you've sacrificed this turn");
                found.extend(self.lit(place, &words));
            }
            Some("SpellsCast") if mine => {
                found.extend(self.lit(place, &format!("spell{ending} you've cast this turn")));
            }
            Some("NoncreatureSpellsCast") => {
                let words = format!("noncreature spell{ending}");
                if let Some(on) = self.lit(place, &words) {
                    if mine {
                        found.extend(self.lit(&on, "you've cast this turn"));
                    } else if place.find(who, false).is_some() {
                        found.extend(self.lit(&on, "they've cast this turn"));
                    }
                }
            }
            Some("Discarded") => {
                if let Some(on) = self.lit(place, &format!("card{ending}")) {
                    for (on, _) in self.player(who, &on) {
                        found.extend(self.lit(&on, "discarded this turn"));
                        found.extend(self.lit(&on, "'ve discarded this turn"));
                    }
                }
            }
            Some("CardsGraved") => {
                if let Some(on) = self.lit(place, &format!("card{ending} put into")) {
                    for on in self.owner(who, &on) {
                        found.extend(self.lit(&on, "graveyard from anywhere this turn"));
                    }
                }
            }
            _ => {}
        }
        found
    }

    /// The places after an amount that is no number of things: life lost, mana spent, damage dealt.
    pub(super) fn measured(&self, amount: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        for words in ["the number of", "the total number of"] {
            if let Some(on) = self.lit(place, words) {
                found.extend(self.things(amount, true, &on));
            }
        }
        if let Some(tallied) = amount
            .get("Tallied")
            .filter(|tallied| Self::fields(tallied, &["who", "what"]).is_some())
        {
            let who = &tallied["who"];
            let mine = *who == you();
            match tallied["what"].as_str() {
                Some(what @ ("LifeLost" | "LifeGainedTotal")) => {
                    let verb = if what == "LifeLost" { "lost" } else { "gained" };
                    for words in ["the amount of life", "the total amount of life", "the life"] {
                        let Some(on) = self.lit(place, words) else {
                            continue;
                        };
                        if mine {
                            found.extend(self.lit(&on, &format!("you've {verb} this turn")));
                        }
                        for (on, _) in self.player(who, &on) {
                            found.extend(self.lit(&on, &format!("{verb} this turn")));
                        }
                    }
                    if *who == "Opponents" {
                        found.extend(self.lit(
                            place,
                            &format!("the total life {verb} by your opponents this turn"),
                        ));
                    }
                }
                Some("DamageTaken") if mine => {
                    found.extend(self.lit(place, "the damage dealt to you this turn"));
                }
                _ => {}
            }
        }
        // Mana spent on the spell this was, or on the spell the event is.
        let spent = if *amount == json!({ "ManaSpent": { "of": null } }) {
            Some(json!("This"))
        } else {
            amount
                .get("Stat")
                .filter(|stat| stat["stat"] == "ManaSpent")
                .map(|stat| stat["of"].clone())
        };
        if let Some(spell) = spent
            && let Some(on) = self.lit(place, "the amount of mana spent to cast")
        {
            found.extend(Self::places(self.object(plain(&spell), &on)));
        }
        // "The greatest number of artifacts an opponent controls": one of them alone has it.
        if let Some(largest) = amount.get("Largest")
            && Self::fields(largest, &["who", "of"]).is_some()
            && largest["who"] == "Opponents"
            && let Some(on) = self.lit(place, "the greatest number of")
        {
            let mut group = list(largest, "of").to_vec();
            let whole = group.len();
            group.retain(|item| *item != json!({ "ControlledBy": "You" }));
            if group.len() + 1 == whole {
                for on in self.those(&group, true, &on) {
                    found.extend(self.lit(&on, "an opponent controls"));
                }
            }
        }
        // "Their total power" is of the ones just named.
        if let Some(total) = amount.get("Total")
            && Self::fields(total, &["of", "stat"]).is_some()
            && total["stat"] == "Power"
            && let Some(index) = place.said.iter().rposition(|said| !said.player)
            && place.said[index].many
            && place.said[index].is(&json!({ "Each": total["of"] }), false)
        {
            found.extend(self.lit(place, "their total power"));
        }
        found
    }
}
