//! czb: spells cast while an ability resolves, as one sentence: how many ("a spell", "up to two spells", "any number of
//! spells"), from where ("from among them", "from your hand", "from among cards exiled with ~"), which ones, and what
//! for ("without paying their mana costs", "by paying life equal to its mana value rather than paying its mana cost").

use serde_json::{Value, json};

use super::clx_groups::owner_in;
use super::clx_names::{plain, you};
use super::clx_steps::{known_owner, list, who};
use super::clx_text::{MOVED, Place, Said};
use super::clx_toward::Script;

/// How many spells the clause has to say.
#[derive(Clone, Copy, PartialEq)]
enum Many<'v> {
    /// One.
    One,
    /// Any number.
    Any,
    /// Up to a number.
    Most(&'v Value),
}

/// The zones the owner's words name after "from".
const ZONES: [(&str, &str); 2] = [("Hand", "hand"), ("Graveyard", "graveyard")];

impl Script<'_> {
    /// A `CastFromZone` or a `P160CastWithin` the plainer words of one card cast do not say.
    pub(super) fn casts(&self, kind: &str, body: &Value, place: &Place) -> Vec<Place> {
        let one = kind == "CastFromZone";
        let known: &[&str] = if one {
            &["who", "what", "free", "rather", "spell", "as", "otherwise"]
        } else {
            &["who", "from", "most", "spell", "free", "as"]
        };
        let Some(fields) = Self::fields(body, known) else {
            return Vec::new();
        };
        let (Some(from), caster) = (
            fields.get(if one { "what" } else { "from" }),
            who(body, "who"),
        ) else {
            return Vec::new();
        };
        let many = match fields.get("most") {
            _ if one => Many::One,
            Some(most) => Many::Most(most),
            None => Many::Any,
        };
        let asked = self.may(&caster, place).into_iter().filter(|on| !on.have);
        let mut starts: Vec<Place> = asked.filter_map(|on| self.lit(&on, "cast")).collect();
        // "Cast any number of ...": none is a number too.
        if many == Many::Any {
            starts.extend(self.doing(&caster, "cast", place));
        }
        let mut found = Vec::new();
        for on in starts {
            for (on, name, several) in self.cast_from(body, from, many, &on) {
                for on in self.paid_for(body, from, several, &on) {
                    found.push(Self::are_cast(body, from, &name, several, on));
                }
            }
        }
        self.cast_declined(body, &caster, found)
    }

    /// The spells cast with where they come from, and whether they are several.
    fn cast_from(
        &self,
        body: &Value,
        from: &Value,
        many: Many,
        place: &Place,
    ) -> Vec<(Place, Value, bool)> {
        let new = json!({ "Unnamed": "Cast" });
        let spells = list(body, "spell");
        let mut found = Vec::new();
        let whole = plain(place.still(from).unwrap_or(from));
        if many == Many::One
            && let Some(index) = place.find(whole, false)
            && !place.said[index].many
        {
            // The one card named before, with what the spell has to be after its cost.
            if spells.is_empty() {
                found.extend(
                    self.one_named(whole, index, place)
                        .into_iter()
                        .map(|on| (on, whole.clone(), false)),
                );
            }
            return found;
        }
        let mut heads: Vec<(Place, bool)> = Vec::new();
        let article = |heads: &mut Vec<(Place, bool)>| {
            for words in ["a", "an"] {
                heads.extend(self.lit(place, words).map(|on| (on, false)));
            }
        };
        match many {
            Many::One => article(&mut heads),
            Many::Any => {
                heads.extend(self.lit(place, "any number of").map(|on| (on, true)));
                heads.push((place.clone(), true));
            }
            Many::Most(most) => {
                if *most == json!(1) {
                    article(&mut heads);
                }
                if let Some(on) = self.lit(place, "up to") {
                    let several = *most != json!(1);
                    heads.extend(self.number(most, &on).into_iter().map(|on| (on, several)));
                }
            }
        }
        for (on, several) in heads {
            // "Any number of the copies", "the copies", "up to three of the copies".
            if several && spells.is_empty() {
                let of = match many {
                    Many::Most(_) => self.lit(&on, "of"),
                    _ => Some(on.clone()),
                };
                if let Some(on) = of
                    && place
                        .find(whole, false)
                        .is_some_and(|index| place.said[index].many)
                {
                    found.extend(
                        self.object(whole, &on)
                            .into_iter()
                            .map(|(on, _)| (on, new.clone(), true)),
                    );
                }
                // "Cast any number of cards exiled with ~".
                if let Some(on) = self.lit(&on, "cards") {
                    found.extend(
                        self.held_cards(from, &on)
                            .into_iter()
                            .map(|on| (on, new.clone(), true)),
                    );
                }
            }
            for on in self.spells_out_of(spells, several, Some(from), &on) {
                found.push((on, new.clone(), several));
            }
        }
        found
    }

    /// The one card named before, by a pronoun, its noun or what was done to it.
    fn one_named(&self, name: &Value, index: usize, place: &Place) -> Vec<Place> {
        let mut found = Self::places(self.object(name, place));
        for done in ["exiled", "revealed", "milled", "discarded"] {
            let noun = format!("{done} card");
            if place.said[index].nouns.contains(&noun) && place.alone(index, done) {
                found.extend(
                    self.lit(place, &format!("the {noun}"))
                        .map(|on| on.again(index)),
                );
            }
        }
        Self::few(&mut found);
        found
    }

    /// "Instant or sorcery spell with mana value 3 or less from your hand": every quality once, those said as clauses
    /// before or after where the cards are.
    fn spells_out_of(
        &self,
        spells: &[Value],
        many: bool,
        from: Option<&Value>,
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        if spells.len() > 4 {
            return found;
        }
        for split in 0..3_usize.pow(u32::try_from(spells.len()).unwrap_or(0)) {
            let (mut noun, mut middle, mut late) = (vec![json!("Spell")], Vec::new(), Vec::new());
            let mut left = split;
            for item in spells {
                match left % 3 {
                    0 => noun.push(item.clone()),
                    1 => middle.push(item.clone()),
                    _ => late.push(item.clone()),
                }
                left /= 3;
            }
            if from.is_none() && !late.is_empty() {
                continue;
            }
            for (on, _) in self.group(&noun, many, place) {
                for on in self.spell_clauses(&middle, many, &on) {
                    let ends = match from {
                        Some(from) => self.taken_from(from, &on),
                        None => vec![on],
                    };
                    for on in ends {
                        found.extend(self.spell_clauses(&late, many, &on));
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// The qualities of a spell said as clauses, each once, in any order.
    fn spell_clauses(&self, items: &[Value], many: bool, place: &Place) -> Vec<Place> {
        if items.is_empty() {
            return vec![place.clone()];
        }
        let mut found = Vec::new();
        for (at, item) in items.iter().enumerate() {
            let mut rest = items.to_vec();
            rest.remove(at);
            for on in self.spell_clause(item, many, place) {
                found.extend(self.spell_clauses(&rest, many, &on));
            }
        }
        found
    }

    /// One quality of a spell: "that shares a card type with it", "with lesser mana value" than the last thing named.
    fn spell_clause(&self, item: &Value, many: bool, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(of) = item.get("SharesType") {
            let words = if many {
                "that share a card type with"
            } else {
                "that shares a card type with"
            };
            if let Some(on) = self.lit(place, words) {
                found.extend(Self::places(self.object(of, &on)));
            }
            return found;
        }
        found.extend(self.clause(item, many, place));
        let Some(compare) = item.get("Compare") else {
            return found;
        };
        let than = &compare["to"]["Stat"];
        let words = match compare["op"].as_str() {
            Some("Lt") => "with lesser mana value",
            Some("Le") => "with equal or lesser mana value",
            _ => return found,
        };
        let last = place.said.iter().rev().find(|said| !said.player);
        if compare["stat"] == "ManaValue"
            && Self::fields(than, &["of", "stat"]).is_some()
            && than["stat"] == "ManaValue"
            && last.is_some_and(|said| said.is(&than["of"], true) && !said.many)
        {
            found.extend(self.lit(place, words));
        }
        found
    }

    /// Where the cards are: "from among them", "from your hand", "from among cards you own exiled with ~".
    fn taken_from(&self, from: &Value, place: &Place) -> Vec<Place> {
        let name = plain(from);
        if let Some(index) = place.find(name, false) {
            return self.among_them(name, index, place);
        }
        let Some(on) = self.lit(place, "from") else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for words in ["among cards", "among the cards"] {
            if let Some(on) = self.lit(&on, words) {
                found.extend(self.held_cards(from, &on));
            }
        }
        // A card cast is no land, whether the data says so or not.
        let mut sel = list(from, "Each").to_vec();
        sel.retain(|item| *item != json!({ "Not": { "Type": "Land" } }));
        if let Some(is) = sel.iter().find_map(|item| item.get("Is")).map(plain) {
            let lies = sel.iter().all(|item| {
                let zone = item.get("In").and_then(Value::as_str);
                item.get("Is").is_some()
                    || zone.is_some_and(|zone| place.lies(&sel, zone))
                    || item.get("OwnedBy").is_some_and(|owner| {
                        known_owner(place, is).is_none_or(|known| known == *owner)
                            && place
                                .find(is, false)
                                .is_some_and(|_| known_owner(place, is).is_some())
                    })
            });
            if let Some(index) = place.find(is, false)
                && lies
                && place.said[index].many
            {
                found.extend(self.among_them(is, index, place));
            }
            return found;
        }
        let ([a, b], Some(owner)) = (sel.as_slice(), owner_in(&sel)) else {
            return found;
        };
        let zone = if a.get("OwnedBy").is_some() { b } else { a };
        let any = list(zone, "AnyOf");
        let zones: Vec<&str> = if any.is_empty() {
            vec![zone]
        } else {
            any.iter().collect()
        }
        .into_iter()
        .filter_map(|item| item.get("In").and_then(Value::as_str))
        .collect();
        if zones.len() != any.len().max(1) {
            return found;
        }
        let word = |zone: &str| {
            ZONES
                .iter()
                .find(|(known, _)| *known == zone)
                .map(|(_, word)| *word)
        };
        for on in self.owner(owner, &on) {
            match zones.as_slice() {
                [one] => found.extend(word(one).and_then(|word| self.lit(&on, word))),
                [one, other] => {
                    for (one, other) in [(one, other), (other, one)] {
                        if let (Some(one), Some(other)) = (word(one), word(other)) {
                            found.extend(self.lit(&on, &format!("{one} or {other}")));
                        }
                    }
                }
                _ => {}
            }
        }
        if *owner == you() && zones == ["Hand", "Graveyard", "Exile"] {
            let words = "your hand , from your graveyard , or from among cards you own in exile";
            found.extend(self.lit(&on, words));
        }
        found
    }

    /// "From among them", "from among the nonland cards exiled this way", "from among those cards".
    fn among_them(&self, name: &Value, index: usize, place: &Place) -> Vec<Place> {
        let Some(on) = self.lit(place, "from among") else {
            return Vec::new();
        };
        let said = &place.said[index];
        if !said.many {
            return Vec::new();
        }
        let mut found = Self::places(self.object(name, &on));
        for done in ["exiled", "revealed", "milled"] {
            let noun = format!("{done} card");
            if !said.nouns.contains(&noun) || !place.alone(index, done) {
                continue;
            }
            for words in [
                format!("cards {done} this way"),
                format!("the cards {done} this way"),
                format!("the {done} cards"),
            ] {
                found.extend(self.lit(&on, &words).map(|on| on.again(index)));
            }
        }
        Self::few(&mut found);
        found
    }

    /// Cards the source holds, after "cards": "exiled with ~", "you own exiled with it".
    fn held_cards(&self, from: &Value, place: &Place) -> Vec<Place> {
        let mut rest = list(from, "Each").to_vec();
        let held = [json!({ "ExiledWith": "This" }), json!({ "In": "Exile" })];
        if !held.iter().all(|item| rest.contains(item)) {
            return Vec::new();
        }
        rest.retain(|item| !held.contains(item));
        let on = match rest.as_slice() {
            [] => Some(place.clone()),
            [own] if *own == json!({ "OwnedBy": "You" }) => self.lit(place, "you own"),
            _ => None,
        };
        on.and_then(|on| self.lit(&on, "exiled with"))
            .map_or_else(Vec::new, |on| {
                Self::places(self.object(&json!("This"), &on))
            })
    }

    /// What the spells are cast for: nothing, or something else than the mana cost.
    fn paid_for(&self, body: &Value, from: &Value, many: bool, place: &Place) -> Vec<Place> {
        let free = body.get("free") == Some(&json!(true));
        let Some(rather) = body.get("rather") else {
            if !free {
                return vec![place.clone()];
            }
            let words = if many {
                "without paying their mana costs"
            } else {
                "without paying its mana cost"
            };
            return self.lit(place, words).into_iter().collect();
        };
        if free || many {
            return Vec::new();
        }
        let Some(on) = self.lit(place, "by") else {
            return Vec::new();
        };
        // The card cast is what the amount of its cost is counted of.
        let its = |amount: &Value| {
            let of = &amount["Stat"];
            Self::fields(of, &["of", "stat"]).is_some()
                && of["stat"] == "ManaValue"
                && (of["of"] == "This" || of["of"] == *plain(from))
        };
        let mut paid: Vec<Place> = Vec::new();
        let cost = match rather {
            Value::Array(all) => match all.as_slice() {
                [one] => one,
                _ => return Vec::new(),
            },
            one => one,
        };
        let symbols = cost
            .as_str()
            .or_else(|| cost.get("Mana").and_then(Value::as_str));
        if let Some(symbols) = symbols {
            let words = super::clx_text::words_of(symbols).join(" ");
            paid.extend(self.lit(&on, &format!("paying {words}")));
        } else if *cost == json!({ "Discard": {} }) {
            paid.extend(self.lit(&on, "discarding a card"));
        } else {
            for (key, words) in [
                ("PayLife", "paying life equal to"),
                ("PayEnergy", "paying an amount of {e} equal to"),
            ] {
                if cost.as_object().is_some_and(|all| all.len() == 1)
                    && cost.get(key).is_some_and(its)
                    && let Some(on) = self.lit(&on, words)
                {
                    for value in [
                        "its mana value",
                        "the spell 's mana value",
                        "that spell 's mana value",
                    ] {
                        paid.extend(self.lit(&on, value));
                    }
                }
            }
        }
        paid.into_iter()
            .filter_map(|on| self.lit(&on, "rather than paying its mana cost"))
            .collect()
    }

    /// The place with the spells cast named, and the cards they were among fewer.
    fn are_cast(body: &Value, from: &Value, name: &Value, many: bool, mut place: Place) -> Place {
        if !many {
            if name.get("Unnamed").is_some() {
                let taken = plain(place.still(from).unwrap_or(from)).clone();
                place.leave(&taken, MOVED);
                place = place.saying(Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns: vec!["card".to_owned()],
                    many: false,
                    player: false,
                });
            }
            return Self::is_cast(body, name, place);
        }
        let taken = list(from, "Each")
            .iter()
            .find_map(|item| item.get("Is"))
            .map_or_else(|| plain(from).clone(), |is| plain(is).clone());
        place.leave(&taken, MOVED);
        let now = body
            .get("as")
            .map_or_else(|| name.clone(), |name| json!({ "Bound": name }));
        place = place.saying(Said {
            now: vec![now],
            was: Vec::new(),
            nouns: vec!["spell".to_owned(), "cast spell".to_owned()],
            many: true,
            player: false,
        });
        place.did.extend(body["as"].as_str().map(str::to_owned));
        place.did.push("done".to_owned());
        place.did.push("may".to_owned());
        place.closed = true;
        place.doer = None;
        place
    }

    /// A step done with each card the source holds, of which there is one: "the exiled card".
    pub(super) fn with_the_held(&self, body: &Value, place: &Place) -> Vec<Place> {
        if Self::fields(body, &["over", "as", "effects"]).is_none() {
            return Vec::new();
        }
        let held = super::czb_held::is_held(&body["over"]);
        if !held {
            return Vec::new();
        }
        let name = json!({ "Bound": body["as"] });
        let mut on = place.clone();
        // Not "it": the clause has to say which card it is once.
        on.said.insert(
            0,
            Said {
                now: vec![name],
                was: Vec::new(),
                nouns: vec!["exiled card".to_owned()],
                many: false,
                player: false,
            },
        );
        self.steps(list(body, "effects"), &on)
    }
}
