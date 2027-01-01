//! Hand-made positions for gaps the finder of overlooked moves names (`examples/bot_gaps.rs`), and whether each level
//! plays the better move there:
//!
//! `cargo run --release -p mtg-testkit --example gap_positions` (`VERBOSE=1` prints every answer too, `CONFIG=<config>`
//! asks a level with changed settings in place of Easy)
#![allow(clippy::unwrap_used, clippy::print_stdout, clippy::pedantic)]

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_cards::keyword::Keyword;
use mtg_cards::value::CounterKind;
use mtg_core::card::Supertype;
use mtg_core::house::{CommanderDamageLimit, HouseRules};
use mtg_core::ids::PlayerId;
use mtg_engine::Engine;
use mtg_engine::choose::{Target, TargetChoice};
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind, PriorityAction};
use mtg_engine::format::Commander;
use mtg_engine::turn::Step;
use mtg_testkit::bot::apply_answer;
use mtg_testkit::brain::windows::{Windows, asked};
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::cards::{
    creature, forest, free_creature, island, keyworded, keyworded_creature, mountain, plains,
};
use mtg_testkit::corpus::card;
use mtg_testkit::overlooked::show::words;
use mtg_testkit::overlooked::wide::attack_of;
use mtg_testkit::{Scenario, ready, sick, with_counters};

#[allow(dead_code)]
mod config;

/// A position: its name, the table, and whether an answer of seat 0 is the better move; a win
/// this turn always is.
struct Position {
    name: &'static str,
    table: Engine,
    better: fn(&Engine, &Answer) -> bool,
}

/// For the positions where the better play is to win before the turn is over: no single answer tells.
fn wins(_: &Engine, _: &Answer) -> bool {
    false
}

/// The answers after which seat 0 has had its chance.
const ASKED: usize = 60;

/// Whether `level` makes the better move before the turn it stands in is over.
fn plays(position: &Position, level: Level) -> bool {
    let changed = std::env::var("CONFIG")
        .ok()
        .filter(|_| level == Level::Easy);
    let changed = changed.and_then(|name| config::named(&name));
    let mut table = position.table.clone();
    let turn = table.state().turn().number();
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..table.state().players().len())
        .map(|at| {
            let seat = PlayerId::from_index(at);
            match &changed {
                Some(config) => config::make(config, 7, seat),
                None => brain(level, 7, seat, false),
            }
        })
        .collect();
    for _ in 0..ASKED {
        let Some(decision) = table.decision().cloned() else {
            break;
        };
        if table.state().turn().number() != turn && table.result().is_none() {
            break;
        }
        let answer = if asked(table.state(), &decision, Windows::Live) {
            brains[decision.player.index()].choose(&decision, Some(&table))
        } else {
            Answer::Priority(PriorityAction::Pass)
        };
        if decision.player == PlayerId(0) && std::env::var_os("VERBOSE").is_some() {
            println!("  {level:?} {}: {}", position.name, words(&table, &answer));
        }
        if decision.player == PlayerId(0) && (position.better)(&table, &answer) {
            return true;
        }
        apply_answer(&mut table, &decision, answer).unwrap();
    }
    !table.state().is_alive(PlayerId(1))
}

/// A legendary creature for {1}, with haste.
fn legend(power: i32, toughness: i32, more: &[Keyword]) -> Arc<CardDefinition> {
    let mut keys = vec![Keyword::Haste];
    keys.extend(more.iter().cloned());
    let mut card = (*keyworded_creature("Leader", 1, &[], power, toughness, &keys)).clone();
    card.supertypes.insert(Supertype::Legendary);
    Arc::new(card)
}

/// Whether the answer plays something the special-action lists offer.
fn special(_: &Engine, answer: &Answer) -> bool {
    matches!(
        answer,
        Answer::Priority(
            PriorityAction::Foretell(_) | PriorityAction::Plot(_) | PriorityAction::Suspend(_)
        )
    )
}

/// A turn of seat 0 with `card` in hand and `lands`, nothing else to do.
fn idle_with(name: &str, lands: Vec<Arc<CardDefinition>>) -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card(name).unwrap()])
        .battlefield(0, lands.into_iter().map(ready).collect::<Vec<_>>())
        .build()
        .unwrap()
}

/// A table where five damage from one commander are enough: what 21 are after some earlier hits.
fn five_damage() -> HouseRules {
    HouseRules {
        commander_damage: Some(CommanderDamageLimit::Lethal(5)),
        ..HouseRules::default()
    }
}

/// Seat 1's commander attacks seat 0, who has a creature to put in its way.
fn commander_attack(life: i32) -> Engine {
    let mut table = Scenario::new(2)
        .format(Arc::new(Commander))
        .house_rules(five_damage())
        .at(5, 1, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .commanders(1, [legend(5, 5, &[])])
        .battlefield(0, vec![ready(free_creature("Guard", 3, 3))])
        .battlefield(1, vec![ready(plains()); 4])
        .life(0, life)
        .build()
        .unwrap();
    // Seat 1 casts its commander and attacks with it.
    while let Some(decision) = table.decision().cloned() {
        let answer = match &decision.kind {
            DecisionKind::DeclareBlockers(_) => break,
            DecisionKind::Priority(options) => Answer::Priority(
                options
                    .castable
                    .first()
                    .map_or(PriorityAction::Pass, |id| PriorityAction::CastSpell(*id)),
            ),
            DecisionKind::DeclareAttackers(options) => {
                let sent = options.attackers.iter();
                Answer::DeclareAttackers(sent.map(|o| (o.object, o.defenders[0])).collect())
            }
            _ => brain(Level::Normal, 1, decision.player, false).choose(&decision, Some(&table)),
        };
        table.apply(answer).unwrap();
    }
    assert!(table.decision().is_some_and(|d| d.player == PlayerId(0)));
    table
}

/// Seat 0 may kill with its flying commander, though no life total says so.
fn commander_kill() -> Engine {
    Scenario::new(2)
        .format(Arc::new(Commander))
        .house_rules(five_damage())
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .commanders(0, [legend(5, 5, &[Keyword::Flying])])
        .battlefield(0, vec![ready(plains()); 4])
        .battlefield(1, vec![ready(free_creature("Foe", 7, 7)); 2])
        .life(0, 6)
        .life(1, 60)
        .build()
        .unwrap()
}

/// Seat 0 at nine poison is attacked by a creature with infect.
fn poisoned() -> Engine {
    let infect = keyworded("Infector", 1, 1, &[Keyword::Infect]);
    let mut table = Scenario::new(2)
        .at(5, 1, Step::DeclareAttackers)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .battlefield(0, vec![ready(free_creature("Chump", 1, 1))])
        .battlefield(1, vec![ready(infect)])
        .counters(0, CounterKind::Poison, 9)
        .build()
        .unwrap();
    let decision = table.decision().unwrap().clone();
    if let DecisionKind::DeclareAttackers(options) = &decision.kind {
        let all = options.attackers.iter().map(|o| (o.object, o.defenders[0]));
        table
            .apply(Answer::DeclareAttackers(all.collect()))
            .unwrap();
    }
    while !matches!(
        table.decision().unwrap().kind,
        DecisionKind::DeclareBlockers(_)
    ) {
        table.apply(Answer::Priority(PriorityAction::Pass)).unwrap();
    }
    table
}

/// Seat 0 attacks an opponent whose planeswalker kills it in two turns.
fn besieged() -> Engine {
    let walker = ready(card("Chandra, Torch of Defiance").unwrap());
    Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .library(0, vec![plains(); 40])
        .library(1, vec![plains(); 40])
        .battlefield(0, vec![ready(free_creature("Own", 4, 4))])
        .battlefield(1, vec![with_counters(walker, CounterKind::Loyalty, 2)])
        .life(0, 6)
        .life(1, 40)
        .build()
        .unwrap()
}

/// Seat 0 holds `bolts` Lightning Bolts and the mana for them, seat 1 has `life` and a wall of creatures.
fn bolts(bolts: usize, life: i32) -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card("Lightning Bolt").unwrap(); bolts])
        .battlefield(0, vec![ready(mountain()); 6])
        .battlefield(1, vec![ready(free_creature("Foe", 3, 3)); 3])
        .life(1, life)
        .build()
        .unwrap()
}

/// Seat 0's 3/3 is blocked by a 2/4 and a new 2/1 of its own stands by; it holds a Giant Growth.
fn blocked_attacker() -> Engine {
    let mut table = Scenario::new(2)
        .at(5, 0, Step::DeclareAttackers)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card("Giant Growth").unwrap()])
        .battlefield(
            0,
            vec![
                ready(forest()),
                ready(free_creature("Fighter", 3, 3)),
                sick(free_creature("Bystander", 2, 1)),
            ],
        )
        .battlefield(1, vec![ready(free_creature("Spider", 2, 4))])
        .build()
        .unwrap();
    while let Some(decision) = table.decision().cloned() {
        let answer = match &decision.kind {
            DecisionKind::DeclareAttackers(options) => {
                let sent = options.attackers.iter();
                Answer::DeclareAttackers(sent.map(|o| (o.object, o.defenders[0])).collect())
            }
            DecisionKind::DeclareBlockers(options) => {
                let sent = options.blockers.iter();
                Answer::DeclareBlockers(sent.map(|o| (o.object, o.can_block[0])).collect())
            }
            _ if table.state().turn().step() == Step::DeclareBlockers => break,
            _ => Answer::Priority(PriorityAction::Pass),
        };
        table.apply(answer).unwrap();
    }
    table
}

/// Seat 0 kills with three 2/2s and a Lightning Bolt; seat 1 has 5 life and one creature to block with.
fn bolt_and_attack() -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card("Lightning Bolt").unwrap()])
        .battlefield(
            0,
            vec![
                ready(mountain()),
                ready(free_creature("A", 2, 2)),
                ready(free_creature("B", 2, 2)),
                ready(free_creature("C", 2, 2)),
            ],
        )
        .battlefield(1, vec![ready(free_creature("Foe", 3, 3))])
        .life(1, 5)
        .build()
        .unwrap()
}

/// Seat 0 has three lands, a creature and a Counterspell on an empty table.
fn empty_table() -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(
            0,
            vec![
                card("Counterspell").unwrap(),
                creature("Sailor", 2, &[], 2, 2),
            ],
        )
        .hand(1, vec![plains(); 5])
        .battlefield(0, vec![ready(island()); 3])
        .battlefield(1, vec![ready(island()); 3])
        .build()
        .unwrap()
}

/// Whether the answer aims at a permanent called `name`.
fn aims_at(table: &Engine, answer: &Answer, name: &str) -> bool {
    let named = |at: &Target| {
        matches!(at, Target::Object(object)
            if table.state().object(object.id).is_some_and(|o| o.card().name == name))
    };
    matches!(answer, Answer::ChooseTargets(TargetChoice::Targets(at)) if at.iter().any(named))
}

/// Seat 0 at 9 life holds one removal spell; seat 1 has a wall that never attacks and a flyer that does.
fn wall_and_flyer() -> Engine {
    Scenario::new(2)
        .at(5, 0, Step::Main1)
        .library(0, vec![plains(); 30])
        .library(1, vec![plains(); 30])
        .hand(0, vec![card("Swords to Plowshares").unwrap()])
        .battlefield(0, vec![ready(plains()); 1])
        .battlefield(
            1,
            vec![
                ready(keyworded("Wall", 0, 5, &[Keyword::Defender])),
                ready(keyworded("Flyer", 1, 2, &[Keyword::Flying])),
            ],
        )
        .life(0, 9)
        .build()
        .unwrap()
}

fn main() {
    let blocks =
        |_: &Engine, answer: &Answer| matches!(answer, Answer::DeclareBlockers(b) if !b.is_empty());
    let attacks = |_: &Engine, answer: &Answer| !attack_of(answer).is_empty();
    let positions = [
        Position {
            name: "blocks a 5/5 commander whose damage becomes lethal, at 40 life",
            table: commander_attack(40),
            better: blocks,
        },
        Position {
            name: "(control) blocks the same attack at 5 life",
            table: commander_attack(5),
            better: blocks,
        },
        Position {
            name: "attacks with its commander for the last of the commander damage, at 60 life opposite",
            table: commander_kill(),
            better: attacks,
        },
        Position {
            name: "blocks an infect creature at nine poison",
            table: poisoned(),
            better: blocks,
        },
        Position {
            name: "attacks the planeswalker that kills it",
            table: besieged(),
            better: |_, answer| {
                attack_of(answer)
                    .iter()
                    .any(|(_, at)| matches!(at, AttackTarget::Planeswalker(_)))
            },
        },
        Position {
            name: "(control) one Lightning Bolt at 3 life opposite",
            table: bolts(1, 3),
            better: wins,
        },
        Position {
            name: "two Lightning Bolts at 5 life opposite, 6 lands",
            table: bolts(2, 5),
            better: wins,
        },
        Position {
            name: "three Lightning Bolts at 9 life opposite, 6 lands",
            table: bolts(3, 9),
            better: wins,
        },
        Position {
            name: "removal hits the 1/2 flyer, not the 0/5 wall with defender",
            table: wall_and_flyer(),
            better: |table, answer| aims_at(table, answer, "Flyer"),
        },
        Position {
            name: "Giant Growth in combat goes on the blocked 3/3, not on the creature standing by",
            table: blocked_attacker(),
            better: |table, answer| aims_at(table, answer, "Fighter"),
        },
        Position {
            name: "three 2/2s and a Lightning Bolt at 5 life opposite, one blocker",
            table: bolt_and_attack(),
            better: wins,
        },
        Position {
            name: "casts its only creature on an empty table, though a Counterspell then stays without mana",
            table: empty_table(),
            better: |table, answer| {
                matches!(answer, Answer::Priority(PriorityAction::CastSpell(id))
                    if table.state().object(*id).is_some_and(|o| o.card().name == "Sailor"))
            },
        },
        Position {
            name: "fetches a land by basic landcycling with nothing else to do (Colossal Collision, four lands)",
            table: idle_with(
                "Colossal Collision",
                vec![mountain(), forest(), mountain(), forest()],
            ),
            better: |_, answer| matches!(answer, Answer::Priority(PriorityAction::Activate(_))),
        },
        Position {
            name: "foretells with nothing else to do (Behold the Multiverse, two lands)",
            table: idle_with("Behold the Multiverse", vec![island(); 2]),
            better: special,
        },
        Position {
            name: "plots with nothing else to do (Highway Robbery, two lands)",
            table: idle_with("Highway Robbery", vec![mountain(); 2]),
            better: special,
        },
        Position {
            name: "suspends a card that cannot be cast (Ancestral Vision)",
            table: idle_with("Ancestral Vision", vec![island(); 2]),
            better: special,
        },
        Position {
            name: "plays the land on the back of its only card (Malakir Rebirth, one land)",
            table: idle_with("Malakir Rebirth", vec![forest(); 1]),
            better: |_, answer| {
                matches!(
                    answer,
                    Answer::Priority(
                        PriorityAction::PlayLand(_) | PriorityAction::PlayLandFace(..)
                    )
                )
            },
        },
    ];
    let levels = [Level::Easy, Level::Normal, Level::Hard, Level::VeryHard];
    println!("| Position | Easy | Normal | Hard | Very Hard |\n| --- | --- | --- | --- | --- |");
    for position in &positions {
        let played = levels.map(|level| if plays(position, level) { "yes" } else { "no" });
        println!("| {} | {} |", position.name, played.join(" | "));
    }
}
