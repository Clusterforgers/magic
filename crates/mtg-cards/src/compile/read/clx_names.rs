//! clx: how a clause names an object or a player the data names: "~", "enchanted creature", a target or a choice at its
//! first place, "it", "that creature", "its controller" and "that player" after. A pronoun is written only for the last
//! thing named that it can stand for.

use serde_json::{Value, json};

use super::clx_groups::owner_in;
use super::clx_steps::list;
use super::clx_text::{LEFT, Owed, Place, Said};
use super::clx_toward::Script;

/// The words for what an Aura or an Equipment is attached to.
const ATTACHED: [&str; 13] = [
    "enchanted creature",
    "equipped creature",
    "enchanted permanent",
    "enchanted land",
    "enchanted artifact",
    "enchanted enchantment",
    "enchanted planeswalker",
    "fortified land",
    "enchanted plains",
    "enchanted island",
    "enchanted swamp",
    "enchanted mountain",
    "enchanted forest",
];

/// "You" as the data writes it.
pub(super) fn you() -> Value {
    json!("You")
}

/// The name without what only says where the object is now.
pub(super) fn plain(name: &Value) -> &Value {
    match name.get("Arrived") {
        Some(arrived) if arrived.get("of").is_some() => &arrived["of"],
        _ => match name
            .get("Each")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
        {
            Some([one]) if one.get("Is").is_some() => plain(&one["Is"]),
            _ => name,
        },
    }
}

/// Whether the name is of a player alone.
pub(super) fn names_player(name: &Value) -> bool {
    matches!(
        name.as_str(),
        Some(
            "You"
                | "Opponents"
                | "EachPlayer"
                | "TriggeringPlayer"
                | "ActivePlayer"
                | "AttachedPlayer"
                | "Defending"
                | "OtherPlayers"
                | "YourTeam"
                | "Chosen"
        )
    ) || name.get("ControllerOf").is_some()
        || name.get("OwnerOf").is_some()
        || name.get("PlayersWhere").is_some()
        || name.get("OrController").is_some()
        || name.get("OpponentsOf").is_some()
}

impl Script<'_> {
    /// The places after the object, with whether it is several.
    pub(super) fn object(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        // "The rest" of what a step before showed: those that still lie there after some were taken.
        let whole = Some(name).filter(|name| place.others(plain(name)));
        let but = place.all_but(name);
        if let Some(cards) = place.still(name).or(whole).or(but).map(plain)
            && let Some(index) = place.find(cards, false)
            && place.said[index].nouns.iter().any(|noun| noun == LEFT)
        {
            for words in [
                "the rest",
                "the other cards",
                "the rest of them",
                "the rest of the cards",
                "the rest of those cards",
                "the rest of the cards revealed this way",
                "all the other cards revealed this way",
                "all other cards revealed this way",
            ] {
                if let Some(on) = self.lit(place, words) {
                    found.push((on.again(index), true));
                }
            }
        }
        found.extend(self.all_revealed(name, place));
        found.extend(self.whole_zone(name, place));
        found.extend(self.just_that(name, place));
        found.extend(self.held_card(name, place));
        found.extend(self.graveyards_of_targets(name, place));
        let worded = self.worded("object", name, place).into_iter();
        found.extend(worded.map(|on| {
            let many = on.said.last().is_some_and(|said| said.many);
            (on, many)
        }));
        let name = plain(place.still(name).unwrap_or(name));
        if name == "This"
            && let Some(on) = self.lit(place, "~")
        {
            let mut on = on.saying(this());
            on.by_name = true;
            found.push((on, false));
        }
        // A legendary creature after its name: "~ ... put a +1/+1 counter on him".
        if name == "This" && place.find(name, false).is_some() {
            for word in ["he", "him", "she", "her"] {
                if let Some(on) = self.lit(place, word) {
                    found.push((on.saying(this()), false));
                }
            }
        }
        if name == "Attached" {
            for words in ATTACHED {
                if let Some(on) = self.lit(place, words) {
                    let noun = words.rsplit(' ').next().unwrap_or("permanent");
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns: vec![noun.to_owned(), "permanent".to_owned()],
                        many: false,
                        player: false,
                    };
                    found.push((on.saying(said), false));
                }
            }
        }
        if let Some(index) = place.find(name, false) {
            // "Whenever you cast ~, copy ~": what the event names is the card.
            if name != "This"
                && place.said[index].is(&json!("This"), false)
                && let Some(on) = self.lit(place, "~")
            {
                found.push((on.again(index), false));
            }
            found.extend(self.again(index, place));
            let more = self.out_of_its_zone(name, &found);
            found.extend(more);
            return found;
        }
        // What moved is another object now: only its owner and its qualities are still asked by the old name.
        if place.find(name, true).is_some() {
            return found;
        }
        if let Some(index) = name.get("Target").and_then(Value::as_u64) {
            found.extend(self.target(index, place));
        }
        if let Some(bound) = name.get("Bound").and_then(Value::as_str)
            && let Some(at) = place.owed.iter().position(|owed| owed.name == bound)
        {
            found.extend(self.owed(at, place));
        }
        found.extend(self.both(name, place));
        if let Some(sel) = name.get("Each").and_then(Value::as_array) {
            found.extend(self.everyone(sel, name, place));
            found.extend(self.with_its_like(name, place));
        }
        found.extend(self.two_joined(name, place));
        found.extend(self.by_old_names(name, place));
        found
    }

    /// Two things joined with "and".
    fn two_joined(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let parts = name.get("Union").and_then(Value::as_array);
        let Some([first, second]) = parts.map(Vec::as_slice) else {
            return Vec::new();
        };
        let ones = self.object(first, place).into_iter();
        ones.filter_map(|(one, _)| self.lit(&one, "and"))
            .flat_map(|on| self.object(second, &on))
            .map(|(on, _)| (on, true))
            .collect()
    }

    /// A thing named before, by a pronoun or by "that" and a noun of it.
    pub(super) fn again(&self, index: usize, place: &Place) -> Vec<(Place, bool)> {
        let said = &place.said[index];
        if said.player {
            return self.player_again(index, place);
        }
        let later = &place.said[index + 1..];
        let mut found = Vec::new();
        let mut add = |words: &str| {
            if let Some(on) = self.lit(place, words) {
                found.push((on.again(index), said.many));
            }
        };
        // "Attach ~ to it": what the step just called by its name is not "it" in the same step.
        let last = !later.iter().any(|other| {
            !other.player
                && other.many == said.many
                && !(place.by_name && other.is(&json!("This"), false))
        });
        if last && said.many {
            ["them", "they", "each of them", "both of them", "each"]
                .iter()
                .take(4)
                .for_each(|word| add(word));
        } else if last {
            add("it");
            add("itself");
        }
        for noun in &said.nouns {
            if noun.starts_with(LEFT) {
                continue;
            }
            if noun == "rest" {
                for words in [
                    "the rest",
                    "the other",
                    "the others",
                    "the other cards",
                    "the other card",
                ] {
                    add(words);
                }
                continue;
            }
            // Two that the noun fits: "that creature" could be either.
            if later
                .iter()
                .any(|other| !other.player && other.many == said.many && other.nouns.contains(noun))
            {
                continue;
            }
            if said.many {
                let many = many(noun);
                add(&format!("those {many}"));
                add(&format!("the {many}"));
                add(&format!("each of those {many}"));
                add(&format!("both of those {many}"));
            } else {
                add(&format!("that {noun}"));
                add(&format!("the {noun}"));
            }
        }
        found.extend(self.target_you_control(index, place).map(|on| (on, false)));
        found
    }

    /// A player named before.
    fn player_again(&self, index: usize, place: &Place) -> Vec<(Place, bool)> {
        let said = &place.said[index];
        let last = !place.said[index + 1..]
            .iter()
            .any(|other| other.player && !other.is(&you(), false));
        let mut found = Vec::new();
        if !last {
            // "The first player ... the second player": a number tells them apart, whoever was named last.
            let numbered = said
                .nouns
                .iter()
                .filter(|noun| noun.starts_with("first ") || noun.starts_with("second "));
            found.extend(numbered.filter_map(|noun| {
                let on = self.lit(place, &format!("the {noun}"))?;
                Some((on.again(index), false))
            }));
            return found;
        }
        for noun in said.nouns.iter().map(String::as_str).chain(["player"]) {
            for (words, bare) in [
                (format!("that {noun}"), false),
                (format!("the {noun}"), false),
                (format!("those {noun}s"), true),
                (format!("each of those {noun}s"), true),
            ] {
                if (!bare || said.many)
                    && let Some(on) = self.lit(place, &words)
                    && !found
                        .iter()
                        .any(|(known, _): &(Place, bool)| known.at == on.at)
                {
                    // "Each of those players mills", "those players mill".
                    let bare = bare && !words.starts_with("each");
                    found.push((on.again(index), bare));
                }
            }
        }
        for word in ["they", "them"] {
            if let Some(on) = self.lit(place, word) {
                found.push((on.again(index), true));
            }
        }
        found
    }

    /// The places after the player, with whether the verbs that follow have no "s".
    pub(super) fn player(&self, name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found: Vec<(Place, bool)> = Vec::new();
        if *name == you() {
            return self
                .lit(place, "you")
                .map(|on| (on, true))
                .into_iter()
                .collect();
        }
        if let Some(index) = place.find(name, false) {
            found.extend(self.player_again(index, place));
        }
        let mut open = |words: &str, bare: bool, noun: &str, many: bool| {
            if let Some(on) = self.lit(place, words) {
                found.push((on.saying(someone(name, noun, many)), bare));
            }
        };
        match name.as_str() {
            Some("Opponents") => {
                open("each opponent", false, "opponent", false);
                open("your opponents", true, "opponent", true);
            }
            Some("EachPlayer") => {
                open("each player", false, "player", false);
                open("players", true, "player", true);
            }
            Some("OtherPlayers") => open("each other player", false, "player", false),
            Some("Defending") => open("defending player", false, "player", false),
            Some("AttachedPlayer") => open("enchanted player", false, "player", false),
            Some("Chosen") => open("the chosen player", false, "player", false),
            Some("Monarch") => open("the monarch", false, "player", false),
            _ => {}
        }
        found.extend(self.attacking_player(name, place).map(|on| (on, false)));
        let worded = self.worded("player", name, place).into_iter();
        found.extend(worded.map(|on| {
            let many = on.said.last().is_some_and(|said| said.many);
            (on, many)
        }));
        found.extend(self.beside(name, place));
        if let Some(holder) = self
            .known_controller(name)
            .filter(|holder| *holder != you())
        {
            found.extend(self.player(&holder, place));
        }
        if name.get("PlayersWhere").is_some() && place.find(name, false).is_none() {
            found.extend(self.players_where(name, place));
        }
        if place.find(name, false).is_none() {
            found.extend(self.or_its_controller(name, place));
        }
        for (key, noun) in [("ControllerOf", "controller"), ("OwnerOf", "owner")] {
            let Some(of) = name.get(key) else {
                continue;
            };
            for on in self.owner(of, place) {
                for (word, bare) in [(noun.to_owned(), false), (format!("{noun}s"), true)] {
                    if let Some(on) = self.lit(&on, &word) {
                        found.push((on.saying(someone(name, noun, bare)), bare));
                    }
                }
            }
            if *plain(of) == "This"
                && key == "OwnerOf"
                && let Some(on) = self.lit(place, "you")
            {
                found.push((on, true));
            }
        }
        if let Some(index) = name.get("Target").and_then(Value::as_u64)
            && place.find(name, false).is_none()
        {
            found.extend(
                self.target(index, place)
                    .into_iter()
                    .filter(|(on, _)| on.said.last().is_some_and(|said| said.player)),
            );
        }
        if let Some(bound) = name.get("Bound").and_then(Value::as_str)
            && let Some(at) = place.owed.iter().position(|owed| owed.name == bound)
        {
            found.extend(self.owed(at, place));
        }
        found
    }

    /// The places after the possessive of the object or player: "its", "that creature's", "your".
    pub(super) fn owner(&self, name: &Value, place: &Place) -> Vec<Place> {
        // As it was before it left is what its words mean (CR 608.2h).
        let name = plain(name.get("Departed").unwrap_or(name));
        if *name == you() {
            return self.lit(place, "your").into_iter().collect();
        }
        let mut found = Vec::new();
        let was = place.find(name, true);
        if let Some(index) = was {
            let said = &place.said[index];
            let later = &place.said[index + 1..];
            let last = !later.iter().any(|other| {
                other.player == said.player
                    && !other.is(&you(), false)
                    && (said.player || other.many == said.many)
            });
            let word = if said.many || said.player {
                "their"
            } else {
                "its"
            };
            if last && let Some(on) = self.lit(place, word) {
                found.push(on.again(index));
            }
            // By its noun, also after it moved: it is asked about as it was.
            for (on, _) in self.again(index, place) {
                found.extend(self.apostrophe(&on));
            }
        }
        if was.is_none() || *name == "This" || *name == "Attached" {
            let named = if names_player(name) {
                self.player(name, place)
            } else {
                self.object(name, place)
            };
            for (on, _) in named {
                found.extend(self.apostrophe(&on));
            }
        }
        if *name == "This" && was.is_some() {
            for word in ["his", "her"] {
                found.extend(self.lit(place, word));
            }
        }
        found
    }

    /// The place after "'s" or the apostrophe of a plural.
    fn apostrophe(&self, place: &Place) -> Option<Place> {
        self.lit(place, "'s").or_else(|| self.lit(place, "'"))
    }

    /// A target at its first place.
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    pub(super) fn target(&self, index: u64, place: &Place) -> Vec<(Place, bool)> {
        let Some(spec) = usize::try_from(index)
            .ok()
            .and_then(|at| self.targets.get(at))
        else {
            return Vec::new();
        };
        let name = json!({ "Target": index });
        let Some(fields) = spec.as_object() else {
            return Vec::new();
        };
        if fields.keys().any(|key| key != "what" && key != "bounds") {
            return Vec::new();
        }
        let what = &spec["what"];
        let mut found = Vec::new();
        if fields.len() == 1 {
            let aimed = self.aimed_by_another(&name, what, place);
            found.extend(aimed.into_iter().map(|on| (on, false)));
        }
        let grave = ["an", "opponent", "'s", "graveyard"].map(str::to_owned);
        let bounds = spec.get("bounds").map(|bounds| boundless(what, bounds));
        for (on, many) in self.how_many(bounds.as_ref(), place) {
            for (words, noun, player) in [
                ("Player", "player", true),
                ("Opponent", "opponent", true),
                ("AnyTarget", "", false),
            ] {
                if what == words {
                    let words = match (words, many) {
                        ("AnyTarget", false) => "any target".to_owned(),
                        ("AnyTarget", true) => "targets".to_owned(),
                        (_, false) => format!("target {noun}"),
                        (_, true) => format!("target {noun}s"),
                    };
                    if let Some(on) = self.lit(&on, &words) {
                        let said = Said {
                            player,
                            nouns: if noun.is_empty() {
                                Vec::new()
                            } else {
                                vec![noun.to_owned()]
                            },
                            ..someone(&name, noun, many)
                        };
                        let on = on.saying(said);
                        // "Any number of target players each draw a card".
                        if many && player {
                            found.extend(self.lit(&on, "each").map(|on| (on, true)));
                        }
                        found.push((on, many && player));
                    }
                }
            }
            // "Choose target opponent who has more life than you do as you activate this ability".
            if !many
                && let Some(among) = what.get("Clread23AsChosen")
                && let Ok(among) = serde_json::from_value(among.clone())
                && let Some(words) = super::r9w_players::clread23_as_chosen(&among)
                && let Some(on) = self.lit(&on, &format!("target {words}"))
            {
                let noun = if words.starts_with("opponent") {
                    "opponent"
                } else {
                    "player"
                };
                let said = Said {
                    player: true,
                    nouns: vec![noun.to_owned()],
                    ..someone(&name, noun, false)
                };
                found.push((on.saying(said), false));
            }
            if !many
                && let Some(but) = super::clz_both::any_but(what)
                && place.find(&but, false).is_some()
                && let Some(on) = self.lit(&on, "any other target")
            {
                let said = Said {
                    nouns: Vec::new(),
                    ..someone(&name, "", false)
                };
                found.push((
                    on.saying(Said {
                        player: false,
                        ..said
                    }),
                    false,
                ));
            }
            // "2 damage to another target, and 3 damage to a third target".
            if !many
                && let Some(word) = super::clz_both::any_after(what, index)
                && let Some(on) = self.lit(&on, word)
            {
                let said = Said {
                    nouns: Vec::new(),
                    ..someone(&name, "", false)
                };
                found.push((
                    on.saying(Said {
                        player: false,
                        ..said
                    }),
                    false,
                ));
            }
            // "Target spell or nonland permanent an opponent controls".
            if !many
                && let Some(sel) = super::cly_owners::spell_or(what)
                && let Some(on) = self.lit(&on, "target spell or")
            {
                for (on, nouns) in self.group(&sel, false, &on) {
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many,
                        player: false,
                    };
                    found.push((on.saying(said), false));
                }
            }
            // "Target permanent with a time counter on it or suspended card".
            if !many
                && let Some(sel) = super::clread18_suspended::permanent_or(what)
                && let Some(on) = self.lit(&on, "target")
            {
                for (on, _) in self.group(sel, false, &on) {
                    if let Some(on) = self.lit(&on, "or suspended card") {
                        let said = Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns: Vec::new(),
                            many,
                            player: false,
                        };
                        found.push((on.saying(said), false));
                    }
                }
            }
            // Several cards of one graveyard: "two target cards from an opponent's graveyard".
            let one_grave = what
                .get("Together")
                .filter(|set| set["rule"] == "SameController")
                .map(|set| &set["what"]);
            let one_grave = one_grave
                .filter(|what| list(what, "Object").contains(&json!({ "In": "Graveyard" })));
            let set = what.get("Together").and_then(super::clz_together::as_a_set);
            let sel = one_grave.unwrap_or(what).get("Object");
            let Some(sel) = set
                .as_ref()
                .filter(|_| many)
                .or(sel.and_then(Value::as_array))
            else {
                continue;
            };
            // "Another" is another than the target before it, else than the card.
            let before = place.said.iter().any(|said| {
                !said.player && said.now.iter().any(|name| name.get("Target").is_some())
            });
            let other = sel.iter().position(|item| {
                if before {
                    item.get("Not")
                        .and_then(|not| not.get("Is"))
                        .is_some_and(|is| place.find(is, false).is_some())
                } else {
                    item == "Other"
                }
            });
            let mut heads = Vec::new();
            if let Some(on) = self.lit(&on, "target") {
                heads.push((on, sel.clone()));
            }
            if let Some(at) = other {
                let mut rest = sel.clone();
                rest.remove(at);
                // "Up to one other target creature", "another target creature".
                let word = if many || on.at > place.at {
                    "other target"
                } else {
                    "another target"
                };
                if let Some(on) = self.lit(&on, word) {
                    heads.push((on, rest));
                }
            }
            // "A third target creature": another than both targets before it.
            if !many
                && let Some(rest) = super::clz_both::than_both(sel, index)
                && let Some(on) = self.lit(&on, "a third target")
            {
                heads.push((on, rest));
            }
            for (on, sel) in heads {
                for (on, nouns) in self.group(&sel, many, &on) {
                    let one = many && self.words[..on.at].ends_with(&grave);
                    if one != one_grave.is_some() {
                        continue;
                    }
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many,
                        player: false,
                    };
                    let on = holder(on, &name, &sel).saying(said);
                    if many {
                        found.extend(self.lit(&on, "each").map(|on| (on, true)));
                    }
                    found.push((on, many));
                }
            }
        }
        found
    }

    /// The number of targets or cards before their noun, with whether it is several; nothing for one.
    pub(super) fn how_many(&self, bounds: Option<&Value>, place: &Place) -> Vec<(Place, bool)> {
        let Some(bounds) = bounds else {
            return vec![(place.clone(), false)];
        };
        let (min, max) = match bounds {
            Value::Object(fields) if fields.keys().all(|key| key == "min" || key == "max") => (
                bounds.get("min").cloned().unwrap_or(json!(0)),
                bounds["max"].clone(),
            ),
            other => (other.clone(), other.clone()),
        };
        let mut found = Vec::new();
        let zero = min == json!(0);
        if zero && max.is_null() {
            found.extend(self.lit(place, "any number of").map(|on| (on, true)));
            return found;
        }
        let several = max != json!(1);
        if !zero && min != max {
            // "One or two target creatures".
            if min == json!(1) && max == json!(2) {
                found.extend(self.lit(place, "one or two").map(|on| (on, true)));
            }
            return found;
        }
        if min == max && !several {
            return vec![(place.clone(), false)];
        }
        let start = if zero {
            self.lit(place, "up to")
        } else {
            Some(place.clone())
        };
        if let Some(start) = start {
            // As many as the event was of.
            if max == "Triggering" {
                found.extend(self.lit(&start, "that many").map(|on| (on, true)));
            }
            found.extend(
                self.number(&max, &start)
                    .into_iter()
                    .map(|on| (on, several)),
            );
        }
        found
    }

    /// Whether the number is as many as there are to choose from.
    fn all_of(max: &Value, sel: &[Value], place: &Place) -> bool {
        let shown = sel
            .iter()
            .find_map(|item| item.get("Is")?.get("Bound")?.as_str())
            .map(|name| format!("{}{name}", super::cly_picks::SHOWN));
        max.get("Count")
            .and_then(Value::as_array)
            .is_some_and(|all| all == sel)
            || shown.is_some_and(|shown| {
                let known = place.lets.iter().rev().find(|(name, _)| *name == shown);
                known.is_some_and(|(_, count)| count == max)
            })
    }

    /// The choice at `at` of the choices not said yet, where a step names it: "a creature card from your hand".
    fn owed(&self, at: usize, place: &Place) -> Vec<(Place, bool)> {
        let owed = place.owed[at].clone();
        if owed.every {
            return self.each_one(at, place);
        }
        // Who chooses is who does the step: a choice of another player is not said by "a card from your hand".
        let doer = place
            .doer
            .as_ref()
            .map_or_else(you, |doer| doer.who.clone());
        if owed.who != doer && !owed.random {
            return Vec::new();
        }
        let mut rest = place.clone();
        rest.owed.remove(at);
        self.choice(&owed, &rest)
    }

    /// What is chosen, with the choice's name bound to it, and what is left bound to its own.
    pub(super) fn choice(&self, owed: &Owed, place: &Place) -> Vec<(Place, bool)> {
        let name = json!({ "Bound": owed.name });
        let sel = owed.from.get("Each").and_then(Value::as_array);
        let from = plain(&owed.from);
        let owner = sel
            .and_then(|sel| owner_in(sel).cloned())
            .or_else(|| super::clx_steps::known_owner(place, from));
        self.choose(owed, place)
            .into_iter()
            .filter_map(|(on, many)| {
                let chosen = self.words[place.at..on.at].join(" ");
                if !owed.random {
                    return (!chosen.contains("at random")).then_some((on, many));
                }
                if chosen.contains("at random") {
                    return Some((on, many));
                }
                self.lit(&on, "at random")
                    .or_else(|| self.lit(&on, "chosen at random"))
                    .map(|on| (on, many))
            })
            .map(|(mut on, many)| {
                on = on.owned(&name, owner.as_ref());
                on.did.push(owed.name.clone());
                on = Self::took(owed, on);
                if let Some(zone) =
                    sel.and_then(|sel| sel.iter().find_map(|item| item.get("In")?.as_str()))
                {
                    on.zones.push((name.clone(), zone.to_owned()));
                } else if super::clz_piles::on_the_battlefield(&owed.from) {
                    on.zones.push((name.clone(), "Battlefield".to_owned()));
                }
                if let Some(rest) = &owed.rest {
                    let rest = json!({ "Bound": rest });
                    let at = on.said.len().saturating_sub(1);
                    on.said.insert(
                        at,
                        Said {
                            now: vec![rest.clone()],
                            was: Vec::new(),
                            nouns: vec!["rest".to_owned()],
                            many: true,
                            player: false,
                        },
                    );
                    on = on.owned(&rest, owner.as_ref());
                }
                (on, many)
            })
            .collect()
    }

    /// The words of [`Script::choice`].
    #[allow(clippy::too_many_lines)]
    fn choose(&self, owed: &Owed, place: &Place) -> Vec<(Place, bool)> {
        let name = json!({ "Bound": owed.name });
        let one = owed.count.is_null() || owed.count == json!(1);
        let maybe_one = owed.count == json!({ "min": 0, "max": 1 });
        let mut found = Vec::new();
        // A player.
        if let Some((words, noun)) = match owed.from.as_str() {
            Some("Opponents") => Some(("an opponent", "opponent")),
            Some("EachPlayer") => Some(("a player", "player")),
            _ => None,
        } {
            if one && let Some(on) = self.lit(place, words) {
                found.push((on.saying(someone(&name, noun, false)), false));
            }
            return found;
        }
        // Some of what a step before showed: "one of them", "any number of them".
        let source = self.just_them(&owed.from, place);
        if let Some(index) = place.find(source, false)
            && !place.said[index].player
        {
            let said = &place.said[index];
            let nouns = said.nouns.clone();
            let mut counts: Vec<(Place, bool)> = Vec::new();
            if one || (maybe_one && owed.may) {
                counts.extend(self.lit(place, "one").map(|on| (on, false)));
                if said.many {
                    counts.extend(self.lit(place, "either").map(|on| (on, false)));
                }
                counts.extend(self.lit(place, "a card").map(|on| (on, false)));
            }
            if !one {
                counts.extend(self.how_many(Some(&owed.count), place));
            }
            if (one || (maybe_one && owed.may))
                && let Some(mut on) = self.one_alone(index, place)
            {
                on.leave(source, &owed.name);
                found.push((
                    on.saying(Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns: nouns.clone(),
                        many: false,
                        player: false,
                    }),
                    false,
                ));
            }
            for (on, many) in counts {
                let mut after: Vec<Place> = ["of", "from among"]
                    .iter()
                    .filter_map(|joint| self.lit(&on, joint))
                    .collect();
                if many && self.of_said(&on) {
                    after.push(on.clone());
                }
                for on in after {
                    for (on, _) in self.object(source, &on) {
                        let said = Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns: nouns.clone(),
                            many,
                            player: false,
                        };
                        let mut on = on;
                        on.leave(source, &owed.name);
                        found.push((on.saying(said), many));
                    }
                }
            }
            return found;
        }
        // One of a group.
        if let Some(sel) = owed.from.get("Each").and_then(Value::as_array) {
            // "A nonland card from it", after "reveals their hand".
            if (one || (maybe_one && owed.may))
                && sel.contains(&json!({ "In": "Hand" }))
                && let Some(owner) = owner_in(sel)
            {
                let rest: Vec<Value> = sel
                    .iter()
                    .filter(|item| item.get("In").is_none() && item.get("OwnedBy").is_none())
                    .cloned()
                    .collect();
                for (on, nouns) in self.of_hand(&rest, &json!({ "Hand": owner }), place) {
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many: false,
                        player: false,
                    };
                    found.push((on.saying(said), false));
                }
            }
            // "May" said the choice of none already; without it only "up to one" does.
            let mut starts: Vec<(Place, bool)> = Vec::new();
            if one || (maybe_one && owed.may) {
                starts.push((place.clone(), false));
            }
            if maybe_one {
                starts.extend(self.lit(place, "up to one").map(|on| (on, false)));
            }
            let mut found_all = Vec::new();
            for (on, many) in starts {
                let said_one = on.at > place.at;
                for (on, nouns) in self.one_of(sel, said_one, &on) {
                    let said = Said {
                        now: vec![name.clone()],
                        was: Vec::new(),
                        nouns,
                        many,
                        player: false,
                    };
                    found_all.push((on.saying(said), many));
                }
            }
            if !one && !maybe_one {
                let mut counts = self.how_many(Some(&owed.count), place);
                if owed.count["min"] == json!(0) && Self::all_of(&owed.count["max"], sel, place) {
                    counts.extend(self.lit(place, "any number of").map(|on| (on, true)));
                }
                for (on, many) in counts {
                    if !many {
                        continue;
                    }
                    for (on, nouns) in self.group(sel, true, &on) {
                        let said = Said {
                            now: vec![name.clone()],
                            was: Vec::new(),
                            nouns,
                            many: true,
                            player: false,
                        };
                        found_all.push((on.saying(said), true));
                    }
                }
            }
            let of = sel.iter().find_map(|item| item.get("Is"));
            for (on, _) in &mut found_all {
                if let Some(of) = of {
                    on.leave(plain(of), &owed.name);
                }
            }
            found.extend(found_all);
        }
        found
    }

    /// One object of the group: "a creature you control", "another artifact"; without the article after a number.
    pub(super) fn one_of(
        &self,
        sel: &[Value],
        counted: bool,
        place: &Place,
    ) -> Vec<(Place, Vec<String>)> {
        let mut found = self.the_extreme(sel, place);
        found.extend(self.greatest_of(sel, place));
        if counted {
            return self.group(sel, false, place);
        }
        for article in ["a", "an"] {
            if let Some(on) = self.lit(place, article) {
                found.extend(self.group(sel, false, &on));
            }
        }
        if let Some(at) = sel.iter().position(|item| item == "Other")
            && let Some(on) = self.lit(place, "another")
        {
            let mut rest = sel.to_vec();
            rest.remove(at);
            found.extend(self.group(&rest, false, &on));
        }
        found
    }

    /// Every object of a group: "each creature you control", "all creatures", "creatures you control".
    fn everyone(&self, sel: &[Value], name: &Value, place: &Place) -> Vec<(Place, bool)> {
        let mut found = Vec::new();
        for (head, many) in [("each", false), ("all", true), ("", true)] {
            let on = if head.is_empty() {
                Some(place.clone())
            } else {
                self.lit(place, head)
            };
            let Some(on) = on else {
                continue;
            };
            for (on, nouns) in self.group(sel, many, &on) {
                let said = Said {
                    now: vec![name.clone()],
                    was: Vec::new(),
                    nouns,
                    many: true,
                    player: false,
                };
                let on = on.owned(name, owner_in(sel));
                found.push((on.saying(said), many));
            }
        }
        found
    }
}

/// The bounds of targets without a most that is as many as there are.
pub(super) fn boundless(what: &Value, bounds: &Value) -> Value {
    let most = &bounds["max"];
    let every = match (what.as_str(), what.get("Object").and_then(Value::as_array)) {
        (Some("Player"), _) => *most == json!({ "Players": "EachPlayer" }),
        (Some("Opponent"), _) => *most == json!({ "Players": "Opponents" }),
        (Some("AnyTarget"), _) => {
            *most == json!({ "Sum": [{ "Players": "EachPlayer" }, { "Count": [] }] })
        }
        (_, Some(sel)) => most
            .get("Count")
            .and_then(Value::as_array)
            .is_some_and(|all| all.len() == sel.len() && sel.iter().all(|item| all.contains(item))),
        _ => false,
    };
    let mut bounds = bounds.clone();
    if every {
        bounds["max"] = Value::Null;
    }
    bounds
}

/// The place with the player who holds an object of the selector named: "target creature an opponent controls" names an
/// opponent, whom "that player" means after.
pub(super) fn holder(place: Place, name: &Value, sel: &[Value]) -> Place {
    let mut place = place.owned(name, owner_in(sel));
    for (key, role) in [("ControlledBy", "ControllerOf"), ("OwnedBy", "OwnerOf")] {
        if sel
            .iter()
            .any(|item| item.get(key) == Some(&json!("Opponents")))
        {
            let mut said = someone(&json!({ role: name }), "opponent", false);
            if key == "OwnedBy" {
                said.now.push(json!({ "ControllerOf": name }));
            }
            place = place.saying(said);
        }
    }
    place
}

/// The plural of a noun of one or more words.
pub(super) fn many(noun: &str) -> String {
    if let Some((head, last)) = noun.rsplit_once(' ') {
        return format!("{head} {}", many(last));
    }
    let mut letters = noun.chars();
    let capital: String = letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect());
    super::subtypes::plural_subtype(&capital).to_lowercase()
}

/// The card itself, as named.
pub(super) fn this() -> Said {
    Said {
        now: vec![json!("This")],
        was: Vec::new(),
        nouns: Vec::new(),
        many: false,
        player: false,
    }
}

/// A player, as named.
pub(super) fn someone(name: &Value, noun: &str, many: bool) -> Said {
    let noun = if noun == "opponent" { noun } else { "player" };
    Said {
        now: vec![name.clone()],
        was: Vec::new(),
        nouns: vec![noun.to_owned()],
        many,
        player: true,
    }
}
