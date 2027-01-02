//! How the bots of a pod treat one guest: a person who attacks nobody (`peaceful`) or one who leads on the board
//! (`leading`, two giants and three lands from the start), by two levels on the same deals.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mtg_core::ids::PlayerId;
use mtg_engine::combat::AttackTarget;
use mtg_engine::decision::{Answer, DecisionKind};
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;
use mtg_engine::{Decision, Engine, Event, GameSetup, PresetPermanent};
use mtg_testkit::brain::{SeatBrain, Seen};
use mtg_testkit::cards::creature;
use mtg_testkit::harness::{PlayOptions, play_brains};

/// Tables drawn again for an interval.
const DRAWS: usize = 2000;

/// The lands a leading guest begins with are of these.
const BASICS: [&str; 5] = ["Plains", "Island", "Swamp", "Mountain", "Forest"];

/// A seat that attacks only where the rules make it.
struct Peaceful(Box<dyn SeatBrain>);

impl SeatBrain for Peaceful {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        match &decision.kind {
            DecisionKind::DeclareAttackers(options) => {
                Answer::DeclareAttackers(options.legal_attack())
            }
            _ => self.0.choose(decision, table),
        }
    }

    fn holds_priority(&self) -> bool {
        self.0.holds_priority()
    }
}

/// What the others' attacks did, one tally a game.
#[derive(Clone, Copy, Default)]
struct Met {
    /// Attacks that had a choice, those at the guest, and those an even share would be.
    attacks: f64,
    at: f64,
    even: f64,
    /// Power sent at anybody weighed by the even share, and at the guest.
    power_even: f64,
    power_at: f64,
    /// How many of the others the guest outlasted, and the turn of the table it fell or the game ended.
    place: f64,
    turn: f64,
    won: f64,
}

/// A bot whose attacks count.
struct Counted {
    inner: Box<dyn SeatBrain>,
    seat: PlayerId,
    guest: PlayerId,
    met: Arc<Mutex<Met>>,
}

impl SeatBrain for Counted {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        let answer = self.inner.choose(decision, table);
        if let (Answer::DeclareAttackers(attack), Some(engine)) = (&answer, table) {
            let seen = Seen::new(engine.state(), self.seat);
            let open = seen.alive().into_iter().filter(|p| *p != self.seat).count();
            if seen.is_alive(self.guest) {
                let mut met = self.met.lock().unwrap();
                met.place = 3.0 - open as f64;
                met.turn = f64::from(engine.state().turn().number());
            }
            if !attack.is_empty() && open > 1 && seen.is_alive(self.guest) {
                let mut met = self.met.lock().unwrap();
                let even = 1.0 / open as f64;
                met.attacks += 1.0;
                met.even += even;
                let at = |t: &AttackTarget| *t == AttackTarget::Player(self.guest);
                met.at += f64::from(u8::from(attack.iter().any(|(_, t)| at(t))));
                for (id, target) in attack {
                    let power = seen.body(*id).map_or(0, |b| b.strength().max(0));
                    met.power_even += even * f64::from(power);
                    if at(target) {
                        met.power_at += f64::from(power);
                    }
                }
            }
        }
        answer
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// The pod of `seed` with its guest, who plays by `former` whatever the others play by.
fn play(leading: bool, seed: u64, level: &str, former: &str) -> Option<Met> {
    let seats = super::pod(true, seed);
    let cards = seats.iter().map(|(deck, _)| deck.cards.clone()).collect();
    let leaders = seats.iter().map(|(d, _)| d.commanders.clone()).collect();
    let mut setup = GameSetup::new(Arc::new(Commander), seed, cards).with_commanders(leaders);
    setup.validate_decks = false;
    let guest = PlayerId::from_index(usize::try_from(seed % 4).unwrap());
    if leading {
        let player = &mut setup.players[guest.index()];
        for name in ["Giant", "Other Giant"] {
            let giant = creature(name, 6, &[], 6, 6);
            player.battlefield.push(PresetPermanent::new(giant));
        }
        let lands: Vec<usize> = (0..player.library.len())
            .filter(|at| BASICS.contains(&player.library[*at].name.as_str()))
            .take(3)
            .collect();
        for at in lands.into_iter().rev() {
            let land = player.library.remove(at);
            player.battlefield.push(PresetPermanent::new(land));
        }
    }
    let met = Arc::new(Mutex::new(Met::default()));
    let mut brains: Vec<Box<dyn SeatBrain>> = (0..4)
        .map(|at| {
            let seat = PlayerId::from_index(at);
            if seat != guest {
                let inner = super::brain(level, seed, seat);
                let met = Arc::clone(&met);
                return Box::new(Counted {
                    inner,
                    seat,
                    guest,
                    met,
                }) as Box<dyn SeatBrain>;
            }
            let inner = super::brain(former, seed, seat);
            if leading {
                inner
            } else {
                Box::new(Peaceful(inner))
            }
        })
        .collect();
    let options = PlayOptions {
        max_answers: 30_000,
        check_invariants: false,
        ..PlayOptions::default()
    };
    let played = catch_unwind(AssertUnwindSafe(|| {
        play_brains(setup, seed, options, &mut brains)
    }));
    let outcome = match played {
        Ok(Ok(outcome)) => outcome,
        // A game that runs away counts as it stood at the last attack; the guest did not win it.
        Err(_) => {
            println!("seed {seed}, others by {level}: RAN AWAY, counted as it stood");
            return Some(*met.lock().unwrap());
        }
        Ok(Err(failure)) => {
            println!("seed {seed}: FAILED {:?}", failure.kind);
            return None;
        }
    };
    drop(brains);
    let mut met = *met.lock().unwrap();
    let (mut turn, mut fell, mut gone) = (0.0, 0.0, None);
    for event in &outcome.events {
        match event {
            Event::TurnBegan { .. } => turn += 1.0,
            Event::PlayerLost { player, .. } if *player == guest => gone = Some((fell, turn)),
            Event::PlayerLost { .. } => fell += 1.0,
            _ => {}
        }
    }
    met.won = f64::from(u8::from(gone.is_none()));
    (met.place, met.turn) = gone.unwrap_or((3.0, turn));
    Some(met)
}

/// `of` over the pairs of games with its 95% interval, by drawing whole deals again.
fn told(name: &str, games: &[(Met, Met)], of: impl Fn(&[(Met, Met)]) -> f64) {
    let mut rng = GameRng::substream(7, 0x6E57);
    let mut drawn: Vec<f64> = (0..DRAWS)
        .map(|_| {
            let again: Vec<_> = (0..games.len())
                .map(|_| games[rng.index(games.len())])
                .collect();
            of(&again)
        })
        .collect();
    drawn.sort_by(f64::total_cmp);
    let (low, high) = (drawn[DRAWS / 40], drawn[DRAWS - 1 - DRAWS / 40]);
    println!("{name}: {:.2} [{low:.2}, {high:.2}]", of(games));
}

/// `guest <peaceful|leading> <level> <other level> <games> <first seed> <threads>`: each deal by both levels.
pub fn run(args: &[String]) {
    let leading = match args[0].as_str() {
        "peaceful" => false,
        "leading" => true,
        other => panic!("unknown guest {other}"),
    };
    let (level, other) = (&args[1], &args[2]);
    let [games, first, threads] = [3, 4, 5].map(|at| args[at].parse::<u64>().unwrap());
    let next = AtomicU64::new(0);
    let met: Mutex<Vec<(u64, Met, Met)>> = Mutex::default();
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let seed = first + next.fetch_add(1, Ordering::SeqCst);
                    if seed >= first + games {
                        break;
                    }
                    let one = play(leading, seed, level, other);
                    if let Some(pair) = one.zip(play(leading, seed, other, other)) {
                        met.lock().unwrap().push((seed, pair.0, pair.1));
                    }
                }
            });
        }
    });
    let mut met = met.into_inner().unwrap();
    met.sort_by_key(|game| game.0);
    let games: Vec<(Met, Met)> = met.into_iter().map(|(_, one, two)| (one, two)).collect();
    println!(
        "{} deals, a {} guest, {level} then {other}",
        games.len(),
        args[0]
    );
    let sum = |games: &[(Met, Met)], one: bool, of: fn(&Met) -> f64| -> f64 {
        games
            .iter()
            .map(|g| of(if one { &g.0 } else { &g.1 }))
            .sum()
    };
    type Of = fn(&Met) -> f64;
    let parts: [(&str, Of, Of); 6] = [
        (
            "attacks at the guest beside an even share",
            |m| m.at,
            |m| m.even,
        ),
        (
            "power at the guest beside an even share",
            |m| m.power_at,
            |m| m.power_even,
        ),
        ("attacks of the others a game", |m| m.attacks, |_| 1.0),
        ("others the guest outlasts", |m| m.place, |_| 1.0),
        (
            "turn of the table the guest falls or wins",
            |m| m.turn,
            |_| 1.0,
        ),
        ("games the guest wins", |m| m.won, |_| 1.0),
    ];
    for (name, top, under) in parts {
        let share =
            |games: &[(Met, Met)], one| sum(games, one, top) / sum(games, one, under).max(1e-9);
        told(&format!("{name}, {level}"), &games, |g| share(g, true));
        told(&format!("{name}, {other}"), &games, |g| share(g, false));
        told(&format!("{name}, difference"), &games, |g| {
            share(g, true) - share(g, false)
        });
    }
}
