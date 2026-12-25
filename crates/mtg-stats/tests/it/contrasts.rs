//! Pairs of bots that differ in one habit, one pair for each axis of the playing style, and the arithmetic that tells how
//! far the axis sets them apart. The tests play a few games of each; the example `style_axes` plays as many as asked.
#![allow(clippy::unwrap_used, clippy::pedantic)]

use std::sync::Arc;

use mtg_cards::vanilla::{basic_land, creature};
use mtg_core::color::Color;
use mtg_core::ids::PlayerId;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Normal;
use mtg_engine::{Decision, Engine, GameSetup};
use mtg_protocol::rest::StyleKey;
use mtg_stats::{GameFacts, Table, axis_of_game, fold};
use mtg_testkit::brain::knobs::{Knobs, with_knobs};
use mtg_testkit::brain::{HeuristicBot, SeatBrain, Settings};
use mtg_testkit::brain_decks::{Duel, duel_deck};
use mtg_testkit::harness::{PlayOptions, play_brains};

/// How one bot plays: its settings, its knobs and, where the contrast is the deck, its decks.
#[derive(Clone)]
pub struct Kind {
    settings: Settings,
    knobs: Knobs,
    attack: Attack,
    decks: &'static [Deck],
}

/// What a bot makes of the attack it chose.
#[derive(Clone, Copy, PartialEq)]
enum Attack {
    /// It stands.
    Own,
    /// Every other creature stays home.
    Half,
    /// Everything goes, at the player it chose or the first there is.
    All,
}

#[derive(Clone, Copy)]
enum Deck {
    Duel(Duel),
    /// 24 lands and four each of these creatures: generic mana (and one green), power, toughness.
    Plain(&'static [(u32, i32, i32)]),
}

const DUELS: &[Deck] = &[
    Deck::Duel(Duel::Gruul),
    Deck::Duel(Duel::Orzhov),
    Deck::Duel(Duel::Izzet),
    Deck::Duel(Duel::Dimir),
    Deck::Duel(Duel::Azorius),
    Deck::Duel(Duel::Selesnya),
];
/// Cheap creatures, and ones that come late and hit no harder for it.
const EARLY: &[Deck] = &[Deck::Plain(&[
    (0, 2, 2),
    (0, 2, 1),
    (0, 2, 3),
    (1, 2, 2),
    (1, 2, 3),
    (1, 2, 1),
    (1, 3, 2),
    (2, 3, 3),
    (2, 2, 4),
])];
const LATE: &[Deck] = &[Deck::Plain(&[
    (4, 2, 2),
    (4, 2, 1),
    (4, 2, 3),
    (5, 2, 2),
    (5, 2, 3),
    (5, 2, 1),
    (6, 3, 2),
    (6, 3, 3),
    (6, 2, 4),
])];
/// Small creatures and big ones of the same costs.
const SMALL: &[Deck] = &[Deck::Plain(&[
    (1, 1, 3),
    (1, 1, 4),
    (2, 1, 5),
    (2, 2, 4),
    (3, 2, 5),
    (3, 2, 6),
    (4, 2, 5),
    (4, 2, 6),
    (4, 2, 7),
])];
const BIG: &[Deck] = &[Deck::Plain(&[
    (1, 3, 1),
    (1, 3, 2),
    (2, 4, 2),
    (2, 5, 1),
    (3, 5, 3),
    (3, 6, 2),
    (4, 7, 3),
    (4, 6, 4),
    (4, 8, 2),
])];

impl Deck {
    fn cards(self) -> Vec<Arc<mtg_cards::CardDefinition>> {
        match self {
            Deck::Duel(duel) => duel_deck(duel).unwrap(),
            Deck::Plain(creatures) => {
                let lands = std::iter::repeat_n(basic_land(Color::Green), 24);
                let bodies =
                    creatures
                        .iter()
                        .enumerate()
                        .flat_map(|(at, (cost, power, toughness))| {
                            let name = format!("Body {cost} {power} {toughness} {at}");
                            std::iter::repeat_n(
                                creature(&name, *cost, &[Color::Green], *power, *toughness),
                                4,
                            )
                        });
                lands.chain(bodies).collect()
            }
        }
    }
}

struct Knobbed {
    inner: HeuristicBot,
    knobs: Knobs,
    attack: Attack,
}

impl SeatBrain for Knobbed {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let inner = &mut self.inner;
        let answer = with_knobs(self.knobs, || inner.choose(decision, table));
        match (&decision.kind, answer, self.attack) {
            (_, answer, Attack::Own) => answer,
            (
                DecisionKind::DeclareAttackers(options),
                Answer::DeclareAttackers(chosen),
                Attack::Half,
            ) if options.required.is_empty() => {
                Answer::DeclareAttackers(chosen.into_iter().skip(1).step_by(2).collect())
            }
            (
                DecisionKind::DeclareAttackers(options),
                Answer::DeclareAttackers(chosen),
                Attack::All,
            ) => {
                let wanted = chosen.first().map(|(_, target)| *target);
                let all = options.attackers.iter().filter_map(|option| {
                    let target = wanted
                        .filter(|target| option.defenders.contains(target))
                        .or_else(|| option.defenders.first().copied())?;
                    Some((option.object, target))
                });
                Answer::DeclareAttackers(all.collect())
            }
            (_, answer, _) => answer,
        }
    }
}

fn kind() -> Kind {
    Kind {
        settings: Settings::NORMAL.untimed(),
        knobs: Knobs::TUNED,
        attack: Attack::Own,
        decks: DUELS,
    }
}

/// The contrasts: a name, the low bot and the high bot of the axis it is about.
pub fn contrasts() -> Vec<(&'static str, StyleKey, Kind, Kind)> {
    let mut spread = kind();
    spread.knobs.spread = 30.0;
    spread.knobs.rival = 0.0;
    let mut focus = kind();
    focus.knobs.spread = -30.0;
    focus.knobs.rival = 0.0;
    let threats = Kind {
        decks: &[Deck::Duel(Duel::Gruul)],
        ..kind()
    };
    let answers = Kind {
        decks: &[Deck::Duel(Duel::Azorius), Deck::Duel(Duel::Dimir)],
        ..kind()
    };
    let with = |attack, decks| Kind {
        attack,
        decks,
        ..kind()
    };
    vec![
        ("spread - focus", StyleKey::Focus, spread, focus),
        (
            "creature deck - control deck",
            StyleKey::Answers,
            threats,
            answers,
        ),
        (
            "half stays home - everything goes",
            StyleKey::Attack,
            with(Attack::Half, DUELS),
            with(Attack::All, DUELS),
        ),
        (
            "late deck - early deck",
            StyleKey::Pace,
            with(Attack::Own, LATE),
            with(Attack::Own, EARLY),
        ),
        (
            "small creatures - big ones",
            StyleKey::Size,
            with(Attack::Own, SMALL),
            with(Attack::Own, BIG),
        ),
    ]
}

/// Two seats of each kind at a table of four, one and two at a table of three, seats turned by the seed.
pub fn play(low: &Kind, high: &Kind, seed: u64, seats: usize) -> (GameFacts, Vec<bool>) {
    let turned = usize::try_from(seed).unwrap();
    let is_high: Vec<bool> = (0..seats).map(|seat| (seat + turned) % 2 == 1).collect();
    let of = |seat: usize| if is_high[seat] { high } else { low };
    let decks = (0..seats)
        .map(|seat| of(seat).decks[(seat / 2 + turned / 2) % of(seat).decks.len()].cards())
        .collect();
    let mut setup = GameSetup::new(Arc::new(Normal), seed, decks);
    setup.validate_decks = false;
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..seats)
        .map(|seat| {
            let kind = of(seat);
            let inner = HeuristicBot::new(seed, PlayerId::from_index(seat), kind.settings);
            Box::new(Knobbed {
                inner,
                knobs: kind.knobs,
                attack: kind.attack,
            }) as Box<dyn SeatBrain>
        })
        .collect();
    let options = PlayOptions {
        check_invariants: false,
        ..PlayOptions::default()
    };
    let game = play_brains(setup.clone(), seed, options, &mut brains).unwrap();
    (
        fold(&Table::from_setup(&setup).unwrap(), &game.events),
        is_high,
    )
}

/// The mean of readings with their weights.
pub fn mean(of: &[(f64, f64)]) -> f64 {
    let weight: f64 = of.iter().map(|(_, weight)| weight).sum();
    of.iter().map(|(at, weight)| at * weight).sum::<f64>() / weight.max(1e-9)
}

/// The standard error of a mean of games.
pub fn error(of: &[(f64, f64)]) -> f64 {
    let middle = mean(of);
    let spread = of.iter().map(|(at, _)| (at - middle).powi(2)).sum::<f64>() / of.len() as f64;
    (spread / of.len() as f64).sqrt()
}

/// How often two halves of `block` games lie on the same side of `cut`.
pub fn halves(of: &[(f64, f64)], cut: f64, block: usize) -> (usize, usize) {
    let mut same = 0;
    let mut all = 0;
    for games in of.chunks_exact(block) {
        let odd: Vec<_> = games.iter().step_by(2).copied().collect();
        let even: Vec<_> = games.iter().skip(1).step_by(2).copied().collect();
        same += usize::from((mean(&odd) > cut) == (mean(&even) > cut));
        all += 1;
    }
    (same, all)
}

/// The facts of a game, with which seats the high bot held.
pub type Played = (GameFacts, Vec<bool>);

/// The readings of an axis with their weights.
pub type Readings = Vec<(f64, f64)>;

/// The readings of `axis` in the games of the low bot and of the high one.
pub fn readings(axis: StyleKey, played: &[Played]) -> (Readings, Readings) {
    let of = |side: bool| {
        played
            .iter()
            .flat_map(|(facts, high)| facts.seats.iter().zip(high))
            .filter(|(_, high)| **high == side)
            .filter_map(|(seat, _)| axis_of_game(axis, seat))
            .collect()
    };
    (of(false), of(true))
}
