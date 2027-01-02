//! clx: an ability written toward a printed clause. The other writers make every wording of an ability and compare; one
//! of many parts has more wordings than can be made. This writer walks the data and the clause together: each part of the
//! data has its few phrases, and only those the clause goes on with are followed, so the work grows with the clause.
//!
//! A clause is written when every part of the data was said by it, in an order that means the same, and no word is left.
//! A field of the data no rule here knows refuses the ability. Parts the other writers word alone are taken from them:
//! the objects a part names are put in as targets of rare kinds, and their words are changed for the name the clause
//! uses there (`clx_names`).

use crate::seek::Seek as _;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use serde_json::{Map, Value, json};

use super::clbeside_one_move::{Moves, listing, moves};
use super::clread16_named::unnamed;
use super::clx_host::{Ability, written_variants};
use super::clx_names::{many as plural, names_player, plain, you};
use super::clx_text::{Doer, Place, Said, words_of};

/// The most steps of work for one clause.
const WORK: usize = 60_000;
/// The most wordings of a part taken from the other writers.
const LEAVES: usize = 400;
/// The most places kept between two steps.
const PLACES: usize = 48;
/// The most abilities one clause asks the other writers for.
const ASKED: usize = 32;
/// The most wordings one ability may have for the others to be asked for as well.
const WORDED: usize = 40_000;
/// The most work of the other writers for one part, and the work of each ability they write anew for it: what they word
/// at all they word within it.
const PART: (usize, usize) = (6_000, 30);
/// The asks one part costs that they have no words for within that work: its longer runs would cost the same again.
const DEAR: usize = 32;
/// The most steps of a part that is asked for still when longer parts were too dear.
const SHORT: usize = 3;
/// The most steps, those inside other steps counted, of a part the other writers are asked for; a longer run is walked.
const STEPS: usize = 6;

/// How many steps an ability has, those inside its other steps counted.
fn steps_in(value: &Value) -> usize {
    match value {
        Value::Object(fields) => fields
            .iter()
            .map(|(key, inner)| {
                let here = ["effects", "then", "otherwise"].contains(&key.as_str());
                steps_in(inner) + inner.as_array().filter(|_| here).map_or(0, Vec::len)
            })
            .sum(),
        Value::Array(items) => items.iter().map(steps_in).sum(),
        _ => 0,
    }
}

/// The rare kinds that stand for the objects a part names.
const KINDS: [&str; 4] = ["Zubera", "Brushwagg", "Thrull", "Homarid"];

/// The wordings of the parts asked for so far, by their data.
type Leaves = RefCell<HashMap<String, Rc<Vec<Vec<String>>>>>;

/// The clause and the targets of the ability that is written toward it.
pub(super) struct Script<'a> {
    /// The words of the clause.
    pub(super) words: &'a [String],
    /// The targets the steps name by number.
    pub(super) targets: &'a [Value],
    /// The work left.
    left: &'a Cell<usize>,
    /// The abilities the other writers may still be asked for.
    ask: &'a Cell<usize>,
    /// What the parts that were too dear take from the longer ones.
    dear: &'a Cell<usize>,
    /// What the other writers worded.
    leaves: &'a Leaves,
    /// How far the walk came.
    pub(super) reach: &'a RefCell<Reach>,
}

/// How far a walk came in its clause: where the last whole step ended and what could not be said after it.
#[derive(Debug, Clone, Default)]
pub struct Reach {
    /// The words of the clause.
    pub words: Vec<String>,
    /// The word after the last whole step.
    pub whole: usize,
    /// The word after the last one any part said.
    pub far: usize,
    /// The step that stands after the last whole one, empty when none is left.
    pub next: String,
}

/// What stands for an object or a player in a part.
#[derive(Clone)]
struct Stand {
    /// Its words after "target".
    word: String,
    /// What it stands for.
    name: Value,
    /// Whether it is a player.
    player: bool,
}

/// A part put in the shape of an ability the other writers can be asked for.
#[derive(Clone)]
pub(super) struct Stood {
    /// The ability.
    pub(super) ability: Value,
    /// What stands for what in it.
    stands: Vec<Stand>,
    /// The targets it chooses itself.
    pub(super) reals: Vec<(u64, Value)>,
    /// The quoted abilities, each with a cost of its own number in its place.
    quotes: Vec<Value>,
    /// The group the kind [`GROUP`] stands for.
    pub(super) group: Option<Vec<Value>>,
    /// The amounts the numbers from [`AMOUNT`] on stand for.
    pub(super) amounts: Vec<Value>,
}

/// The number that stands for the first amount.
const AMOUNT: usize = 17;

/// The numbers that stand for amounts, as words.
const AMOUNT_WORDS: [&str; 3] = ["seventeen", "eighteen", "nineteen"];

/// Which players named by what they control or own get a stand-in of their own.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Whole {
    /// Those named before.
    Said,
    /// Every one.
    All,
    /// None: they are said by the object's.
    None,
    /// None, and the targets the steps choose have what stands for them too.
    Targets,
}

/// The rare kind that stands for the group an event is about.
const GROUP: &str = "Kavu";

/// The words for a thing named before.
const PRONOUNS: [&str; 5] = ["it", "its", "it's", "itself", "one"];

/// Steps with a number for each amount the other writers may have no words for, and a kind for their group.
#[derive(Default)]
pub(super) struct Swap {
    /// The steps.
    pub(super) data: Value,
    /// The amounts.
    pub(super) amounts: Vec<Value>,
    /// The group.
    pub(super) group: Option<Vec<Value>>,
    /// Whether the amount is said by "for each" and the number is its factor.
    pub(super) each: bool,
    /// Which of the steps hold the amounts or the group.
    counted: Vec<bool>,
}

impl Swap {
    /// The ways to put numbers and a kind into the data.
    pub(super) fn of(data: &Value) -> Vec<Swap> {
        let mut found = Vec::new();
        for (amounts, group, each) in [
            (true, false, true),
            (true, false, false),
            (false, true, false),
            (true, true, false),
        ] {
            let mut swap = Swap {
                data: data.clone(),
                each,
                ..Swap::default()
            };
            let mut value = std::mem::take(&mut swap.data);
            swap.change(&mut value, "", amounts, group);
            sized_as_printed(&mut value);
            swap.counted = match (data, &value) {
                (Value::Array(was), Value::Array(now)) => {
                    was.iter().zip(now).map(|(was, now)| was != now).collect()
                }
                _ => Vec::new(),
            };
            swap.data = value;
            let fits = (!amounts || !swap.amounts.is_empty())
                && group == swap.group.is_some()
                && (!each || swap.amounts.len() == 1);
            if fits {
                found.push(swap);
            }
        }
        found
    }

    /// Changes the value under `key`.
    fn change(&mut self, value: &mut Value, key: &str, amounts: bool, group: bool) {
        let counts = matches!(
            key,
            "amount"
                | "count"
                | "power"
                | "toughness"
                | "size"
                | "at_most"
                | "value"
                | "times"
                | "AnyColor"
        );
        let bounds = value.get("min").is_some() || value.get("max").is_some();
        if amounts && counts && !bounds && (value.is_object() || *value == "Triggering") {
            let mut number = AMOUNT;
            if self.each {
                number = match value.get("Times") {
                    Some(times) => match times.get("by").and_then(Value::as_u64) {
                        Some(by) => usize::try_from(by).unwrap_or(1),
                        None => return,
                    },
                    None => 1,
                };
            }
            let at = self
                .amounts
                .iter()
                .position(|known| known == value)
                .unwrap_or_else(|| {
                    self.amounts.push(value.clone());
                    self.amounts.len() - 1
                });
            *value = json!(if self.each { number } else { number + at });
            return;
        }
        if group
            && self.group.is_none()
            && let Some(sel) = value.get("Each").and_then(Value::as_array)
            && !sel.is_empty()
            && !sel.iter().any(|item| item == "This")
        {
            self.group = Some(sel.clone());
            *value = json!({ "Each": [{ "Subtype": GROUP }] });
            return;
        }
        match value {
            Value::Object(map) => {
                // "With mana value X or less": what a characteristic is compared to is an amount too.
                let compares = map.contains_key("stat") && map.contains_key("op");
                for (key, child) in map.iter_mut() {
                    if !matches!(key.as_str(), "GrantAbility" | "abilities") {
                        let key = if compares && key == "to" {
                            "count"
                        } else {
                            key
                        };
                        self.change(child, key, amounts, group);
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.change(item, "", amounts, group);
                }
            }
            _ => {}
        }
    }
}

impl Stood {
    /// How many objects the steps are about: what they were given, what they target and what they make or find.
    fn objects(&self, steps: &[Value]) -> usize {
        let given = self.stands.iter().filter(|stand| !stand.player).count();
        let chosen = self
            .reals
            .iter()
            .filter(|(_, spec)| spec["what"].get("Object").is_some())
            .count();
        let new = steps.iter().filter(|step| makes(step)).count();
        let own = usize::from(self.ability.to_string().contains("\"This\""));
        given + chosen + new + own
    }
}

/// Tokens of a counted size with a number in its place, as tokens of that power and toughness.
fn sized_as_printed(value: &mut Value) {
    if let Some(sized) = value.get("Sized")
        && let Some(size) = sized["size"].as_u64()
        && let Some(token) = sized["token"].as_object()
    {
        let mut token = token.clone();
        let tough = sized.get("toughness").cloned().unwrap_or(json!(size));
        token.insert("power".to_owned(), json!(size));
        token.insert("toughness".to_owned(), tough);
        *value = json!({ "Custom": token });
        return;
    }
    match value {
        Value::Object(map) => map.values_mut().for_each(sized_as_printed),
        Value::Array(items) => items.iter_mut().for_each(sized_as_printed),
        _ => {}
    }
}

/// Whether the words name an object as "that creature" or the like.
fn that_object(words: &[String]) -> bool {
    let nouns = [
        "creature",
        "card",
        "permanent",
        "creature's",
        "card's",
        "permanent's",
    ];
    words
        .windows(2)
        .any(|pair| pair[0] == "that" && nouns.contains(&pair[1].as_str()))
}

/// Whether a target is said to be other than the card itself.
fn other_than_card(spec: &Value) -> bool {
    let sel = spec["what"].get("Object").and_then(Value::as_array);
    sel.is_some_and(|sel| {
        sel.iter()
            .any(|item| item == "Other" || *item == json!({ "Not": { "Is": "This" } }))
    })
}

/// Whether a step makes or finds something new to name.
fn makes(step: &Value) -> bool {
    super::clx_steps::entry(step).is_some_and(|(kind, body)| {
        kind == "CreateToken"
            || (body.get("as").is_some()
                && !["what", "on"]
                    .iter()
                    .any(|key| body.get(key).is_some_and(|what| what.get("Each").is_none())))
    })
}

/// The place in which a run of steps is worded: what one of them makes is named before what a later one is about.
fn amid(steps: &[Value], place: &Place) -> Place {
    let before = steps.split_last().map_or(&[][..], |(_, before)| before);
    if !before.iter().any(makes) {
        return place.clone();
    }
    Place {
        said: Script::told(before, place.clone()).said,
        ..place.clone()
    }
}

/// The generic mana that stands for the first quoted ability.
const QUOTED: usize = 90;

/// Whether a step puts a card onto the battlefield and a later one changes its types, colors or size: the change comes
/// after it entered.
fn is_after_it_enters(value: &Value) -> bool {
    let changes = |step: &Value, moved: &[&Value]| {
        let change = &step["Continuous"];
        moved.contains(&&change["affected"])
            && change["mods"].as_array().into_iter().flatten().any(|one| {
                let name = super::clx_steps::entry(one)
                    .map_or_else(|| one.as_str(), |(name, _)| Some(name));
                name.is_some_and(|name| {
                    (name.starts_with("Add") && name != "AddKeyword")
                        || (name.starts_with("Set") && name != "SetController")
                })
            })
    };
    match value {
        Value::Array(steps) => {
            let bound: Vec<Value> = (steps.iter())
                .filter_map(|step| step["Move"].get("as"))
                .map(|name| json!({ "Bound": name }))
                .collect();
            let enters = |step: &&Value| step["Move"]["to"].get("Battlefield").is_some();
            let mut moved: Vec<&Value> = bound.iter().collect();
            moved.extend(
                steps
                    .iter()
                    .filter(enters)
                    .map(|step| &step["Move"]["what"]),
            );
            (steps.iter().any(|step| enters(&step))
                && steps.iter().any(|step| changes(step, &moved)))
                || steps.iter().any(is_after_it_enters)
        }
        Value::Object(fields) => fields.values().any(is_after_it_enters),
        _ => false,
    }
}

/// Whether a mode has the name the clause prints but for its capitals, which the words compared here have lost.
fn renames_a_mode(value: &Value, clause: &str) -> bool {
    match value {
        Value::Array(all) => all.iter().any(|one| renames_a_mode(one, clause)),
        Value::Object(fields) => fields.iter().any(|(key, one)| match one.as_str() {
            Some(name) if key == "label" => {
                !clause.contains(name) && clause.to_lowercase().contains(&name.to_lowercase())
            }
            _ => renames_a_mode(one, clause),
        }),
        _ => false,
    }
}

/// Whether a clause says what something "is" outside quotes: said of a card an effect puts onto the battlefield, it is
/// that from the moment it enters (CR 611.2e). What it "still" is changes nothing.
fn says_what_it_is(clause: &str) -> bool {
    clause.split('"').step_by(2).any(|part| {
        let words = words_of(part);
        words.iter().enumerate().any(|(at, word)| {
            matches!(word.as_str(), "it's" | "they're" | "that's" | "is" | "are")
                && words.get(at + 1).is_none_or(|next| next != "still")
        })
    })
}

/// Whether the clause is a wording of the ability.
pub fn clx_says(ability: &Ability, clause: &str) -> bool {
    clx_walk(ability, clause).0
}

/// Whether the clause is a wording of the ability, and how far the walk came in it.
pub fn clx_walk(ability: &Ability, clause: &str) -> (bool, Reach) {
    match moves(ability) {
        Moves::None => walk_told(ability, clause),
        Moves::Apart => (false, Reach::default()),
        Moves::AtOnce(listed) => {
            let (said, reach) = listing(|| walk_told(&listed, clause));
            if said {
                (said, reach)
            } else {
                walk_told(ability, clause)
            }
        }
    }
}

/// [`clx_walk`] before several groups moved at once are told apart from groups moved one after another.
fn walk_told(ability: &Ability, clause: &str) -> (bool, Reach) {
    // "That player" of an event is the player of it: of who controls its object now the walk says it nowhere.
    if super::cl20_that_player::other_player(ability, clause) {
        return (false, Reach::default());
    }
    let (said, reach) = walk(ability, clause);
    if !said && let Some(as_controller) = super::cl20_that_player::as_controller(ability, clause) {
        let (said, other) = walk(&as_controller, clause);
        if said || other.far > reach.far {
            return (said, other);
        }
    }
    (said, reach)
}

/// [`clx_walk`] of rules whose player is told by the words alone.
fn walk(ability: &Ability, clause: &str) -> (bool, Reach) {
    let reach = RefCell::new(Reach::default());
    // What the writers may not say of these rules the walk may not either.
    if super::clifd_held::refuses(ability, clause) {
        return (false, reach.into_inner());
    }
    if super::written_memo::sharing(|| says(ability, clause, &reach)) {
        return (true, reach.into_inner());
    }
    let Ok(value) = serde_json::to_value(ability) else {
        return (false, reach.into_inner());
    };
    // The same rules once more without the names nothing uses, and in the plain form.
    for again in [unnamed(&value), super::czb_plain::plain_form(&value)]
        .into_iter()
        .flatten()
    {
        let Ok(ability) = serde_json::from_value::<Ability>(again) else {
            continue;
        };
        let other = RefCell::new(Reach::default());
        let said = super::written_memo::sharing(|| says(&ability, clause, &other));
        if said || other.borrow().far > reach.borrow().far {
            reach.replace(other.into_inner());
        }
        if said {
            return (true, reach.into_inner());
        }
    }
    // Who puts the counters is held against the player the steps name; the words are those of the same rules without it.
    if let super::clputb_by::Putter::Named(plain) = super::clputb_by::plain(ability) {
        let (said, other) = clx_walk(&plain, clause);
        if said || other.far > reach.borrow().far {
            return (said, other);
        }
    }
    (false, reach.into_inner())
}

/// [`clx_says`] with where the walk came to.
fn says(ability: &Ability, clause: &str, reach: &RefCell<Reach>) -> bool {
    let words = words_of(clause);
    reach.borrow_mut().words.clone_from(&words);
    let mut end = words.len();
    while end > 0 && words[end - 1] == "." {
        end -= 1;
    }
    let (left, ask, leaves) = (Cell::new(WORK), Cell::new(ASKED), Leaves::default());
    let dear = Cell::new(0);
    let Ok(value) = serde_json::to_value(ability) else {
        return false;
    };
    if renames_a_mode(&value, clause) {
        return false;
    }
    if is_after_it_enters(&value) && says_what_it_is(clause) {
        return false;
    }
    // The caller compared the other writers' wordings of the whole ability already, and they are the dearest to ask for.
    leaves
        .borrow_mut()
        .insert(value.to_string(), Rc::new(Vec::new()));
    let script = Script {
        words: &words[..end],
        targets: &[],
        left: &left,
        ask: &ask,
        dear: &dear,
        leaves: &leaves,
        reach,
    };
    script
        .ability(&value, &Place::start(0))
        .iter()
        .any(|place| place.at == end)
}

impl Script<'_> {
    /// Takes one step of work; whether there was any left.
    pub(super) fn work(&self) -> bool {
        let left = self.left.get();
        self.left.set(left.saturating_sub(1));
        left > 0
    }

    /// Notes that a part said the words before `at`.
    fn came(&self, at: usize) {
        let mut reach = self.reach.borrow_mut();
        reach.far = reach.far.max(at);
    }

    /// Notes that a whole step ended before `at` and what stands after it.
    pub(super) fn ended(&self, at: usize, next: Option<&Value>) {
        let mut reach = self.reach.borrow_mut();
        reach.far = reach.far.max(at);
        if at > reach.whole || (at == reach.whole && next.is_none()) {
            reach.whole = at;
            reach.next = next.map_or_else(String::new, Value::to_string);
        }
    }

    /// The same clause with other targets.
    pub(super) fn with_targets<'b>(&'b self, targets: &'b [Value]) -> Script<'b> {
        Script {
            words: self.words,
            targets,
            left: self.left,
            ask: self.ask,
            dear: self.dear,
            leaves: self.leaves,
            reach: self.reach,
        }
    }

    /// The same targets with another clause.
    pub(super) fn with_words<'b>(&'b self, words: &'b [String]) -> Script<'b> {
        Script {
            words,
            targets: self.targets,
            left: self.left,
            ask: self.ask,
            dear: self.dear,
            leaves: self.leaves,
            reach: self.reach,
        }
    }

    /// The place after these words, or none.
    pub(super) fn lit(&self, place: &Place, words: &str) -> Option<Place> {
        let mut at = place.at;
        for word in words.split(' ').filter(|word| !word.is_empty()) {
            let (word, comma) = match word.strip_suffix(',') {
                Some(head) if !head.is_empty() => (head, true),
                _ => (word, false),
            };
            if self.words.get(at).is_none_or(|here| here != word) {
                return None;
            }
            at += 1;
            if comma {
                if self.words.get(at).is_none_or(|here| here != ",") {
                    return None;
                }
                at += 1;
            }
        }
        self.came(at);
        Some(Place {
            at,
            ..place.clone()
        })
    }

    /// The fields of the data when it has no other than these.
    pub(super) fn fields<'v>(value: &'v Value, known: &[&str]) -> Option<&'v Map<String, Value>> {
        value
            .as_object()
            .filter(|fields| fields.keys().all(|key| known.contains(&key.as_str())))
    }

    /// Keeps the places apart and few.
    pub(super) fn few(places: &mut Vec<Place>) {
        let mut kept: Vec<Place> = Vec::new();
        for place in places.drain(..) {
            if kept.len() < PLACES && !kept.contains(&place) {
                kept.push(place);
            }
        }
        *places = kept;
    }

    /// The place with the object named by "it" there, when "it" can only be that object.
    pub(super) fn only(name: &Value, place: &Place) -> Option<Place> {
        let index = place.find(plain(name), true)?;
        let said = &place.said[index];
        let last = !place.said[index + 1..]
            .iter()
            .any(|other| !other.player && !other.many);
        (!said.player && !said.many && last).then(|| place.clone().again(index))
    }

    /// The other writers' wordings of an ability, as words.
    pub(super) fn leaf(&self, ability: &Value) -> Rc<Vec<Vec<String>>> {
        let key = ability.to_string();
        if let Some(known) = self.leaves.borrow().get(&key) {
            return Rc::clone(known);
        }
        let mut found = Vec::new();
        let asked = self.ask.get();
        let steps = steps_in(ability);
        let kept = if steps <= SHORT { 0 } else { self.dear.get() };
        if asked > kept
            && steps <= STEPS
            && let Ok(ability) = serde_json::from_value::<Ability>(ability.clone())
        {
            self.ask.set(asked - 1);
            let (most, anew) = PART;
            let texts = super::written_memo::bounded_by(most, anew, || written_variants(&ability));
            if texts.is_none() {
                self.dear.set(self.dear.get() + DEAR);
            }
            let mut texts = texts.unwrap_or_default();
            if texts.len() > WORDED {
                self.ask.set(0);
            }
            texts.sort_by_key(String::len);
            for text in texts.iter().take(LEAVES) {
                let mut words = words_of(text);
                while words.last().is_some_and(|word| word == ".") {
                    words.pop();
                }
                for word in &mut words {
                    if word == "~~" {
                        "~".clone_into(word);
                    }
                }
                if !found.contains(&words) {
                    found.push(words);
                }
            }
        }
        let found = Rc::new(found);
        self.leaves.borrow_mut().insert(key, Rc::clone(&found));
        found
    }

    /// The places after a step, or a run of steps, as the other writers word it alone.
    pub(super) fn step_leaf(&self, steps: &[Value], place: &Place) -> Vec<Place> {
        let mut found = self.step_plain(steps, place, &Swap::default());
        if !found.is_empty() {
            return found;
        }
        // The amounts and the group the other writers have no words for, worded here.
        for swap in Swap::of(&json!(steps)) {
            let Some(steps) = swap.data.as_array() else {
                continue;
            };
            let mut start = vec![place.clone()];
            // "For each ..., do A and B" counts every step, "do A and B for each ..." the last one at least.
            if swap.each && swap.counted.iter().all(|counts| *counts) {
                start = self
                    .for_each(&swap.amounts, place)
                    .iter()
                    .filter_map(|on| self.lit(on, ","))
                    .collect();
                start.push(place.clone());
            }
            for (at, from) in start.iter().enumerate() {
                for on in self.step_plain(steps, from, &swap) {
                    if swap.each && at + 1 == start.len() {
                        if swap.counted.last() != Some(&false) {
                            found.extend(self.for_each(&swap.amounts, &on));
                        }
                    } else if !swap.each || !self.step_follows(&on) {
                        found.push(on);
                    }
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// Whether the sentence goes on with another step: "for each ..., add {G} and you gain 1 life" counts that step too.
    fn step_follows(&self, place: &Place) -> bool {
        self.lit(place, "and").is_some() || self.lit(place, ", then").is_some()
    }

    /// "For each creature you control": what the one amount counts, by one or by its factor.
    pub(super) fn for_each(&self, amounts: &[Value], place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let [amount] = amounts else {
            return found;
        };
        let Some(on) = self.lit(place, "for each") else {
            return self.for_every(amount, place);
        };
        let amount = match amount.get("Times") {
            Some(times) => &times["of"],
            None => amount,
        };
        let scried = super::czb_small::SCRIED;
        if amount == "Triggering"
            && place
                .lets
                .iter()
                .any(|(_, words)| words.as_str().is_some_and(|words| words.ends_with(scried)))
        {
            found.extend(self.lit(&on, &format!("card {scried}")));
        }
        found.extend(self.in_the_hand(amount, &on));
        found.extend(self.worded("each", amount, &on));
        if amount == "X" {
            found.extend(self.things_paid(false, &on));
        }
        found.extend(self.among_paid(amount, false, &on));
        found.extend(self.things(amount, false, &on));
        found.extend(self.deeds(amount, &on));
        found.extend(self.each_of_one(amount, &on));
        if let Some(sel) = amount.get("Count").and_then(Value::as_array) {
            found.extend(self.group(sel, false, &on).into_iter().map(|(on, _)| on));
            found.extend(self.those_again(sel, "of ", &on));
        } else if let Some(counters) = amount.get("Counters")
            && let Some(fields) = Self::fields(counters, &["on", "counter"])
            && let (Some(of), Some(kind)) = (fields.get("on"), fields.get("counter"))
            && let Some(on) = self.lit(
                &on,
                &format!("{} counter on", super::clx_groups::counter(kind)),
            )
        {
            found.extend(Self::places(self.object(of, &on)));
        } else if let Some(who) = amount.get("Players").and_then(Value::as_str) {
            let words = match who {
                "Opponents" => "opponent",
                "EachPlayer" => "player",
                _ => return found,
            };
            found.extend(self.lit(&on, words));
        } else if let Some(name) = amount.get("Bound").and_then(Value::as_str)
            && let Some(name) = name.strip_suffix("~moved")
            && let Some(index) = place.find(&json!({ "Bound": name }), true)
        {
            for noun in &place.said[index].nouns {
                if let Some((done, noun)) = noun.split_once(' ')
                    && place.alone(index, done)
                {
                    found.extend(self.lit(&on, &format!("{noun} {done} this way")));
                }
            }
        }
        found
    }

    /// The place with the targets the words chose, for an amount said after them.
    fn so_far(words: &[String], stood: &Stood, place: Place) -> Place {
        if words.iter().any(|word| word == "target") {
            Self::with_reals(place, &stood.reals)
        } else {
            place
        }
    }

    /// The words of an amount where a number stands for it: "X", "that many", "damage equal to ...".
    fn stood_amount(
        &self,
        words: &[String],
        at: usize,
        stood: &Stood,
        place: &Place,
    ) -> Option<Vec<(usize, Place)>> {
        let word = words.get(at)?;
        let word = match AMOUNT_WORDS.iter().position(|known| known == word) {
            Some(index) => &(AMOUNT + index).to_string(),
            None => word,
        };
        let (index, amount) = stood
            .amounts
            .iter()
            .enumerate()
            .find(|(index, _)| word.contains(&(AMOUNT + index).to_string()))?;
        let number = (AMOUNT + index).to_string();
        let mut found = Vec::new();
        // "X", said by "where X is" at the end.
        if let Some(mut on) = self.lit(place, &word.swap_all(&number, "x"))
            && on.x.as_ref().is_none_or(|known| known == amount)
        {
            // "Pay {X}, where X is ...": what was said once is not said again.
            if on.x.is_some() || !Self::x_is(&on, amount) {
                on.x = Some(amount.clone());
            }
            found.push((at + 1, on));
        }
        if *word != number {
            return Some(found);
        }
        let next = words.get(at + 1)?;
        if next == "cards" {
            found.extend(self.and_one(amount, place).map(|on| (at + 2, on)));
        }
        if amount == "Triggering" || Self::just_done(amount, place) {
            let that = if matches!(next.as_str(), "life" | "damage") {
                "that much"
            } else {
                "that many"
            };
            found.extend(self.lit(place, that).map(|on| (at + 1, on)));
        }
        if matches!(next.as_str(), "life" | "damage" | "cards")
            && let Some(on) = self.lit(place, next)
        {
            if let Some(on) = self.lit(&on, "equal to") {
                let on = Self::so_far(&words[..at], stood, on);
                found.extend(self.amount(amount, &on).into_iter().map(|on| (at + 2, on)));
            }
            let mut on = on;
            if on.due.is_none() {
                on.due = Some(amount.clone());
                found.push((at + 2, on));
            }
        }
        Some(found)
    }

    /// [`Script::step_leaf`] for steps whose amounts and group have what stands for them.
    fn step_plain(&self, steps: &[Value], place: &Place, swap: &Swap) -> Vec<Place> {
        let mut found = Vec::new();
        if self.lasts_beyond(steps, place) {
            return found;
        }
        for whole in [Whole::Said, Whole::All, Whole::None, Whole::Targets] {
            let Some(mut stood) = self.stood(steps, place, whole) else {
                continue;
            };
            stood.group.clone_from(&swap.group);
            if !swap.each {
                stood.amounts.clone_from(&swap.amounts);
            }
            // Among several steps about several objects "it" could be any of them.
            let several = steps.len() > 1 && stood.objects(steps) > 1;
            let own = several && stood.ability.to_string().contains("\"This\"");
            let place = &amid(steps, place);
            for words in self.leaf(&stood.ability).iter() {
                if !Self::names_all(words, &stood, place)
                    || (own && that_object(words))
                    || (several && words.iter().any(|word| PRONOUNS.contains(&word.as_str())))
                {
                    continue;
                }
                // "Target opponent loses 3 life and puts a card ...": they go on doing.
                let doer = match (
                    words.first().map(String::as_str),
                    words.get(1).map(String::as_str),
                ) {
                    (Some("target"), Some("player" | "opponent")) => stood
                        .reals
                        .iter()
                        .find(|(_, spec)| spec["what"] == "Player" || spec["what"] == "Opponent")
                        .map(|(index, _)| Doer {
                            who: json!({ "Target": index }),
                            bare: false,
                        }),
                    _ => None,
                };
                for on in self.follow(words, &stood, place, true) {
                    let mut on = Self::with_reals(on, &stood.reals);
                    on.doer = doer.clone().or(on.doer);
                    found.push(on);
                }
                // The time first: "until end of turn, target creature gains ...", which then is the time of every step.
                let times: Vec<Option<&Value>> = steps
                    .iter()
                    .map(|step| {
                        super::clx_steps::entry(step).and_then(|(_, body)| body.get("duration"))
                    })
                    .collect();
                let of_all = steps.len() == 1
                    || times.iter().all(|time| time.is_some() && *time == times[0]);
                for time in [
                    "until end of turn",
                    "until your next turn",
                    "this turn",
                    "until your next end step",
                    "until the end of your next turn",
                    "until end of your next turn",
                ] {
                    let count = time.split(' ').count();
                    if let Some(head) = words.len().checked_sub(count)
                        && of_all
                        && head > 0
                        && words[head..].join(" ") == time
                    {
                        // A time that opened the sentence is that of its later steps too.
                        let starts = if self.opened_by(time, place) {
                            Some(place.clone())
                        } else {
                            self.lit(place, &format!("{time},"))
                        };
                        if let Some(on) = starts {
                            for on in self.follow(&words[..head], &stood, &on, true) {
                                found.push(Self::with_reals(on, &stood.reals));
                            }
                        }
                    }
                }
                if found.len() >= PLACES {
                    break;
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        found.retain(|on| self.holds_on(steps, place, on));
        Self::few(&mut found);
        found
    }

    /// Whether steps inside a choice or a condition stay in its sentence, or the last is about what one before it made: a
    /// new sentence is outside.
    fn holds_on(&self, steps: &[Value], place: &Place, on: &Place) -> bool {
        let words = &self.words[place.at.min(on.at)..on.at];
        // The option or the condition itself: a sentence after its first says "if you do" again.
        if let [step] = steps {
            let held = match super::clx_steps::entry(step) {
                Some(("May", body)) => super::clx_steps::list(body, "effects"),
                Some(("If", body)) => super::clx_steps::list(body, "then"),
                Some(("Pay", body)) => super::clx_steps::list(body, "paid"),
                _ => &[],
            };
            let free = words.windows(2).any(|pair| {
                pair[0] == "." && !matches!(pair[1].as_str(), "if" | "when" | "otherwise")
            });
            return held.len() < 2 || !free || Self::goes_on(held);
        }
        place.inner.is_none() || !words.iter().any(|word| word == ".") || Self::goes_on(steps)
    }

    /// Whether the last step is about what one before it made.
    fn goes_on(steps: &[Value]) -> bool {
        let [before @ .., last] = steps else {
            return false;
        };
        let mut names = Vec::new();
        for step in before {
            binds(step, &mut names);
        }
        names
            .iter()
            .any(|name| super::clx_steps::mentions(last, &json!({ "Bound": name })))
    }

    /// Whether the sentence of the place opened with the time, or named it after its condition ("whenever ~ attacks, until
    /// end of turn, you may ..."): it then is that of each of its steps.
    pub(super) fn opened_by(&self, time: &str, place: &Place) -> bool {
        let said = &self.words[..place.at.min(self.words.len())];
        let from = said
            .iter()
            .rposition(|word| word == "." || word == "•" || word == ":" || word == "~~")
            .map_or(0, |at| at + 1);
        let words: Vec<&str> = time.split(' ').chain([","]).collect();
        let said = &said[from..];
        (0..said.len()).any(|at| {
            (at == 0 || said[at - 1] == ",")
                && said[at..].len() > words.len()
                && said[at..].iter().zip(&words).all(|(a, b)| a == b)
        })
    }

    /// Whether a step lasts for good in a sentence that has a time, or beside a step that has one: the other
    /// writers leave "for good" unsaid, and the time would be read as its own.
    pub(super) fn lasts_beyond(&self, steps: &[Value], place: &Place) -> bool {
        let times = || {
            steps.iter().filter_map(|step| {
                super::clx_steps::entry(step).and_then(|(_, body)| body.get("duration"))
            })
        };
        if !times().any(|time| time == "Forever") {
            return false;
        }
        let said = &self.words[..place.at.min(self.words.len())];
        let from = said
            .iter()
            .rposition(|word| word == ".")
            .map_or(0, |at| at + 1);
        let rest = &self.words[place.at.min(self.words.len())..];
        let to = rest
            .iter()
            .position(|word| [".", "\"", "•", "~~"].contains(&word.as_str()))
            .unwrap_or(rest.len());
        let after = rest[..to].join(" ");
        times().any(|time| time != "Forever")
            || after.contains("until end of turn")
            || after.contains("until your next turn")
            || said[from..].join(" ").starts_with("until end of turn")
            || said[from..].join(" ").starts_with("until your next turn")
    }

    /// Whether a pronoun comes before the object that only it can mean: "~ deals damage equal to its power to target
    /// creature" is about the power of the card.
    fn before_named(words: &[String], stood: &Stood, place: &Place) -> bool {
        let new: Vec<&str> = stood
            .stands
            .iter()
            .filter(|stand| !stand.player && place.find(&stand.name, true).is_none())
            .map(|stand| stand.word.as_str())
            .collect();
        if new.is_empty() && stood.reals.is_empty() {
            return false;
        }
        let first = words
            .iter()
            .position(|word| word == "target" || new.contains(&word.as_str()));
        let head = &words[..first.unwrap_or(words.len())];
        let pronoun = head.iter().enumerate().any(|(at, word)| {
            (PRONOUNS[..4].contains(&word.as_str())
                && head.get(at + 1).is_none_or(|next| next != "deals"))
                || matches!(word.as_str(), "his" | "her")
        });
        if !pronoun && !that_object(head) {
            return false;
        }
        // Whether an amount is one of the object not named yet.
        let data = stood.ability.to_string();
        let targets = stood
            .ability
            .as_object()
            .and_then(|kinds| kinds.values().next())
            .map_or(&[][..], |body| super::clx_steps::list(body, "targets"));
        targets.iter().enumerate().any(|(at, spec)| {
            let word = spec["what"]["Object"][0]["Subtype"]
                .as_str()
                .map(str::to_lowercase);
            let stands = stood
                .stands
                .iter()
                .any(|stand| word.as_ref() == Some(&stand.word));
            (!stands || word.is_some_and(|word| new.contains(&word.as_str())))
                && data.contains(&format!(r#""of":{{"Target":{at}}}"#))
        })
    }

    /// Whether a wording names all it is about: the other writers write "it" for what an ability of theirs would have
    /// named before, which here is another object.
    fn names_all(words: &[String], stood: &Stood, place: &Place) -> bool {
        let said = |word: &str| words.iter().any(|here| here == word);
        if !stood.stands.iter().all(|stand| said(&stand.word)) {
            return false;
        }
        // "~'s power" is of the card, though the other writers have it for a target as well.
        let own = words
            .windows(2)
            .any(|pair| pair[0] == "~" && pair[1] == "'s");
        if own && !stood.ability.to_string().contains("\"This\"") {
            return false;
        }
        if Self::before_named(words, stood, place) {
            return false;
        }
        // After two objects a pronoun of the other writers could mean either.
        let mut before: Vec<&str> = Vec::new();
        for (at, word) in words.iter().enumerate() {
            let object = word == "~"
                || (word == "target"
                    && !words
                        .get(at + 1)
                        .is_some_and(|next| matches!(next.as_str(), "opponent" | "player")));
            let word = if object && word == "target" {
                words.get(at + 1).map_or("target", String::as_str)
            } else {
                word.as_str()
            };
            if object && !before.contains(&word) {
                before.push(word);
            }
            if before.len() > 1 && PRONOUNS.contains(&word) {
                return false;
            }
        }
        if !stood.ability.to_string().contains("\"This\"") {
            return true;
        }
        // "That creature's power" of the card itself, where the words before may have named a creature.
        let that = that_object(words);
        let objects = !stood.reals.is_empty() || stood.stands.iter().any(|stand| !stand.player);
        if that && objects && stood.ability.to_string().contains(r#""of":"This""#) {
            return false;
        }
        if that && stood.stands.iter().all(|stand| stand.player) && stood.reals.is_empty() {
            return Self::only(&json!("This"), place).is_some();
        }
        if said("~") {
            return true;
        }
        let pronoun = ["it", "its", "it's", "itself"]
            .iter()
            .any(|word| said(word));
        !pronoun || Self::only(&json!("This"), place).is_some()
    }

    /// The places after the wordings of one step, between the words before and after the part asked for.
    pub(super) fn leaf_between(
        &self,
        step: &Value,
        before: &[&str],
        after: &[&str],
        place: &Place,
    ) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(stood) = self.stood(std::slice::from_ref(step), place, Whole::Said) else {
            return found;
        };
        for words in self.leaf(&stood.ability).iter() {
            if words.len() <= before.len() + after.len()
                || !before.iter().zip(words).all(|(a, b)| a == b)
                || !after
                    .iter()
                    .rev()
                    .zip(words.iter().rev())
                    .all(|(a, b)| a == b)
                || !Self::names_all(words, &stood, place)
            {
                continue;
            }
            let part = &words[before.len()..words.len() - after.len()];
            for on in self.follow(part, &stood, place, false) {
                found.push(Self::with_reals(on, &stood.reals));
            }
            if found.len() >= PLACES {
                break;
            }
        }
        Self::few(&mut found);
        found
    }

    /// [`Script::leaf_between`] with nothing after.
    pub(super) fn leaf_after(&self, step: &Value, before: &[&str], place: &Place) -> Vec<Place> {
        self.leaf_between(step, before, &[], place)
    }

    /// The place with the targets a part chose named.
    pub(super) fn with_reals(mut place: Place, reals: &[(u64, Value)]) -> Place {
        for (index, spec) in reals {
            let what = &spec["what"];
            let player = what == "Player" || what == "Opponent";
            let mut nouns = Vec::new();
            if let Some(sel) = what.get("Object").and_then(Value::as_array) {
                for item in sel {
                    if let Some(kind) = item.get("Type").or_else(|| item.get("Subtype")) {
                        nouns.extend(kind.as_str().map(str::to_lowercase));
                    }
                }
                let on_table = !sel
                    .iter()
                    .any(|item| item.get("In").is_some() || item == "Spell");
                nouns.push(if on_table { "permanent" } else { "card" }.to_owned());
                if sel.iter().any(|item| item == "Spell") {
                    nouns = vec!["spell".to_owned()];
                }
            } else if player {
                nouns.push(what.as_str().unwrap_or("player").to_lowercase());
            }
            let name = json!({ "Target": index });
            if let Some(sel) = what.get("Object").and_then(Value::as_array) {
                place = super::clx_names::holder(place, &name, sel);
            }
            place = place.saying(Said {
                now: vec![name],
                was: Vec::new(),
                nouns,
                many: spec.get("bounds").is_some_and(|bounds| {
                    *bounds != json!({ "min": 0, "max": 1 }) && *bounds != json!(1)
                }),
                player,
            });
        }
        place
    }

    /// The steps as a spell of their own, with a target of a rare kind for each thing named before: the spell, what stands
    /// for what, and the targets it chooses itself; `None` when a name is known neither before nor in the steps.
    pub(super) fn stood(&self, steps: &[Value], place: &Place, whole: Whole) -> Option<Stood> {
        let mut own = Vec::new();
        for step in steps {
            binds(step, &mut own);
        }
        let mut stands: Vec<Stand> = Vec::new();
        let mut reals: Vec<(u64, Value)> = Vec::new();
        let mut order: Vec<Value> = Vec::new();
        let mut effects = Value::Array(steps.to_vec());
        let mut quotes = Vec::new();
        quoted_out(&mut effects, &mut quotes);
        let mut known = true;
        let mut walk = Walk {
            script: self,
            place,
            own: &own,
            whole,
            stands: &mut stands,
            reals: &mut reals,
            order: &mut order,
            known: &mut known,
        };
        walk.value(&mut effects, "effects");
        if !known {
            return None;
        }
        // Two of one kind of player cannot be told apart in the words.
        let mut specs = Vec::new();
        for name in &order {
            if let Some(real) = name.get("Real") {
                let index = real.as_u64()?;
                let (_, spec) = reals.iter().find(|(at, _)| *at == index)?;
                // A target of the part that is a player, or that names another target, keeps to its own words.
                if spec.to_string().contains("\"Target\"") {
                    return None;
                }
                let what = &spec["what"];
                if (what == "Player" || what == "Opponent")
                    && stands.iter().any(|stand| stand.player)
                {
                    return None;
                }
                specs.push(spec.clone());
                continue;
            }
            let stand = stands.iter().find(|stand| stand.name == *name)?;
            specs.push(if stand.player {
                json!({ "what": if stand.word == "opponent" { "Opponent" } else { "Player" } })
            } else {
                let kind = KINDS
                    .iter()
                    .find(|kind| kind.to_lowercase() == stand.word)?;
                json!({ "what": { "Object": [{ "Subtype": kind }] } })
            });
        }
        Some(Stood {
            ability: json!({ "Spell": { "targets": specs, "effects": effects } }),
            stands,
            reals,
            quotes,
            group: None,
            amounts: Vec::new(),
        })
    }

    /// An ability asked for as it is, but for its quoted abilities.
    pub(super) fn stood_whole(ability: &Value) -> Stood {
        let mut ability = ability.clone();
        let mut quotes = Vec::new();
        quoted_out(&mut ability, &mut quotes);
        Stood {
            ability,
            stands: Vec::new(),
            reals: Vec::new(),
            quotes,
            group: None,
            amounts: Vec::new(),
        }
    }

    /// The places after the words of a group where a part has the kind that stands for it.
    fn stood_group(
        &self,
        words: &[String],
        at: usize,
        sel: &[Value],
        place: &Place,
    ) -> Option<Vec<(usize, Place)>> {
        let word = |more: usize| words.get(at + more).map(String::as_str);
        let one = GROUP.to_lowercase();
        let many = plural(&one);
        let bare = |found: Vec<(Place, Vec<String>)>, more: usize| {
            Some(found.into_iter().map(|(on, _)| (at + more, on)).collect())
        };
        if matches!(word(0), Some("a" | "an" | "another")) && word(1) == Some(one.as_str()) {
            return bare(self.one_of(sel, false, place), 2);
        }
        if word(0) == Some("each") && word(1) == Some(one.as_str()) {
            let on = self.lit(place, "each");
            let mut found = on.map_or_else(Vec::new, |on| self.group(sel, false, &on));
            found.extend(self.each_of_those(sel, place));
            let again = self.those_again(sel, "each of ", place);
            found.extend(again.into_iter().map(|on| (on, Vec::new())));
            return bare(found, 2);
        }
        // "Exile target creature and all Auras attached to it", where the other writers say "all" of the group.
        if word(0) == Some("all") && word(1) == Some(many.as_str()) {
            let all = json!({ "Each": sel });
            let mut like = self.with_its_like(&all, place);
            like.extend(self.both(&all, place));
            let again = self.those_again(sel, "", place);
            like.extend(again.into_iter().map(|on| (on, false)));
            if !like.is_empty() {
                return Some(like.into_iter().map(|(on, _)| (at + 2, on)).collect());
            }
        }
        if word(0) == Some(many.as_str()) {
            let on = self.lit(place, "other");
            let mut found = self.group(sel, true, place);
            if let (Some(on), Some(at)) = (on, sel.iter().position(|item| item == "Other")) {
                let mut rest = sel.to_vec();
                rest.remove(at);
                found.extend(self.group(&rest, true, &on));
            }
            return bare(found, 1);
        }
        None
    }

    /// The event of a trigger as other data the other writers word: an object it names as the card itself, or a group of
    /// its own kind, with what stands for what.
    pub(super) fn stood_events(body: &Value, place: &Place) -> Vec<Stood> {
        let mut found = Vec::new();
        let Some((kind, event)) = super::clx_steps::entry(&body["when"]) else {
            return found;
        };
        let batch = kind == "Batch";
        let outer = event;
        let (kind, event) = match super::clx_steps::entry(event) {
            Some(inner) if batch => inner,
            _ => (kind, outer),
        };
        for key in ["what", "source", "by", "to"] {
            let Some(sel) = event.get(key).and_then(Value::as_array) else {
                continue;
            };
            let mut other = body.clone();
            let mut stands = Vec::new();
            let mut group = None;
            let named: Vec<&Value> = sel.iter().filter_map(|one| one.get("Is")).collect();
            let set = |other: &mut Value, sel: Value| {
                if batch {
                    other["when"]["Batch"][kind][key] = sel;
                } else {
                    other["when"][kind][key] = sel;
                }
            };
            if let [name] = named.as_slice()
                && sel.iter().filter(|one| one.get("Is").is_none()).all(|one| {
                    let kind = one
                        .get("Type")
                        .and_then(Value::as_str)
                        .map(str::to_lowercase);
                    let said = place
                        .find(plain(name), true)
                        .map(|at| &place.said[at].nouns);
                    kind.is_some_and(|kind| said.is_some_and(|nouns| nouns.contains(&kind)))
                })
            {
                let name = *name;
                stands.push(Stand {
                    word: "~".to_owned(),
                    name: name.clone(),
                    player: false,
                });
                set(&mut other, json!(["This"]));
            } else if !sel.is_empty() && !sel.contains(&json!("This")) {
                group = Some(sel.clone());
                set(&mut other, json!([{ "Subtype": GROUP }]));
            } else {
                continue;
            }
            if !stands.is_empty() && other.to_string().matches("\"This\"").count() > 1 {
                continue;
            }
            let mut quotes = Vec::new();
            quoted_out(&mut other, &mut quotes);
            found.push(Stood {
                ability: json!({ "Triggered": other }),
                stands,
                reals: Vec::new(),
                quotes,
                group,
                amounts: Vec::new(),
            });
        }
        found
    }

    /// The places after an ability the other writers word but for its quoted abilities.
    pub(super) fn whole_leaf(&self, ability: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let mut swaps = vec![Swap {
            data: ability.clone(),
            ..Swap::default()
        }];
        swaps.extend(Swap::of(ability));
        for swap in swaps {
            let mut stood = Self::stood_whole(&swap.data);
            stood.group.clone_from(&swap.group);
            if !swap.each {
                stood.amounts.clone_from(&swap.amounts);
            }
            for words in self.leaf(&stood.ability).iter() {
                for on in self.follow(words, &stood, place, false) {
                    if swap.each {
                        found.extend(self.for_each(&swap.amounts, &on));
                    } else {
                        found.extend(self.settled(&on));
                    }
                }
            }
            if !found.is_empty() {
                break;
            }
        }
        Self::few(&mut found);
        found
    }

    /// The words of an ability's frame before and after its steps, `ability` having the one step that stands for them.
    pub(super) fn frames(&self, stood: &Stood) -> Vec<(Vec<String>, Vec<String>)> {
        let mut found = Vec::new();
        for words in self.leaf(&stood.ability).iter() {
            let mut places = words
                .iter()
                .enumerate()
                .filter(|(_, word)| *word == "proliferate");
            if let (Some((at, _)), None) = (places.next(), places.next()) {
                let frame = (words[..at].to_vec(), words[at + 1..].to_vec());
                if !found.contains(&frame) {
                    found.push(frame);
                }
            }
        }
        found
    }

    /// The places after a quoted ability, from its first word to before the closing quote.
    pub(super) fn quoted(&self, ability: &Value, place: &Place) -> Vec<Place> {
        // A quoted loyalty cost stands in brackets: "[ -4 ] : ".
        let bracket = |at: usize, sign: &str| self.words.get(at).is_some_and(|word| word == sign);
        if ability.get("Loyalty").is_some() && bracket(place.at, "[") && bracket(place.at + 2, "]")
        {
            let words: Vec<String> = (self.words.iter().enumerate())
                .filter(|(at, _)| *at != place.at && *at != place.at + 2)
                .map(|(_, word)| word.clone())
                .collect();
            let mut found = self.with_words(&words).quoted(ability, place);
            for on in &mut found {
                on.at += 2;
            }
            return found;
        }
        let start = Place::start(place.at);
        let inner = self.with_targets(&[]);
        // A quote in the middle of a list has the comma of the list inside.
        let close = |found: Vec<Place>| -> Vec<Place> {
            let ends = found.into_iter().filter_map(|on| match self.lit(&on, ",") {
                Some(on) if self.lit(&on, "\"").is_some() => Some(on),
                _ => self.lit(&on, "\"").is_some().then_some(on),
            });
            ends.collect()
        };
        let mut found = close(inner.whole_leaf(ability, &start));
        if found.is_empty() {
            found = close(inner.ability(ability, &start));
        }
        found
            .into_iter()
            .take(1)
            .map(|on| Place {
                at: on.at,
                ..place.clone()
            })
            .collect()
    }

    /// The places after the words of a part, what stands for something changed for its name there. `opens` tells whether
    /// the part opens with who does it, whom a sentence under way need not name again.
    #[allow(clippy::too_many_lines)]
    pub(super) fn follow(
        &self,
        words: &[String],
        stood: &Stood,
        place: &Place,
        opens: bool,
    ) -> Vec<Place> {
        let stands = stood.stands.as_slice();
        // (the next word of the part, the place, whether the last name takes verbs without an "s")
        let mut ways: Vec<(usize, Place, Option<bool>)> = Vec::new();
        let first = stood_at(words, 0, stands);
        if opens {
            let doer = place.doer.clone();
            if let Some((name, _, after)) = &first {
                if let Some(doer) = doer.as_ref().filter(|doer| doer.who == *name) {
                    ways.push((*after, place.clone(), Some(doer.bare)));
                }
            } else if words.first().is_some_and(|word| word != "you") {
                // The step of the ability's controller, without "you": after a "they" it would be theirs.
                if doer
                    .as_ref()
                    .is_some_and(|doer| doer.bare && doer.who != you())
                {
                    return self.said_you(words, stood, place);
                }
                if let Some(on) = self.lit(place, "you") {
                    ways.push((0, on, Some(true)));
                }
            }
            if words.first().is_some_and(|word| word == "you")
                && doer.is_none_or(|doer| doer.who == you())
            {
                ways.push((1, place.clone(), None));
            }
        }
        ways.push((0, place.clone(), None));
        let mut found = Vec::new();
        while let Some((at, on, verb)) = ways.pop() {
            // The words are said already: that costs nothing.
            if found.len() >= PLACES || (at < words.len() && !self.work()) {
                break;
            }
            if at == words.len() {
                let mut on = on;
                if let Some(amount) = on.due.take() {
                    // "Deals damage to target creature equal to its power".
                    let Some(end) = self.lit(&on, "equal to") else {
                        continue;
                    };
                    let end = Self::so_far(words, stood, end);
                    for on in self.amount(&amount, &end) {
                        ways.push((at, on, verb));
                    }
                    continue;
                }
                if opens {
                    let who = first.as_ref().map_or_else(you, |(name, _, _)| name.clone());
                    let bare = who == you() || self.bare_after(&who, place, &on);
                    on.doer = Some(Doer { who, bare });
                }
                found.push(on);
                continue;
            }
            if let Some((name, player, after)) = stood_at(words, at, stands) {
                let owns = words.get(after).is_some_and(|word| word == "'s");
                if owns {
                    for on in self.owner(&name, &on) {
                        ways.push((after + 1, on, None));
                    }
                } else {
                    let named = if player {
                        self.player(&name, &on)
                    } else {
                        self.object(&name, &on)
                    };
                    for (on, bare) in named {
                        let bare = bare || on.have;
                        ways.push((after, on, Some(bare)));
                    }
                }
                continue;
            }
            if let Some(ends) = self.stood_amount(words, at, stood, &on) {
                ways.extend(ends.into_iter().map(|(after, on)| (after, on, None)));
                continue;
            }
            if let Some(sel) = stood.group.as_deref()
                && let Some(ends) = self.stood_group(words, at, sel, &on)
            {
                ways.extend(ends.into_iter().map(|(after, on)| (after, on, None)));
                continue;
            }
            let word = &words[at];
            if word == "\""
                && let Some(ability) = words
                    .get(at + 1)
                    .and_then(|cost| {
                        cost.strip_prefix('{')?
                            .strip_suffix('}')?
                            .parse::<usize>()
                            .ok()
                    })
                    .and_then(|number| stood.quotes.get(number.checked_sub(QUOTED)?))
                && let Some(on) = self.lit(&on, "\"")
            {
                // The stand-in is `"{90}: proliferate`; the closing quote is a word of both.
                for on in self.quoted(ability, &on) {
                    ways.push((at + 4, on, None));
                }
                continue;
            }
            let Some(here) = self.words.get(on.at) else {
                continue;
            };
            let same = here == word
                || match verb {
                    Some(true) => same_verb(here, word),
                    Some(false) => same_verb(word, here),
                    None => {
                        matches!(
                            (word.as_str(), here.as_str()),
                            ("its", "their")
                                | ("it", "they" | "them")
                                | ("is", "are")
                                | ("are", "is")
                        ) && on.said.last().is_some_and(|said| said.many || said.player)
                    }
                };
            if same {
                self.came(on.at + 1);
                ways.push((at + 1, on.on(1), None));
            }
        }
        found
    }

    /// [`Script::follow`] for a step of the controller's that has to say "you".
    fn said_you(&self, words: &[String], stood: &Stood, place: &Place) -> Vec<Place> {
        let Some(mut on) = self.lit(place, "you") else {
            return Vec::new();
        };
        on.doer = Some(Doer {
            who: you(),
            bare: true,
        });
        self.follow(words, stood, &on, true)
    }

    /// The places after steps of another player's, who was said: "that player exiles a card from their hand".
    pub(super) fn step_by(&self, steps: &[Value], who: &Value, place: &Place) -> Vec<Place> {
        let mut found = Vec::new();
        let Some(doer) = place.doer.clone().filter(|doer| doer.who == *who) else {
            return found;
        };
        let Some(stood) = self.stood(steps, place, Whole::Said) else {
            return found;
        };
        let place = &amid(steps, place);
        for words in self.leaf(&stood.ability).iter() {
            let Some((verb, rest)) = words.split_first() else {
                continue;
            };
            if !Self::names_all(words, &stood, place)
                || (steps.len() > 1
                    && stood.objects(steps) > 1
                    && words.iter().any(|word| PRONOUNS.contains(&word.as_str())))
            {
                continue;
            }
            let said = self.words.get(place.at).is_some_and(|here| {
                if doer.bare {
                    here == verb
                } else {
                    here != verb && same_verb(verb, here)
                }
            });
            if said {
                for mut on in self.follow(rest, &stood, &place.on(1), false) {
                    on.doer = Some(doer.clone());
                    found.push(Self::with_reals(on, &stood.reals));
                }
            }
        }
        Self::few(&mut found);
        found
    }

    /// Whether the verb after the doer had no "s": the clause names it by "they" or by several.
    fn bare_after(&self, who: &Value, before: &Place, after: &Place) -> bool {
        if let Some(doer) = &before.doer
            && doer.who == *who
            && self.words.get(before.at).is_some_and(|word| {
                !matches!(
                    word.as_str(),
                    "that" | "it" | "each" | "they" | "target" | "those" | "the"
                )
            })
        {
            return doer.bare;
        }
        self.words
            .get(before.at)
            .is_some_and(|word| matches!(word.as_str(), "they" | "those" | "players" | "your"))
            || after
                .find(who, false)
                .is_some_and(|index| after.said[index].many)
    }
}

/// Whether `bare` is the verb `third` without its "s".
pub(super) fn same_verb(bare: &str, third: &str) -> bool {
    if bare == third {
        return true;
    }
    match (bare, third) {
        ("have", "has")
        | ("do", "does")
        | ("don't", "doesn't")
        | ("are", "is")
        | ("were", "was") => true,
        _ => {
            third == format!("{bare}s")
                || third == format!("{bare}es")
                || bare
                    .strip_suffix('y')
                    .is_some_and(|stem| third == format!("{stem}ies"))
        }
    }
}

/// What the words at `at` of a part stand for: its name, whether it is a player and where its words end.
fn stood_at(words: &[String], at: usize, stands: &[Stand]) -> Option<(Value, bool, usize)> {
    let word = words.get(at)?;
    if word == "~" {
        let name = stands.iter().find(|stand| stand.word == "~");
        return Some((
            name.map_or_else(|| json!("This"), |stand| stand.name.clone()),
            false,
            at + 1,
        ));
    }
    if !matches!(word.as_str(), "target" | "that" | "the") {
        return None;
    }
    let next = words.get(at + 1)?;
    stands
        .iter()
        .find(|stand| stand.word == *next)
        .map(|stand| (stand.name.clone(), stand.player, at + 2))
}

/// The names the steps bind.
pub(super) fn binds(value: &Value, names: &mut Vec<String>) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                match child {
                    Value::String(name)
                        if key == "as" || key.ends_with("_as") || key == "won_as" =>
                    {
                        names.push(name.clone());
                    }
                    _ => binds(child, names),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| binds(item, names)),
        _ => {}
    }
}

/// Takes the abilities the data quotes out of it, a cost of its own number in the place of each.
fn quoted_out(value: &mut Value, quotes: &mut Vec<Value>) {
    let put = |ability: &mut Value, quotes: &mut Vec<Value>| {
        if ability.get("Keyword").is_some() || ability.get("Manual").is_some() {
            return;
        }
        let stand = json!({ "Activated": {
            "cost": format!("{{{}}}", QUOTED + quotes.len()),
            "effects": [{ "Proliferate": {} }],
        } });
        quotes.push(std::mem::replace(ability, stand));
    };
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if key == "GrantAbility" {
                    put(child, quotes);
                } else if key == "abilities"
                    && let Some(all) = child.as_array_mut()
                {
                    for one in all {
                        put(one, quotes);
                    }
                } else {
                    quoted_out(child, quotes);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|item| quoted_out(item, quotes)),
        _ => {}
    }
}

/// The walk that puts what stands for the things named before into the steps.
struct Walk<'a, 'b> {
    script: &'a Script<'b>,
    place: &'a Place,
    own: &'a [String],
    whole: Whole,
    stands: &'a mut Vec<Stand>,
    reals: &'a mut Vec<(u64, Value)>,
    order: &'a mut Vec<Value>,
    known: &'a mut bool,
}

/// The fields whose value is a number: a name there is the number an event or a step gave.
const NUMBERS: [&str; 14] = [
    "amount",
    "count",
    "times",
    "power",
    "toughness",
    "left",
    "right",
    "min",
    "max",
    "of_amount",
    "Sum",
    "Times",
    "Half",
    "times_",
];

impl Walk<'_, '_> {
    /// The number of the target that stands for the name.
    fn stand(&mut self, name: &Value, player: bool) -> Value {
        if !self.stands.iter().any(|stand| stand.name == *name) {
            let count = self
                .stands
                .iter()
                .filter(|stand| stand.player == player)
                .count();
            let word = if player {
                ["opponent", "player"].get(count).copied()
            } else {
                KINDS.get(count).copied()
            };
            let Some(word) = word else {
                *self.known = false;
                return json!({ "Target": 0 });
            };
            self.stands.push(Stand {
                word: word.to_lowercase(),
                name: name.clone(),
                player,
            });
            self.order.push(name.clone());
        }
        let at = self.order.iter().position(|one| one == name).unwrap_or(0);
        json!({ "Target": at })
    }

    /// Changes the value, found under `key`.
    fn value(&mut self, value: &mut Value, key: &str) {
        if !*self.known {
            return;
        }
        let number = NUMBERS.contains(&key);
        match value {
            Value::String(name) => {
                if number || matches!(key, "as" | "stat" | "op" | "duration" | "counter") {
                    return;
                }
                let event = matches!(
                    name.as_str(),
                    "Triggering"
                        | "TriggeringPlayer"
                        | "TriggeringFirst"
                        | "Dealer"
                        | "Against"
                        | "ActivePlayer"
                        | "Attached"
                        | "Defending"
                        | "Chosen"
                        | "AttachedPlayer"
                );
                if event {
                    self.named(value);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.value(item, key);
                }
            }
            Value::Object(map) => {
                let one = map.len() == 1;
                if one && let Some(name) = map.get("Bound").and_then(Value::as_str) {
                    let head = name.split('~').next().unwrap_or(name);
                    let own = self.own.iter().any(|own| own == head);
                    if own {
                        return;
                    }
                    if number {
                        *self.known = false;
                        return;
                    }
                    self.named(value);
                    return;
                }
                // "You may exile it" of a card that died: the writers of costs word it as it arrived.
                let cost = map.get("ExileFromGraveyard").map(|cost| &cost["filter"]);
                if one && cost.is_some_and(|filter| {
                    *filter
                        == json!([{ "Is": { "Arrived": { "of": "This", "zone": "Graveyard" } } }])
                }) {
                    return;
                }
                if let Some(name) = Script::arrived(&Value::Object(map.clone()), self.place) {
                    *value = name.clone();
                    self.named(value);
                    return;
                }
                if let Some(name) = self.place.still(&Value::Object(map.clone())) {
                    *value = name.clone();
                    self.value(value, key);
                    return;
                }
                if one && map.get("Target").is_some_and(Value::is_u64) {
                    self.named(value);
                    return;
                }
                let holder = map.contains_key("ControllerOf") || map.contains_key("OwnerOf");
                if one
                    && holder
                    && match self.whole {
                        Whole::Said => self
                            .place
                            .find(&Value::Object(map.clone()), false)
                            .is_some(),
                        Whole::All => true,
                        Whole::None | Whole::Targets => false,
                    }
                {
                    self.named(value);
                    return;
                }
                for (key, child) in map.iter_mut() {
                    self.value(child, key);
                }
            }
            _ => {}
        }
    }

    /// Puts what stands for the name in its place: a thing named before, a choice not said yet, or a target of the part.
    fn named(&mut self, value: &mut Value) {
        let name = value.clone();
        let said = self.place.find(&name, true);
        if let Some(index) = said {
            let player = self.place.said[index].player;
            *value = self.stand(&name, player);
            return;
        }
        if let Some(bound) = name.get("Bound").and_then(Value::as_str)
            && let Some(owed) = self.place.owed.iter().find(|owed| owed.name == bound)
        {
            let player = names_player(&owed.from);
            *value = self.stand(&name, player);
            return;
        }
        if name == "Attached" {
            *value = self.stand(&name, false);
            return;
        }
        if names_player(&name) {
            *value = self.stand(&name, true);
            return;
        }
        if let Some(index) = name.get("Target").and_then(Value::as_u64)
            && let Some(spec) = usize::try_from(index)
                .ok()
                .and_then(|at| self.script.targets.get(at))
        {
            // "Other target creature" after a target is other than it, not than the card.
            let named = |said: &Said| {
                !said.player
                    && said
                        .now
                        .iter()
                        .chain(&said.was)
                        .any(|name| name.get("Target").is_some())
            };
            if other_than_card(spec) && self.place.said.iter().any(named) {
                *self.known = false;
                return;
            }
            let object = spec["what"].get("Object").is_some()
                || super::clread18_suspended::permanent_or(&spec["what"]).is_some();
            if self.whole == Whole::Targets && object {
                *value = self.stand(&name, false);
                return;
            }
            let real = json!({ "Real": index });
            if !self.order.contains(&real) {
                self.order.push(real.clone());
                self.reals.push((index, spec.clone()));
            }
            let at = self.order.iter().position(|one| *one == real).unwrap_or(0);
            *value = json!({ "Target": at });
            return;
        }
        *self.known = false;
    }
}
