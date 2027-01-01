//! Commander games for tests: legendary commanders and pairs of partners, 100-card singleton decks built from the corpus
//! within the color identity of their commanders, and setups of 2 to 6 seats.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::keyword::Keyword;
use mtg_cards::support::Support;
use mtg_core::card::{CardType, Supertype};
use mtg_core::color::{Color, ColorSet};
use mtg_engine::GameSetup;
use mtg_engine::format::Commander;
use mtg_engine::rng::GameRng;

use crate::brain::combo::table::{Combo, Kind, Table};
use crate::brain::combo::{piece, seeks};
use crate::cards::{cost, land, wastes};
use crate::corpus::{self, CorpusError};

/// Cards of the deck besides its commander.
pub const DECK_CARDS: usize = 99;
/// The most distinct corpus cards one generated deck holds; basic lands fill the rest.
const MOST_SPELLS: usize = 60;

/// A legendary creature costing `generic` and one colored mana per entry of `colors`.
pub fn legend(
    name: &str,
    generic: u32,
    colors: &[Color],
    power: i32,
    toughness: i32,
) -> Arc<CardDefinition> {
    Arc::new(
        CardDefinition::new(name)
            .with_mana_cost(cost(generic, colors))
            .with_supertype(Supertype::Legendary)
            .with_type(CardType::Creature)
            .with_power_toughness(power, toughness),
    )
}

/// A legendary creature with Partner, costing `generic` and one colored mana per entry of `colors`.
pub fn partner_legend(
    name: &str,
    generic: u32,
    colors: &[Color],
    power: i32,
    toughness: i32,
) -> Arc<CardDefinition> {
    let card = legend(name, generic, colors, power, toughness)
        .as_ref()
        .clone();
    Arc::new(card.with_rules(Ability::Keyword(Keyword::Partner)))
}

/// A basic land of each color of `identity`, or Wastes for a colorless identity.
fn basics(identity: ColorSet) -> Vec<Arc<CardDefinition>> {
    let lands: Vec<_> = identity.iter().map(land).collect();
    if lands.is_empty() {
        vec![wastes()]
    } else {
        lands
    }
}

/// The corpus cards the engine plays whole.
pub(crate) fn playable() -> Result<Vec<Arc<CardDefinition>>, CorpusError> {
    let corpus = corpus::corpus()?;
    let mut playable: Vec<Arc<CardDefinition>> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for name in corpus.names() {
        if corpus.support(name)?.support == Support::Verified {
            let card = corpus.card(name)?;
            // An adventure or a split card is listed under each of its names but is one card.
            if seen.insert(card.name.clone()) {
                playable.push(card);
            }
        }
    }
    Ok(playable)
}

/// A corpus card the engine plays whole, with what the deck builders read of it.
pub(crate) struct Playable {
    pub(crate) card: Arc<CardDefinition>,
    /// Its color identity (CR 903.4).
    pub(crate) identity: ColorSet,
    /// Whether a singleton deck holds one copy of it.
    pub(crate) single: bool,
    /// Whether it can lead a deck.
    pub(crate) leader: bool,
}

/// The corpus cards the engine plays whole, read once for the process: the identity of a card scans all its rules.
pub(crate) fn playable_read() -> Result<&'static [Playable], CorpusError> {
    static PLAYABLE: OnceLock<Result<Vec<Playable>, CorpusError>> = OnceLock::new();
    PLAYABLE
        .get_or_init(|| {
            Ok(playable()?
                .into_iter()
                .map(|card| Playable {
                    identity: card.color_identity(),
                    single: card.singleton_limit() == Some(1),
                    leader: card.can_be_commander(),
                    card,
                })
                .collect())
        })
        .as_deref()
        .map_err(Clone::clone)
}

/// `size` cards for the deck of `commanders`: the `required` cards, distinct playable corpus cards within their color
/// identities together, and basic lands to fill.
pub(crate) fn deck_for(
    rng: &mut GameRng,
    playable: &[Playable],
    commanders: &[&CardDefinition],
    required: &[Arc<CardDefinition>],
    size: usize,
) -> Vec<Arc<CardDefinition>> {
    let identity = commanders.iter().fold(ColorSet::EMPTY, |all, card| {
        card.color_identity().iter().fold(all, ColorSet::with)
    });
    let mut spells: Vec<_> = playable
        .iter()
        .filter(|read| read.single && read.identity.is_subset_of(identity))
        .map(|read| &read.card)
        .filter(|card| commanders.iter().all(|leader| card.name != leader.name))
        .filter(|card| required.iter().all(|kept| card.name != kept.name))
        .cloned()
        .collect();
    rng.shuffle(&mut spells);
    spells.truncate(MOST_SPELLS.saturating_sub(required.len()));
    let basics = basics(identity);
    let mut deck = required.to_vec();
    deck.extend(spells);
    let mut next = 0;
    while deck.len() < size {
        deck.push(Arc::clone(&basics[next % basics.len()]));
        next += 1;
    }
    rng.shuffle(&mut deck);
    deck
}

/// A legal Commander deck led by a legendary creature of the corpus: the 99 other cards (distinct corpus cards the
/// engine plays whole, within the commander's color identity, and basic lands to fill), and the commander. Everything
/// is derived from `rng`.
pub fn commander_deck(
    rng: &mut GameRng,
) -> Result<(Vec<Arc<CardDefinition>>, Arc<CardDefinition>), CorpusError> {
    let playable = playable_read()?;
    let leaders: Vec<_> = playable
        .iter()
        .filter(|read| read.leader)
        .map(|read| Arc::clone(&read.card))
        .collect();
    let commander = leaders
        .get(rng.index(leaders.len().max(1)))
        .cloned()
        .ok_or_else(|| CorpusError::Data("the corpus has no commander".into()))?;
    let deck = deck_for(rng, playable, &[&commander], &[], DECK_CARDS);
    Ok((deck, commander))
}

/// The cards of its theme a [`themed_deck`] holds at most, before the rest of its [`MOST_SPELLS`].
const THEME_CARDS: usize = 38;

/// A Commander deck as [`commander_deck`] makes one, up to [`THEME_CARDS`] of its cards among those `wanted` holds for.
pub fn themed_deck(
    rng: &mut GameRng,
    wanted: impl Fn(&CardDefinition) -> bool,
) -> Result<(Vec<Arc<CardDefinition>>, Arc<CardDefinition>), CorpusError> {
    let playable = playable_read()?;
    let leaders: Vec<_> = playable
        .iter()
        .filter(|read| read.leader && read.identity.iter().count() >= 2)
        .collect();
    let leader = leaders
        .get(rng.index(leaders.len().max(1)))
        .ok_or_else(|| CorpusError::Data("the corpus has no commander".into()))?;
    let mut required: Vec<_> = playable
        .iter()
        .filter(|read| read.single && read.identity.is_subset_of(leader.identity))
        .filter(|read| read.card.name != leader.card.name && wanted(&read.card))
        .filter(|read| !read.card.is_type(CardType::Land))
        .map(|read| Arc::clone(&read.card))
        .collect();
    rng.shuffle(&mut required);
    required.truncate(THEME_CARDS);
    let commander = Arc::clone(&leader.card);
    let deck = deck_for(rng, playable, &[&commander], &required, DECK_CARDS);
    Ok((deck, commander))
}

/// The cards of known combos and the tutors a [`combo_deck`] holds at most.
const COMBO_CARDS: usize = 24;
const COMBO_TUTORS: usize = 6;
/// The most played combos of a colour identity a [`combo_deck`] draws from.
const COMBO_POOL: usize = 60;

/// The known combos that win or go on without end and that `cards` holds whole, the most played first.
pub fn combos_among(cards: &[Arc<CardDefinition>]) -> Vec<&'static Combo> {
    let table = Table::known();
    let held: HashSet<u16> = cards.iter().filter_map(|card| piece(card)).collect();
    let whole = |combo: &&Combo| combo.parts.iter().all(|part| held.contains(&part.card));
    let counted = table.combos.iter().filter(|c| c.kind != Kind::Value);
    counted.filter(whole).collect()
}

/// A Commander deck as [`commander_deck`] makes one: with `whole` it holds a few of the known combos most played in its
/// colours and tutors to find them, else none, though cards of combos may be among its others.
pub fn combo_deck(
    rng: &mut GameRng,
    whole: bool,
) -> Result<(Vec<Arc<CardDefinition>>, Arc<CardDefinition>), CorpusError> {
    let playable = playable_read()?;
    let leaders: Vec<_> = playable
        .iter()
        .filter(|read| read.leader && read.identity.len() >= 2)
        .collect();
    let leader = leaders
        .get(rng.index(leaders.len().max(1)))
        .ok_or_else(|| CorpusError::Data("the corpus has no commander".into()))?;
    let commander = Arc::clone(&leader.card);
    if !whole {
        let mut deck = deck_for(rng, playable, &[&commander], &[], DECK_CARDS);
        let basics = basics(leader.identity);
        // A combo whole in the deck gives up its last card for a land.
        for next in 0..DECK_CARDS {
            let mut all = deck.clone();
            all.push(Arc::clone(&commander));
            let found = combos_among(&all);
            let Some(combo) = found.first() else { break };
            let part = |card: &Arc<CardDefinition>| piece(card).is_some_and(|at| combo.takes(at));
            let Some(at) = deck.iter().rposition(part) else {
                break;
            };
            deck[at] = Arc::clone(&basics[next % basics.len()]);
        }
        return Ok((deck, commander));
    }
    let mut own: HashMap<u16, &Arc<CardDefinition>> = HashMap::new();
    let mut tutors: Vec<Arc<CardDefinition>> = Vec::new();
    for read in playable.iter().filter(|read| {
        read.single
            && read.identity.is_subset_of(leader.identity)
            && read.card.name != commander.name
    }) {
        if let Some(at) = piece(&read.card) {
            own.insert(at, &read.card);
        }
        if seeks(&read.card) {
            tutors.push(Arc::clone(&read.card));
        }
    }
    let table = Table::known();
    let mut combos: Vec<&Combo> = table
        .combos
        .iter()
        .filter(|combo| combo.kind != Kind::Value)
        .filter(|combo| combo.parts.iter().all(|part| own.contains_key(&part.card)))
        .take(COMBO_POOL)
        .collect();
    rng.shuffle(&mut combos);
    let mut required: Vec<Arc<CardDefinition>> = Vec::new();
    for part in combos.iter().flat_map(|combo| &combo.parts) {
        if let Some(card) = own.get(&part.card)
            && required.len() < COMBO_CARDS
            && !required.iter().any(|kept| kept.name == card.name)
        {
            required.push(Arc::clone(card));
        }
    }
    rng.shuffle(&mut tutors);
    tutors.retain(|card| required.iter().all(|kept| kept.name != card.name));
    required.extend(tutors.into_iter().take(COMBO_TUTORS));
    let deck = deck_for(rng, playable, &[&commander], &required, DECK_CARDS);
    Ok((deck, commander))
}

/// A Commander game of `players` seats with [`combo_deck`]s, fully determined by `seed`.
pub fn combo_setup(players: usize, seed: u64, whole: bool) -> Result<GameSetup, CorpusError> {
    let mut decks = Vec::with_capacity(players);
    let mut commanders = Vec::with_capacity(players);
    for seat in 0u64..players as u64 {
        let mut rng = GameRng::substream(seed, 9_700 + seat);
        let (deck, commander) = combo_deck(&mut rng, whole)?;
        decks.push(deck);
        commanders.push(vec![commander]);
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(commanders))
}

/// A deck and its pair of partners.
pub type PartnerDeck = (Vec<Arc<CardDefinition>>, [Arc<CardDefinition>; 2]);

/// A legal Commander deck led by a pair of partners in two colors: the 98 other cards, within the two colors together,
/// and the pair. Everything is derived from `rng`.
pub fn partner_deck(rng: &mut GameRng) -> Result<PartnerDeck, CorpusError> {
    let at = rng.index(Color::ALL.len());
    let first = Color::ALL[at];
    let second = Color::ALL[(at + 1 + rng.index(Color::ALL.len() - 1)) % Color::ALL.len()];
    let pair = [
        partner_legend("First Partner", 1, &[first], 2, 2),
        partner_legend("Second Partner", 1, &[second], 2, 2),
    ];
    let deck = deck_for(
        rng,
        playable_read()?,
        &[&pair[0], &pair[1]],
        &[],
        DECK_CARDS - 1,
    );
    Ok((deck, pair))
}

/// A Commander game of `players` seats with [`commander_deck`]s, fully determined by `seed`.
pub fn commander_fuzz_setup(players: usize, seed: u64) -> Result<GameSetup, CorpusError> {
    let mut decks = Vec::with_capacity(players);
    let mut commanders = Vec::with_capacity(players);
    for seat in 0u64..players as u64 {
        let (deck, commander) = commander_deck(&mut GameRng::substream(seed, 9_000 + seat))?;
        decks.push(deck);
        commanders.push(vec![commander]);
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(commanders))
}

/// The corpus cards that read a cast trigger on a subtype, "permanent", "multicolored" or "historic" spell, the limit
/// "This ability triggers only once each turn.", the times a commander was cast, or the cast trigger of the card itself
/// that copies it for each of them.
pub const CAST_KIND_CARDS: [&str; 13] = [
    "Commander's Insignia",
    "Jyoti, Moag Ancient",
    "Deeproot Waters",
    "Hero of Precinct One",
    "Archmage of Echoes",
    "Sarah Jane Smith",
    "True Identity",
    "Teshar, Ancestor's Apostle",
    "Oyobi, Who Split the Heavens",
    "Echo Storm",
    "Empyrial Storm",
    "Fury Storm",
    "Hatut Zeraze Strike Force",
];

/// The subtypes of spells the cards of [`CAST_KIND_CARDS`] watch for.
const CAST_KIND_SUBTYPES: [&str; 6] = ["Merfolk", "Faerie", "Wizard", "Spirit", "Arcane", "Saga"];

/// A legal Commander deck in all five colors led by a legend that is cast again and again: the cards of
/// [`CAST_KIND_CARDS`], up to 24 more corpus cards that those watch for (multicolored, artifact and subtype spells),
/// the rest of the corpus within the identity and basic lands. Everything is derived from `rng`.
pub fn cast_kind_deck(
    rng: &mut GameRng,
) -> Result<(Vec<Arc<CardDefinition>>, Arc<CardDefinition>), CorpusError> {
    let commander = legend("Rainbow Leader", 0, &Color::ALL, 3, 3);
    let mut required = CAST_KIND_CARDS
        .iter()
        .map(|name| corpus::card(name))
        .collect::<Result<Vec<_>, _>>()?;
    let mut watched: Vec<_> = playable()?
        .into_iter()
        .filter(|card| !CAST_KIND_CARDS.contains(&card.name.as_str()))
        .filter(|card| {
            card.colors().iter().count() >= 2
                || card.is_type(CardType::Artifact)
                || card
                    .subtypes
                    .iter()
                    .any(|found| CAST_KIND_SUBTYPES.contains(&found.0.as_str()))
        })
        .filter(|card| card.singleton_limit() == Some(1))
        .collect();
    rng.shuffle(&mut watched);
    watched.truncate(24);
    required.extend(watched);
    let deck = deck_for(rng, playable_read()?, &[&commander], &required, DECK_CARDS);
    Ok((deck, commander))
}

/// A Commander game of `players` seats with [`cast_kind_deck`]s, fully determined by `seed`.
pub fn cast_kind_fuzz_setup(players: usize, seed: u64) -> Result<GameSetup, CorpusError> {
    let mut decks = Vec::with_capacity(players);
    let mut commanders = Vec::with_capacity(players);
    for seat in 0u64..players as u64 {
        let (deck, commander) = cast_kind_deck(&mut GameRng::substream(seed, 9_800 + seat))?;
        decks.push(deck);
        commanders.push(vec![commander]);
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(commanders))
}

/// A Commander game of `players` seats, each led by a pair of partners ([`partner_deck`]), fully determined by `seed`.
pub fn partner_fuzz_setup(players: usize, seed: u64) -> Result<GameSetup, CorpusError> {
    let mut decks = Vec::with_capacity(players);
    let mut commanders = Vec::with_capacity(players);
    for seat in 0u64..players as u64 {
        let (deck, pair) = partner_deck(&mut GameRng::substream(seed, 9_500 + seat))?;
        decks.push(deck);
        commanders.push(pair.to_vec());
    }
    Ok(GameSetup::new(Arc::new(Commander), seed, decks).with_commanders(commanders))
}
