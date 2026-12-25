//! Goal: shared helpers that play seeded bot games where every card has a distinct name.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

pub mod table;

pub mod sides;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine, Event, GameSetup, GameState};
use mtg_testkit::bot::apply_answer;
use mtg_testkit::{RandomBot, fuzz_setup};

/// Whether `viewer` may not know which card is in `zone`: any library, or another seat's hand.
///
/// Stated here on its own so tests judge the crate's visibility rule against a second opinion.
pub fn is_hidden(zone: Zone, viewer: PlayerId) -> bool {
    match zone {
        Zone::Library(_) => true,
        Zone::Hand(owner) => owner != viewer,
        _ => false,
    }
}

/// [`is_hidden`] at the table of `state`: a hand is also known to the seats of its owner's team while the table leaves
/// team hands on (on with teams unless `team_hands` is false). A spectator is on no team.
pub fn is_hidden_in(state: &GameState, zone: Zone, viewer: PlayerId) -> bool {
    let house = state.house_rules();
    let teammate = |owner: PlayerId| {
        house.team_hands != Some(false)
            && house.teams.as_ref().is_some_and(|teams| {
                teams.seats.get(viewer.index()).is_some()
                    && teams.seats.get(viewer.index()) == teams.seats.get(owner.index())
            })
    };
    is_hidden(zone, viewer) && !matches!(zone, Zone::Hand(owner) if teammate(owner))
}

/// The top card of each library whose owner controls a permanent that prints "play with the top card of your library
/// revealed": every seat knows these cards. Stated here from the printed rules alone, as a second opinion on
/// `GameState::revealed_top`.
pub fn revealed_tops(state: &GameState) -> BTreeMap<PlayerId, ObjectId> {
    use mtg_cards::ability::Ability;
    use mtg_cards::modify::GameRule;
    use mtg_cards::refs::Ref;

    let reveals = |seat: PlayerId| {
        state.zone(Zone::Battlefield).iter().any(|id| {
            state.object(*id).is_some_and(|o| {
                o.controller() == seat
                    && o.card().rules.iter().any(|rules| {
                        matches!(
                            **rules,
                            Ability::Rule {
                                rule: GameRule::RevealTop(Ref::You),
                                ..
                            }
                        )
                    })
            })
        })
    };
    state
        .alive_players()
        .filter(|seat| reveals(*seat))
        .filter_map(|seat| {
            state
                .zone(Zone::Library(seat))
                .last()
                .map(|top| (seat, *top))
        })
        .collect()
}

/// Ids of the objects `viewer` may identify in `state`.
pub fn visible_ids(state: &GameState, viewer: PlayerId) -> BTreeSet<ObjectId> {
    state
        .objects()
        .filter(|o| !is_hidden_in(state, o.zone(), viewer))
        .map(mtg_engine::object::GameObject::id)
        .collect()
}

/// One answer's worth of progress: the state around it and the events it produced.
pub struct Step<'a> {
    /// State before the events.
    pub before: &'a GameState,
    /// The events, in log order.
    pub events: &'a [Event],
    /// State after the events.
    pub after: &'a GameState,
    /// Log position of the first event.
    pub from_seq: u64,
    /// How many answers have been applied (0 for the setup events).
    pub answers: usize,
    /// The decision waiting after the events, or `None` once the game is over.
    pub decision: Option<&'a Decision>,
}

/// A fuzz setup whose every card has a distinct name, so a leak of any card can be searched for.
pub fn unique_setup(players: usize, seed: u64) -> GameSetup {
    with_unique_names(fuzz_setup(players, seed))
}

/// `setup` with every card renamed to a name no other card has; what the cards do is left as it was.
pub fn with_unique_names(mut setup: GameSetup) -> GameSetup {
    for (seat, player) in setup.players.iter_mut().enumerate() {
        player.library = player
            .library
            .iter()
            .enumerate()
            .map(|(i, card)| {
                let mut def = (**card).clone();
                def.name = format!("Secret<p{seat}:c{i}>");
                std::sync::Arc::new(def)
            })
            .collect();
    }
    setup.validate_decks = false;
    setup
}

/// Plays `setup` to the end with seeded random bots, calling `observe` for the setup events and then every answer.
pub fn run_game(setup: GameSetup, seed: u64, mut observe: impl FnMut(&Step)) -> Engine {
    let initial = GameState::from_setup(&setup).expect("valid setup");
    let mut bots: Vec<RandomBot> = (0u64..)
        .take(setup.players.len())
        .map(|seat| RandomBot::new(seed, seat))
        .collect();
    let mut engine = Engine::new(setup).expect("engine starts");
    let setup_events = engine.events().to_vec();
    observe(&Step {
        before: &initial,
        events: &setup_events,
        after: engine.state(),
        from_seq: 0,
        answers: 0,
        decision: engine.decision(),
    });
    let mut answers = 0;
    while let Some(decision) = engine.decision().cloned() {
        let answer = bots[decision.player.index()].choose(&decision);
        let before = engine.state().clone();
        let from_seq = engine.events().len() as u64;
        let events = apply_answer(&mut engine, &decision, answer).expect("bot answers are legal");
        answers += 1;
        observe(&Step {
            before: &before,
            events: &events,
            after: engine.state(),
            from_seq,
            answers,
            decision: engine.decision(),
        });
    }
    engine
}

/// The bindings the wire types generate today, as file name to text. They are exported once per process: ts-rs syncs
/// every file it writes while it holds one lock, so exports that each test made for itself queued behind each other.
pub fn generated() -> BTreeMap<String, String> {
    static FILES: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    FILES
        .get_or_init(|| {
            let scratch = tempfile::tempdir().unwrap();
            mtg_protocol::bindings::export_to(scratch.path()).unwrap();
            std::fs::read_dir(scratch.path())
                .unwrap()
                .map(|entry| {
                    let path = entry.unwrap().path();
                    (
                        path.file_name().unwrap().to_string_lossy().into_owned(),
                        std::fs::read_to_string(&path).unwrap(),
                    )
                })
                .collect()
        })
        .clone()
}
