//! What the seat knows of every deck: which cards of its list a player has not shown yet. Hard and Very Hard know every
//! list, the other levels those the table shows ([`knowing`]). Only the cards in the hand and the library together are
//! told, never which of the two one lies in, nor the library's order: tables that differ in that read the same.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use mtg_cards::CardDefinition;
use mtg_cards::ability::Ability;
use mtg_cards::cost::CostItem;
use mtg_cards::effect::Effect;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::zones::Zone;

use super::super::rules;
use super::super::seen::Seen;
use super::table::Table;
use super::{hash_of, seeks};

/// What a card of a list is to a combo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Listed {
    id: ObjectId,
    piece: Option<u16>,
    tutor: bool,
    outlet: bool,
}

/// The cards of a player's deck that matter to a combo and that the seat had not seen when it was asked.
#[derive(Debug, Clone, Default)]
struct Deck {
    cards: Vec<Listed>,
}

/// The cards of a player's deck that are not seen now, by what they are to a combo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unseen {
    /// The cards of combos, each with its copies, by their place in the table.
    pub pieces: Vec<(u16, u32)>,
    /// How many cards find another.
    pub tutors: u32,
    /// Whether one of them wins with mana without end.
    pub outlet: bool,
}

impl Unseen {
    /// How many copies of `card` are not seen.
    pub fn copies(&self, card: u16) -> u32 {
        let at = self.pieces.binary_search_by_key(&card, |(held, _)| *held);
        at.ok()
            .and_then(|at| self.pieces.get(at))
            .map_or(0, |(_, copies)| *copies)
    }
}

thread_local! {
    /// The decks known in the decision under way, by seat; none of a player whose list is not known.
    static DECKS: RefCell<Rc<[Option<Deck>]>> = RefCell::new(Rc::new([]));
    /// Whether a decision with known decks is under way.
    static KNOWING: Cell<bool> = const { Cell::new(false) };
    /// What the cards met last are to a combo, by where each lies in memory; its name tells whether it is still that one.
    static NEAR: RefCell<Vec<Option<Kept>>> = RefCell::new(vec![None; READS]);
    /// The same of every card met, by its name.
    static READ: RefCell<HashMap<String, Read>> = RefCell::new(HashMap::new());
}

/// The cards kept in [`NEAR`], a power of two.
const READS: usize = 4_096;

/// What a card is to a combo, whoever has it.
#[derive(Debug, Clone, Copy)]
pub struct Read {
    /// Its place in the table of combos, when one takes it.
    pub piece: Option<u16>,
    /// Whether it finds another card than a land.
    tutor: bool,
    /// Whether it wins with mana without end.
    outlet: bool,
    /// Its name, hashed.
    pub hash: u64,
}

/// Where a card lies in memory, its name, and what it is.
type Kept = (usize, Box<str>, Read);

/// What the rules of `card` say it is to a combo.
fn scan(card: &CardDefinition) -> Read {
    Read {
        piece: Table::known().piece(&card.name),
        tutor: seeks(card),
        outlet: outlet(card),
        hash: hash_of(&card.name),
    }
}

/// What `card` is to a combo; the evaluation asks it of every permanent, so it is kept beside the card's address.
pub fn read(card: &CardDefinition) -> Read {
    let address = std::ptr::from_ref(card) as usize;
    let at = (address >> 4).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 52;
    NEAR.with(|kept| {
        if let Some(Some((held, name, read))) = kept.borrow().get(at)
            && *held == address
            && **name == *card.name
        {
            return *read;
        }
        let known = READ.with(|all| all.borrow().get(&card.name).copied());
        let read = known.unwrap_or_else(|| {
            let read = scan(card);
            READ.with(|all| all.borrow_mut().insert(card.name.clone(), read));
            read
        });
        if let Some(slot) = kept.borrow_mut().get_mut(at) {
            *slot = Some((address, card.name.as_str().into(), read));
        }
        read
    })
}

/// Whether `card` turns mana without end into a win.
pub fn lets_out(card: &CardDefinition) -> bool {
    read(card).outlet
}

/// Whether `effect` brings a win nearer each time it is done: it hurts, draws, mills, or makes creatures or counters.
fn wins_by(effect: &Effect) -> bool {
    matches!(
        effect,
        Effect::DealDamage { .. }
            | Effect::LoseLife { .. }
            | Effect::Mill { .. }
            | Effect::PutCounters { .. }
            | Effect::CreateToken { .. }
    ) || rules::draws(effect)
}

/// Whether `card` turns mana without end into a win: an ability used for mana alone, or a cost with X.
fn outlet(card: &CardDefinition) -> bool {
    let sink = |rule: &Ability| {
        let costs = rules::costs(rule);
        !costs.is_empty()
            && !rule.is_mana_ability()
            && costs.iter().all(|cost| matches!(cost, CostItem::Mana(_)))
            && rules::any(rule.effects(), &wins_by)
    };
    card.rules.iter().any(|rule| sink(rule))
        || card.x_in_cost > 0 && rules::card_does(card, &wins_by)
}

/// Whether the seat may not identify `id`, a card of `player` in a hand, a library or exile.
fn hidden(seen: &Seen<'_>, player: PlayerId, id: ObjectId) -> bool {
    let state = seen.state();
    let Some(object) = state.object(id) else {
        return false;
    };
    match object.zone() {
        Zone::Library(owner) => owner == player,
        Zone::Hand(owner) => {
            owner == player && player != seen.seat() && !state.is_shown_to(seen.seat(), id)
        }
        Zone::Exile => object.owner() == player && object.face_down().is_some(),
        _ => false,
    }
}

/// The cards of `player` that lie where the seat cannot read them, or in a library.
fn away<'a>(seen: &'a Seen<'_>, player: PlayerId) -> impl Iterator<Item = ObjectId> + 'a {
    let state = seen.state();
    let zones = [Zone::Hand(player), Zone::Library(player), Zone::Exile];
    let all = zones.into_iter().flat_map(|zone| state.zone(zone));
    all.copied().filter(move |id| hidden(seen, player, *id))
}

/// Runs `work`, a decision of `seen`'s seat, with the decks of the players `known` holds for, the seat's own among them.
pub fn knowing<T>(
    seen: &Seen<'_>,
    known: impl Fn(PlayerId) -> bool,
    work: impl FnOnce() -> T,
) -> T {
    let state = seen.state();
    let listed = |id: ObjectId| {
        let card = state.object(id)?.whole_card();
        let Read {
            piece,
            tutor,
            outlet,
            ..
        } = read(card);
        (tutor || outlet || piece.is_some()).then_some(Listed {
            id,
            piece,
            tutor,
            outlet,
        })
    };
    let deck = |player: PlayerId| Deck {
        cards: away(seen, player).filter_map(listed).collect(),
    };
    let decks: Vec<Option<Deck>> = state
        .players()
        .iter()
        .map(mtg_engine::player::Player::id)
        .map(|player| (player == seen.seat() || known(player)).then(|| deck(player)))
        .collect();
    let before = DECKS.with(|kept| kept.replace(decks.into()));
    let knew = KNOWING.with(|cell| cell.replace(true));
    let result = work();
    DECKS.with(|kept| kept.replace(before));
    KNOWING.with(|cell| cell.set(knew));
    result
}

/// What the seat knows to be unseen of the deck of `player`, in the hand and the library together; none when it does not
/// know the list.
pub fn unseen(seen: &Seen<'_>, player: PlayerId) -> Option<Unseen> {
    if !KNOWING.with(Cell::get) {
        return None;
    }
    let decks = DECKS.with(|kept| Rc::clone(&kept.borrow()));
    let deck = decks.get(player.index())?.as_ref()?;
    let mut found = Unseen::default();
    for card in deck
        .cards
        .iter()
        .filter(|card| hidden(seen, player, card.id))
    {
        found.tutors += u32::from(card.tutor);
        found.outlet |= card.outlet;
        if let Some(piece) = card.piece {
            match found.pieces.iter_mut().find(|(held, _)| *held == piece) {
                Some((_, copies)) => *copies += 1,
                None => found.pieces.push((piece, 1)),
            }
        }
    }
    found.pieces.sort_unstable();
    Some(found)
}
