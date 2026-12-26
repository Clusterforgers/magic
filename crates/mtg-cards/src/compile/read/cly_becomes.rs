//! cly: what something becomes: "~ becomes a 4/4 white Spirit artifact creature with flying until end of turn", "it's
//! still a land", "its base power and toughness become 1/1". The subject is said once and each change of the data once.

use serde_json::{Value, json};

use super::clx_steps::{entry, list};
use super::clx_text::{Place, words_of};
use super::clx_toward::Script;

/// The card types a sentence names.
const TYPES: [&str; 6] = [
    "Artifact",
    "Creature",
    "Enchantment",
    "Land",
    "Planeswalker",
    "Battle",
];

/// The verbs that open what something is.
const IS: [(&str, bool); 8] = [
    ("becomes", false),
    ("become", true),
    ("is", false),
    ("are", true),
    ("it's", false),
    ("he's", false),
    ("she's", false),
    ("they're", true),
];

/// The most changes of one subject.
const CHANGES: usize = 9;

/// The colors in the order of the data.
const COLORS: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// How the kinds named stand to those the thing had before.
#[derive(Clone, Copy, PartialEq)]
enum Keeps {
    /// Nothing more: what is named replaces its like, but an "artifact creature" keeps its other types.
    Unsaid,
    /// "In addition to its other types".
    Types,
    /// "In addition to its other colors and types".
    Colors,
    /// "That's still a land".
    Still,
}

/// How far a sentence came: the changes left, and whether each change was said.
#[derive(Clone, PartialEq)]
struct Way {
    /// The changes nothing said yet.
    left: Vec<usize>,
    /// Whether the time the changes last was said.
    timed: bool,
    /// What the kinds said still owe: "in addition to its other types", "it's still a land".
    owes: Keeps,
    /// The place.
    on: Place,
}

/// The names in the list of a change.
fn named(change: &Value) -> Vec<&str> {
    let list = change.as_array().map_or(&[][..], Vec::as_slice);
    list.iter().filter_map(Value::as_str).collect()
}

/// The ways a copy is given its own name.
fn names_it(name: &Value) -> Vec<String> {
    let name = name.as_str().map(|name| words_of(name).join(" "));
    name.map_or_else(Vec::new, |name| {
        ["its", "his", "her", "their"]
            .map(|whose| format!("{whose} name is {name}"))
            .to_vec()
    })
}

impl Script<'_> {
    /// The places after the changes of a body when one of them is what the thing becomes. `time` is how long they last.
    pub(super) fn becomes(&self, body: &Value, place: &Place) -> Vec<Place> {
        let time = match body.get("duration").map(Value::as_str) {
            None => None,
            Some(Some("Forever")) => Some(""),
            Some(Some("UntilEndOfTurn")) => Some("until end of turn"),
            Some(Some("UntilYourNextTurn")) => Some("until your next turn"),
            Some(_) => return Vec::new(),
        };
        let mods = list(body, "mods");
        let shapes = mods.iter().any(|change| {
            entry(change).is_some_and(|(kind, _)| {
                kind.starts_with("Set") && kind != "SetController"
                    || matches!(kind, "AddType" | "AddSubtype" | "AddColors")
            })
        });
        if !shapes
            || mods.len() > CHANGES
            || Self::fields(body, &["affected", "mods", "duration"]).is_none()
        {
            return Vec::new();
        }
        let time = time.unwrap_or("");
        // What lasts for good is not said in a sentence that a time opened.
        let opened = |time: &str| !time.is_empty() && self.opened_by(time, place);
        if time.is_empty()
            && body.get("duration").is_some()
            && ["until end of turn", "until your next turn"]
                .into_iter()
                .any(opened)
        {
            return Vec::new();
        }
        let mut starts = vec![(place.clone(), time.is_empty() || opened(time))];
        if !time.is_empty() {
            starts.extend(self.lit(place, &format!("{time} ,")).map(|on| (on, true)));
        }
        let mut found = Vec::new();
        for (start, timed) in starts {
            let left: Vec<usize> = (0..mods.len()).collect();
            let mut ways: Vec<Way> = Vec::new();
            for on in self.subjects(&body["affected"], &start) {
                ways.push(Way {
                    left: left.clone(),
                    timed,
                    owes: Keeps::Unsaid,
                    on,
                });
            }
            for words in ["the base power and toughness of", "the base power of"] {
                let Some(on) = self.lit(&start, words) else {
                    continue;
                };
                for (on, _) in self.object(&body["affected"], &on) {
                    ways.extend(self.sizes(mods, &left, words, &on).into_iter().map(
                        |(left, on)| Way {
                            left,
                            timed,
                            owes: Keeps::Unsaid,
                            on,
                        },
                    ));
                }
            }
            for (on, words) in self
                .owner(&body["affected"], &start)
                .into_iter()
                .flat_map(|on| {
                    ["base power and toughness", "base power", "base toughness"]
                        .into_iter()
                        .filter_map(move |words| Some((self.lit(&on, words)?, words)))
                        .collect::<Vec<_>>()
                })
            {
                ways.extend(
                    self.sizes(mods, &left, words, &on)
                        .into_iter()
                        .map(|(left, on)| Way {
                            left,
                            timed,
                            owes: Keeps::Unsaid,
                            on,
                        }),
                );
            }
            found.extend(self.sentence(mods, time, ways, false));
        }
        Self::few(&mut found);
        found
    }

    /// The places after the subject of the changes.
    fn subjects(&self, affected: &Value, place: &Place) -> Vec<Place> {
        let mut found: Vec<Place> = Vec::new();
        // "If it's ..., it's a 0/0 creature": the verb is in the pronoun.
        let short = |word: &str| self.lit(place, word).is_some();
        if ["it's", "he's", "she's"].iter().any(|word| short(word)) {
            found.extend(Self::only(affected, place));
        }
        for (on, _) in self.object(affected, place) {
            // "Up to two target swamps each become".
            found.extend(self.lit(&on, "each"));
            found.push(on);
        }
        found
    }

    /// The places after what a copy has that the original has not: "it's a Spirit in addition to its other types".
    pub(super) fn exceptions(&self, mods: &[Value], place: &Place) -> Vec<Place> {
        if mods.len() > CHANGES {
            return Vec::new();
        }
        let start = Way {
            left: (0..mods.len()).collect(),
            timed: true,
            owes: Keeps::Unsaid,
            on: place.clone(),
        };
        let mut found = self.sentence(mods, "", vec![start], true);
        Self::few(&mut found);
        found
    }

    /// The places after the changes, one after the other. `copy` tells that they are what a copy has beside the original,
    /// each named by a pronoun of its own.
    fn sentence(&self, mods: &[Value], time: &str, mut ways: Vec<Way>, copy: bool) -> Vec<Place> {
        let mut found: Vec<Place> = Vec::new();
        let mut seen: Vec<Way> = Vec::new();
        while let Some(way) = ways.pop() {
            if seen.contains(&way) || !self.work() {
                continue;
            }
            seen.push(way.clone());
            if way.left.is_empty() && way.timed && way.owes == Keeps::Unsaid {
                found.push(way.on);
                continue;
            }
            for on in self.paid(way.owes, &way.on) {
                ways.push(Way {
                    owes: Keeps::Unsaid,
                    on,
                    ..way.clone()
                });
            }
            if !way.timed
                && way.left.len() < mods.len()
                && let Some(on) = self.lit(&way.on, time)
            {
                ways.push(Way {
                    timed: true,
                    on,
                    ..way.clone()
                });
            }
            if way.left.is_empty() {
                continue;
            }
            let joints: &[&str] = if way.left.len() == mods.len() {
                &[""]
            } else if copy {
                &["and", ", and", ",", "with"]
            } else {
                &[
                    "and", ", and", ",", "and it", ", and it", ". it", ". they", "and they",
                    "with", ".",
                ]
            };
            for joint in joints {
                let Some(on) = self.lit(&way.on, joint) else {
                    continue;
                };
                let contracted = ["it's", "he's", "she's", "they're"];
                if *joint == "." && !contracted.iter().any(|word| self.lit(&on, word).is_some()) {
                    continue;
                }
                let mut starts = vec![on.clone()];
                if copy && *joint != "with" {
                    for word in ["it", "they", "he", "she", "the token", "the tokens"] {
                        starts.extend(self.lit(&on, word));
                    }
                }
                let changed = starts
                    .iter()
                    .flat_map(|on| self.change(mods, &way.left, on, *joint == "with"));
                for (left, on, owes) in changed {
                    if owes != Keeps::Unsaid && way.owes != Keeps::Unsaid {
                        continue;
                    }
                    ways.push(Way {
                        left,
                        timed: way.timed,
                        owes: if owes == Keeps::Unsaid {
                            way.owes
                        } else {
                            owes
                        },
                        on,
                    });
                }
            }
        }
        found
    }

    /// The ways to say some of the changes left with one verb, or without one after "with".
    fn change(
        &self,
        mods: &[Value],
        left: &[usize],
        place: &Place,
        with: bool,
    ) -> Vec<(Vec<usize>, Place, Keeps)> {
        let mut found = Vec::new();
        let had = |on: &Place| {
            let all = self.possessions(mods, left, on).into_iter();
            all.map(|(left, on)| (left, on, Keeps::Unsaid))
                .collect::<Vec<_>>()
        };
        if with {
            return had(place);
        }
        for (verb, many) in IS {
            if let Some(on) = self.lit(place, verb) {
                found.extend(self.is_kinds(mods, left, &on, many));
            }
        }
        for verb in ["has", "have", "gains", "gain"] {
            if let Some(on) = self.lit(place, verb) {
                found.extend(had(&on));
            }
        }
        for (at, &index) in left.iter().enumerate() {
            let mut rest = left.to_vec();
            rest.remove(at);
            let words: Vec<String> = match (mods[index].as_str(), entry(&mods[index])) {
                (Some("LoseAbilities"), _) => ["loses", "lose"]
                    .iter()
                    .flat_map(|verb| {
                        [
                            format!("{verb} all abilities"),
                            format!("{verb} all other abilities"),
                        ]
                    })
                    .collect(),
                (None, Some(("RemoveSupertype", kind))) if *kind == "Legendary" => {
                    ["isn't", "aren't", "it's not", "they're not"]
                        .map(|words| format!("{words} legendary"))
                        .to_vec()
                }
                (None, Some(("AddSupertype", kind))) if *kind == "Legendary" => {
                    ["is", "are", "it's", "he's", "she's", "they're"]
                        .iter()
                        .flat_map(|is| {
                            ["its", "his", "her", "their"].map(|whose| {
                                format!("{is} legendary in addition to {whose} other types")
                            })
                        })
                        .collect()
                }
                (Some("AddAllCreatureTypes"), _) => ["is", "are"]
                    .iter()
                    .flat_map(|is| {
                        ["all creature types", "every creature type"]
                            .map(|types| format!("{is} {types}"))
                    })
                    .collect(),
                // "Except its name is ~": of a copy alone, before the pronoun or without one.
                (None, Some(("SetName", name))) => names_it(name),
                (Some("CantBlock"), _) => vec!["can't block".to_owned()],
                (Some("CantAttack"), _) => vec!["can't attack".to_owned()],
                (Some("CantBeBlocked"), _) => vec!["can't be blocked".to_owned()],
                (None, Some(("ModifyPT", by))) => {
                    let (Some(power), Some(toughness)) =
                        (by["power"].as_i64(), by["toughness"].as_i64())
                    else {
                        continue;
                    };
                    if power < 0 || toughness < 0 {
                        continue;
                    }
                    vec![
                        format!("gets +{power}/+{toughness}"),
                        format!("get +{power}/+{toughness}"),
                    ]
                }
                (None, Some(("RemoveKeyword", keyword))) => self
                    .keyword(keyword)
                    .iter()
                    .flat_map(|word| [format!("loses {word}"), format!("lose {word}")])
                    .collect(),
                _ => continue,
            };
            for words in words {
                // "Loses all other abilities" stands beside those the same effect gives.
                let others = words.ends_with("other abilities");
                if others && !mods.iter().any(gives) {
                    continue;
                }
                if words.ends_with("all abilities") && left.len() < mods.len() {
                    let given = |index: &usize| gives(&mods[*index]) && !left.contains(index);
                    if (0..mods.len()).any(|index| given(&index)) {
                        continue;
                    }
                }
                found.extend(
                    self.lit(place, &words)
                        .map(|on| (rest.clone(), on, Keeps::Unsaid)),
                );
            }
        }
        found
    }

    /// "Flying, haste and "{T}: ..."", "base power and toughness 4/4": what the thing has, in any order.
    fn possessions(
        &self,
        mods: &[Value],
        left: &[usize],
        place: &Place,
    ) -> Vec<(Vec<usize>, Place)> {
        let mut found = Vec::new();
        for words in ["base power and toughness", "power and toughness"] {
            if let Some(on) = self.lit(place, words) {
                found.extend(self.sizes(mods, left, "", &on));
            }
        }
        let mut ways: Vec<(Vec<usize>, Place)> = vec![(left.to_vec(), place.clone())];
        while let Some((left, on)) = ways.pop() {
            let first = on.at == place.at;
            let joints: &[&str] = if first { &[""] } else { &[",", "and", ", and"] };
            for joint in joints {
                let Some(on) = self.lit(&on, joint) else {
                    continue;
                };
                for (at, &index) in left.iter().enumerate() {
                    let mut rest = left.clone();
                    rest.remove(at);
                    for on in self.possession(&mods[index], &on) {
                        found.push((rest.clone(), on.clone()));
                        ways.push((rest.clone(), on));
                    }
                }
            }
        }
        found
    }

    /// One keyword or one quoted ability.
    fn possession(&self, change: &Value, place: &Place) -> Vec<Place> {
        if change == "ThisAbility" {
            return self.lit(place, "this ability").into_iter().collect();
        }
        match entry(change) {
            Some(("AddKeyword", keyword)) => self
                .keyword(keyword)
                .iter()
                .filter_map(|word| self.lit(place, &words_of(word).join(" ")))
                .collect(),
            Some(("GrantAbility", ability)) if ability.get("Keyword").is_none() => self
                .lit(place, "\"")
                .into_iter()
                .flat_map(|on| self.quoted(ability, &on))
                .filter_map(|on| self.lit(&on, "\""))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The size after its name: "4/4", "each equal to its mana value", "become equal to ~'s power and toughness".
    fn sizes(
        &self,
        mods: &[Value],
        left: &[usize],
        name: &str,
        place: &Place,
    ) -> Vec<(Vec<usize>, Place)> {
        let mut found = Vec::new();
        for (at, &index) in left.iter().enumerate() {
            let Some((kind, by)) = entry(&mods[index]) else {
                continue;
            };
            let mut rest = left.to_vec();
            rest.remove(at);
            let both = name.is_empty() || name.contains("power and toughness");
            let mut places: Vec<Place> = Vec::new();
            if kind == "SetPT" && both {
                let (power, toughness) = (&by["power"], &by["toughness"]);
                let verbs: &[&str] = if name.is_empty() {
                    &[""]
                } else {
                    &["become", "are"]
                };
                for on in verbs.iter().filter_map(|verb| self.lit(place, verb)) {
                    if let (Some(power), Some(toughness)) = (power.as_i64(), toughness.as_i64()) {
                        places.extend(self.lit(&on, &format!("{power}/{toughness}")));
                        continue;
                    }
                    let equal = ["equal to", "each equal to", "become equal to"];
                    for on in equal.iter().filter_map(|words| self.lit(&on, words)) {
                        if power == toughness {
                            places.extend(self.amount(power, &on));
                        }
                        // "That creature's power and toughness".
                        let (one, other) = (&power["Stat"], &toughness["Stat"]);
                        if one["stat"] == "Power"
                            && other["stat"] == "Toughness"
                            && one["of"] == other["of"]
                        {
                            for on in self.owner(&one["of"], &on) {
                                places.extend(self.lit(&on, "power and toughness"));
                            }
                        }
                    }
                }
            }
            let one = match kind {
                "SetPower" => name.ends_with("base power") || name == "the base power of",
                "SetToughness" => name.ends_with("base toughness"),
                _ => false,
            };
            if one {
                // "Becomes 4" names a number; what is counted or read off is "equal to" it.
                let named = by.is_number() || by == "X";
                let ways: [(&str, bool); 5] = [
                    ("becomes equal to", false),
                    ("become equal to", false),
                    ("is equal to", false),
                    ("becomes", true),
                    ("become", true),
                ];
                for (words, _) in ways.into_iter().filter(|(_, number)| named || !number) {
                    if let Some(on) = self.lit(place, words) {
                        places.extend(self.amount(by, &on));
                    }
                }
            }
            found.extend(places.into_iter().map(|on| (rest.clone(), on)));
        }
        found
    }

    /// "A legendary 4/4 white and black Spirit artifact creature in addition to its other types".
    #[allow(clippy::too_many_lines)]
    fn is_kinds(
        &self,
        mods: &[Value],
        left: &[usize],
        place: &Place,
        many: bool,
    ) -> Vec<(Vec<usize>, Place, Keeps)> {
        let mut left = left.to_vec();
        let mut take = |kind: &str| -> Option<Value> {
            let at = left
                .iter()
                .position(|&index| entry(&mods[index]).is_some_and(|(name, _)| name == kind))?;
            let index = left.remove(at);
            entry(&mods[index]).map(|(_, body)| body.clone())
        };
        let mut on = place.clone();
        for article in ["a", "an"] {
            on = self.lit(&on, article).unwrap_or(on);
        }
        let mut found = Vec::new();
        if let Some(next) = self.lit(&on, "legendary")
            && take("AddSupertype").is_some_and(|kind| kind == "Legendary")
        {
            on = next;
        }
        // The size, when it is said here.
        let mut size = false;
        if let Some(word) = self.words.get(on.at)
            && let Some((power, toughness)) = word.split_once('/')
            && let (Ok(power), Ok(toughness)) = (power.parse::<i64>(), toughness.parse::<i64>())
        {
            let Some(by) = take("SetPT") else {
                return found;
            };
            if by["power"] != json!(power) || by["toughness"] != json!(toughness) {
                return found;
            }
            on.at += 1;
            size = true;
        }
        // The colors.
        let mut colors: Vec<&str> = Vec::new();
        let mut colorless = false;
        if let Some(next) = self.lit(&on, "colorless") {
            (on, colorless) = (next, true);
        } else if let Some(next) = self.lit(&on, "all colors") {
            (on, colors) = (next, COLORS.to_vec());
        } else {
            loop {
                let from = if colors.is_empty() {
                    Some(on.clone())
                } else {
                    [", and", "and", ","]
                        .iter()
                        .find_map(|joint| self.lit(&on, joint))
                };
                let next = from.and_then(|from| {
                    COLORS
                        .iter()
                        .find_map(|color| Some((self.lit(&from, &color.to_lowercase())?, *color)))
                });
                let Some((next, color)) = next else { break };
                on = next;
                colors.push(color);
            }
        }
        // The subtypes and the types, as far as the data has them.
        let subtypes: Vec<String> = mods
            .iter()
            .filter_map(entry)
            .flat_map(|(kind, body)| match kind {
                "AddSubtype" => body.as_str().map(str::to_owned).into_iter().collect(),
                "SetCreatureTypes" | "SetLandTypes" => {
                    named(body).into_iter().map(str::to_owned).collect()
                }
                _ => Vec::new(),
            })
            .collect();
        let (mut kinds, mut types): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
        loop {
            let from = [", and", "and", ","]
                .iter()
                .find_map(|joint| self.lit(&on, joint))
                .filter(|_| many && !kinds.is_empty())
                .into_iter()
                .chain([on.clone()]);
            let mut next = None;
            for from in from {
                for (word, subtype) in subtypes
                    .iter()
                    .map(|name| (name.as_str(), true))
                    .chain(TYPES.iter().map(|name| (*name, false)))
                {
                    let lower = word.to_lowercase();
                    let ahead = self
                        .lit(&from, &lower)
                        .or_else(|| self.lit(&from, &super::clx_names::many(&lower)));
                    if next.is_none()
                        && let Some(ahead) = ahead
                        && (subtype || TYPES.contains(&word))
                    {
                        next = Some((ahead, word, subtype));
                    }
                }
            }
            let Some((ahead, word, subtype)) = next else {
                break;
            };
            on = ahead;
            if subtype {
                kinds.push(word.to_owned());
            } else if let Some(name) = TYPES.iter().find(|name| **name == word) {
                types.push(name);
            }
        }
        if !size && !colorless && colors.is_empty() && kinds.is_empty() && types.is_empty() {
            return found;
        }
        for keeps in [Keeps::Unsaid, Keeps::Types, Keeps::Colors, Keeps::Still] {
            if let Some(left) = replaced(mods, &left, (&colors, colorless), (&kinds, &types), keeps)
            {
                if keeps == Keeps::Unsaid && holds(mods, "SetTypes") {
                    for verb in ["loses", "lose"] {
                        let words = format!("and {verb} all other card types");
                        found.extend(self.lit(&on, &words).map(|on| (left.clone(), on, keeps)));
                    }
                }
                found.push((left, on.clone(), keeps));
            }
        }
        found
    }

    /// The places after what the kinds said owe.
    fn paid(&self, owes: Keeps, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let what: &[&str] = match owes {
            Keeps::Unsaid => return found,
            Keeps::Types => &["types", "creature types"],
            Keeps::Colors => &["colors and types", "colors"],
            Keeps::Still => {
                for words in [
                    "that's still a",
                    "that's still an",
                    "that are still",
                    "it's still a",
                    "they're still",
                    ". it's still a",
                    ". it's still an",
                    ". they're still",
                ] {
                    if let Some(on) = self.lit(place, words) {
                        for kind in TYPES.map(str::to_lowercase) {
                            found.extend(self.lit(&on, &kind));
                            found.extend(self.lit(&on, &format!("{kind}s")));
                        }
                    }
                }
                return found;
            }
        };
        for whose in ["its", "their", "his", "her"] {
            for what in what {
                let words = format!("in addition to {whose} other {what}");
                found.extend(self.lit(place, &words));
            }
        }
        found
    }
}

/// Whether one of the changes is of the kind.
fn holds(mods: &[Value], kind: &str) -> bool {
    mods.iter()
        .any(|change| entry(change).is_some_and(|(name, _)| name == kind))
}

/// Whether a change gives an ability.
fn gives(change: &Value) -> bool {
    matches!(entry(change), Some(("AddKeyword" | "GrantAbility", _)))
}

/// Whether two lists name the same.
fn same(one: &[&str], other: &[&str]) -> bool {
    one.len() == other.len() && one.iter().all(|name| other.contains(name))
}

/// The changes left after a thing was said to be of `colors`, `kinds` and `types`, when the data makes the same of it.
fn replaced(
    mods: &[Value],
    left: &[usize],
    (colors, colorless): (&[&str], bool),
    (kinds, types): (&[String], &[&str]),
    keeps: Keeps,
) -> Option<Vec<usize>> {
    let kinds: Vec<&str> = kinds.iter().map(String::as_str).collect();
    let bare = kinds.is_empty() && types.is_empty();
    let mut rest = Vec::new();
    let (mut set_colors, mut added_colors) = (None, None);
    let (mut set_types, mut added_types) = (None, Vec::new());
    let (mut set_kinds, mut added_kinds) = (None, Vec::new());
    for &index in left {
        let Some((kind, value)) = entry(&mods[index]) else {
            rest.push(index);
            continue;
        };
        match kind {
            "SetColors" if colorless || !colors.is_empty() => set_colors = Some(named(value)),
            "AddColors" if colorless || !colors.is_empty() => added_colors = Some(named(value)),
            "SetTypes" if !bare => set_types = Some(named(value)),
            "AddType" if !bare => added_types.extend(value.as_str()),
            "AddSubtype" if !bare => added_kinds.extend(value.as_str()),
            "SetCreatureTypes" if !bare => set_kinds = Some(named(value)),
            // A basic land type replaces the others and never stands beside them.
            "SetLandTypes" if !bare && keeps == Keeps::Unsaid => set_kinds = Some(named(value)),
            _ => rest.push(index),
        }
    }
    if colorless || !colors.is_empty() {
        let (right, wrong) = match keeps {
            Keeps::Colors => (added_colors, set_colors),
            _ => (set_colors, added_colors),
        };
        if wrong.is_some() || !same(&right?, colors) {
            return None;
        }
    } else if keeps == Keeps::Colors {
        return None;
    }
    if bare {
        return matches!(keeps, Keeps::Unsaid | Keeps::Colors).then_some(rest);
    }
    // "Becomes an artifact creature" and "is still a land" keep the types it had (CR 205.1b); "becomes an enchantment"
    // does not.
    let machine = same(types, &["Artifact", "Creature"]);
    let of_type = match &set_types {
        Some(set) => keeps == Keeps::Unsaid && added_types.is_empty() && same(set, types),
        None => {
            (keeps != Keeps::Unsaid || machine || types.is_empty()) && same(&added_types, types)
        }
    };
    let beside = matches!(keeps, Keeps::Types | Keeps::Colors);
    let kinded = if let Some(set) = &set_kinds {
        !beside && added_kinds.is_empty() && same(set, &kinds)
    } else {
        // A thing that was no creature had no creature types to lose.
        let new = !types.is_empty() && (machine || set_types.is_some());
        same(&added_kinds, &kinds) && (kinds.is_empty() || keeps != Keeps::Unsaid || new)
    };
    let still = keeps != Keeps::Still || types.contains(&"Creature");
    (of_type && kinded && still).then_some(rest)
}
