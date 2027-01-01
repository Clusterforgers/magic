//! clx: numbers, amounts and conditions in the words of a clause. An amount the rules here do not word is worded as the
//! other writers word it in a sentence of its own ("You gain life equal to ..."), its objects named as the clause does.

use serde_json::{Value, json};

use super::clx_groups::{counter, stat_word};
use super::clx_text::Place;
use super::clx_toward::Script;

/// What stands among the bound amounts for an event of damage.
pub(super) const HURT: &str = "?damage";

/// The words of the numbers up to twenty.
pub(super) const NUMBERS: [&str; 21] = [
    "zero",
    "one",
    "two",
    "three",
    "four",
    "five",
    "six",
    "seven",
    "eight",
    "nine",
    "ten",
    "eleven",
    "twelve",
    "thirteen",
    "fourteen",
    "fifteen",
    "sixteen",
    "seventeen",
    "eighteen",
    "nineteen",
    "twenty",
];

impl Script<'_> {
    /// A number as a digit or a word, or "X", whose value "where X is" says later when it is no X of the cost.
    pub(super) fn number(&self, amount: &Value, place: &Place) -> Vec<Place> {
        if let Some(number) = amount.as_i64() {
            let word = usize::try_from(number).ok().and_then(|at| NUMBERS.get(at));
            let word = word.or(match number {
                30 => Some(&"thirty"),
                40 => Some(&"forty"),
                50 => Some(&"fifty"),
                99 => Some(&"ninety-nine"),
                100 => Some(&"one hundred"),
                _ => None,
            });
            return [Some(number.to_string()), word.map(|&word| word.to_owned())]
                .into_iter()
                .flatten()
                .filter_map(|word| self.lit(place, &word))
                .collect();
        }
        // "Twice X", "three times X".
        if let Some(times) = amount.get("Times").filter(|times| times["of"] == "X") {
            let words: &[&str] = match times["by"].as_i64() {
                Some(2) => &["twice"],
                Some(3) => &["three times"],
                _ => &[],
            };
            if let Some(on) = words.iter().find_map(|words| self.lit(place, words)) {
                return self.number(&times["of"], &on);
            }
        }
        let Some(mut on) = self.lit(place, "x") else {
            return Vec::new();
        };
        if amount == "X" && Self::picked_x(place).is_none() {
            return if on.x.is_none() { vec![on] } else { Vec::new() };
        }
        if on.x.is_none() && Self::x_is(&on, amount) {
            return vec![on];
        }
        match &on.x {
            Some(known) if known != amount => Vec::new(),
            _ => {
                on.x = Some(amount.clone());
                vec![on]
            }
        }
    }

    /// "Where X is ..." at the end of a sentence that used an X of its own; the place itself when none is open.
    pub(super) fn settled(&self, place: &Place) -> Vec<Place> {
        let Some(amount) = &place.x else {
            return vec![place.clone()];
        };
        let Some(mut on) = self
            .lit(place, ", where x is")
            .or_else(|| self.lit(place, "where x is"))
        else {
            return Vec::new();
        };
        on.x = None;
        self.amount(amount, &on)
            .into_iter()
            .map(|on| Self::x_was(on, amount))
            .collect()
    }

    /// An amount in words: "the number of creatures you control", "its power", "twice X".
    #[allow(clippy::too_many_lines)]
    pub(super) fn amount(&self, amount: &Value, place: &Place) -> Vec<Place> {
        if !self.work() {
            return Vec::new();
        }
        if amount == "X" && Self::picked_x(place).is_some() {
            return self.number_paid(place);
        }
        if amount.is_number() || amount == "X" {
            return self.number(amount, place);
        }
        let mut found = Vec::new();
        if let Some(on) = self.lit(place, "the number of") {
            found.extend(self.among_paid(amount, true, &on));
        }
        if amount == "Triggering" && place.lets.iter().any(|(name, _)| name == HURT) {
            found.extend(self.lit(place, "that damage"));
        }
        if let Some(sel) = amount.get("Count").and_then(Value::as_array) {
            if let Some(on) = self.lit(place, "the number of") {
                found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
            }
        } else if let Some(stat) = amount.get("Stat") {
            if let Some(fields) = Self::fields(stat, &["of", "stat"])
                && let (Some(of), Some(word)) =
                    (fields.get("of"), fields.get("stat").and_then(stat_word))
            {
                for on in self.owner(of, place) {
                    found.extend(self.lit(&on, word));
                }
                if let Some(on) = self.lit(place, &format!("the {word} of")) {
                    found.extend(Self::places(self.object(of, &on)));
                }
            }
        } else if let Some(who) = amount.get("Life") {
            for on in self.owner(who, place) {
                found.extend(self.lit(&on, "life total"));
            }
        } else if let Some(on_it) = amount.get("Counters") {
            if let Some(fields) = Self::fields(on_it, &["on", "counter"])
                && let (Some(of), Some(kind)) = (fields.get("on"), fields.get("counter"))
                && let Some(on) = self.lit(
                    place,
                    &format!("the number of {} counters on", counter(kind)),
                )
            {
                found.extend(Self::places(self.object(of, &on)));
            }
        } else if let Some(parts) = amount.get("Sum").and_then(Value::as_array)
            && let [first, second] = parts.as_slice()
        {
            for (a, b) in [(first, second), (second, first)] {
                for on in self.amount(a, place) {
                    if let Some(times) = b.get("Times")
                        && times.get("by") == Some(&json!(-1))
                        && times.as_object().is_some_and(|fields| fields.len() == 2)
                    {
                        if let Some(on) = self.lit(&on, "minus") {
                            found.extend(self.amount(&times["of"], &on));
                        }
                    } else if let Some(less) = b.as_i64().filter(|less| *less < 0) {
                        if let Some(on) = self.lit(&on, "minus") {
                            found.extend(self.number(&json!(-less), &on));
                        }
                    } else if let Some(on) = self.lit(&on, "plus") {
                        found.extend(self.amount(b, &on));
                    }
                }
            }
        } else if let Some(times) = amount.get("Times") {
            if let Some(fields) = Self::fields(times, &["by", "of"])
                && let Some(words) = match fields.get("by").and_then(Value::as_i64) {
                    Some(2) => Some("twice"),
                    Some(3) => Some("three times"),
                    _ => None,
                }
                && let Some(of) = fields.get("of")
                && let Some(on) = self.lit(place, words)
            {
                found.extend(self.amount(of, &on));
            }
        } else if let Some(half) = amount.get("Half")
            && let Some(fields) = Self::fields(half, &["of", "up"])
            && let Some(of) = fields.get("of")
            && let Some(on) = self.lit(place, "half")
        {
            let way = if fields.get("up") == Some(&json!(true)) {
                ", rounded up"
            } else {
                ", rounded down"
            };
            for on in self.amount(of, &on) {
                found.extend(self.lit(&on, way));
            }
        }
        if let Some(fields) = amount
            .get("Total")
            .and_then(|total| Self::fields(total, &["of", "stat"]))
            && let (Some(name), Some(stat)) = (
                fields.get("of").and_then(everywhere),
                fields.get("stat").and_then(stat_word),
            )
            && let Some(index) = place.find(super::clx_names::plain(name), true)
        {
            // The one card named, wherever it is: "that card's mana value".
            if place.said[index].many {
                if let Some(on) = self.lit(place, &format!("the total {stat} of")) {
                    found.extend(Self::places(self.object(name, &on)));
                }
            } else {
                for on in self.owner(name, place) {
                    found.extend(self.lit(&on, stat));
                }
            }
        }
        found.extend(self.held_amount(amount, place));
        found.extend(self.halved(amount, place));
        found.extend(self.two_sides(amount, place));
        for (key, words) in [("Greatest", "the greatest"), ("Total", "the total")] {
            let joint = if key == "Total" { "of" } else { "among" };
            if let Some(fields) = amount
                .get(key)
                .and_then(|most| Self::fields(most, &["of", "stat"]))
                && let (Some(sel), Some(stat)) = (
                    fields.get("of").and_then(Value::as_array),
                    fields.get("stat").and_then(stat_word),
                )
                && let Some(on) = self.lit(place, &format!("{words} {stat} {joint}"))
            {
                found.extend(self.group(sel, true, &on).into_iter().map(|(on, _)| on));
            }
        }
        if let Some(name) = amount.get("Bound").and_then(Value::as_str)
            && let Some(name) = name.strip_suffix("~moved")
            && let Some(index) = place.find(&json!({ "Bound": name }), true)
        {
            for noun in &place.said[index].nouns {
                if let Some((done, noun)) = noun.split_once(' ')
                    && place.alone(index, done)
                {
                    let noun = super::clx_names::many(noun);
                    found.extend(self.lit(place, &format!("the number of {noun} {done} this way")));
                }
            }
        }
        if let Some(name) = amount.get("Bound").and_then(Value::as_str)
            && let Some((_, value)) = place.lets.iter().find(|(known, _)| known == name)
        {
            found.extend(self.amount(value, place));
        }
        found.extend(self.total_of_those(amount, place));
        found.extend(self.worded("amount", amount, place));
        found.extend(self.difference(amount, place));
        found.extend(self.rolled(amount, place));
        found.extend(self.measured(amount, place));
        found.extend(self.cle3_put_into_graveyard(amount, place));
        found.extend(self.more_amounts(amount, place));
        if let Some(of) = amount.get("AnyCounters")
            && let Some(on) = self.lit(place, "the number of counters on")
        {
            found.extend(Self::places(self.object(of, &on)));
        }
        if found.is_empty() {
            let frame = json!({ "GainLife": { "amount": amount } });
            found = self.leaf_after(&frame, &["you", "gain", "life", "equal", "to"], place);
        }
        found
    }

    /// The words of the keyword the other writers use.
    pub(super) fn keyword(&self, keyword: &Value) -> Vec<String> {
        let frame = json!({ "Spell": {
            "targets": [{ "what": { "Object": [{ "Type": "Creature" }] } }],
            "effects": [{ "Continuous": {
                "affected": { "Target": 0 },
                "mods": [{ "AddKeyword": keyword }],
                "duration": "UntilEndOfTurn",
            } }],
        } });
        let mut found: Vec<String> = self
            .leaf(&frame)
            .iter()
            .filter_map(|words| {
                let line = words.join(" ");
                let word = line
                    .strip_prefix("target creature gains ")?
                    .strip_suffix(" until end of turn")?;
                Some(word.to_owned())
            })
            .collect();
        found.extend(plain_keyword(keyword));
        found.extend(super::czc_words::texts("kw", keyword));
        found.extend(self.its_colors(keyword));
        found.sort();
        found.dedup();
        found
    }

    /// A condition after "if" or "as long as".
    #[expect(clippy::too_many_lines, reason = "one case after the other")]
    pub(super) fn condition(&self, condition: &Value, place: &Place) -> Vec<Place> {
        if !self.work() {
            return Vec::new();
        }
        let mut found = self.life_or_named(condition, place);
        found.extend(self.worded("cond", condition, place));
        found.extend(self.done_this_way(condition, place));
        found.extend(self.shares_with_held(condition, place));
        found.extend(self.clread24_compared(condition, place));
        found.extend(self.has_the_chosen_name(condition, place));
        found.extend(self.on_a_creature(condition, place));
        // Of an enchanted or equipped creature it goes without saying that it is a creature.
        let host = &condition["Matches"];
        if host["subject"] == "Attached"
            && let [kind, rest @ ..] = super::clx_steps::list(host, "selector")
            && !rest.is_empty()
            && *kind == json!({ "Type": "Creature" })
            && self.words.iter().any(|word| word == "creature")
        {
            let plain = json!({ "Matches": { "subject": "Attached", "selector": rest } });
            found.extend(self.condition(&plain, place));
        }
        if let Some(matches) = condition.get("Matches")
            && let Some(fields) = Self::fields(matches, &["subject", "selector"])
            && let (Some(subject), Some(sel)) = (
                fields.get("subject"),
                fields.get("selector").and_then(Value::as_array),
            )
        {
            found.extend(self.is_a(subject, sel, true, place));
        }
        if let Some(count) = condition.get("CountOf")
            && let Some(fields) = Self::fields(count, &["subject", "selector", "op", "right"])
            && let (Some(subject), Some(sel)) = (
                fields.get("subject"),
                fields.get("selector").and_then(Value::as_array),
            )
            && !sel.is_empty()
            && let Some(index) = place.find(super::clx_names::plain(subject), true)
            && place.said[index].many
        {
            if fields.get("op") == Some(&json!("Ge")) && fields.get("right") == Some(&json!(1)) {
                found.extend(self.this_way(subject, sel, place));
            }
        } else if let Some(count) = condition.get("CountOf")
            && let Some(fields) = Self::fields(count, &["subject", "selector", "op", "right"])
            && let (Some(subject), Some(sel)) = (
                fields.get("subject"),
                fields.get("selector").and_then(Value::as_array),
            )
            && !sel.is_empty()
            && place.find(super::clx_names::plain(subject), true).is_some()
        {
            let (op, right) = (fields.get("op"), fields.get("right"));
            let one = right == Some(&json!(1));
            if one && (op == Some(&json!("Ge")) || op == Some(&json!("Eq"))) {
                found.extend(self.this_way(subject, sel, place));
            }
            if one && (op == Some(&json!("Ge")) || op == Some(&json!("Eq"))) {
                found.extend(self.is_a(subject, sel, true, place));
            } else if (one && op == Some(&json!("Lt")))
                || (right == Some(&json!(0)) && op == Some(&json!("Eq")))
            {
                found.extend(self.is_a(subject, sel, false, place));
            }
        }
        if let Some(compare) = condition.get("Compare")
            && let Some(fields) = Self::fields(compare, &["left", "op", "right"])
            && let (Some(left), Some(op), Some(right)) = (
                fields.get("left"),
                fields.get("op").and_then(Value::as_str),
                fields.get("right"),
            )
        {
            found.extend(self.compare(left, op, right, place));
        }
        if let Some(not) = condition.get("Not")
            && let Some(matches) = not.get("Matches")
            && let Some(fields) = Self::fields(matches, &["subject", "selector"])
            && let (Some(subject), Some(sel)) = (
                fields.get("subject"),
                fields.get("selector").and_then(Value::as_array),
            )
        {
            found.extend(self.is_a(subject, sel, false, place));
        }
        if let Some(all) = condition.get("All").and_then(Value::as_array) {
            let mut places = vec![place.clone()];
            for (at, one) in all.iter().enumerate() {
                let mut next = Vec::new();
                for on in &places {
                    let on = if at == 0 {
                        Some(on.clone())
                    } else {
                        self.lit(on, "and")
                    };
                    if let Some(on) = on {
                        next.extend(self.condition(one, &on));
                    }
                }
                places = next;
            }
            found.extend(places);
        }
        found.extend(self.told_condition(condition, place));
        found.extend(self.hurt_this_way(condition, place));
        let frame = json!({ "If": { "condition": condition, "then": [{ "Proliferate": {} }] } });
        found.extend(self.leaf_between(&frame, &["if"], &[",", "proliferate"], place));
        found.extend(self.leaf_between(&frame, &["proliferate", "if"], &[], place));
        Self::few(&mut found);
        found
    }

    /// "A land card is discarded this way", "you sacrificed a creature this way".
    fn this_way(&self, subject: &Value, sel: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(index) = place.find(super::clx_names::plain(subject), true) else {
            return found;
        };
        let mut card = sel.to_vec();
        card.push(json!({ "In": "Pile" }));
        let done: Vec<&str> = place.said[index]
            .nouns
            .iter()
            .filter_map(|noun| noun.split_once(' '))
            .map(|(done, _)| done)
            .filter(|done| place.alone(index, done))
            .collect();
        for done in done {
            let sel = if done == "sacrificed" { sel } else { &card[..] };
            for (on, _) in self.one_of(sel, false, place) {
                for verb in ["is", "was"] {
                    found.extend(self.lit(&on, &format!("{verb} {done} this way")));
                }
            }
            if let Some(on) = self.lit(place, &format!("you {done}")) {
                for (on, _) in self.one_of(sel, false, &on) {
                    found.extend(self.lit(&on, "this way"));
                }
            }
        }
        found
    }

    /// "It attacked this turn".
    fn did_this_turn(&self, subject: &Value, what: &Value, place: &Place) -> Vec<Place> {
        let words = match what.as_str() {
            Some("AttackedThisTurn") => "attacked this turn",
            Some("EnteredThisTurn") => "entered this turn",
            Some("DamagedThisTurn") => "was dealt damage this turn",
            _ => return Vec::new(),
        };
        let subjects = self.object(subject, place).into_iter();
        subjects
            .filter_map(|(on, _)| self.lit(&on, words))
            .collect()
    }

    /// "It's a creature", "that card was red", "~ isn't tapped".
    fn is_a(&self, subject: &Value, sel: &[Value], yes: bool, place: &Place) -> Vec<Place> {
        if yes
            && let [one] = sel
            && let Some(card) = one.get("CardIs").and_then(Value::as_array)
        {
            return self.cle3_is_card(subject, card, place);
        }
        // A face-down permanent is a creature whatever card lies under it: its kind says nothing of the card.
        let hidden = self.words.iter().any(|word| word == "face-down");
        if hidden
            && sel.iter().any(|item| item.get("Type").is_some())
            && self.words.iter().any(|word| word == "card")
        {
            return Vec::new();
        }
        let mut starts: Vec<Place> = Vec::new();
        let short = if yes {
            &["it's", "he's", "she's"][..]
        } else {
            &[
                "it isn't",
                "it's not",
                "it wasn't",
                "he wasn't",
                "she wasn't",
            ][..]
        };
        // "It's" is one word: the name must be the one "it" can stand for.
        for words in short {
            if let Some(on) = self.lit(place, words) {
                let probe = Self::only(subject, place);
                if let Some(said) = probe {
                    starts.push(Place { at: on.at, ..said });
                }
            }
        }
        for (on, _) in self.object(subject, place) {
            let verbs = if yes {
                &["is", "are", "was", "were"][..]
            } else {
                &["isn't", "aren't", "wasn't", "weren't"][..]
            };
            starts.extend(verbs.iter().filter_map(|verb| self.lit(&on, verb)));
        }
        starts.extend(self.it_was(subject, yes, place));
        let mut found = match neither(sel) {
            Some(any) if yes => self.is_a(subject, &[any], false, place),
            _ => Vec::new(),
        };
        if yes && let [one] = sel {
            found.extend(self.did_this_turn(subject, one, place));
        }
        found.extend(self.has_it(subject, sel, yes, place));
        // The kind it was named by is no word of its own: "that creature is red".
        let named: Vec<Value> = match place.find(super::clx_names::plain(subject), true) {
            Some(at) => sel
                .iter()
                .filter(|item| {
                    let kind = item.get("Type").and_then(Value::as_str);
                    let nouns = &place.said[at].nouns;
                    !kind.is_some_and(|kind| nouns.contains(&kind.to_lowercase()))
                })
                .cloned()
                .collect(),
            None => Vec::new(),
        };
        if let [one] = named.as_slice()
            && sel.len() > 1
        {
            for on in &starts {
                found.extend(self.adjective_alone(one, on));
            }
        }
        // "It's an enchantment" of an enchanted creature.
        if !named.is_empty() && named.len() < sel.len() {
            for on in &starts {
                let ends = self.one_of(&named, false, on).into_iter();
                found.extend(ends.map(|(on, _)| on));
            }
        }
        for on in starts {
            // The noun alone: "a creature card" of a card, "a creature" of a permanent; an adjective alone.
            for (on, _) in self.one_of(sel, false, &on) {
                found.push(on);
            }
            for zone in ["Pile", "Graveyard", "Exile"] {
                let extra = json!({ "In": zone });
                let mut card: Vec<Value> = sel.to_vec();
                if card.iter().any(|item| item.get("In").is_some()) {
                    continue;
                }
                card.push(extra);
                for (on, _) in self.one_of(&card, false, &on) {
                    found.push(on);
                }
            }
            if let [one] = sel {
                found.extend(self.adjective_alone(one, &on));
            }
        }
        found
    }

    /// Whether the count of a group and the like compares as the clause says: "you control three or more creatures",
    /// "its power is 4 or greater", "X is 5 or more".
    fn compare(&self, left: &Value, op: &str, right: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        if let Some(sel) = left.get("Count").and_then(Value::as_array) {
            found.extend(self.controls(sel, op, right, place));
        }
        // "If X is three or more" after "where X is ...".
        let known = (left != "X" && Self::x_is(place, left)).then(|| self.lit(place, "x"));
        let mut starts = self.amount(left, place);
        starts.extend(known.flatten());
        for on in starts {
            let Some(on) = self.lit(&on, "is") else {
                continue;
            };
            let words = match op {
                "Ge" => &["or greater", "or more"][..],
                "Le" => &["or less"][..],
                "Eq" => &[""][..],
                _ => &[][..],
            };
            for after in self.number(right, &on) {
                found.extend(words.iter().filter_map(|word| self.lit(&after, word)));
            }
            let head = match op {
                "Ge" => "greater than or equal to",
                "Gt" => "greater than",
                "Le" => "less than or equal to",
                "Lt" => "less than",
                "Eq" => "equal to",
                _ => continue,
            };
            if let Some(on) = self.lit(&on, head) {
                let after = self.amount(right, &on).into_iter();
                found.extend(after.map(|on| Self::compared_so(left, op, right, on)));
            }
        }
        found
    }

    /// "You control three or more artifacts", "an opponent controls no creatures", "you control a Wolf".
    fn controls(&self, sel: &[Value], op: &str, right: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(at) = sel
            .iter()
            .position(|item| item.get("ControlledBy").is_some())
        else {
            return found;
        };
        let who = &sel[at]["ControlledBy"];
        if who == "Opponents" && op == "Eq" && right == &json!(0) {
            let mut rest = sel.to_vec();
            rest.remove(at);
            if let Some(on) = self.lit(place, "your opponents control no") {
                found.extend(self.group(&rest, true, &on).into_iter().map(|(on, _)| on));
            }
            if let Some(on) = self.lit(place, "no opponent controls") {
                found.extend(self.one_of(&rest, false, &on).into_iter().map(|(on, _)| on));
            }
        }
        // One of several opponents who control some is not all of them together.
        if who == "Opponents" || who == "EachPlayer" {
            return found;
        }
        let mut rest = Self::besides(sel).unwrap_or_else(|| sel.to_vec());
        rest.remove(at);
        for (on, bare) in self.player(who, place) {
            let Some(control) = self.lit(&on, if bare { "control" } else { "controls" }) else {
                let not = if bare {
                    "don't control"
                } else {
                    "doesn't control"
                };
                let none = (op == "Eq" && right == &json!(0)) || (op == "Lt" && right == &json!(1));
                if none && let Some(on) = self.lit(&on, not) {
                    found.extend(self.one_of(&rest, false, &on).into_iter().map(|(on, _)| on));
                }
                continue;
            };
            if op == "Ge" && right == &json!(1) {
                found.extend(
                    self.one_of(&rest, false, &control)
                        .into_iter()
                        .map(|(on, _)| on),
                );
            }
            let number = match (op, right.as_i64()) {
                ("Ge", Some(_)) => Some((right.clone(), "or more")),
                ("Le", Some(_)) => Some((right.clone(), "or fewer")),
                ("Eq", Some(0)) => {
                    if let Some(on) = self.lit(&control, "no") {
                        found.extend(self.group(&rest, true, &on).into_iter().map(|(on, _)| on));
                    }
                    None
                }
                ("Eq", Some(_)) => {
                    for on in self.number(right, &control) {
                        found.extend(self.group(&rest, true, &on).into_iter().map(|(on, _)| on));
                    }
                    None
                }
                _ => None,
            };
            if let Some((number, tail)) = number {
                for on in self.number(&number, &control) {
                    if let Some(on) = self.lit(&on, tail) {
                        found.extend(self.group(&rest, true, &on).into_iter().map(|(on, _)| on));
                    }
                }
            }
        }
        found
    }
}

/// The words of a keyword that is a name alone, or a name and a number: "first strike", "toxic 1".
pub(super) fn plain_keyword(keyword: &Value) -> Option<String> {
    if let Some(cost) = keyword.get("Equip").and_then(Value::as_str) {
        return Some(format!("equip {}", cost.to_lowercase()));
    }
    if let Some(to) = keyword.get("EquipTo")
        && let [kind] = super::clx_steps::list(to, "to")
        && let (Some(kind), Some(cost)) = (kind.get("Subtype"), to["cost"].as_str())
        && to.as_object().is_some_and(|fields| fields.len() == 2)
    {
        let kind = kind.as_str()?.to_lowercase();
        return Some(format!("equip {kind} {}", cost.to_lowercase()));
    }
    if let Some(from) = super::czb_small::from_colors(keyword) {
        return Some(from);
    }
    let (name, number) = match (keyword.as_str(), super::clx_steps::entry(keyword)) {
        (Some(name), _) => (name, None),
        (None, Some((name @ ("Toxic" | "Annihilator" | "Bushido" | "Rampage"), number))) => {
            (name, Some(number.as_u64()?))
        }
        _ => return None,
    };
    let mut words = String::new();
    for letter in name.chars() {
        if letter.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(letter.to_lowercase());
    }
    if let Some(number) = number {
        words.push(' ');
        words.push_str(&number.to_string());
    }
    Some(words)
}

/// The name whose cards an amount counts, wherever they are by now: as many as the step moved.
pub(super) fn moved(amount: &Value) -> Option<&str> {
    everywhere(amount.get("Count")?)?.get("Bound")?.as_str()
}

/// The quality of lying in any zone.
pub(super) fn any_zone() -> Value {
    json!({ "AnyOf": [
        { "In": "Battlefield" }, { "In": "Hand" }, { "In": "Library" },
        { "In": "Graveyard" }, { "In": "Exile" }, { "In": "Stack" }
    ] })
}

/// The name of the cards a selector takes wherever they are by now.
fn everywhere(sel: &Value) -> Option<&Value> {
    let sel = sel.as_array()?;
    let [one, zones] = sel.as_slice() else {
        return None;
    };
    (*zones == any_zone()).then_some(one.get("Is")?)
}

/// "It isn't a creature or Vehicle": what an object is none of, when `sel` only says what it is not.
fn neither(sel: &[Value]) -> Option<Value> {
    let not: Vec<Value> = sel
        .iter()
        .filter_map(|item| item.get("Not").cloned())
        .collect();
    (sel.len() > 1 && not.len() == sel.len()).then(|| json!({ "AnyOf": not }))
}
