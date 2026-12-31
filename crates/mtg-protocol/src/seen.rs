//! The cards of each starting deck that everybody at the table has seen this game, which a deck list marks.
//!
//! Only what the table itself shows counts, never what one seat knows, and copies count by the most that lay in sight at
//! one time: a second copy of a card that went back into hiding may be the first one again, and saying which would tell
//! what is hidden.

use std::collections::BTreeMap;
use std::sync::Arc;

use mtg_cards::{CardDefinition, CardIdentity};
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::events::Event;
use mtg_engine::object::GameObject;
use mtg_engine::setup::GameSetup;
use mtg_engine::state::GameState;
use mtg_engine::zones::Zone;
use mtg_engine::{apply_event, replay};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::ProtocolError;
use crate::events::knows;
use crate::pictures::{ListGroup, deck_lists};
use crate::project::spectator_viewer;
use crate::viewer::Viewer;

/// How many copies of one line of a seat's deck list everybody has seen this game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeenCard {
    /// The seat whose deck it is.
    pub seat: PlayerId,
    /// The card's name.
    pub name: String,
    /// The card in the printing of its line, as the list tells it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub identity: Option<CardIdentity>,
    /// The copies, never more than the line holds; 0 takes a mark back after the log was cut.
    pub count: u32,
}

/// The lines of the starting decks by what a card of them is known by.
type Lines = BTreeMap<(PlayerId, String, Option<(String, Option<String>)>), usize>;

/// What everybody has seen of the starting decks up to a place in the log.
#[derive(Debug, Clone)]
pub struct CardsSeen {
    /// The log position it is of.
    at: u64,
    /// Every line of the decks but the commanders and companions, which lie open from the start.
    cards: Arc<Vec<SeenCard>>,
    lines: Arc<Lines>,
    /// The line of each object met so far; none for a token or a card of no starting deck.
    line_of: BTreeMap<ObjectId, Option<usize>>,
    /// The most copies of each line that lay in sight at one time.
    most: Vec<u32>,
}

impl CardsSeen {
    /// Nothing seen yet of the decks of `setup`.
    pub fn new(setup: &GameSetup) -> CardsSeen {
        let seats: Vec<PlayerId> = (0..setup.players.len()).map(PlayerId::from_index).collect();
        let table = PlayerId::from_index(seats.len());
        let mut cards = Vec::new();
        let mut lines = Lines::new();
        for list in deck_lists(setup, table, &seats) {
            for line in list.cards {
                if matches!(line.group, ListGroup::Commander | ListGroup::Companion) {
                    continue;
                }
                lines.insert(
                    key(list.seat, &line.name, line.identity.as_ref()),
                    cards.len(),
                );
                cards.push(SeenCard {
                    seat: list.seat,
                    name: line.name,
                    identity: line.identity,
                    count: line.count,
                });
            }
        }
        CardsSeen {
            at: 0,
            most: vec![0; cards.len()],
            cards: Arc::new(cards),
            lines: Arc::new(lines),
            line_of: BTreeMap::new(),
        }
    }

    /// What everybody has seen once the `events` of the game `setup` happened.
    pub fn of_log(setup: &GameSetup, events: &[Event]) -> Result<CardsSeen, ProtocolError> {
        let mut state = replay(setup, &[])?;
        let mut seen = CardsSeen::new(setup);
        for event in events {
            apply_event(&mut state, event)?;
            seen.note(&state, event);
        }
        seen.at = events.len() as u64;
        Ok(seen)
    }

    /// The log position it is of.
    pub fn at(&self) -> u64 {
        self.at
    }

    /// Moves it on to the log position `at`, whose events were all noted.
    pub(crate) fn reach(&mut self, at: u64) {
        self.at = at;
    }

    /// Notes what `event` showed everybody; `after` is the state it led to.
    pub(crate) fn note(&mut self, after: &GameState, event: &Event) {
        if self.cards.is_empty() {
            return;
        }
        if matches!(
            event,
            Event::PriorityGranted { .. } | Event::StepBegan { .. } | Event::MulliganPhaseEnded
        ) {
            self.look_around(after);
            return;
        }
        // A card that is gone again before anybody has priority: milled and shuffled away, or only revealed.
        let table = Viewer::from(spectator_viewer(after));
        let mut shown: Vec<usize> = match event {
            Event::Revealed(revealed) => (revealed.cards.iter())
                .filter_map(|id| self.line(after, *id))
                .collect(),
            _ => (event.touched_objects().into_iter())
                .filter(|id| knows(after, *id, table))
                .filter_map(|id| self.line(after, id))
                .collect(),
        };
        shown.sort_unstable();
        for copies in shown.chunk_by(|a, b| a == b) {
            self.raise(copies[0], copies.len());
        }
    }

    /// Counts every card that lies in sight in `state`.
    fn look_around(&mut self, state: &GameState) {
        let table = Viewer::from(spectator_viewer(state));
        let mut in_sight = vec![0; self.most.len()];
        for object in state.objects() {
            let id = object.id();
            // Of a library only the top card can lie open.
            if let Zone::Library(owner) = object.zone()
                && state.zone(object.zone()).last() != Some(&id)
                && state.revealed_top(owner) != Some(id)
            {
                continue;
            }
            if let Some(line) = self.line(state, id)
                && knows(state, id, table)
            {
                in_sight[line] += 1;
            }
        }
        for (line, copies) in in_sight.into_iter().enumerate() {
            self.raise(line, copies);
        }
    }

    /// Notes that `copies` cards of `line` lay in sight at one time.
    fn raise(&mut self, line: usize, copies: usize) {
        let copies = u32::try_from(copies).unwrap_or(u32::MAX);
        // Counted over the copies of the line, which `cards` holds.
        if let (Some(most), Some(card)) = (self.most.get_mut(line), self.cards.get(line)) {
            *most = (*most).max(copies.min(card.count));
        }
    }

    /// The line of the object `id`, if it is a card of a starting deck.
    fn line(&mut self, state: &GameState, id: ObjectId) -> Option<usize> {
        if let Some(known) = self.line_of.get(&id) {
            return *known;
        }
        let object = state.object(id)?;
        let line = self.line_of_card(object);
        self.line_of.insert(id, line);
        line
    }

    fn line_of_card(&self, object: &GameObject) -> Option<usize> {
        if object.is_token() || object.ability().is_some() {
            return None;
        }
        let card: &CardDefinition = object.own_card();
        let key = key(object.owner(), &card.name, card.identity.as_ref());
        self.lines.get(&key).copied()
    }

    /// The lines whose count is another one than in `before`, with their count now, in the order of the lists; without
    /// `before` every line of which a copy has been seen.
    pub fn since(&self, before: Option<&CardsSeen>) -> Vec<SeenCard> {
        let earlier = |line: usize| before.and_then(|seen| seen.most.get(line)).copied();
        self.told(|line, count| count != earlier(line).unwrap_or(0))
    }

    fn told(&self, tells: impl Fn(usize, u32) -> bool) -> Vec<SeenCard> {
        (self.cards.iter().zip(&self.most).enumerate())
            .filter(|(line, (_, count))| tells(*line, **count))
            .map(|(_, (card, count))| SeenCard {
                count: *count,
                ..card.clone()
            })
            .collect()
    }
}

fn key(
    seat: PlayerId,
    name: &str,
    identity: Option<&CardIdentity>,
) -> (PlayerId, String, Option<(String, Option<String>)>) {
    let printing = identity.map(|card| (card.oracle_id.clone(), card.printing_id.clone()));
    (seat, name.to_owned(), printing)
}

#[cfg(test)]
mod tests {
    //! Goal: a card counts as seen once it lies face up in a public zone or was revealed to all, never for being drawn, put back or laid face down, and the copies of a line count by the most that were in sight at one time, so that a second copy after the first went back into hiding is not told from the first.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use mtg_engine::events::ZoneCause;
    use mtg_engine::library::Revealed;
    use mtg_testkit::cards::{bear, forest};
    use mtg_testkit::fuzz_setup;
    use rstest::rstest;

    use super::*;

    const OWNER: PlayerId = PlayerId(0);

    /// What happens to one of the two copies of a card.
    #[derive(Debug, Clone, Copy)]
    enum Happens {
        Plays(usize),
        Dies(usize),
        Mills(usize),
        Returns(usize),
        TucksAway(usize),
        Foretells(usize),
        Reveals(usize),
        RevealsBoth,
        SomebodyGetsPriority,
    }
    use Happens::*;

    #[rstest]
    #[case::nothing(&[SomebodyGetsPriority], 0)]
    #[case::played(&[Plays(0)], 1)]
    #[case::played_and_looked_at_again(&[Plays(0), SomebodyGetsPriority], 1)]
    #[case::both_out(&[Plays(0), Plays(1), SomebodyGetsPriority], 2)]
    #[case::one_out_one_milled(&[Plays(0), Mills(1), SomebodyGetsPriority], 2)]
    #[case::the_same_one_twice(&[Plays(0), Returns(0), Plays(0), SomebodyGetsPriority], 1)]
    #[case::perhaps_the_same_one(&[Plays(0), Returns(0), Plays(1), SomebodyGetsPriority], 1)]
    #[case::perhaps_the_same_from_the_library(&[Plays(0), TucksAway(0), Mills(1), SomebodyGetsPriority], 1)]
    #[case::two_stay_seen(&[Plays(0), Plays(1), SomebodyGetsPriority, TucksAway(0), TucksAway(1), SomebodyGetsPriority], 2)]
    #[case::gone_before_anybody_acts(&[Mills(0), TucksAway(0), SomebodyGetsPriority], 1)]
    #[case::died(&[Plays(0), Dies(0), SomebodyGetsPriority], 1)]
    #[case::face_down(&[Foretells(0), SomebodyGetsPriority], 0)]
    #[case::revealed_in_hand(&[Reveals(0), SomebodyGetsPriority], 1)]
    #[case::revealed_one_after_the_other(&[Reveals(0), SomebodyGetsPriority, Reveals(1)], 1)]
    #[case::revealed_together(&[RevealsBoth], 2)]
    #[case::moved_between_hidden_places(&[TucksAway(0), Returns(0), SomebodyGetsPriority], 0)]
    fn copies_count_by_the_most_in_sight_at_one_time(
        #[case] happens: &[Happens],
        #[case] expected: u32,
    ) {
        let mut pictured = bear().as_ref().clone();
        pictured.identity = Some(CardIdentity {
            oracle_id: "bear".into(),
            printing_id: None,
        });
        let pictured = Arc::new(pictured);
        let mut setup = fuzz_setup(2, 1);
        for seat in &mut setup.players {
            seat.library = vec![forest(); 60];
            seat.hand.clear();
        }
        setup.players[0].hand = vec![Arc::clone(&pictured), pictured];
        let mut state = GameState::from_setup(&setup).unwrap();
        let copies = state.zone(Zone::Hand(OWNER)).to_vec();
        assert_eq!(copies.len(), 2);
        let mut seen = CardsSeen::new(&setup);
        for happened in happens {
            let moved = |at: usize, to: Zone, cause: ZoneCause| Event::ZoneChanged {
                object: copies[at],
                from: state.object(copies[at]).unwrap().zone(),
                to,
                cause,
            };
            let event = match *happened {
                Plays(at) => moved(at, Zone::Battlefield, ZoneCause::Moved),
                Dies(at) | Mills(at) => moved(at, Zone::Graveyard(OWNER), ZoneCause::Moved),
                Returns(at) => moved(at, Zone::Hand(OWNER), ZoneCause::Moved),
                TucksAway(at) => moved(at, Zone::Library(OWNER), ZoneCause::Moved),
                Foretells(at) => moved(at, Zone::Exile, ZoneCause::Foretold),
                Reveals(at) => Event::Revealed(Revealed {
                    player: OWNER,
                    cards: vec![copies[at]],
                }),
                RevealsBoth => Event::Revealed(Revealed {
                    player: OWNER,
                    cards: copies.clone(),
                }),
                SomebodyGetsPriority => {
                    seen.look_around(&state);
                    continue;
                }
            };
            // A reveal belongs to a resolution, which this table does not run: it moves nothing.
            if !matches!(event, Event::Revealed(_)) {
                apply_event(&mut state, &event).unwrap();
            }
            seen.note(&state, &event);
        }
        let count = seen
            .since(None)
            .iter()
            .find(|card| card.seat == OWNER && card.name == bear().name)
            .map_or(0, |card| card.count);
        assert_eq!(count, expected);
    }
}
