//! Goal: games that must end alike are played twice and compared, for every card of the corpus and every draft: each relation names the rule that holds the two alike and what the rules let differ.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::value::CounterKind;
use mtg_core::card::CardType;
use mtg_core::ids::PlayerId;
use mtg_engine::manual::{ManualAction, ManualZone};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Engine, Event, PresetPermanent};
use mtg_testkit::cards::{forest, island, mountain, plains, swamp};
use mtg_testkit::scenario::attached_to;
use mtg_testkit::{Scenario, ready};
use rstest::rstest;

use crate::boards::{artifacts, cards_of_each_kind, creatures, is_permanent, plain};
use crate::pool::{PARTS, every_card, part, report};
use crate::twins::{Held, Twins};

/// What a seat begins with.
#[derive(Clone, Default)]
pub struct Seat {
    pub hand: Vec<Arc<CardDefinition>>,
    pub library: Vec<Arc<CardDefinition>>,
    pub graveyard: Vec<Arc<CardDefinition>>,
    pub field: Vec<PresetPermanent>,
}

/// A table both games are made from.
#[derive(Clone)]
pub struct Table {
    pub seats: Vec<Seat>,
}

pub fn lands(each: usize) -> Vec<PresetPermanent> {
    [plains, island, swamp, mountain, forest]
        .into_iter()
        .flat_map(|land| (0..each).map(move |_| ready(land())))
        .collect()
}

/// `card` as a permanent of seat 0, an Aura on the creature at place 0 of it.
pub fn own(card: &Arc<CardDefinition>) -> PresetPermanent {
    let aura = card.subtypes.iter().any(|subtype| subtype.0 == "Aura");
    let own = ready(Arc::clone(card));
    if aura { attached_to(own, 0, 0) } else { own }
}

impl Table {
    /// `seats` seats with creatures, artifacts, graveyards and lands.
    pub fn new(seats: usize) -> Table {
        let filler = || (0..4).flat_map(|_| cards_of_each_kind()).collect();
        let seat = |at: usize| Seat {
            hand: cards_of_each_kind()
                .into_iter()
                .take(if at == 0 { 7 } else { 4 })
                .collect(),
            library: filler(),
            graveyard: cards_of_each_kind(),
            field: creatures()
                .into_iter()
                .chain(artifacts().into_iter().take(if at == 0 { 6 } else { 4 }))
                .chain(lands(if at == 0 { 4 } else { 2 }))
                .collect(),
        };
        Table {
            seats: (0..seats).map(seat).collect(),
        }
    }

    /// The table with `card` in play for seat 0, or first in its hand.
    pub fn with(seats: usize, card: &Arc<CardDefinition>, cast: bool) -> Table {
        let mut table = Table::new(seats);
        if cast || !is_permanent(card) {
            table.seats[0].hand.insert(0, Arc::clone(card));
        } else {
            table.seats[0].field.push(own(card));
        }
        table
    }

    /// The game of the table with every seat `turned` places further round.
    pub fn deal(&self, turned: usize) -> Option<Engine> {
        let seats = self.seats.len();
        let mut scenario = Scenario::new(seats).seed(3).at(6, turned, Step::Main1);
        for (at, seat) in self.seats.iter().enumerate() {
            let at = (at + turned) % seats;
            let field = seat.field.iter().cloned().map(|mut one| {
                if let Some((seat, _)) = &mut one.attached_to {
                    *seat = (*seat + turned) % seats;
                }
                one
            });
            scenario = scenario
                .hand(at, seat.hand.iter().cloned())
                .library(at, seat.library.iter().cloned())
                .graveyard(at, seat.graveyard.iter().cloned())
                .battlefield(at, field)
                .life(at, 40)
                .counters(at, CounterKind::Other("energy".to_owned()), 10);
        }
        scenario.build().ok()
    }
}

/// A relation: the two games of a card (in play, or cast), and how they are played on.
pub type Relation = fn(&Arc<CardDefinition>, bool) -> Option<Twins>;

/// A synthetic card with these abilities, in the words of the rules files.
pub fn made(name: &str, types: &[CardType], rules: &str) -> Arc<CardDefinition> {
    let mut card = plain(name, "", types, &[]);
    for rule in serde_json::from_str::<Vec<Ability>>(rules).unwrap() {
        card = card.with_rules(rule);
    }
    Arc::new(card)
}

/// A land that taps for one mana of any color.
fn harbor() -> Arc<CardDefinition> {
    let any = r#"[{"Activated":{"cost":["Tap"],"effects":[{"AddMana":{"mana":{"AnyColor":1}}}]}}]"#;
    made("Plain Harbor", &[CardType::Land], any)
}

/// A permission to spend mana as any color changes nothing beside lands that give any (CR 609.4b).
/// A card that counts the colors of the mana spent is left out: which lands pay is the engine's choice.
fn needless(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    if speaks_of(card, &["ColorsSpent"]) {
        return None;
    }
    let rules = r#"[
        {"Rule":{"rule":{"SpendManaAs":{"who":"You","spend_as":"AnyColor"}}}}
    ]"#;
    let mut table = Table::with(2, card, cast);
    // Every land gives any color and nothing else gives mana, so that the permission changes nothing.
    let gives = ["Mind Stone", "Llanowar Elves"];
    table.seats[0]
        .field
        .retain(|one| !gives.contains(&one.card.name.as_str()));
    for one in &mut table.seats[0].field {
        if one.card.is_type(CardType::Land) {
            *one = ready(harbor());
        }
    }
    let first = &mut table.seats[0];
    for one in [&mut first.hand, &mut first.library, &mut first.graveyard]
        .into_iter()
        .flatten()
        .filter(|one| one.name.as_str() != card.name.as_str() && one.is_type(CardType::Land))
    {
        *one = harbor();
    }
    if cast {
        // A single land, so that a way of paying that is cheaper than the cost casts what can't be cast.
        let mut lands = 0;
        table.seats[0].field.retain(|one| {
            let land = one.card.is_type(CardType::Land);
            lands += usize::from(land);
            !land || lands == 1
        });
    }
    let kinds = [CardType::Enchantment];
    table.seats[0]
        .field
        .push(ready(made("Plain Leave", &kinds, rules)));
    let a = table.deal(0)?;
    table.seats[0].field.pop();
    table.seats[0]
        .field
        .push(ready(made("Plain Leave", &kinds, "[]")));
    let held = Held {
        but: &[
            "ManaAdded",
            "ManaSpent",
            "PermanentTapped",
            "ManaAbilityActivated",
            "SpellPaid",
            "AbilityActivated",
            "PermanentUntapped",
            "ManaPoolEmptied",
        ],
        kinds_only: true,
        offers: true,
        mana_apart: true,
        rules_apart: true,
        any_mana: true,
        ..Held::default()
    };
    let mut twins = Twins::new(table.deal(0)?, a, 0, held);
    twins.busy(&card.name);
    Some(twins)
}

/// Whether the rules of `card` name one of `words`, as a whole word.
pub fn speaks_of(card: &CardDefinition, words: &[&str]) -> bool {
    let text = format!("{:?} {:?}", card.rules, card.faces);
    text.split(|letter: char| !letter.is_alphanumeric())
        .any(|one| words.contains(&one))
}

/// A card put into play, and a token that is a copy of it (CR 111.10, 707.2).
/// Texts about tokens are left out: they tell one from a card (empowering looks for a token as well).
fn copied(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    if cast || !is_permanent(card) || speaks_of(card, &["Token", "TokenCreated", "Empower"]) {
        return None;
    }
    let mut table = Table::new(2);
    let mut theirs = own(card);
    if theirs.attached_to.is_some() {
        theirs.attached_to = Some((1, 0));
    }
    table.seats[1].field.push(theirs);
    let b = table.deal(0)?;
    // The card comes from the end of the hand and the token from nowhere.
    table.seats[0].hand.push(Arc::clone(card));
    let mut twins = Twins::new(
        table.deal(0)?,
        b,
        0,
        Held {
            effects_apart: true,
            counts_apart: true,
            // A line played by hand is a note for the players (it may speak of nontoken creatures).
            but: &["ByHandDue"],
            kinds_only: true,
            mana_apart: true,
            ..Held::default()
        },
    );
    if !twins.settle() {
        return Some(twins);
    }
    let there = twins.find(|o| o.own_card().name == card.name)?;
    // One that is a copy of something else by now gives the token other values (CR 707.2).
    if twins.a.state().object(there)?.card().name != card.name {
        return None;
    }
    let here = *twins.a.state().zone(Zone::Hand(PlayerId(0))).last()?;
    let to = ManualZone::Battlefield;
    twins.names.count_from_here(&twins.a, &twins.b);
    twins.names.one_more();
    twins
        .a
        .manual(PlayerId(0), &ManualAction::Move { object: here, to })
        .ok()?;
    let token = twins.b.state().next_object();
    twins
        .b
        .manual(
            PlayerId(0),
            &ManualAction::CopyToken {
                object: twins.names.object(there),
                count: 1,
            },
        )
        .ok()?;
    twins.names.call_token(here, token);
    twins.own = Some((here, token));
    twins.fresh = true;
    if twins.settle() && twins.both_stay() {
        twins.fresh = false;
        twins.busy(&card.name);
    }
    Some(twins)
}

/// A permanent that phases in as the untap step begins, and one that phased in just before (CR 502.1, 702.26a).
/// What phases by itself goes away again in that step (CR 702.26a), and what waits for phasing in does so in another step.
fn phased(card: &Arc<CardDefinition>, cast: bool) -> Option<Twins> {
    if cast || !is_permanent(card) || speaks_of(card, &["Phasing", "PhasedIn"]) {
        return None;
    }
    let table = |then: &str| {
        let mut table = Table::with(2, card, false);
        let rules = format!(
            r#"[{{"Activated":{{"cost":[],"targets":[{{"what":{{"Object":[]}}}}],"effects":[
                {{"PhaseOut":{{"what":{{"Target":0}}}}}},
                {{"DelayedTrigger":{{"when":{{"StepBegins":{{"step":"End"}}}},"effects":[{then}]}}}}
            ]}}}}]"#
        );
        let drift = made("Plain Drift", &[CardType::Artifact], &rules);
        table.seats[0].field.push(ready(drift));
        for one in table.seats[0].field.iter_mut().take(4) {
            one.tapped = true;
        }
        table.deal(0)
    };
    let held = Held {
        counts_apart: true,
        rules_apart: true,
        but: &["PermanentPhasedIn"],
        ..Held::default()
    };
    let a = table(r#"{"R113PhaseIn":{"what":{"Target":0}}}"#)?;
    let b = table(r#"{"GainLife":{"amount":0}}"#)?;
    let mut twins = Twins::new(a, b, 0, held);
    if !twins.settle() || !twins.until(6, Step::End) {
        return Some(twins);
    }
    let own = twins.find(|o| o.own_card().name == card.name)?;
    let drift = twins.find(|o| o.own_card().name == "Plain Drift")?;
    if !twins.at(own, drift, 0) {
        return None;
    }
    // The first game has the permanent back at the end of the turn between, the second as the next turn begins.
    twins.quiet = true;
    let back = twins.until(7, Step::End);
    let state = twins.a.state();
    let stays = (state.object(own)).is_some_and(|object| object.zone() == Zone::Battlefield);
    let there = back && stays && twins.until(8, Step::Upkeep);
    twins.quiet = false;
    // What it does in the turn between, or a step it skips (CR 614.10), is no difference.
    let state = [twins.a.state(), twins.b.state()];
    let field = |at: usize| {
        let mut field = state[at].zone(Zone::Battlefield).to_vec();
        field.sort_unstable();
        field
    };
    let untaps = |at: usize| {
        let untap = |event: &&Event| matches!(event, Event::StepBegan { step: Step::Untap });
        [&twins.a, &twins.b][at]
            .events()
            .iter()
            .filter(untap)
            .count()
    };
    if !there
        || field(0) != field(1)
        || untaps(0) != untaps(1)
        || state[0].turn().step() != Step::Upkeep
    {
        return None;
    }
    if there && twins.alike() && twins.until(8, Step::Main1) {
        twins.busy(&card.name);
    }
    Some(twins)
}

/// Names what was played when an engine check ends the game.
struct Playing<'a>(&'a str);

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            eprintln!("while playing {}", self.0);
        }
    }
}

/// What a relation finds in the cards of one part.
pub fn walk(name: &str, at: usize, relation: Relation) {
    assert!(at < PARTS);
    let cards = part(at);
    let (mut games, mut answers) = (0, 0);
    let mut found = Vec::new();
    for card in &cards {
        for cast in [false, true] {
            let _playing = Playing(&card.name);
            let Some(twins) = relation(card, cast) else {
                continue;
            };
            games += 1;
            answers += twins.answers;
            if let Some(wrong) = twins.wrong {
                let way = if cast { "cast" } else { "in play" };
                found.push(format!("{}\t{way}\t{}\t{wrong}", card.name, twins.answers));
            }
        }
    }
    println!("{name} {at}: {games} games, {answers} answers");
    report(name, at, cards.len(), &found);
}

#[rstest]
fn relations_hold(
    #[values("needless", "copied", "phased")] name: &str,
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: usize,
    #[values(0, 1, 2, 3, 4, 5)] ones: usize,
) {
    let relation: Relation = match name {
        "needless" => needless,
        "copied" => copied,
        _ => phased,
    };
    walk(name, tens * 6 + ones, relation);
}

/// A game of `seats` bots with cards of the pool alone, the same for each `seed`.
fn pool_table(seats: usize, seed: u64) -> Table {
    let only = std::env::var("WALK_ONLY").map(|_| part(0));
    let pool = only.as_deref().unwrap_or_else(|_| every_card());
    let mut at = seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1;
    let mut draw = |count: usize, keep: &dyn Fn(&CardDefinition) -> bool| {
        let mut drawn = Vec::new();
        while drawn.len() < count {
            at ^= at << 13;
            at ^= at >> 7;
            at ^= at << 17;
            let card = &pool[usize::try_from(at >> 8).unwrap() % pool.len()];
            if keep(card) {
                drawn.push(Arc::clone(card));
            }
        }
        drawn
    };
    let aura = |card: &CardDefinition| card.subtypes.iter().any(|kind| kind.0 == "Aura");
    let seat = |_| {
        let mut library = draw(24, &|_| true);
        library.extend((0..8).map(|_| harbor()));
        library.rotate_left(20);
        Seat {
            hand: draw(7, &|_| true),
            library,
            graveyard: draw(5, &|_| true),
            field: draw(5, &|card| is_permanent(card) && !aura(card))
                .into_iter()
                .chain((0..9).map(|_| harbor()))
                .map(ready)
                .collect(),
        }
    };
    Table {
        seats: (0..seats).map(seat).collect(),
    }
}

/// Whole games of bots that play what they are offered, with the seats and the starting player one place further round
/// the table in the second: turn order is all that tells the seats apart (CR 101.4, 103.1).
/// `SAME_GAMES=<n>` plays that many a part, `SAME_GAME=<seed>` one alone and prints both games.
#[rstest]
fn games_go_alike(
    #[values(0, 1, 2, 3, 4, 5, 6, 7)] tens: u64,
    #[values(0, 1, 2, 3, 4, 5)] ones: u64,
) {
    let part = tens * 6 + ones;
    let number = |name: &str| std::env::var(name).ok().map(|text| text.parse().unwrap());
    let games: u64 = number("SAME_GAMES").unwrap_or(4);
    let one = number("SAME_GAME");
    let found: Vec<String> = (0..games)
        .map(|game| part * 1000 + game)
        .filter(|seed| one.is_none_or(|one| one == *seed))
        .filter_map(|seed| {
            let game = format!("game {seed}");
            let _playing = Playing(&game);
            let seats = 4;
            let table = pool_table(seats, seed);
            let a = table.deal(0)?;
            let mut twins = Twins::new(a, table.deal(1)?, 1, Held::default());
            twins.plays(seed, seats);
            let turn = twins.a.state().turn().number();
            let wrong = twins.wrong?;
            Some(format!(
                "game {seed}\tturn {turn}\t{}\t{wrong}",
                twins.answers
            ))
        })
        .collect();
    report(
        "turned",
        usize::try_from(part).unwrap(),
        usize::try_from(games).unwrap(),
        &found,
    );
}
