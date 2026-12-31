//! What the seat knows of every deck: which cards of its list a player has not shown yet. Hard and Very Hard know every
//! list, the other levels those the table shows ([`knowing`]). Only the cards in the hand, in the library and face down
//! are told together, never which of them one lies in, nor the library's order: tables that differ in that read the same.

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
use super::super::threat::traits;
use super::table::Table;
use super::{hash_of, seeks};

/// What a card of a list is to a combo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Listed {
    id: ObjectId,
    piece: Option<u16>,
    tutor: bool,
    outlet: bool,
    answer: bool,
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
    /// How many of them stop a spell or a permanent at instant speed.
    pub answers: u32,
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
    /// Whether it stops a spell or a permanent at instant speed.
    pub answer: bool,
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
        answer: answers(card),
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

/// Whether `card` stops a spell or a permanent at instant speed: a counterspell or removal.
fn answers(card: &CardDefinition) -> bool {
    let read = traits(card);
    read.fast && !read.permanent && (read.counter || read.removal || read.wipe)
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

/// Whether the seat may not identify `id`, a card of `player` in a hand, a library or exile or face down in play.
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
        // Its controller may look at a face-down permanent or spell.
        Zone::Battlefield | Zone::Stack => {
            object.owner() == player
                && object.face_down().is_some()
                && object.controller() != seen.seat()
        }
        _ => false,
    }
}

/// The libraries a seat read last, each by its cards: they change seldom, and a list is asked for at every answer.
#[derive(Debug, Clone, Default)]
pub struct Shelves(HashMap<PlayerId, (Vec<ObjectId>, Vec<Listed>)>);

impl Shelves {
    /// The deck of `player` as far as it lies where the seat cannot read it, or in a library.
    fn deck(&mut self, seen: &Seen<'_>, player: PlayerId) -> Deck {
        let state = seen.state();
        let list = |id: &ObjectId| listed(seen, *id);
        let library = state.zone(Zone::Library(player));
        let (cards, kept) = self.0.entry(player).or_default();
        if cards != library {
            *kept = library.iter().filter_map(list).collect();
            cards.clear();
            cards.extend_from_slice(library);
        }
        let mut deck = kept.clone();
        let zones = [
            Zone::Hand(player),
            Zone::Exile,
            Zone::Battlefield,
            Zone::Stack,
        ];
        let away = zones.into_iter().flat_map(|zone| state.zone(zone));
        deck.extend(
            away.filter(|id| hidden(seen, player, **id))
                .filter_map(list),
        );
        Deck { cards: deck }
    }
}

/// What the card `id` is to a combo, when it is anything.
fn listed(seen: &Seen<'_>, id: ObjectId) -> Option<Listed> {
    let Read {
        piece,
        tutor,
        outlet,
        answer,
        ..
    } = read(seen.state().object(id)?.whole_card());
    (tutor || outlet || answer || piece.is_some()).then_some(Listed {
        id,
        piece,
        tutor,
        outlet,
        answer,
    })
}

/// Runs `work`, a decision of `seen`'s seat, with the decks of the players `known` holds for, the seat's own among them.
pub fn knowing<T>(
    seen: &Seen<'_>,
    known: impl Fn(PlayerId) -> bool,
    work: impl FnOnce() -> T,
) -> T {
    knowing_from(&mut Shelves::default(), seen, known, work)
}

/// [`knowing`] with the `shelves` of the seat's earlier decisions of the game.
pub fn knowing_from<T>(
    shelves: &mut Shelves,
    seen: &Seen<'_>,
    known: impl Fn(PlayerId) -> bool,
    work: impl FnOnce() -> T,
) -> T {
    let state = seen.state();
    let decks: Vec<Option<Deck>> = state
        .players()
        .iter()
        .map(mtg_engine::player::Player::id)
        .map(|player| (player == seen.seat() || known(player)).then(|| shelves.deck(seen, player)))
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
        found.answers += u32::from(card.answer);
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
