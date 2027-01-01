//! Decks for measuring what bots do about combos: that of a pilot ([`crate::brain::combo::pilot`]), full of combos a bot
//! plays out and of ways to them, and those of the seats against it, with the answers a player's deck holds.

use std::sync::Arc;

use mtg_cards::CardDefinition;
use mtg_core::color::Color;
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;

use crate::brain::threat::traits;
use crate::commander_cards::{DECK_CARDS, Playable, deck_for, playable_read};
use crate::corpus::CorpusError;

/// Combos of two cards that a bot which holds them wins with (`combo_drill` with `HELD=1`).
const PLAYED: &[[&str; 2]] = &[
    ["Demonic Consultation", "Thassa's Oracle"],
    ["Bruvac the Grandiloquent", "Maddening Cacophony"],
    ["Bruvac the Grandiloquent", "Traumatize"],
    ["Heliod, Sun-Crowned", "Walking Ballista"],
    ["Niv-Mizzet, Parun", "Niv-Mizzet, Visionary"],
    ["Niv-Mizzet, Parun", "Tandem Lookout"],
    ["Enduring Tenacity", "Exquisite Blood"],
    ["Exquisite Blood", "Starscape Cleric"],
    ["Ancient Gold Dragon", "Dragon Tempest"],
    ["Kiki-Jiki, Mirror Breaker", "Zealous Conscripts"],
    ["Godo, Bandit Warlord", "Helm of the Host"],
    ["Aggravated Assault", "Neheb, the Eternal"],
    ["Demonic Consultation", "Jace, Wielder of Mysteries"],
    ["Leveler", "Thassa's Oracle"],
    ["Beacon of Immortality", "Enduring Tenacity"],
    ["Revival // Revenge", "Sanguine Bond"],
    ["Dina, Soul Steeper", "Exquisite Blood"],
    ["Exquisite Blood", "Vizkopa Guildmage"],
    ["Bloodletter of Aclazotz", "Tree of Perdition"],
    ["Tree of Perdition", "Wound Reflection"],
    ["Unstoppable Slasher", "Wound Reflection"],
    ["Felidar Guardian", "Kiki-Jiki, Mirror Breaker"],
    ["Helm of the Host", "Port Razer"],
    ["Forerunner of the Empire", "Polyraptor"],
    ["Guilty Conscience", "Phyrexian Vindicator"],
    ["Heartless Hidetsugu", "Twinflame Tyrant"],
    ["Grindstone", "Painter's Servant"],
    ["All Will Be One", "The Red Terror"],
];

/// Cards that find another in the library, whatever it is or by a kind the combos have.
const TUTORS: &[&str] = &[
    "Dark Petition",
    "Demonic Counsel",
    "Demonic Tutor",
    "Dimir Machinations",
    "Drift of Phantasms",
    "Gamble",
    "Increasing Ambition",
    "Liliana Vess",
    "Long-Term Plans",
    "Mastermind's Acquisition",
    "Muddle the Mixture",
    "Scheming Symmetry",
    "Search for Glory",
    "Wishclaw Talisman",
    "Worldly Tutor",
];

/// Artifacts that make mana.
const ROCKS: &[&str] = &[
    "Arcane Signet",
    "Azorius Signet",
    "Boros Signet",
    "Chromatic Lantern",
    "Commander's Sphere",
    "Dimir Signet",
    "Fellwar Stone",
    "Izzet Signet",
    "Mind Stone",
    "Orzhov Signet",
    "Prismatic Lens",
    "Sol Ring",
    "Star Compass",
    "Talisman of Conviction",
    "Talisman of Dominance",
    "Talisman of Hierarchy",
    "Thought Vessel",
    "Thran Dynamo",
    "Worn Powerstone",
];

/// Cards that bring more of them.
const CARDS: &[&str] = &[
    "Ambition's Cost",
    "Black Market Connections",
    "Brainstorm",
    "Compulsive Research",
    "Consider",
    "Deep Analysis",
    "Fact or Fiction",
    "Harmonize",
    "Night's Whisper",
    "Opt",
    "Painful Truths",
    "Phyrexian Arena",
    "Ponder",
    "Preordain",
    "Rhystic Study",
    "Sign in Blood",
];

/// Counterspells.
const GUARDS: &[&str] = &[
    "An Offer You Can't Refuse",
    "Counterspell",
    "Delay",
    "Mana Drain",
    "Swan Song",
];

/// The combos a pilot's deck holds at least and at most.
const COMBOS: std::ops::RangeInclusive<usize> = 4..=9;
/// The answers to a permanent or a spell in the deck of a seat against it.
const ANSWERS: usize = 14;

/// A Commander deck, and its commander.
type Deck = (Vec<Arc<CardDefinition>>, Arc<CardDefinition>);

/// The deck of a pilot: combos of [`PLAYED`] in the colours of a random leader with black in
/// them (the tutors are black), tutors, mana, cards and counterspells.
pub fn pilot_deck(rng: &mut GameRng) -> Result<Deck, CorpusError> {
    let playable = playable_read()?;
    let leaders: Vec<&Playable> = playable
        .iter()
        .filter(|read| read.leader && read.identity.contains(Color::Black))
        .filter(|read| read.identity.len() >= 2)
        .collect();
    let find = |name: &str| playable.iter().find(|read| read.card.name == name);
    let combos: Vec<[&Playable; 2]> = PLAYED
        .iter()
        .filter_map(|[one, other]| Some([find(one)?, find(other)?]))
        .collect();
    // A leader whose colours hold enough of them.
    let mut chosen = None;
    for _ in 0..1_000 {
        let Some(leader) = leaders.get(rng.index(leaders.len().max(1))) else {
            break;
        };
        let fits = |card: &&Playable| {
            card.identity.is_subset_of(leader.identity) && card.card.name != leader.card.name
        };
        let own: Vec<_> = combos.iter().filter(|two| two.iter().all(&fits)).collect();
        if own.len() >= *COMBOS.start() {
            chosen = Some((leader, own));
            break;
        }
    }
    let (leader, mut own) =
        chosen.ok_or_else(|| CorpusError::Data("no leader for a deck of combos".into()))?;
    rng.shuffle(&mut own);
    let mut deck: Vec<Arc<CardDefinition>> = Vec::new();
    for read in own.into_iter().take(*COMBOS.end()).flatten() {
        if deck.iter().all(|card| card.name != read.card.name) {
            deck.push(Arc::clone(&read.card));
        }
    }
    for name in [TUTORS, ROCKS, CARDS, GUARDS].concat() {
        let held = deck.iter().any(|card| card.name == name);
        let fits = |read: &&Playable| {
            !held && read.identity.is_subset_of(leader.identity) && name != leader.card.name
        };
        deck.extend(find(name).filter(fits).map(|read| Arc::clone(&read.card)));
    }
    let deck = deck_for(rng, playable, &[&leader.card], &deck, DECK_CARDS);
    Ok((deck, Arc::clone(&leader.card)))
}

/// The deck of a seat against a pilot: random cards in the colours of a random leader, [`ANSWERS`] cheap answers among
/// them.
pub fn guard_deck(rng: &mut GameRng) -> Result<Deck, CorpusError> {
    let playable = playable_read()?;
    let leaders: Vec<&Playable> = playable
        .iter()
        .filter(|read| read.leader && read.identity.len() >= 2)
        .collect();
    let leader = leaders
        .get(rng.index(leaders.len().max(1)))
        .ok_or_else(|| CorpusError::Data("the corpus has no commander".into()))?;
    let all: Vec<&Playable> = playable
        .iter()
        .filter(|read| read.single && read.identity.is_subset_of(leader.identity))
        .filter(|read| read.card.name != leader.card.name)
        .collect();
    let mut deck = Vec::new();
    let answers = |card: &CardDefinition| {
        let read = traits(card);
        !read.permanent && (read.removal || read.counter) && card.mana_value() <= 4
    };
    let mut fitting: Vec<_> = all.iter().filter(|read| answers(&read.card)).collect();
    rng.shuffle(&mut fitting);
    deck.extend(
        fitting
            .into_iter()
            .take(ANSWERS)
            .map(|read| Arc::clone(&read.card)),
    );
    let deck = deck_for(rng, playable, &[&leader.card], &deck, DECK_CARDS);
    Ok((deck, Arc::clone(&leader.card)))
}

/// A Commander game of `players` seats with a [`pilot_deck`] at `pilot` and [`guard_deck`]s at the others, fully
/// determined by `seed`.
pub fn pilot_setup(players: usize, seed: u64, pilot: usize) -> Result<GameSetup, CorpusError> {
    let (mut decks, mut commanders) = (Vec::new(), Vec::new());
    for (seat, stream) in (0..players).zip(9_600u64..) {
        let mut rng = GameRng::substream(seed, stream);
        let (deck, commander) = if seat == pilot {
            pilot_deck(&mut rng)?
        } else {
            guard_deck(&mut rng)?
        };
        decks.push(deck);
        commanders.push(vec![commander]);
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(commanders))
}
