//! clx: a group of objects in the words of a clause. Each quality of the data is one adjective, noun or clause after the
//! noun, in whatever order the print has them; a group is written only when every quality is said once and nothing else is.

use serde_json::{Value, json};

use super::clx_names::{many as plural, plain};
use super::clx_text::Place;
use super::clx_toward::Script;

/// The card types and what more than one is called.
const TYPES: [(&str, &str); 9] = [
    ("Artifact", "artifact"),
    ("Creature", "creature"),
    ("Enchantment", "enchantment"),
    ("Land", "land"),
    ("Planeswalker", "planeswalker"),
    ("Battle", "battle"),
    ("Instant", "instant"),
    ("Sorcery", "sorcery"),
    ("Kindred", "kindred"),
];

/// The most places a group is followed to.
const MOST: usize = 24;

/// The word of a card type.
fn type_word(item: &Value) -> Option<&'static str> {
    let name = item.get("Type")?.as_str()?;
    TYPES
        .iter()
        .find(|(kind, _)| *kind == name)
        .map(|(_, word)| *word)
}

/// The members of a union of qualities, each as one quality.
fn members(item: &Value) -> Option<&Vec<Value>> {
    item.get("AnyOf")?.as_array()
}

/// Whether the union is that of every permanent type.
fn is_permanent(item: &Value) -> bool {
    members(item).is_some_and(|all| {
        let mut words: Vec<&str> = all.iter().filter_map(type_word).collect();
        words.sort_unstable();
        words.dedup();
        all.len() == 6
            && words
                == [
                    "artifact",
                    "battle",
                    "creature",
                    "enchantment",
                    "land",
                    "planeswalker",
                ]
    })
}

/// The adjective of a quality.
fn adjectives(item: &Value) -> Vec<String> {
    let worded = super::czc_words::adjectives(item);
    if !worded.is_empty() {
        return worded;
    }
    if let Some(word) = item.as_str() {
        return match word {
            "Other" => vec!["other".into()],
            "Tapped" => vec!["tapped".into()],
            "Untapped" => vec!["untapped".into()],
            "Attacking" => vec!["attacking".into()],
            "Blocking" => vec!["blocking".into()],
            "Unblocked" => vec!["unblocked".into()],
            "Blocked" => vec!["blocked".into()],
            "Colorless" => vec!["colorless".into()],
            "FaceDown" => vec!["face-down".into()],
            "Modified" => vec!["modified".into()],
            "Suspected" => vec!["suspected".into()],
            "Goaded" => vec!["goaded".into()],
            _ => Vec::new(),
        };
    }
    let lower = |key: &str| {
        item.get(key)
            .and_then(Value::as_str)
            .map(|word| vec![word.to_lowercase()])
    };
    if let Some(found) = lower("Supertype").or_else(|| lower("Color")) {
        return found;
    }
    if let Some(held) = item.get("HasAttached").and_then(Value::as_array)
        && let [kind] = held.as_slice()
    {
        return match kind.get("Subtype").and_then(Value::as_str) {
            Some("Aura") => vec!["enchanted".into()],
            Some("Equipment") => vec!["equipped".into()],
            _ => Vec::new(),
        };
    }
    if let Some("historic") = members(item).and_then(|parts| super::clz_facts::kind_word(parts)) {
        return vec!["historic".into()];
    }
    if let Some(parts) = members(item) {
        let words: Vec<String> = parts
            .iter()
            .filter(|part| part.get("Color").is_some() || part.is_string())
            .flat_map(adjectives)
            .collect();
        if let [a, b] = words.as_slice()
            && parts.len() == 2
        {
            return vec![format!("{a} or {b}"), format!("{b} or {a}")];
        }
        return Vec::new();
    }
    let Some(not) = item.get("Not") else {
        return Vec::new();
    };
    if not == "Token" {
        return vec!["nontoken".into()];
    }
    if let Some(word) = type_word(not) {
        return vec![format!("non{word}")];
    }
    for key in ["Supertype", "Color"] {
        if let Some(word) = not.get(key).and_then(Value::as_str) {
            return vec![format!("non{}", word.to_lowercase())];
        }
    }
    if let Some(word) = not.get("Subtype").and_then(Value::as_str) {
        return vec![format!("non-{}", word.to_lowercase())];
    }
    Vec::new()
}

impl Script<'_> {
    /// The places after a group's words from its adjectives on, with the nouns "that" may take for one of it.
    pub(super) fn group(
        &self,
        sel: &[Value],
        many: bool,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        let mut found = self.by_qualities(sel, many, place);
        for (on, nouns) in self.worded_group(sel, many, place) {
            if !found.iter().any(|(known, _)| known.at == on.at) {
                found.push((on, nouns));
            }
        }
        found
    }

    /// The places after a group in words of its qualities.
    fn by_qualities(&self, sel: &[Value], many: bool, place: &Place) -> Vec<(Place, Vec<String>)> {
        let fallen = self.fallen(sel, many, place);
        if !fallen.is_empty() {
            return fallen;
        }
        let abilities = self.abilities_of(sel, many, place);
        if !abilities.is_empty() {
            return abilities;
        }
        let mut items: Vec<Value> = Vec::new();
        for item in sel {
            // "Not (not A or not B)" is A and B.
            let both = item
                .get("Not")
                .and_then(members)
                .and_then(|all| all.iter().map(|part| part.get("Not").cloned()).collect());
            match both {
                Some(parts) => {
                    let parts: Vec<Value> = parts;
                    items.extend(parts);
                }
                None => match super::clz_together::crossed(item) {
                    Some(two) => items.extend(two),
                    None => items.push(item.clone()),
                },
            }
        }
        // "From among the milled cards": where the cards lie by now is no word of its own.
        let pile = items.iter().any(|item| {
            item.get("Is")
                .is_some_and(|name| place.find(plain(name), false).is_some())
        });
        if pile {
            let lies = |item: &Value| {
                let zone = item.get("In").and_then(Value::as_str);
                zone.is_some_and(|zone| place.lies(&items, zone))
            };
            let anywhere = [
                "Battlefield",
                "Hand",
                "Library",
                "Graveyard",
                "Exile",
                "Stack",
            ];
            let fits = items.iter().any(|item| {
                lies(item)
                    || members(item).is_some_and(|all| {
                        let zones: Vec<&str> = all
                            .iter()
                            .filter_map(|part| part.get("In").and_then(Value::as_str))
                            .collect();
                        zones.len() == all.len()
                            && (zones == anywhere
                                || (zones == ["Graveyard", "Exile"] && all.iter().any(lies)))
                    })
            });
            if !fits {
                return Vec::new();
            }
            items.retain(|item| {
                item.get("In").is_none()
                    && !members(item)
                        .is_some_and(|all| all.iter().all(|part| part.get("In").is_some()))
            });
            // Whose cards they are goes unsaid only when they are that player's.
            let owners: Vec<&Value> = items
                .iter()
                .filter_map(|item| item.get("Is"))
                .filter_map(|name| place.owners.iter().find(|(known, _)| known == plain(name)))
                .map(|(_, owner)| owner)
                .collect();
            if items
                .iter()
                .filter_map(|item| item.get("OwnedBy"))
                .any(|owner| owners != [owner])
            {
                return Vec::new();
            }
            items.retain(|item| item.get("OwnedBy").is_none());
            items.push(json!({ "In": "Pile" }));
        }
        let zone_at = items.iter().position(|item| item.get("In").is_some());
        let either_zone = items.iter().position(hand_or_graveyard);
        let zone = match (zone_at, either_zone) {
            (Some(at), _) => items.remove(at)["In"].clone(),
            (None, Some(at)) => {
                items.remove(at);
                json!(BOTH)
            }
            (None, None) => json!("Battlefield"),
        };
        // "Cards exiled with ~" lie in exile.
        let with = items.iter().any(|item| item.get("ExiledWith").is_some());
        let zone = if with && zone == "Exile" {
            json!("Pile")
        } else {
            zone
        };
        let mut found = Vec::new();
        self.adjective(&items, &zone, many, place, &mut found);
        found.truncate(MOST);
        self.on_the_battlefield(sel, &zone, &mut found);
        found
    }

    /// Takes the adjectives in any order, then the noun.
    fn adjective(
        &self,
        items: &[Value],
        zone: &Value,
        many: bool,
        place: &Place,
        found: &mut Vec<(Place, Vec<String>)>,
    ) {
        if found.len() >= MOST || !self.work() {
            return;
        }
        self.noun(items, zone, many, place, found);
        for (at, item) in items.iter().enumerate() {
            for word in Self::said_adjectives(item, place) {
                let Some(on) = self.lit(place, &word) else {
                    continue;
                };
                let on = self.lit(&on, ",").unwrap_or(on);
                let mut rest = items.to_vec();
                rest.remove(at);
                self.adjective(&rest, zone, many, &on, found);
            }
            // "A blue, black, or red spell".
            let colors: Option<Vec<String>> = members(item).and_then(|parts| {
                let color = |part: &Value| Some(part.get("Color")?.as_str()?.to_lowercase());
                parts.iter().map(color).collect()
            });
            if let Some(colors) = colors.filter(|colors| colors.len() > 2) {
                let mut rest = items.to_vec();
                rest.remove(at);
                for (on, ()) in self.listed(&colors, false, place) {
                    self.adjective(&rest, zone, many, &on, found);
                }
            }
        }
    }

    /// The adjectives of a quality at this place: after a target was named, "other" is other than it and not than the card.
    fn said_adjectives(item: &Value, place: &Place) -> Vec<String> {
        let than = item.get("Not").and_then(|not| not.get("Is"));
        let last = place.said.iter().rev().find(|said| !said.player);
        let of_card = last.is_none_or(|said| said.is(&json!("This"), false));
        match than {
            Some(name) => {
                let named = last.is_some_and(|said| said.is(plain(name), false));
                if named && !of_card {
                    vec!["other".to_owned()]
                } else {
                    Vec::new()
                }
            }
            None if item == "Other" && !of_card => Vec::new(),
            None => adjectives(item),
        }
    }

    /// A quality said alone: "tapped", "red".
    pub(super) fn adjective_alone(&self, item: &Value, place: &Place) -> Vec<Place> {
        adjectives(item)
            .iter()
            .filter_map(|word| self.lit(place, word))
            .collect()
    }

    /// The noun of the group: its types and subtypes, then "card", "spell" or "token".
    fn noun(
        &self,
        items: &[Value],
        zone: &Value,
        many: bool,
        place: &Place,
        found: &mut Vec<(Place, Vec<String>)>,
    ) {
        let spell = items.iter().any(|item| item == "Spell") || zone == "Stack";
        let token = items.iter().any(|item| item == "Token");
        let card = !spell && zone != "Battlefield";
        let (kinds, rest): (Vec<Value>, Vec<Value>) = items.iter().cloned().partition(|item| {
            item.get("Type").is_some()
                || item.get("Subtype").is_some()
                || item == "Commander"
                || members(item).is_some_and(|all| {
                    all.iter()
                        .all(|part| part.get("Type").is_some() || part.get("Subtype").is_some())
                })
        });
        let mut rest = rest;
        rest.retain(|item| !(item == "Spell" || item == "Token"));
        let with = items.iter().any(|item| item.get("ExiledWith").is_some());
        if zone == "Pile" && !kinds.is_empty() && !with {
            // "Islands tapped this way", "creatures sacrificed this way".
            self.noun(items, &json!("Table"), many, place, found);
        }
        if zone == "Pile" && kinds.is_empty() && !with {
            // "For each creature tapped this way": the noun they were named by.
            let of = items.iter().find_map(|item| item.get("Is"));
            let at = of.and_then(|of| place.find(plain(of), false));
            let nouns = at.map(|at| place.said[at].nouns.clone());
            for noun in nouns.unwrap_or_default() {
                let word = if many { plural(&noun) } else { noun.clone() };
                for on in self
                    .lit(place, &word)
                    .into_iter()
                    .filter(|_| !noun.contains(' '))
                {
                    for on in self.after_noun(&rest_of(items), &json!("Table"), many, &on) {
                        found.push((on, vec![noun.clone()]));
                    }
                }
            }
        }
        let card = card && zone != "Table";
        let ending = if spell {
            Some("spell")
        } else if card {
            Some("card")
        } else if token {
            Some("token")
        } else {
            None
        };
        let several = |word: &str| {
            if many { plural(word) } else { word.to_owned() }
        };
        // The words of the kinds in the order the clause has them, the last in the plural when nothing follows it.
        let mut heads: Vec<(Place, Vec<String>)> = Vec::new();
        self.kinds(
            &kinds,
            ending.is_none() && many,
            place,
            Vec::new(),
            &mut heads,
        );
        if kinds.is_empty() {
            heads = vec![(place.clone(), Vec::new())];
            if ending.is_none() {
                heads = self
                    .lit(place, &several("permanent"))
                    .map(|on| (on, vec!["permanent".to_owned()]))
                    .into_iter()
                    .collect();
            }
        }
        for (on, mut nouns) in heads {
            nouns.push(ending.unwrap_or("permanent").to_owned());
            let on = match ending {
                Some(word) => self.lit(&on, &several(word)),
                None => Some(on),
            };
            let Some(on) = on else {
                continue;
            };
            nouns.dedup();
            for on in self.after_noun(&rest, zone, many, &on) {
                if found.len() < MOST {
                    found.push((on, nouns.clone()));
                }
            }
        }
    }

    /// The types and subtypes, each once.
    fn kinds(
        &self,
        kinds: &[Value],
        many: bool,
        place: &Place,
        nouns: Vec<String>,
        found: &mut Vec<(Place, Vec<String>)>,
    ) {
        if kinds.is_empty() {
            if !nouns.is_empty() {
                found.push((place.clone(), nouns));
            }
            return;
        }
        for (at, kind) in kinds.iter().enumerate() {
            let mut rest = kinds.to_vec();
            rest.remove(at);
            let many = many && rest.is_empty();
            let several = |word: &str| {
                if many { plural(word) } else { word.to_owned() }
            };
            if is_permanent(kind) {
                if let Some(on) = self.lit(place, &several("permanent")) {
                    let mut nouns = nouns.clone();
                    nouns.push("permanent".into());
                    self.kinds(&rest, many, &on, nouns, found);
                }
                continue;
            }
            if let Some(parts) = members(kind)
                && let Some(word) = super::clz_facts::kind_word(parts)
            {
                if let Some(on) = self.lit(place, &several(word)) {
                    let mut nouns = nouns.clone();
                    nouns.push(word.to_owned());
                    self.kinds(&rest, many, &on, nouns, found);
                }
                continue;
            }
            if let Some(parts) = members(kind) {
                let words: Option<Vec<String>> = parts
                    .iter()
                    .map(|part| {
                        type_word(part).map(str::to_owned).or_else(|| {
                            part.get("Subtype")
                                .and_then(Value::as_str)
                                .map(str::to_lowercase)
                        })
                    })
                    .collect();
                if let Some(words) = words {
                    for (on, ()) in self.listed(&words, many, place) {
                        let mut nouns = nouns.clone();
                        nouns.push(String::from("permanent"));
                        nouns.extend(words.iter().cloned());
                        self.kinds(&rest, many, &on, nouns, found);
                    }
                }
                continue;
            }
            let word = if kind == "Commander" {
                "commander".to_owned()
            } else if let Some(word) = type_word(kind) {
                word.to_owned()
            } else if let Some(word) = kind.get("Subtype").and_then(Value::as_str) {
                word.to_lowercase()
            } else {
                continue;
            };
            if let Some(on) = self.lit(place, &several(&word)) {
                let mut nouns = nouns.clone();
                nouns.push(word);
                self.kinds(&rest, many, &on, nouns, found);
            }
        }
    }

    /// "Artifact, creature, or enchantment" with the parts in the order the clause has them, each once.
    pub(super) fn listed(&self, words: &[String], many: bool, place: &Place) -> Vec<(Place, ())> {
        fn go(
            script: &Script<'_>,
            left: &[String],
            many: bool,
            place: &Place,
            total: usize,
            out: &mut Vec<(Place, ())>,
        ) {
            let taken = total - left.len();
            if left.is_empty() {
                out.push((place.clone(), ()));
                return;
            }
            let joints: &[&str] = match (taken, left.len()) {
                (0, _) => &[""],
                (_, 1) if total == 2 && many => &["or", "and/or", "and"],
                (_, 1) if total == 2 => &["or", "or a", "or an", "and/or"],
                (_, 1) if many => &[", or", ", and/or", ", and"],
                (_, 1) => &[", or", ", and/or"],
                _ => &[","],
            };
            for joint in joints {
                let Some(on) = script.lit(place, joint) else {
                    continue;
                };
                for (at, word) in left.iter().enumerate() {
                    let word = if many { plural(word) } else { word.clone() };
                    if let Some(on) = script.lit(&on, &word) {
                        let mut rest = left.to_vec();
                        rest.remove(at);
                        go(script, &rest, many, &on, total, out);
                    }
                }
            }
        }
        let mut out = Vec::new();
        go(self, words, many, place, words.len(), &mut out);
        out
    }

    /// The clauses after the noun, in any order.
    fn after_noun(&self, items: &[Value], zone: &Value, many: bool, place: &Place) -> Vec<Place> {
        if !self.work() {
            return Vec::new();
        }
        let owner = items.iter().find_map(|item| item.get("OwnedBy"));
        let mut found = Vec::new();
        // The zone and its owner are one phrase.
        if zone != "Battlefield" && zone != "Stack" && zone != "Pile" && zone != "Table" {
            let Some(word) = zone.as_str().map(str::to_lowercase) else {
                return found;
            };
            let rest: Vec<Value> = items
                .iter()
                .filter(|item| item.get("OwnedBy").is_none())
                .cloned()
                .collect();
            let mut zones = Vec::new();
            let words: Vec<&str> = if zone == BOTH && many {
                vec![
                    "hand or graveyard",
                    "graveyard or hand",
                    "hand and/or graveyard",
                    "hand and graveyard",
                    "graveyard and hand",
                ]
            } else if zone == BOTH {
                vec![
                    "hand or graveyard",
                    "graveyard or hand",
                    "hand and/or graveyard",
                ]
            } else {
                vec![&word]
            };
            // Another quality may stand before the zone: "creature card with flying from your graveyard".
            for (at, item) in rest.iter().enumerate() {
                let mut left = rest.clone();
                left.remove(at);
                left.extend(owner.map(|owner| json!({ "OwnedBy": owner })));
                for on in self.clause(item, many, place) {
                    found.extend(self.after_noun(&left, zone, many, &on));
                }
            }
            if word == "exile"
                && let Some(owner) = owner
            {
                for on in self.clause(&json!({ "OwnedBy": owner }), many, place) {
                    found.extend(self.after_noun(&rest, zone, many, &on));
                }
                return found;
            }
            let random = self.lit(place, "at random");
            for (start, head) in [
                (Some(place), "from"),
                (Some(place), "in"),
                (random.as_ref(), "from"),
            ] {
                let Some(on) = start.and_then(|start| self.lit(start, head)) else {
                    continue;
                };
                match owner {
                    Some(owner) if word != "exile" => {
                        for on in self.owner(owner, &on) {
                            zones.extend(words.iter().filter_map(|word| self.lit(&on, word)));
                        }
                        if owner == "Opponents" {
                            zones.extend(self.lit(&on, &format!("an opponent 's {word}")));
                            if zone == BOTH && many {
                                zones.extend(self.lit(&on, "all opponents ' hands and graveyards"));
                            }
                        }
                    }
                    None if word == "graveyard" => {
                        zones.extend(self.lit(&on, "a graveyard"));
                        zones.extend(self.lit(&on, "graveyards"));
                        zones.extend(self.lit(&on, "all graveyards"));
                    }
                    None if word == "exile" => zones.extend(self.lit(&on, "exile")),
                    _ => {}
                }
            }
            for on in zones {
                found.extend(self.clauses(&rest, many, &on));
            }
            return found;
        }
        self.clauses(items, many, place)
    }

    /// The clauses of the items, each once, in any order.
    pub(super) fn clauses(&self, items: &[Value], many: bool, place: &Place) -> Vec<Place> {
        if items.is_empty() {
            return vec![place.clone()];
        }
        if !self.work() {
            return Vec::new();
        }
        let mut found = Vec::new();
        if let Some((words, rest)) = super::czh_sizes::base_size(items)
            && let Some(on) = self.lit(place, &words)
        {
            found.extend(self.clauses(&rest, many, &on));
        }
        for (at, item) in items.iter().enumerate() {
            let mut rest = items.to_vec();
            rest.remove(at);
            for on in self.clause(item, many, place) {
                found.extend(self.clauses(&rest, many, &on));
            }
        }
        found
    }

    /// One quality as a clause after the noun.
    #[allow(clippy::too_many_lines)]
    pub(super) fn clause(&self, item: &Value, many: bool, place: &Place) -> Vec<Place> {
        let lits = |all: &[&str]| -> Vec<Place> {
            all.iter()
                .filter_map(|words| self.lit(place, words))
                .collect()
        };
        let that = if many { "that are" } else { "that's" };
        let worded = self.worded(if many { "clauses" } else { "clause" }, item, place);
        if !worded.is_empty() {
            return worded;
        }
        if let Some(word) = item.as_str() {
            return match word {
                "Other" => lits(&["other than ~"]),
                "EnteredThisTurn" => lits(&["that entered this turn"]),
                "AttackedThisTurn" => lits(&["that attacked this turn"]),
                "DamagedThisTurn" => lits(&[
                    "that was dealt damage this turn",
                    "that has been dealt damage this turn",
                    "dealt damage this turn",
                ]),
                "Attacking" | "Blocking" | "Tapped" | "Untapped" => {
                    lits(&[&format!("{that} {}", word.to_lowercase())])
                }
                "HasAdventure" if many => lits(&["that have an adventure"]),
                "HasAdventure" => lits(&["that has an adventure"]),
                "XInCost" => lits(&["with {x} in its mana cost"]),
                "HasAnyCounter" => lits(&[
                    "with a counter on it",
                    "with counters on it",
                    "with one or more counters on it",
                    "with counters on them",
                    "with one or more counters on them",
                ]),
                "ChosenSubtype" => lits(&["of the chosen type"]),
                "ChosenColor" => lits(&["of the chosen color"]),
                _ => Vec::new(),
            };
        }
        if let Some(who) = item.get("ControlledBy") {
            if who == "You" {
                return lits(&["you control"]);
            }
            if who == "Opponents" {
                return lits(&["an opponent controls", "your opponents control"]);
            }
            return self.does(who, "control", place);
        }
        if let Some(who) = item.get("OwnedBy") {
            if who == "You" {
                return lits(&["you own"]);
            }
            let mut found = self.does(who, "own", place);
            found.extend(self.owned_by(item, place));
            return found;
        }
        if let Some(zone) = item.get("ArrivedFrom").and_then(Value::as_str) {
            return self.put_there(zone, many, place);
        }
        if let Some(keyword) = item.get("HasKeyword") {
            return self.with(place, &self.keyword(keyword));
        }
        if let Some(name) = item.get("HasKeywordNamed").and_then(Value::as_str) {
            let word = name.to_lowercase();
            // "A kicker ability" is multikicker too.
            if word == "kicker" {
                return lits(&["with kicker"]);
            }
            return lits(&[
                &format!("with {word}"),
                &format!("with a {word} ability"),
                &format!("with an {word} ability"),
            ]);
        }
        if let Some(kind) = item.get("Not").and_then(|not| not.get("HasCounter")) {
            let kind = counter(kind);
            return ["a", "an"]
                .iter()
                .flat_map(|a| {
                    lits(&[
                        &format!("without {a} {kind} counter on it"),
                        &format!("that doesn't have {a} {kind} counter on it"),
                    ])
                })
                .collect();
        }
        if let Some(kind) = item.get("HasCounter") {
            let kind = counter(kind);
            let kind = kind.as_str();
            return ["a", "an"]
                .iter()
                .flat_map(|a| {
                    lits(&[
                        &format!("with {a} {kind} counter on it"),
                        &format!("with {a} {kind} counter on them"),
                    ])
                })
                .chain(lits(&[&format!("with {kind} counters on them")]))
                .collect();
        }
        if let Some(name) = item.get("Named").and_then(Value::as_str) {
            let words = super::clx_text::words_of(name).join(" ");
            return lits(&[&format!("named {words}")]);
        }
        if let Some(compare) = item.get("Compare") {
            return self.compared(compare, place);
        }
        if let Some(found) = self.like_the_held(item, many, place) {
            return found;
        }
        if let Some(found) = self.more_clauses(item, many, place) {
            return found;
        }
        if let Some(name) = item.get("ChosenAs").and_then(Value::as_str) {
            return self.of_the_chosen(name, place);
        }
        if let Some(of) = item.get("SharesName") {
            return self
                .lit(place, "with the same name as")
                .map_or_else(Vec::new, |on| Self::places(self.object(of, &on)));
        }
        if let Some(of) = item.get("AttachedTo") {
            return self.lit(place, "attached to").map_or_else(Vec::new, |on| {
                let mut found = Self::places(self.object(of, &on));
                // "Aura attached to a land".
                if let Some(sel) = of.get("Each").and_then(Value::as_array).filter(|_| !many) {
                    found.extend(self.one_of(sel, false, &on).into_iter().map(|(on, _)| on));
                }
                found
            });
        }
        for (key, word) in [("Blocks", "blocking"), ("BlockedBy", "blocked by")] {
            if let Some(of) = item.get(key) {
                return self
                    .lit(place, word)
                    .map_or_else(Vec::new, |on| Self::places(self.object(of, &on)));
            }
        }
        // "Blocking or blocked by ~": the same creature both ways.
        if let Some([a, b]) = item
            .get("AnyOf")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            let basic = [
                json!({ "Not": { "Supertype": "Basic" } }),
                json!({ "Not": { "Type": "Land" } }),
            ];
            if basic.contains(a) && basic.contains(b) && a != b {
                let kinds = lits(&["other than a basic land card"]);
                return if many { Vec::new() } else { kinds };
            }
            for (one, other) in [(a, b), (b, a)] {
                if let (Some(of), Some(by)) = (one.get("Blocks"), other.get("BlockedBy"))
                    && of == by
                    && let Some(on) = self.lit(place, "blocking or blocked by")
                {
                    return Self::places(self.object(of, &on));
                }
            }
        }
        if let Some(who) = item.get("AttackingPlayer") {
            return self.attacking_whom(who, place);
        }
        if let Some(of) = item.get("ExiledWith") {
            return self
                .lit(place, "exiled with")
                .map_or_else(Vec::new, |on| Self::places(self.object(of, &on)));
        }
        if let Some(of) = item.get("Is") {
            return self.among(of, place);
        }
        if let Some(greatest) = item.get("GreatestAmong") {
            return self.greatest(greatest, place);
        }
        if item.get("Color").is_some() || members(item).is_some() {
            return adjectives(item)
                .iter()
                .filter_map(|word| self.lit(place, &format!("{that} {word}")))
                .collect();
        }
        let Some(not) = item.get("Not") else {
            return Vec::new();
        };
        if let Some(who) = not.get("ControlledBy") {
            if who == "You" {
                return lits(&["you don't control"]);
            }
            return self.does(who, "don't control", place);
        }
        if let Some(who) = not.get("OwnedBy") {
            if who == "You" {
                return lits(&["you don't own"]);
            }
            return self.does(who, "don't own", place);
        }
        if let Some(keyword) = not.get("HasKeyword") {
            let words = self.keyword(keyword);
            return words
                .iter()
                .filter_map(|word| self.lit(place, &format!("without {word}")))
                .collect();
        }
        if let Some(of) = not.get("Is") {
            return self
                .lit(place, "other than")
                .map_or_else(Vec::new, |on| Self::places(self.object(of, &on)));
        }
        Vec::new()
    }

    /// "They control", "that player controls".
    fn does(&self, who: &Value, verb: &str, place: &Place) -> Vec<Place> {
        let third = match verb.strip_prefix("don't ") {
            Some(verb) => format!("doesn't {verb}"),
            None => format!("{verb}s"),
        };
        self.player(who, place)
            .into_iter()
            .filter_map(|(on, bare)| self.lit(&on, if bare { verb } else { &third }))
            .collect()
    }

    /// "With flying".
    fn with(&self, place: &Place, words: &[String]) -> Vec<Place> {
        words
            .iter()
            .filter_map(|word| self.lit(place, &format!("with {word}")))
            .collect()
    }

    /// "From among them", "exiled this way": of the cards a step before named.
    fn among(&self, of: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(index) = place.find(plain(of), false)
            && !place.said[index].player
        {
            for words in [
                "from among cards milled this way",
                "from among the cards milled this way",
                "from among cards revealed this way",
                "from among the cards revealed this way",
                "from among cards exiled this way",
                "milled this way",
                "revealed this way",
                "exiled this way",
                "discarded this way",
                "sacrificed this way",
                "destroyed this way",
                "tapped this way",
                "drawn this way",
            ] {
                let done = words.trim_end_matches(" this way");
                let done = done.rsplit(' ').next().unwrap_or_default();
                let noun = format!("{done} card");
                if place.said[index].nouns.contains(&noun)
                    && place.alone(index, done)
                    && let Some(on) = self.lit(place, words)
                {
                    found.push(on);
                }
            }
            for head in ["from among", "of"] {
                if let Some(on) = self.lit(place, head) {
                    found.extend(Self::places(self.object(of, &on)));
                }
            }
        }
        found
    }

    /// "With the greatest power among creatures you control".
    fn greatest(&self, greatest: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(greatest, &["stat", "group"]) else {
            return Vec::new();
        };
        let (Some(stat), Some(group)) = (
            fields.get("stat").and_then(stat_word),
            fields.get("group").and_then(Value::as_array),
        ) else {
            return Vec::new();
        };
        let Some(on) = self.lit(place, &format!("with the greatest {stat} among")) else {
            return Vec::new();
        };
        // "Among creatures target opponent controls": whose they are belongs to the group.
        let free = !group.iter().any(|item| item.get("ControlledBy").is_some());
        self.group(group, true, &on)
            .into_iter()
            .map(|(on, _)| on)
            .filter(|on| !(free && self.controls_next(on)))
            .collect()
    }

    /// Whether the words from here on say who controls what was just named.
    fn controls_next(&self, place: &Place) -> bool {
        self.words[place.at..]
            .iter()
            .take_while(|word| ![".", ",", ";", ":"].contains(&word.as_str()))
            .take(4)
            .any(|word| word.starts_with("control"))
    }

    /// "With power 2 or less", "with mana value less than or equal to ...".
    fn compared(&self, compare: &Value, place: &Place) -> Vec<Place> {
        let Some(fields) = Self::fields(compare, &["stat", "op", "to"]) else {
            return Vec::new();
        };
        let Some(stat) = fields.get("stat").and_then(stat_word) else {
            return Vec::new();
        };
        let heads = [format!("with {stat}"), format!("{} {stat} is", "whose")];
        heads
            .iter()
            .find_map(|head| self.lit(place, head))
            .map_or_else(Vec::new, |on| self.compares(compare, &on))
    }

    /// "2 or less", "less than or equal to ..." after the characteristic.
    pub(super) fn compares(&self, compare: &Value, on: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let (Some(op), Some(to)) = (compare.get("op").and_then(Value::as_str), compare.get("to"))
        else {
            return found;
        };
        let tail = match op {
            "Le" => Some("or less"),
            "Ge" => Some("or greater"),
            "Eq" => Some(""),
            _ => None,
        };
        if let Some(tail) = tail {
            for on in self.number(to, on) {
                found.extend(self.lit(&on, tail));
            }
        }
        let head = match op {
            "Le" => "less than or equal to",
            "Lt" => "less than",
            "Ge" => "greater than or equal to",
            "Gt" => "greater than",
            "Eq" => "equal to",
            _ => return found,
        };
        if let Some(on) = self.lit(on, head) {
            found.extend(self.amount(to, &on));
        }
        found
    }

    /// The places alone.
    pub(super) fn places(found: Vec<(Place, bool)>) -> Vec<Place> {
        found.into_iter().map(|(place, _)| place).collect()
    }
}

/// The qualities that are no part of the noun.
fn rest_of(items: &[Value]) -> Vec<Value> {
    let mut rest = items.to_vec();
    rest.retain(|item| !(item == "Spell" || item == "Token"));
    rest
}

/// The two zones "from your hand or graveyard" names, as one.
const BOTH: &str = "Hand or Graveyard";

/// Whether a quality is to lie in a hand or a graveyard.
fn hand_or_graveyard(item: &Value) -> bool {
    let zones = super::clx_steps::list(item, "AnyOf");
    zones.len() == 2
        && ["Hand", "Graveyard"]
            .iter()
            .all(|zone| zones.contains(&json!({ "In": zone })))
}

/// Who owns the cards of a selector.
pub(super) fn owner_in(sel: &[Value]) -> Option<&Value> {
    sel.iter().find_map(|item| item.get("OwnedBy"))
}

/// The word of a characteristic.
pub(super) fn stat_word(stat: &Value) -> Option<&'static str> {
    Some(match stat.as_str()? {
        "Power" => "power",
        "Toughness" => "toughness",
        "ManaValue" => "mana value",
        "Loyalty" => "loyalty",
        "BasePower" => "base power",
        "BaseToughness" => "base toughness",
        _ => return None,
    })
}

/// The word of a kind of counter.
pub(super) fn counter(kind: &Value) -> String {
    kind.as_str()
        .or_else(|| kind.get("Other").and_then(Value::as_str))
        .unwrap_or("?")
        .to_lowercase()
}
