//! Goal: from the end of any step of a game, at every kind of table, the game goes on where it stood: the engine built
//! from the log up to there asks the very question the live game asked with the very state it had, the stack and the
//! combat included; with a new seed and the libraries dealt anew it asks the same question of the same table.

use std::sync::{Arc, Mutex};

use mtg_core::house::HouseRules;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::teams::{TeamMode, Teams};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Answer, Decision, DecisionKind, Engine, GameSetup, GameState, deal_on};
use mtg_stats::{cut, goes_on_after};
use mtg_testkit::brain::{Level, SeatBrain, brain};
use mtg_testkit::harness::{PlayOptions, play_brains};
use rstest::rstest;

use crate::common::{commanders, duels, on_cores};

/// The steps of the combat phase.
const IN_COMBAT: [Step; 6] = [
    Step::BeginCombat,
    Step::DeclareAttackers,
    Step::DeclareBlockers,
    Step::FirstStrikeDamage,
    Step::CombatDamage,
    Step::EndCombat,
];

/// What a seat was asked in the live game: how long the log was, the state's fingerprint and the question.
type Asked = Arc<Mutex<Vec<(usize, u64, Decision)>>>;

/// A bot that notes what it is asked.
struct Noting {
    brain: Box<dyn SeatBrain>,
    asked: Asked,
}

impl SeatBrain for Noting {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let engine = table.unwrap();
        self.asked.lock().unwrap().push((
            engine.events().len(),
            engine.state_hash(),
            decision.clone(),
        ));
        self.brain.choose(decision, table)
    }
}

fn setup(kind: &str, seed: u64) -> GameSetup {
    let teams = |teams| HouseRules {
        teams: Some(teams),
        ..HouseRules::default()
    };
    match kind {
        "duel" => duels(2, seed, HouseRules::default()),
        "four" => duels(4, seed, HouseRules::default()),
        "giant" => duels(4, seed, teams(Teams::even(TeamMode::TwoHeadedGiant, 2, 2))),
        "commander" => commanders(4, seed),
        _ => {
            let mut table = Teams::even(TeamMode::Teams, 2, 2);
            table.seats = vec![0, 0, 0, 1];
            let mut setup = commanders(4, seed).with_house_rules(teams(table));
            setup.players[3].life = Some(110);
            setup
        }
    }
}

/// Everything of a table but the order of the libraries, as each seat may see it and as it is.
fn table(state: &GameState) -> impl PartialEq + use<> {
    let zones = |player: PlayerId| {
        let mut library = state.zone(Zone::Library(player)).to_vec();
        library.sort();
        let list = |zone| state.zone(zone).to_vec();
        [
            library,
            list(Zone::Hand(player)),
            list(Zone::Graveyard(player)),
            list(Zone::Command(player)),
        ]
    };
    let players: Vec<_> = state.players().to_vec();
    let own: Vec<[Vec<ObjectId>; 4]> = players.iter().map(|player| zones(player.id())).collect();
    let shared: Vec<Vec<ObjectId>> = [Zone::Battlefield, Zone::Stack, Zone::Exile, Zone::PhasedOut]
        .into_iter()
        .map(|zone| state.zone(zone).to_vec())
        .collect();
    let objects: Vec<_> = shared
        .iter()
        .flatten()
        .map(|id| format!("{:?}", state.object(*id)))
        .collect();
    (players, own, shared, objects, format!("{:?}", state.turn()))
}

#[rstest]
#[case::duel("duel", Level::Normal)]
#[case::four("four", Level::Easy)]
#[case::giant("giant", Level::Easy)]
#[case::commander("commander", Level::Easy)]
#[case::boss("boss", Level::Easy)]
fn a_game_goes_on_from_any_step(#[case] kind: &str, #[case] level: Level) {
    let seen = on_cores(4, |at| {
        let seed = 900 + u64::try_from(at).unwrap();
        let setup = setup(kind, seed);
        let asked = Asked::default();
        let mut brains: Vec<Box<dyn SeatBrain>> = (0..setup.players.len())
            .map(|seat| {
                Box::new(Noting {
                    brain: brain(level, seed, PlayerId::from_index(seat), false),
                    asked: Arc::clone(&asked),
                }) as Box<dyn SeatBrain>
            })
            .collect();
        let options = PlayOptions {
            check_invariants: false,
            auto_pass: false,
            ..PlayOptions::default()
        };
        let events = play_brains(setup.clone(), seed, options, &mut brains)
            .unwrap()
            .events;
        let asked = asked.lock().unwrap();
        let mut end = 0;
        let mut ends = Vec::new();
        for step in cut(&events) {
            end += step.len();
            ends.push(goes_on_after(&events, end));
        }
        // Steps spread over the game by a stride of their own, and none of its end.
        let stride = 1 + usize::try_from(seed % 5).unwrap() + ends.len() / 25;
        let mut points: Vec<usize> = ends.iter().copied().step_by(stride).collect();
        // Few steps end with a spell waiting, so the windows in which one was answered join them.
        points.extend(
            asked
                .iter()
                .filter(|(.., question)| matches!(question.kind, DecisionKind::Priority(_)))
                .map(|(len, ..)| *len)
                .step_by(stride * 7),
        );
        let (mut on_stack, mut in_combat, mut compared) = (0, 0, 0);
        for end in points {
            let told = format!("{kind}, seed {seed}, after {end} events");
            let same = Engine::resume(setup.clone(), events[..end].to_vec()).unwrap();
            let Some(decision) = same.decision().cloned() else {
                assert!(same.result().is_some(), "{told}");
                continue;
            };
            let now = same.events().len();
            assert!(events.starts_with(same.events()), "{told}");
            if let Some((_, hash, question)) = asked.iter().find(|(len, ..)| *len == now) {
                assert_eq!(*hash, same.state_hash(), "{told}");
                assert_eq!(*question, decision, "{told}");
                compared += 1;
            }
            on_stack += usize::from(!same.state().zone(Zone::Stack).is_empty());
            in_combat += usize::from(IN_COMBAT.contains(&same.state().turn().step()));

            let mut anew = setup.clone();
            anew.seed = seed + 77_000;
            let mut log = events[..end].to_vec();
            log.extend(deal_on(&anew, &log).unwrap());
            let other = Engine::resume(anew, log).unwrap();
            assert_eq!(other.decision(), Some(&decision), "{told}");
            assert!(table(same.state()) == table(other.state()), "{told}");
        }
        (on_stack, in_combat, compared)
    });
    let sum = |of: fn(&(usize, usize, usize)) -> usize| seen.iter().map(of).sum::<usize>();
    assert!(
        sum(|seen| seen.0) > 0,
        "no step with something on the stack"
    );
    assert!(sum(|seen| seen.1) > 0, "no step in combat");
    assert!(sum(|seen| seen.2) > 40, "{seen:?}");
}
