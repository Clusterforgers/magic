//! cly: a permission to cast or play cards of a zone, as a rule or for a turn: which cards, from where, how often, and what
//! they cost besides or instead ("once during each of your turns, you may cast a creature spell from your graveyard by
//! sacrificing a land in addition to paying its other costs").

use serde_json::{Value, json};

use super::clx_names::you;
use super::clx_steps::{list, who};
use super::clx_text::Place;
use super::clx_toward::Script;

/// What is said of a permission after its cards, each once and in any order.
#[derive(Clone, Copy, PartialEq)]
enum Part {
    /// For how long.
    Time,
    /// That it is free.
    Free,
    /// What is paid besides.
    Besides,
    /// What is paid instead of the mana cost.
    Rather,
    /// That it can be done at instant speed.
    Flash,
}

/// The form of a verb after "by".
fn doing(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "pay" => "paying",
        "sacrifice" => "sacrificing",
        "exile" => "exiling",
        "discard" => "discarding",
        "remove" => "removing",
        "tap" => "tapping",
        "collect" => "collecting",
        "return" => "returning",
        "reveal" => "revealing",
        _ => return None,
    })
}

/// Several parts as a list: "a", "a and b", "a, b, and c".
fn listed(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [one] => one.clone(),
        [one, two] => format!("{one} and {two}"),
        [first @ .., last] => format!("{} , and {last}", first.join(" , ")),
    }
}

impl Script<'_> {
    /// A cost with its verbs as they stand after "by", or as they are for `plain`, in every wording of its parts.
    pub(super) fn cost_words(&self, cost: &Value, plain: bool) -> Vec<String> {
        let one = [cost.clone()];
        let parts: &[Value] = cost.as_array().map_or(&one, Vec::as_slice);
        let mut found: Vec<Vec<String>> = vec![Vec::new()];
        for part in parts {
            let cost =
                if part.is_string() && part.as_str().is_some_and(|text| text.starts_with('{')) {
                    part.clone()
                } else {
                    json!([part])
                };
            let ability = json!({ "Activated": {
                "cost": cost, "effects": [{ "GainLife": { "amount": 31 } }]
            } });
            let mut words: Vec<String> = Vec::new();
            for text in self.leaf(&ability).iter() {
                let Some(end) = text.iter().position(|word| word == ":") else {
                    continue;
                };
                let (Some(first), rest) = (text.first(), &text[1..end.max(1)]) else {
                    continue;
                };
                let said = if first.starts_with('{') {
                    let verb = if plain { "pay" } else { "paying" };
                    format!("{verb} {}", text[..end].join(" "))
                } else if plain {
                    text[..end].join(" ")
                } else if let Some(verb) = doing(first) {
                    format!("{verb} {}", rest.join(" "))
                } else {
                    continue;
                };
                if !words.contains(&said) {
                    words.push(said);
                }
            }
            found = found
                .iter()
                .flat_map(|before| {
                    words.iter().map(move |word| {
                        let mut all = before.clone();
                        all.push(word.clone());
                        all
                    })
                })
                .take(16)
                .collect();
        }
        found.iter().map(|parts| listed(parts)).collect()
    }

    /// "You may cast ~ from your graveyard by paying {2} rather than paying its mana cost".
    pub(super) fn cast_otherwise(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["way", "cost", "from"]).is_none()
            || body["way"] != "Alternative"
            || body["from"] != "Graveyard"
        {
            return Vec::new();
        }
        let Some(on) = self.lit(place, "you may cast ~ from your graveyard by") else {
            return Vec::new();
        };
        self.cost_words(&body["cost"], false)
            .iter()
            .filter_map(|words| self.lit(&on, words))
            .filter_map(|on| self.lit(&on, "rather than paying its mana cost"))
            .collect()
    }

    /// A rule or a step that lets a player cast cards by what they are and where they lie.
    #[allow(clippy::too_many_lines)]
    pub(super) fn permits(&self, body: &Value, step: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let permission = &body["rule"]["MayCast"];
        let known = [
            "what",
            "from",
            "free",
            "flash",
            "play",
            "once",
            "any_turn",
            "additional",
            "rather",
            "spend_as",
            "any_cast",
            "riders",
        ];
        let outer: &[&str] = if step {
            &["rule", "duration"]
        } else {
            &["rule", "from"]
        };
        if Self::fields(body, outer).is_none()
            || Self::fields(&body["rule"], &["MayCast"]).is_none()
            || Self::fields(permission, &known).is_none()
            || (step && body["duration"] != "UntilEndOfTurn")
        {
            return found;
        }
        let is = |key: &str| permission.get(key) == Some(&json!(true));
        let this = *list(permission, "what") == [json!("This")];
        // A card that lets itself be cast does so where it lies.
        let lies = body.get("from").cloned();
        if !step && lies.is_some() && (!this || lies != permission.get("from").cloned()) {
            return found;
        }
        let once = is("once");
        let head = match (once && !step, is("any_turn") && !step) {
            (true, false) => Some("once during each of your turns ,"),
            (true, true) => Some("once each turn ,"),
            (false, false) => None,
            (false, true) => return found,
        };
        // What a step allows once holds on whoever's turn it is.
        if step && once != is("any_turn") {
            return found;
        }
        let start = match head {
            Some(words) => match self.lit(place, words) {
                Some(on) => on,
                None => return found,
            },
            None => place.clone(),
        };
        if is("any_cast") {
            return self.any_cast(permission, once, &start);
        }
        let mut parts = Vec::new();
        for (key, part) in [
            ("free", Part::Free),
            ("additional", Part::Besides),
            ("rather", Part::Rather),
            ("flash", Part::Flash),
        ] {
            if permission.get(key).is_some() {
                parts.push(part);
            }
        }
        let mut starts = vec![(start.clone(), parts.clone())];
        if step {
            starts[0].1.push(Part::Time);
            if let Some(on) = self.lit(&start, "until end of turn ,") {
                starts.push((on, parts));
            }
        }
        for (on, parts) in starts {
            for on in self.may(&you(), &on) {
                if on.have {
                    continue;
                }
                let cards = if this {
                    self.this_card(permission, &on)
                } else {
                    self.zone_cards(permission, once, &on)
                };
                for on in cards {
                    let mut ends = Vec::new();
                    self.parts(permission, &parts, !this && !once, &on, &mut ends);
                    for on in ends {
                        for on in self.mana_spent(permission, &you(), !this && !once, &on) {
                            found.extend(self.riders(permission, &on));
                        }
                    }
                }
            }
        }
        for on in &mut found {
            on.doer = None;
            on.have = false;
            on.closed = step;
        }
        Self::few(&mut found);
        found
    }

    /// "Cast ~ from your graveyard".
    fn this_card(&self, permission: &Value, place: &Place) -> Vec<Place> {
        let words = match permission.get("from").and_then(Value::as_str) {
            Some("Graveyard") => "cast ~ from your graveyard",
            Some("Exile") => "cast ~ from exile",
            None => "cast ~",
            _ => return Vec::new(),
        };
        self.lit(place, words).into_iter().collect()
    }

    /// "Cast creature spells from your graveyard", "play lands and cast spells from the top of your library".
    fn zone_cards(&self, permission: &Value, once: bool, place: &Place) -> Vec<Place> {
        let play = permission.get("play") == Some(&json!(true));
        let mut kinds = list(permission, "what").to_vec();
        // Only a land is played and not cast.
        kinds.retain(|kind| play || *kind != json!({ "Not": { "Type": "Land" } }));
        let mut take = |item: &Value| {
            let at = kinds.iter().position(|kind| kind == item);
            at.map(|at| kinds.remove(at)).is_some()
        };
        let exiled = take(&json!({ "ExiledWith": "This" }));
        let top = take(&json!("TopOfLibrary"));
        let mine = exiled && take(&json!({ "OwnedBy": "You" }));
        let theirs = kinds
            .iter()
            .position(|kind| kind.get("OwnedBy").is_some())
            .map(|at| kinds.remove(at)["OwnedBy"].clone());
        let named = |kind: &Value| kind == "This" || kind.get("Is").is_some();
        if kinds.iter().any(named) {
            return Vec::new();
        }
        let from = permission.get("from").and_then(Value::as_str);
        let from: Vec<String> = match (from, exiled, top, &theirs) {
            (Some("Exile"), true, false, None) if mine => {
                vec!["from among cards you own exiled with ~".to_owned()]
            }
            (Some("Exile"), true, false, None) => ["cards", "the cards"]
                .map(|cards| format!("from among {cards} exiled with ~"))
                .to_vec(),
            (Some("Library"), false, true, None) => vec!["from the top of your library".to_owned()],
            (Some("Graveyard"), false, false, None) => vec!["from your graveyard".to_owned()],
            (Some("Hand"), false, false, None) => vec!["from your hand".to_owned()],
            (Some("Graveyard"), false, false, Some(_)) => Vec::new(),
            (None, false, false, None) if permission.get("flash").is_some() => vec![String::new()],
            _ => return Vec::new(),
        };
        let mut found = Vec::new();
        if play && kinds.is_empty() && !once {
            let whole: &[&str] = if top {
                &[
                    "play cards from the top of your library",
                    "play the top card of your library",
                ]
            } else if exiled && !mine {
                &["play cards exiled with ~"]
            } else {
                &[]
            };
            found.extend(whole.iter().filter_map(|words| self.lit(place, words)));
        }
        let with = |item: Value| {
            let mut all = kinds.clone();
            all.push(item);
            all
        };
        let one_or_all = |sel: &[Value], place: &Place| -> Vec<Place> {
            let ends = if once {
                self.one_of(sel, false, place)
            } else {
                self.group(sel, true, place)
            };
            ends.into_iter().map(|(on, _)| on).collect()
        };
        // "Play a land from your graveyard": one that is for lands alone.
        if play && once && kinds == [json!({ "Type": "Land" })] {
            let on = self.lit(place, "play");
            let lands = on.iter().flat_map(|on| one_or_all(&kinds, on));
            found.extend(
                lands.flat_map(|on| from.iter().filter_map(move |words| self.lit(&on, words))),
            );
        }
        let mut starts = Vec::new();
        if play {
            // Lands and spells of the same quality, which says nothing of what a land cannot be.
            let quality = kinds.iter().all(|kind| {
                !kind.to_string().contains("\"ManaValue\"") && kind.get("Type").is_none()
            });
            let joint = if once { "or" } else { "and" };
            if let Some(on) = self.lit(place, "play").filter(|_| quality) {
                for on in one_or_all(&with(json!({ "Type": "Land" })), &on) {
                    starts.extend(self.lit(&on, &format!("{joint} cast")));
                }
            }
        } else {
            starts.extend(self.lit(place, "cast"));
        }
        for on in starts {
            for on in one_or_all(&with(json!("Spell")), &on) {
                for words in &from {
                    if words.is_empty() {
                        found.push(on.clone());
                    } else {
                        found.extend(self.lit(&on, words));
                    }
                }
                if let Some(owner) = &theirs
                    && let Some(on) = self.lit(&on, "from")
                {
                    for on in self.owner(owner, &on) {
                        found.extend(self.lit(&on, "graveyard"));
                    }
                }
            }
        }
        found
    }

    /// What is left to say after the cards.
    fn parts(
        &self,
        permission: &Value,
        left: &[Part],
        many: bool,
        place: &Place,
        found: &mut Vec<Place>,
    ) {
        if left.is_empty() {
            found.push(place.clone());
            return;
        }
        let (whose, cost, had) = if many {
            ("their", "mana costs", "they")
        } else {
            ("its", "mana cost", "it")
        };
        for (at, part) in left.iter().enumerate() {
            let mut ends: Vec<Place> = Vec::new();
            match part {
                Part::Time => {
                    ends.extend(self.lit(place, "this turn"));
                    ends.extend(self.lit(place, "until end of turn"));
                }
                Part::Free => {
                    ends.extend(self.lit(place, &format!("without paying {whose} {cost}")));
                }
                Part::Flash => {
                    let flash = format!("as though {had} had flash");
                    ends.extend(self.lit(place, &flash));
                    ends.extend(self.lit(place, &format!("and {flash}")));
                    if left.len() == 1 {
                        ends.extend(self.lit(
                            place,
                            ". if you cast a spell this way , you may cast it as though it had flash",
                        ));
                    }
                }
                Part::Besides | Part::Rather => {
                    let rather = *part == Part::Rather;
                    let key = if rather { "rather" } else { "additional" };
                    let tails = if rather {
                        vec![format!("rather than paying {whose} {cost}")]
                    } else {
                        vec![
                            format!("in addition to paying {whose} other costs"),
                            format!("in addition to {whose} other costs"),
                        ]
                    };
                    let Some(on) = self.lit(place, "by") else {
                        continue;
                    };
                    for words in self.cost_words(&permission[key], false) {
                        if let Some(on) = self.lit(&on, &words) {
                            ends.extend(tails.iter().filter_map(|tail| self.lit(&on, tail)));
                        }
                    }
                }
            }
            let mut rest = left.to_vec();
            rest.remove(at);
            for on in ends {
                self.parts(permission, &rest, many, &on, found);
            }
        }
    }

    /// "You may pay {1} rather than pay the mana cost for Rune spells you cast".
    fn any_cast(&self, permission: &Value, once: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let known = ["what", "once", "any_turn", "rather", "any_cast"];
        if Self::fields(permission, &known).is_none() || who(permission, "who") != you() {
            return found;
        }
        let mut kinds = list(permission, "what").to_vec();
        let exile = kinds
            .iter()
            .position(|kind| *kind == json!({ "In": "Exile" }));
        if let Some(at) = exile {
            kinds.remove(at);
        }
        kinds.push(json!("Spell"));
        for on in self.may(&you(), place) {
            for words in self.cost_words(&permission["rather"], true) {
                let words = format!("{words} rather than pay the mana cost for");
                let Some(on) = self.lit(&on, &words) else {
                    continue;
                };
                let spells = if once {
                    self.one_of(&kinds, false, &on)
                } else {
                    self.group(&kinds, true, &on)
                };
                let end = if exile.is_some() {
                    "you cast from exile"
                } else {
                    "you cast"
                };
                found.extend(spells.iter().filter_map(|(on, _)| self.lit(on, end)));
            }
        }
        for on in &mut found {
            on.doer = None;
        }
        found
    }

    /// What the spells get, as a sentence of its own.
    fn riders(&self, permission: &Value, place: &Place) -> Vec<Place> {
        let mut ends = vec![place.clone()];
        for rider in list(permission, "riders") {
            let kinds = list(permission, "what");
            let mut words: Vec<String> = Vec::new();
            if rider == "ExiledInstead" {
                for (spell, grave) in [
                    ("a spell cast this way", "your"),
                    ("a spell cast this way", "a"),
                    ("that spell", "a"),
                    ("that spell", "your"),
                ] {
                    words.push(format!(
                        ". if {spell} would be put into {grave} graveyard , exile it instead"
                    ));
                }
            } else if let Some(kind) = rider["EntersWithCounter"].get("Other") {
                let Some(kind) = kind.as_str() else {
                    return Vec::new();
                };
                let noun = kinds.iter().find_map(|kind| kind.get("Type")?.as_str());
                let noun = noun.map_or_else(|| "permanent".to_owned(), str::to_lowercase);
                let article = if kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
                    "an"
                } else {
                    "a"
                };
                words.push(format!(
                    ". if you cast a spell this way , that {noun} enters with {article} {kind} counter on it"
                ));
            }
            ends = ends
                .iter()
                .flat_map(|on| words.iter().filter_map(|words| self.lit(on, words)))
                .collect();
        }
        ends
    }
}
