//! Cards a bot holds and never uses: each card of the corpus in a hand, or on the table, where it can be paid and has
//! something to aim at on both sides, and what the bot makes of it in two turns of its own and one of its opponent
//! (`examples/unplayed.rs`, `docs/bots.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::support::Support;
use mtg_core::card::CardType;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::abilities::AbilityRef;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, PresetPermanent};
use serde_json::Value;

use crate::bot::apply_answer;
use crate::brain::windows::{Windows, asked};
use crate::brain::{SeatBrain, Seen, rules};
use crate::cards::{cost, creature, keyworded_creature, land, wastes};
use crate::corpus::{CorpusError, corpus, scryfall_array};
use crate::scenario::{Scenario, ready};

/// The turn a watched game begins in, the seat's own.
const FIRST: u32 = 9;
/// The answers after which a watched game ends.
const ANSWERS: usize = 1_000;

/// What a card of the corpus prints that a table is built by.
#[derive(Debug, Clone)]
pub struct Printed {
    /// Its full name.
    pub name: String,
    /// Its place among the cards of Commander decks, 1 the most played.
    pub rank: u32,
    /// Its mana cost as printed on the front.
    pub cost: String,
    /// Its mana value.
    pub value: u32,
    /// The colours of its identity.
    pub identity: Vec<Color>,
}

/// The `count` most played cards the engine proves and plays from a hand, lands left out, most played first.
pub fn popular(count: usize) -> Result<Vec<Printed>, CorpusError> {
    let data = |error: serde_json::Error| CorpusError::Data(error.to_string());
    let rows: Vec<Value> = serde_json::from_str(&scryfall_array()?).map_err(data)?;
    let corpus = corpus()?;
    let mut found: Vec<Printed> = rows
        .iter()
        .filter_map(printed)
        .filter(|card| {
            let proven = corpus.support(&card.name);
            proven.is_ok_and(|record| record.support == Support::Verified)
        })
        .collect();
    found.sort_by_key(|card| card.rank);
    found.truncate(count);
    Ok(found)
}

/// What the Scryfall object `row` prints; none for a land and for a card no deck list counts.
fn printed(row: &Value) -> Option<Printed> {
    let front = row["card_faces"].get(0).unwrap_or(row);
    let text = |key: &str| row[key].as_str().or_else(|| front[key].as_str());
    if front["type_line"].as_str()?.contains("Land") {
        return None;
    }
    let identity = row["color_identity"].as_array()?;
    Some(Printed {
        name: row["name"].as_str()?.to_owned(),
        rank: u32::try_from(row["edhrec_rank"].as_u64()?).ok()?,
        cost: text("mana_cost")?.to_owned(),
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        value: row["cmc"].as_f64()? as u32,
        identity: identity
            .iter()
            .filter_map(|letter| color(letter.as_str()?.chars().next()?))
            .collect(),
    })
}

fn color(letter: char) -> Option<Color> {
    let at = "WUBRG".find(letter)?;
    Color::ALL.get(at).copied()
}

/// The table the watched seat plays at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// The same board and life on both sides.
    Even,
    /// More creatures, and an opponent at nine life with one fewer.
    Ahead,
    /// The other way round.
    Behind,
    /// The same board, small, and lands for the card alone.
    Early,
    /// The even board at a table of four.
    Pod,
}

/// Every stand.
pub const STANDS: [Stand; 5] = [
    Stand::Even,
    Stand::Ahead,
    Stand::Behind,
    Stand::Early,
    Stand::Pod,
];

/// Where the watched card starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// In the seat's hand.
    Hand,
    /// On the seat's side of the table, able to act.
    Table,
}

/// The lands that pay `card`: one for each coloured symbol of its cost, then its other colours in turn, two more than its
/// mana value and four more for an X; ten for a card that lies on the table. Early there is no land to spare.
fn lands(card: &Printed, stand: Stand, place: Place) -> Vec<PresetPermanent> {
    let every = [
        Color::White,
        Color::Blue,
        Color::Black,
        Color::Red,
        Color::Green,
    ];
    let colors = if card.identity.is_empty() {
        &every[..]
    } else {
        &card.identity
    };
    let symbols = card
        .cost
        .split('}')
        .map(|symbol| symbol.trim_start_matches('{'));
    let mut lands = Vec::new();
    let mut open = 0;
    for symbol in symbols {
        match symbol.chars().find_map(color) {
            Some(color) => lands.push(land(color)),
            None if symbol == "C" => lands.push(wastes()),
            None if symbol == "X" => open += 4,
            None => {}
        }
    }
    let wanted = match (place, stand) {
        (Place::Hand, Stand::Early) => (card.value as usize + open).max(3),
        (Place::Hand, _) => (card.value as usize + 2 + open).max(5),
        (Place::Table, Stand::Early) => 5,
        (Place::Table, _) => 10,
    };
    let rest = wanted.saturating_sub(lands.len());
    lands.extend(colors.iter().cycle().take(rest).map(|color| land(*color)));
    lands.into_iter().map(ready).collect()
}

/// The cards by name that both sides have beside the watched one; a name the corpus lacks is left out.
fn named(names: &[&str]) -> Vec<Arc<CardDefinition>> {
    names
        .iter()
        .filter_map(|name| crate::corpus::card(name).ok())
        .collect()
}

/// The creatures of a side, all of one `tribe`: the first ones of a ground creature, a flyer, two more on the ground and a
/// large flyer.
fn creatures(count: usize, tribe: &str) -> Vec<PresetPermanent> {
    let body = |name: &str, generic, color, size, flies: bool| {
        let mut card = CardDefinition::new(name)
            .with_type(CardType::Creature)
            .with_subtype(tribe)
            .with_mana_cost(cost(generic, &[color]))
            .with_power_toughness(size, size);
        if flies {
            card = card.with_rules(Ability::Keyword(Keyword::Flying));
        }
        ready(Arc::new(card))
    };
    let all = [
        body("Centaur Courser", 2, Color::Green, 3, false),
        body("Wind Drake", 2, Color::Blue, 2, true),
        body("Hill Giant", 3, Color::Red, 3, false),
        body("Walking Corpse", 1, Color::Black, 2, false),
        body("Air Elemental", 3, Color::Blue, 4, true),
    ];
    all.into_iter().take(count).collect()
}

/// What the seat has beside its creatures, and what each opponent has.
const BESIDE: [[&str; 2]; 2] = [
    ["Fellwar Stone", "Phyrexian Arena"],
    ["Gilded Lotus", "Rhystic Study"],
];
/// What lies in each graveyard.
const DEAD: [&str; 6] = [
    "Serra Angel",
    "Lightning Bolt",
    "Rampant Growth",
    "Mind Stone",
    "Glorious Anthem",
    "Elvish Visionary",
];
/// What the libraries hold in turn with lands.
const DECK: [&str; 10] = [
    "Rampant Growth",
    "Eternal Witness",
    "Mind Stone",
    "Solemn Simulacrum",
    "Murder",
    "Serra Angel",
    "Ajani Goldmane",
    "Acidic Slime",
    "Glorious Anthem",
    "Gurmag Angler",
];

/// A table where the first seat has `card` in its `place` and stands as `stand` says. Every side has creatures, an
/// artifact, an enchantment and a graveyard with a card of each kind; the watched seat holds a land and a creature it can
/// only pay with mana from elsewhere, each opponent five cards and the mana to cast a large creature and to kill one.
pub fn table(card: &Printed, stand: Stand, place: Place) -> Result<Scenario, CorpusError> {
    let watched = crate::corpus::card(&card.name)?;
    let (own, other, life, theirs) = match stand {
        Stand::Even | Stand::Pod => (3, 3, 25, 25),
        Stand::Ahead => (5, 2, 25, 9),
        Stand::Behind => (2, 5, 9, 25),
        Stand::Early => (1, 1, 35, 35),
    };
    let seats = if stand == Stand::Pod { 4 } else { 2 };
    let mut field = lands(card, stand, place);
    let dear = u32::try_from(field.len()).unwrap_or(10) + 3;
    let mut hand = vec![land(Color::White), creature("Colossus", dear, &[], 7, 7)];
    match place {
        Place::Hand => hand.insert(0, watched),
        Place::Table => field.push(ready(watched)),
    }
    let mut scenario = Scenario::new(seats)
        .at(FIRST, 0, Step::Main1)
        .hand(0, hand)
        .battlefield(0, field)
        .battlefield(0, creatures(own, "Elf"))
        .life(0, life);
    for seat in 1..seats {
        let six = [Color::Green, Color::Black].iter().cycle().take(6);
        let trampler = keyworded_creature(
            "Trampler",
            4,
            &[Color::Green, Color::Green],
            6,
            6,
            &[Keyword::Trample],
        );
        scenario = scenario
            .hand(
                seat,
                [trampler, crate::corpus::card("Murder")?]
                    .into_iter()
                    .chain((0..3).map(|_| land(Color::Black))),
            )
            .battlefield(seat, six.map(|color| ready(land(*color))))
            .battlefield(seat, creatures(other, "Zombie"))
            .life(seat, theirs);
    }
    for seat in 0..seats {
        let mut library = Vec::new();
        for (at, card) in named(&DECK).into_iter().cycle().take(40).enumerate() {
            library.extend([land(Color::ALL[at % Color::ALL.len()]), card]);
        }
        let beside = BESIDE[seat.min(1)];
        if stand != Stand::Early {
            scenario = scenario.battlefield(seat, named(&beside).into_iter().map(ready));
        }
        scenario = scenario
            .graveyard(seat, named(&DEAD).into_iter().chain([land(Color::Red)]))
            .library(seat, library);
    }
    Ok(scenario)
}

/// What the first seat was offered and what it did with the watched card.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Watched {
    /// It could cast the card.
    pub castable: bool,
    /// It cast it.
    pub cast: bool,
    /// The card left its hand another way: cycled, foretold, discarded.
    pub gone: bool,
    /// The abilities of the card on the table that it could use, those that only make mana left out, by what they do.
    pub offered: BTreeSet<String>,
    /// Those it used.
    pub used: BTreeSet<String>,
}

impl Watched {
    /// What became of the card in the hand.
    pub fn hand(&self) -> Hand {
        match (self.castable, self.cast, self.gone) {
            (_, true, _) => Hand::Cast,
            (_, _, true) => Hand::Gone,
            (true, ..) => Hand::Held,
            _ => Hand::Dead,
        }
    }
}

/// Plays `scenario` to the end of the seat's next turn, seat by seat with `brains`, and notes what the first one does with
/// the card called `name`, whose answers `see` is shown; none when the table cannot be set up.
pub fn watch(
    scenario: Scenario,
    name: &str,
    brains: &mut [Box<dyn SeatBrain>],
    see: &mut dyn FnMut(&Engine, &Decision, &Answer),
) -> Option<Watched> {
    let mut engine = scenario.build().ok()?;
    let mut watched = Watched::default();
    let holds = held(&engine, name);
    let last = FIRST + u32::try_from(engine.state().players().len()).ok()?;
    for _ in 0..ANSWERS {
        let Some(decision) = engine.decision().cloned() else {
            break;
        };
        if engine.state().turn().number() > last {
            break;
        }
        let answer = if asked(engine.state(), &decision, Windows::Live) {
            brains
                .get_mut(decision.player.index())?
                .choose(&decision, Some(&engine))
        } else {
            Answer::Priority(PriorityAction::Pass)
        };
        if decision.player == PlayerId::from_index(0) {
            note(&mut watched, &engine, &decision, &answer, name);
            see(&engine, &decision, &answer);
        }
        if apply_answer(&mut engine, &decision, answer).is_err() {
            break;
        }
    }
    watched.gone = holds && !watched.cast && !held(&engine, name);
    Some(watched)
}

/// Whether the first seat has the card called `name` in hand.
fn held(engine: &Engine, name: &str) -> bool {
    let hand = engine.state().zone(Zone::Hand(PlayerId::from_index(0)));
    hand.iter().any(|id| called(engine, *id, name))
}

fn called(engine: &Engine, id: ObjectId, name: &str) -> bool {
    let object = engine.state().object(id);
    object.is_some_and(|object| object.card().name == name)
}

/// Notes what `decision` offers of the card called `name` and what `answer` does with it.
fn note(watched: &mut Watched, engine: &Engine, decision: &Decision, answer: &Answer, name: &str) {
    let DecisionKind::Priority(options) = &decision.kind else {
        return;
    };
    let seen = Seen::new(engine.state(), decision.player);
    let its = |ability: &AbilityRef| {
        called(engine, ability.object, name)
            && engine
                .state()
                .zone(Zone::Battlefield)
                .contains(&ability.object)
            && !seen.payment_mana(*ability)
    };
    watched.castable |= options.castable.iter().any(|id| called(engine, *id, name));
    let offered = options.abilities.iter().filter(|ability| its(ability));
    watched
        .offered
        .extend(offered.map(|ability| does(&seen, *ability)));
    match answer {
        Answer::Priority(PriorityAction::CastSpell(id)) => {
            watched.cast |= called(engine, *id, name);
        }
        Answer::Priority(PriorityAction::Activate(ability)) if its(ability) => {
            watched.used.insert(does(&seen, *ability));
        }
        _ => {}
    }
}

/// What an ability does, by the names of the DSL; the keyword that gives it, when one does.
fn does(seen: &Seen<'_>, ability: AbilityRef) -> String {
    let Some(rule) = rules::printed(seen, ability) else {
        return format!("{:?}", ability.source);
    };
    let mut names = BTreeSet::new();
    if let Ok(Value::Object(tagged)) = serde_json::to_value(rule) {
        for (kind, inside) in &tagged {
            effects(inside, &mut names);
            if names.is_empty() {
                names.insert(kind.clone());
            }
        }
    }
    names.into_iter().collect::<Vec<_>>().join(", ")
}

/// What the rules of `card` do, by the names of the DSL: `Spell: Draw` for an effect as it resolves, `Triggered: Draw`,
/// `Activated: Draw` and `Loyalty: Draw` for one of an ability, `Static: ModifyPT` for a lasting change; `Body` for a permanent with no
/// more than keywords.
pub fn tags(card: &CardDefinition) -> BTreeSet<String> {
    let mut tags = BTreeSet::new();
    let values = card
        .rules
        .iter()
        .filter_map(|rule| serde_json::to_value(&**rule).ok());
    for value in values {
        for (kind, inside) in value.as_object().into_iter().flatten() {
            if kind == "Keyword" {
                continue;
            }
            let mut found = BTreeSet::new();
            effects(inside, &mut found);
            if found.is_empty() {
                tags.insert(kind.clone());
            }
            tags.extend(found.into_iter().map(|name| format!("{kind}: {name}")));
        }
    }
    if tags.is_empty() {
        tags.insert("Body".to_owned());
    }
    tags
}

/// The names of the effects, changes and rules inside `value`, those of what a trigger or a choice leads to included.
fn effects(value: &Value, found: &mut BTreeSet<String>) {
    let lists = [
        "effects", "mods", "then", "else", "unpaid", "modes", "at_end",
    ];
    let Value::Object(fields) = value else {
        return;
    };
    for (key, inside) in fields {
        match inside {
            Value::Array(items) if lists.contains(&key.as_str()) => {
                for item in items {
                    match item {
                        Value::String(name) => {
                            found.insert(name.clone());
                        }
                        Value::Object(tagged) if key == "modes" => {
                            effects(&Value::Object(tagged.clone()), found);
                        }
                        Value::Object(tagged) => {
                            for (name, of) in tagged {
                                found.insert(name.clone());
                                effects(of, found);
                            }
                        }
                        _ => {}
                    }
                }
            }
            Value::Object(tagged) if key == "rule" => {
                found.extend(tagged.keys().map(|name| format!("Rule {name}")));
            }
            _ => {}
        }
    }
}

/// Whether `card` waits for a moment of its own: it counters a spell, or it is an instant or has flash and does no more
/// than change a fight.
pub fn waits(card: &CardDefinition) -> bool {
    let traits = crate::brain::threat::traits(card);
    traits.counter || traits.fast && (traits.trick || traits.fog || !traits.permanent)
}

/// The cards of `cards` by each of their `tags`, with the number `unused` picks.
pub fn by_tag<'a>(
    cards: impl Iterator<Item = (&'a BTreeSet<String>, bool)>,
) -> BTreeMap<String, (usize, usize)> {
    let mut groups: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (tags, unused) in cards {
        for tag in tags {
            let group = groups.entry(tag.clone()).or_default();
            group.0 += 1;
            group.1 += usize::from(unused);
        }
    }
    groups
}

/// Whether `card` is a permanent card.
pub fn stays(card: &CardDefinition) -> bool {
    !card.types.contains(&CardType::Instant) && !card.types.contains(&CardType::Sorcery)
}

/// What a bot made of one card at every table: a line of the ratchet ([`ratchet_file`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Made {
    /// The card's full name.
    pub name: String,
    /// What became of it in the hand, the best of the tables.
    pub hand: Hand,
    /// What its abilities do that the bot used.
    pub used: BTreeSet<String>,
    /// What those do that it was offered and never used.
    pub idle: BTreeSet<String>,
}

/// What became of a card in the hand.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hand {
    /// It could never be cast.
    #[default]
    Dead,
    /// It could be cast and was not.
    Held,
    /// It left the hand another way.
    Gone,
    /// It was cast.
    Cast,
}

impl Hand {
    /// Every one, by the word the ratchet writes.
    const WORDS: [(Hand, &'static str); 4] = [
        (Hand::Dead, "-"),
        (Hand::Held, "held"),
        (Hand::Gone, "gone"),
        (Hand::Cast, "cast"),
    ];
}

/// What the brains of `seats` make of `card`, in the hand and, when it is a permanent, on the table.
pub fn made(
    card: &Printed,
    seats: &dyn Fn() -> Vec<Box<dyn SeatBrain>>,
) -> Result<Made, CorpusError> {
    let on_table = if stays(crate::corpus::card(&card.name)?.as_ref()) {
        at_every_table(card, Place::Table, seats)
    } else {
        Vec::new()
    };
    Ok(Made::of(
        &card.name,
        &at_every_table(card, Place::Hand, seats),
        &on_table,
    ))
}

/// What the brains of `seats` do with `card` in its `place`, table by table.
pub fn at_every_table(
    card: &Printed,
    place: Place,
    seats: &dyn Fn() -> Vec<Box<dyn SeatBrain>>,
) -> Vec<Watched> {
    let tables = STANDS
        .iter()
        .filter_map(|stand| table(card, *stand, place).ok());
    tables
        .filter_map(|table| watch(table, &card.name, &mut seats(), &mut |_, _, _| {}))
        .collect()
}

impl Made {
    /// What was made of the card called `name` in the `hand` and on the `table`.
    pub fn of(name: &str, hand: &[Watched], table: &[Watched]) -> Made {
        let all = |pick: fn(&Watched) -> &BTreeSet<String>| -> BTreeSet<String> {
            table.iter().flat_map(pick).cloned().collect()
        };
        let (offered, used) = (
            all(|watched| &watched.offered),
            all(|watched| &watched.used),
        );
        Made {
            name: name.to_owned(),
            hand: hand.iter().map(Watched::hand).max().unwrap_or_default(),
            idle: offered.difference(&used).cloned().collect(),
            used,
        }
    }

    /// What the bot did with the card as `self` tells and no longer does in `now`.
    pub fn lost(&self, now: &Made) -> Vec<String> {
        let mut lost = Vec::new();
        if self.hand == Hand::Cast && now.hand != Hand::Cast {
            lost.push(format!("{} is no longer cast", self.name));
        }
        for ability in self.used.difference(&now.used) {
            lost.push(format!("{}: {ability} is no longer used", self.name));
        }
        lost
    }

    /// The line of the ratchet: name, hand, abilities used and abilities left alone, tabs between them.
    pub fn line(&self) -> String {
        let word = Hand::WORDS.iter().find(|(hand, _)| *hand == self.hand);
        let list = |of: &BTreeSet<String>| of.iter().cloned().collect::<Vec<_>>().join("; ");
        let word = word.map_or("-", |(_, word)| word);
        format!(
            "{}\t{word}\t{}\t{}",
            self.name,
            list(&self.used),
            list(&self.idle)
        )
    }

    /// The card a line of the ratchet tells of.
    pub fn read(line: &str) -> Option<Made> {
        let mut parts = line.split('\t');
        let name = parts.next()?.to_owned();
        let word = parts.next()?;
        let (hand, _) = Hand::WORDS.iter().find(|(_, known)| *known == word)?;
        let mut list = || -> BTreeSet<String> {
            let part = parts.next().unwrap_or_default();
            let names = part.split("; ").filter(|name| !name.is_empty());
            names.map(str::to_owned).collect()
        };
        let (used, idle) = (list(), list());
        Some(Made {
            name,
            hand: *hand,
            used,
            idle,
        })
    }
}

/// The ratchet: one line for each of the most played cards, most played first, with what Normal made of it
/// (`examples/unplayed.rs` writes it, `tests/game/unplayed.rs` holds it).
pub fn ratchet_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unplayed.tsv")
}

#[cfg(test)]
mod tests {
    //! Goal: the bench builds a table where a card can be cast or used, sees what a seat does with it, and its lines tell
    //! what was lost since they were written and read back as they were written.
    use rstest::rstest;

    use super::*;
    use crate::brain::{Level, brain};

    /// The card called `name` as the bench reads it.
    fn named_card(name: &str) -> Printed {
        let cards = popular(usize::MAX).unwrap();
        cards.into_iter().find(|card| card.name == name).unwrap()
    }

    fn normal() -> Vec<Box<dyn SeatBrain>> {
        let seats = (1_u64..).zip((0..4).map(PlayerId::from_index));
        seats
            .map(|(seed, seat)| brain(Level::Normal, seed, seat, false))
            .collect()
    }

    #[rstest]
    #[case::a_spell("Rampant Growth", Hand::Cast, false)]
    #[case::a_creature("Elvish Visionary", Hand::Cast, false)]
    #[case::an_artifact_that_draws("Mind Stone", Hand::Cast, true)]
    #[case::a_spell_without_a_target_of_its_kind("Coalition Victory", Hand::Held, false)]
    fn a_card_is_watched_at_every_table(
        #[case] name: &str,
        #[case] hand: Hand,
        #[case] uses: bool,
    ) {
        let made = made(&named_card(name), &normal).unwrap();
        assert_eq!((made.hand, !made.used.is_empty()), (hand, uses), "{made:?}");
    }

    #[rstest]
    #[case::the_same("A\tcast\tDraw\tScry", "A\tcast\tDraw\tScry", 0)]
    #[case::better("A\theld\t\tDraw", "A\tcast\tDraw\t", 0)]
    #[case::held_now("A\tcast\t\t", "A\theld\t\t", 1)]
    #[case::left_the_hand_another_way("A\tcast\t\t", "A\tgone\t\t", 1)]
    #[case::one_ability_left_alone("A\tcast\tDraw; Scry\t", "A\tcast\tScry\tDraw", 1)]
    #[case::never_castable("A\t-\t\t", "A\t-\t\t", 0)]
    fn a_line_tells_what_was_lost(#[case] then: &str, #[case] now: &str, #[case] lost: usize) {
        let (then, now) = (Made::read(then).unwrap(), Made::read(now).unwrap());
        assert_eq!(then.lost(&now).len(), lost);
        assert_eq!(Made::read(&then.line()), Some(then));
    }
}
