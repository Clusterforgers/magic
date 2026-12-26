//! cze: a token said piece by piece: how many, its name, tapped or attacking, its size, colors and kinds, and what it has,
//! also what it says of itself by its own name: "create Smaug, a legendary 6/6 red Dragon creature token with flying, haste,
//! and "When Smaug dies, create fourteen Treasure tokens."".

use serde_json::{Value, json};

use super::clx_steps::who;
use super::clx_text::Place;
use super::clx_toward::Script;

/// The strings of a list of the data.
fn names(custom: &Value, key: &str) -> Vec<String> {
    let all = custom.get(key).and_then(Value::as_array);
    let all = all.into_iter().flatten().filter_map(Value::as_str);
    all.map(str::to_lowercase).collect()
}

/// Whether an ability gives its card the size, which the print then leaves out before the colors.
pub(super) fn sizes(ability: &Value) -> bool {
    let given = &ability["Static"];
    given["defining"] == true
        && (given["mods"].as_array())
            .is_some_and(|mods| mods.iter().any(|one| one.get("SetPT").is_some()))
}

/// Whether the colors are all five.
fn every_color(colors: &[String]) -> bool {
    ["white", "blue", "black", "red", "green"]
        .iter()
        .all(|color| colors.iter().any(|one| one == color))
}

/// Every order of the colors.
fn orders(colors: &[String]) -> Vec<String> {
    match colors {
        [] => vec!["colorless".to_owned()],
        [one] => vec![one.clone()],
        [a, b] => vec![format!("{a} and {b}"), format!("{b} and {a}")],
        [first @ .., last] => vec![format!("{} , and {last}", first.join(" , "))],
    }
}

impl Script<'_> {
    /// The places after a token of its own making.
    pub(super) fn token_by_parts(&self, body: &Value, place: &Place) -> Vec<Place> {
        let custom = &body["token"]["Custom"];
        let known = [
            "name",
            "colors",
            "supertypes",
            "types",
            "subtypes",
            "power",
            "toughness",
            "abilities",
        ];
        let step = [
            "token",
            "who",
            "count",
            "as",
            "tapped",
            "attacking",
            "against",
        ];
        if !self.words[place.at..]
            .iter()
            .any(|word| word.starts_with("token"))
            || Self::fields(custom, &known).is_none()
            || Self::fields(body, &step).is_none()
        {
            return Vec::new();
        }
        let one = json!(1);
        let count = body.get("count").unwrap_or(&one);
        let mut found = Vec::new();
        for on in self.doing(&who(body, "who"), "create", place) {
            if *count != one {
                for on in self.amount(count, &on) {
                    found.extend(self.token_kind(body, true, &on));
                }
            }
            // "For each" is said after the token.
            let single = ["a", "an"].iter().filter_map(|word| self.lit(&on, word));
            for on in single.flat_map(|on| self.token_kind(body, false, &on)) {
                if *count == one {
                    found.push(on);
                } else {
                    found.extend(self.for_each(std::slice::from_ref(count), &on));
                }
            }
            // "Create Beau, a legendary blue Ox creature token".
            if *count == one
                && let Some(name) = custom["name"].as_str()
                && let Some(on) = self.lit(&on, &format!("{} , a", name.to_lowercase()))
            {
                let own = super::clx_text::words_of(name);
                found.extend(self.token_kind_named(body, &own, &on));
            }
        }
        found
    }

    /// The places after a token whose name is said before it: the quotes in it name it by that name.
    fn token_kind_named(&self, body: &Value, own: &[String], place: &Place) -> Vec<Place> {
        let [own] = own else {
            return self.token_after(body, false, true, place);
        };
        let words: Vec<String> = (self.words.iter().enumerate())
            .map(|(at, word)| {
                if at >= place.at && word == own {
                    "~"
                } else {
                    word
                }
            })
            .map(str::to_owned)
            .collect();
        self.with_words(&words)
            .token_after(body, false, true, place)
    }

    /// The places after a token without a name said before it.
    fn token_kind(&self, body: &Value, many: bool, place: &Place) -> Vec<Place> {
        self.token_after(body, many, false, place)
    }

    /// The places after what the token is, from behind its number.
    fn token_after(&self, body: &Value, many: bool, named: bool, place: &Place) -> Vec<Place> {
        let custom = &body["token"]["Custom"];
        let none = Vec::new();
        let abilities = custom["abilities"].as_array().unwrap_or(&none);
        let (tapped, attacking) = (body["tapped"] == true, body["attacking"] == true);
        // (the word before the token, the words after it)
        let states: &[(&str, &str)] = match (tapped, attacking) {
            (false, false) => &[("", "")],
            (true, false) => &[("tapped", "")],
            (false, true) => &[("attacking", ""), ("", "that's attacking")],
            (true, true) => &[
                ("tapped and attacking", ""),
                ("tapped", "that's attacking"),
                ("", "that's tapped and attacking"),
                ("", "that are tapped and attacking"),
            ],
        };
        let size = match (&custom["power"], &custom["toughness"]) {
            (power, toughness) if abilities.iter().any(sizes) => {
                if [power, toughness]
                    .iter()
                    .any(|size| size.as_i64() != Some(0))
                {
                    return Vec::new();
                }
                String::new()
            }
            (Value::Null, Value::Null) => String::new(),
            (power, toughness) => format!("{power}/{toughness}"),
        };
        let kinds = names(custom, "subtypes");
        let (types, supers) = (names(custom, "types"), names(custom, "supertypes"));
        let own = custom["name"].as_str().unwrap_or_default();
        let own = super::clx_text::words_of(own).join(" ");
        let called = named || own == kinds.join(" ");
        let colors = names(custom, "colors");
        // "That's attacking that opponent": whom it attacks is said right after.
        let against = body.get("against");
        let mut said: Vec<(&str, &str, String)> = Vec::new();
        for (before, after) in states {
            said.extend((orders(&colors).into_iter()).map(|color| (*before, *after, color)));
            if after.is_empty() && every_color(&colors) {
                let all = if many {
                    "that are all colors"
                } else {
                    "that's all colors"
                };
                said.push((*before, all, String::new()));
            }
        }
        let mut found = Vec::new();
        for (before, after, color) in said {
            let mut words = vec![before.to_owned()];
            words.extend(supers.iter().cloned());
            words.extend([size.clone(), color]);
            words.extend(kinds.iter().cloned());
            words.extend(types.iter().cloned());
            words.push(if many { "tokens" } else { "token" }.to_owned());
            if !called {
                words.push(format!("named {own}"));
            }
            words.retain(|word| !word.is_empty());
            let Some(on) = self.lit(place, &words.join(" ")) else {
                continue;
            };
            for on in self.token_has(abilities, &on) {
                let ends = if after.is_empty() {
                    Some(on)
                } else {
                    self.lit(&on, after)
                };
                match against {
                    None => found.extend(ends),
                    Some(_) if !after.ends_with("attacking") => {}
                    Some(whom) => {
                        if let Some(on) = ends {
                            found.extend(self.player(whom, &on).into_iter().map(|(on, _)| on));
                        }
                    }
                }
            }
        }
        found
    }

    /// The places after "with" and what the token has.
    fn token_has(&self, abilities: &[Value], place: &Place) -> Vec<Place> {
        if abilities.is_empty() {
            return vec![place.clone()];
        }
        let mut places: Vec<Place> = self.lit(place, "with").into_iter().collect();
        for (index, ability) in abilities.iter().enumerate() {
            let joints: &[&str] = match (index, abilities.len()) {
                (0, _) => &[""],
                (1, 2) => &["and"],
                (at, all) if at + 1 == all => &[", and", "and"],
                _ => &[",", ""],
            };
            let mut next = Vec::new();
            for on in &places {
                for on in joints.iter().filter_map(|joint| {
                    if joint.is_empty() {
                        Some(on.clone())
                    } else {
                        self.lit(on, joint)
                    }
                }) {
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
}
