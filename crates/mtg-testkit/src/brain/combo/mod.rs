//! How near each player is to a known combo ([`table`]), by what the seat may know: permanents, graveyards, cards face up
//! in exile and in command zones, revealed cards, its own hand, and the deck lists it knows ([`decks`]). A missing card
//! counts by the chance that the player has it soon: by the copies and tutors of the list that are not seen, or where the
//! list is not known by public counts alone (cards drawn, tutors played, the colours of the commander).

pub mod assault;
pub mod decks;
pub mod going;
pub mod pilot;
pub mod plan;
pub mod rounds;
pub mod stops;
pub mod table;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use mtg_cards::CardDefinition;
use mtg_core::card::Supertype;
use mtg_core::color::ColorSet;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::zones::Zone;

use super::knobs::{Rule, follows};
use super::rules;
use super::seen::{Body, Seen};
use super::threat::traits;
use table::{BATTLEFIELD, COMMAND, COMMANDER, Combo, EXILE, GRAVEYARD, HAND, Kind, LIBRARY, Table};

/// What a player who wins with a combo next turn stands above one with none, in the points of the evaluation.
pub const WORTH: f64 = 60.0;
/// On the stack, or with an ability of its own there: played, and not yet done.
const STACK: u8 = 128;
/// The most combos of a player that are looked at.
const LINES: usize = 12;
/// What a combo that goes on without end, and wins with an outlet, counts beside one that wins.
const ENDLESS: f64 = 0.3;
/// The same for a deck known to hold an outlet, and for one known to hold none.
const LET_OUT: f64 = 0.7;
const SHUT_IN: f64 = 0.1;
/// What a combo that needs something more than its cards counts.
const MORE: f64 = 0.7;
/// What each mana the player lacks for a combo leaves of its chance.
const SHORT: f64 = 0.75;
/// What mana that is spent this turn and back in the next leaves of it.
const NEXT_TURN: f64 = 0.8;
/// The most often a deck with a card of the best known combo holds its other card.
const SHARE: f64 = 0.6;
/// Decks that hold a card and none of its combos, beside those of its best one.
const OTHERS: f64 = 15_000.0;
/// How much likelier a third card is in the deck once two of the combo show.
const PAIRED: f64 = 2.5;
/// The draws until a missing card comes too late to count.
const DRAWS: f64 = 2.0;
/// The chance that a tutor another player played did not find the missing card, and that one in the seat's own hand does.
const MISSED: f64 = 0.75;
const FINDS: f64 = 0.6;
/// What is left of the chance once an opponent left a combo alone that lay whole before them for a turn.
const IDLE: f64 = 0.65;
/// The most certain a combo to come is.
const SURE: f64 = 0.95;

/// A combo of which a player lacks at most one card.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    /// The combo, by its place in the table.
    pub combo: u16,
    /// The card not seen, when one is missing.
    pub missing: Option<u16>,
    /// The mana it still takes, the cards to be cast first included.
    pub mana: u32,
    /// Whether all its cards are on the battlefield.
    pub laid: bool,
    /// The chance that the player wins with it soon.
    pub chance: f64,
}

/// How near a player is to a combo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Near {
    /// The combos within one card, the most promising first.
    pub lines: Vec<Line>,
}

impl Near {
    /// How much the player's combos are to be reckoned with, from 0 to 1: the square of [`Near::chance`]. Many faint
    /// chances of a lone card say nothing of who wins, one that lies ready says much.
    pub fn peril(&self) -> f64 {
        self.without(None).powi(2)
    }

    /// The chance that the player has one of them whole soon, from 0 to 1.
    pub fn chance(&self) -> f64 {
        self.without(None)
    }

    /// The chance of those that still have a card to come: what lies whole on the table is met now or never.
    fn to_come(&self) -> f64 {
        let coming = self.lines.iter().filter(|line| !line.laid);
        1.0 - coming.fold(1.0, |fails, line| fails * (1.0 - line.chance))
    }

    /// That chance once the card `gone` cannot be had any more.
    fn without(&self, gone: Option<u16>) -> f64 {
        let takes = |line: &&Line| {
            gone.is_some_and(|gone| combo(line.combo).is_some_and(|combo| combo.takes(gone)))
        };
        let fails = |fails: f64, line: &Line| fails * (1.0 - line.chance);
        1.0 - self
            .lines
            .iter()
            .filter(|line| !takes(line))
            .fold(1.0, fails)
    }

    /// What of the peril hangs on the card `piece` alone: little while another card does the same.
    pub fn hangs_on(&self, piece: u16) -> f64 {
        self.peril() - self.without(Some(piece)).powi(2)
    }
}

/// The combo at `at` of the known ones.
fn combo(at: u16) -> Option<&'static Combo> {
    Table::known().combo(at)
}

/// The place of `card` in the table of combos, when one takes it.
pub fn piece(card: &CardDefinition) -> Option<u16> {
    decks::read(card).piece
}

/// The cards of combos a player has where the seat sees them.
#[derive(Debug, Clone, Default)]
struct Held {
    /// Each card with the places it is in, as bits.
    cards: Vec<(u16, u8)>,
    /// What is not seen of the player's deck, where the seat knows the list; of its own it is what the library holds.
    unseen: Option<decks::Unseen>,
    /// Whether these are the seat's own cards.
    own: bool,
    /// Whether an outlet for mana without end shows.
    outlet: bool,
    /// The names of the player's commanders, hashed.
    leaders: u64,
}

impl Held {
    /// Adds `card` at `place`.
    fn add(&mut self, card: u16, place: u8) {
        match self.cards.iter_mut().find(|(held, _)| *held == card) {
            Some((_, places)) => *places |= place,
            None => self.cards.push((card, place)),
        }
    }

    /// The cards of combos `player` has, as the seat of `seen` sees them; the library alone when there is anything to
    /// add to.
    fn of(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> Held {
        let state = seen.state();
        let mut held = Held::default();
        let note = |held: &mut Held, id: ObjectId, place: u8| {
            // Basic lands are in no combo, and many.
            let special = |card: &&CardDefinition| !card.supertypes.contains(&Supertype::Basic);
            let Some(found) = seen.card(id).filter(special).and_then(piece) else {
                return;
            };
            let leads = if seen.is_commander(id) { COMMANDER } else { 0 };
            held.add(found, place | leads);
        };
        for body in bodies.iter().filter(|body| body.controller == player) {
            note(&mut held, body.id, BATTLEFIELD);
        }
        for id in state.zone(Zone::Graveyard(player)) {
            note(&mut held, *id, GRAVEYARD);
        }
        for id in state.zone(Zone::Command(player)) {
            note(&mut held, *id, COMMAND);
        }
        let owned = |id: &&ObjectId| state.object(**id).is_some_and(|o| o.owner() == player);
        for id in state.zone(Zone::Exile).iter().filter(owned) {
            note(&mut held, *id, EXILE);
        }
        for id in state.zone(Zone::Hand(player)) {
            if player == seen.seat() || state.is_shown_to(seen.seat(), *id) {
                note(&mut held, *id, HAND);
            }
        }
        for id in state.stack() {
            let Some(object) = state.object(*id).filter(|o| o.controller() == player) else {
                continue;
            };
            let source = object.ability().map_or(*id, |ability| ability.source().id);
            note(&mut held, source, STACK);
        }
        if held.cards.is_empty() {
            return held;
        }
        for id in state.commanders() {
            if let Some(card) = state.object(id).filter(|o| o.owner() == player) {
                held.leaders = mix(held.leaders, decks::read(card.whole_card()).hash);
            }
        }
        let table = bodies.iter().filter(|body| body.controller == player);
        let table = table.map(|body| body.id);
        let near = [Zone::Hand(player), Zone::Command(player)];
        let near = near.into_iter().flat_map(|zone| state.zone(zone)).copied();
        let mut there = table.chain(near).filter_map(|id| seen.card(id));
        held.outlet = there.any(decks::lets_out);
        held.own = player == seen.seat();
        held.unseen = decks::unseen(seen, player);
        if held.unseen.is_none() && held.own {
            // Asked outside a decision: the seat knows its own list all the same.
            held.unseen = decks::knowing(seen, |_| false, || decks::unseen(seen, player));
        }
        held.cards.sort_unstable();
        held
    }

    /// The places of `card`, none when it is not seen.
    fn places(&self, card: u16) -> u8 {
        let at = self.cards.iter().find(|(held, _)| *held == card);
        at.map_or(0, |(_, places)| *places)
    }

    /// What tells two of these apart.
    fn key(&self) -> u64 {
        let mut key = self.leaders;
        for (card, places) in &self.cards {
            key = mix(key, u64::from(*card) << 8 | u64::from(*places));
        }
        for (card, copies) in self.unseen.iter().flat_map(|unseen| &unseen.pieces) {
            key = mix(key, u64::from(*card) | 1 << 32 | u64::from(*copies) << 33);
        }
        let outlet = self.unseen.as_ref().map(|unseen| unseen.outlet);
        let known = outlet.map_or(0, |unseen| 1 + u64::from(unseen));
        mix(
            key,
            known << 2 | u64::from(self.own) << 1 | u64::from(self.outlet),
        )
    }
}

/// `key` with `more` stirred in.
const fn mix(key: u64, more: u64) -> u64 {
    (key.rotate_left(5) ^ more).wrapping_mul(0x517C_C1B7_2722_0A95)
}

/// A hash of `text`, the same in every run.
fn hash_of(text: &str) -> u64 {
    text.bytes().fold(0, |key, byte| mix(key, u64::from(byte)))
}

/// A line before the counts of the table are read: how likely it is with its missing card in hand and its mana there.
#[derive(Debug, Clone, Copy)]
struct Draft {
    combo: u16,
    missing: Option<u16>,
    mana: u32,
    likely: f64,
    /// The chance that the missing card is in the deck at all.
    share: f64,
    /// Whether the missing card does its work from the library.
    lies: bool,
    /// Whether each of its cards is on the battlefield.
    laid: bool,
}

thread_local! {
    /// The drafts of the cards held, by [`Held::key`]: they change only as a card of a combo moves.
    static DRAFTS: RefCell<HashMap<u64, Rc<[Draft]>>> = RefCell::new(HashMap::new());
}

/// Sets of held cards kept per thread.
const KEPT: usize = 4_096;

/// The mana a card with `cost` takes to get from `places` to one of `zones`; none when it cannot be used any more.
fn way(places: u8, zones: u8, cost: u32) -> Option<u32> {
    if zones & COMMANDER != 0 && places & COMMANDER == 0 {
        return None;
    }
    if places & zones & !COMMANDER != 0 || places & STACK != 0 && zones & (BATTLEFIELD | HAND) != 0
    {
        return Some(0);
    }
    let playable = places & (HAND | COMMAND) != 0;
    if playable && zones & (BATTLEFIELD | GRAVEYARD) != 0 {
        return Some(cost);
    }
    // An imprint takes the card from the hand for nothing.
    (places & HAND != 0 && zones & EXILE != 0).then_some(0)
}

/// The drafts of what `held` makes, for a player of the colours `identity` (any when they have no commander).
fn drafts(held: &Held, identity: Option<ColorSet>) -> Vec<Draft> {
    let table = Table::known();
    let mut drafts: Vec<Draft> = Vec::new();
    for (first, _) in &held.cards {
        let Some(card) = table.card(*first) else {
            continue;
        };
        for at in &card.combos {
            let Some(combo) = table.combo(*at) else {
                continue;
            };
            // A combo is read at the first of its cards that is held.
            let seen_before =
                |part: &table::Part| part.card < *first && held.places(part.card) != 0;
            if !combo.parts.iter().any(seen_before) {
                drafts.extend(draft(held, identity, *at, combo));
            }
        }
    }
    drafts.sort_by(|a, b| {
        let of = |draft: &Draft| draft.likely * draft.share;
        of(b).total_cmp(&of(a)).then(a.combo.cmp(&b.combo))
    });
    drafts.truncate(LINES);
    drafts
}

/// The draft of `combo` at `at`; none when two of its cards are missing or one is out of reach.
fn draft(held: &Held, identity: Option<ColorSet>, at: u16, combo: &Combo) -> Option<Draft> {
    let table = Table::known();
    let mut mana = combo.mana;
    let mut missing = None;
    let mut decks = f64::MAX;
    for part in &combo.parts {
        let card = table.card(part.card)?;
        let places = held.places(part.card);
        // Another copy may still come where a deck may hold several.
        let several = identity.is_none();
        match way(places, part.zones, card.cost) {
            Some(cost) if places != 0 => {
                mana += cost;
                decks = decks.min(f64::from(card.decks));
            }
            _ if places != 0 && !several => return None,
            _ if missing.is_some() || part.zones & COMMANDER != 0 => return None,
            _ => {
                if identity.is_some_and(|colors| !card.identity.is_subset_of(colors)) {
                    return None;
                }
                let list = held.unseen.as_ref();
                if list.is_some_and(|unseen| unseen.copies(part.card) == 0) {
                    return None;
                }
                if part.zones & (HAND | EXILE | LIBRARY) == 0 {
                    mana += card.cost;
                }
                missing = Some((part.card, part.zones & LIBRARY != 0));
            }
        }
    }
    let mut likely = match combo.kind {
        Kind::Wins => 1.0,
        Kind::Endless => match &held.unseen {
            _ if held.outlet => LET_OUT,
            Some(unseen) if unseen.outlet => LET_OUT,
            Some(_) => SHUT_IN,
            None => ENDLESS,
        },
        Kind::Value => return None,
    };
    if combo.more {
        likely *= MORE;
    }
    let paired = if combo.parts.len() > 2 { PAIRED } else { 1.0 };
    let share = if missing.is_none() || held.unseen.is_some() {
        1.0
    } else {
        (paired * SHARE * f64::from(combo.decks) / (decks + OTHERS)).min(SHARE)
    };
    Some(Draft {
        combo: at,
        missing: missing.map(|(card, _)| card),
        mana,
        likely,
        share,
        lies: missing.is_some_and(|(_, lies)| lies),
        laid: combo
            .parts
            .iter()
            .all(|part| held.places(part.card) & BATTLEFIELD != 0),
    })
}

/// The colours a deck of `player` may have, when they have a commander.
fn colors(seen: &Seen<'_>, player: PlayerId) -> Option<ColorSet> {
    let state = seen.state();
    let own = state.commanders().filter_map(|id| state.object(id));
    own.filter(|object| object.owner() == player)
        .map(|object| object.whole_card().color_identity())
        .reduce(|all, more| more.iter().fold(all, ColorSet::with))
}

/// The drafts of `held`, kept by what it holds.
fn drafted(seen: &Seen<'_>, player: PlayerId, held: &Held) -> Rc<[Draft]> {
    let key = held.key();
    if let Some(found) = DRAFTS.with(|kept| kept.borrow().get(&key).cloned()) {
        return found;
    }
    let made: Rc<[Draft]> = drafts(held, colors(seen, player)).into();
    DRAFTS.with(|kept| {
        let mut kept = kept.borrow_mut();
        if kept.len() >= KEPT {
            kept.clear();
        }
        kept.insert(key, Rc::clone(&made));
    });
    made
}

/// Whether `card` finds more than lands in a library.
pub fn seeks(card: &CardDefinition) -> bool {
    traits(card).tutor
        && rules::card_does(card, &|effect| {
            rules::searches(effect) && !rules::finds_land(effect)
        })
}

/// The tutors that tell of what `player` holds: those they played, for the seat itself those in its hand.
fn tutors(seen: &Seen<'_>, player: PlayerId) -> i32 {
    let state = seen.state();
    let zone = if player == seen.seat() {
        Zone::Hand(player)
    } else {
        Zone::Graveyard(player)
    };
    let cards = state.zone(zone).iter().filter_map(|id| seen.card(*id));
    i32::try_from(cards.filter(|card| seeks(card)).count()).unwrap_or(0)
}

/// The chance that `player` has soon a card of which `copies` are among those the seat has not seen of them, `unseen` being
/// what it knows of those.
fn soon(seen: &Seen<'_>, player: PlayerId, unseen: Option<&decks::Unseen>, card: u16) -> f64 {
    let library = count(seen.library_size(player));
    let copies = unseen.map_or(1.0, |unseen| f64::from(unseen.copies(card)));
    if player == seen.seat() {
        let drawn = (copies * DRAWS / library.max(DRAWS)).min(1.0);
        return 1.0 - (1.0 - drawn) * (1.0 - FINDS).powi(tutors(seen, player));
    }
    let state = seen.state();
    let hand = state.zone(Zone::Hand(player)).iter();
    let hidden = count(
        hand.filter(|id| !state.is_shown_to(seen.seat(), **id))
            .count(),
    );
    // Any of the cards not seen is as likely as another to be one of those in hand or drawn next.
    let among = |cards: f64| {
        let share = (cards / (hidden + library).max(1.0)).min(1.0);
        1.0 - (1.0 - share).powf(hidden + DRAWS)
    };
    let here = among(copies);
    let held = unseen.map_or(0.0, |unseen| FINDS * among(f64::from(unseen.tutors)));
    let sought = if hidden > 0.0 {
        MISSED.powi(tutors(seen, player))
    } else {
        1.0
    };
    1.0 - (1.0 - here) * (1.0 - held) * sought
}

/// How near `player` is to a combo, as the seat of `seen` sees it.
pub fn near(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> Near {
    let held = Held::of(seen, player, bodies);
    near_with(seen, player, bodies, &held, None)
}

/// [`near`] of the cards `held`, a missing card had with the chance `sure` when one is given.
fn near_with(
    seen: &Seen<'_>,
    player: PlayerId,
    bodies: &[Body],
    held: &Held,
    sure: Option<f64>,
) -> Near {
    if held.cards.is_empty() {
        return Near::default();
    }
    let drafts = drafted(seen, player, held);
    if drafts.is_empty() {
        return Near::default();
    }
    let (mut all, mut open) = (0u32, 0u32);
    for body in bodies.iter().filter(|b| b.controller == player && b.source) {
        all += 1;
        open += u32::from(!body.tapped);
    }
    let paid =
        |mana: u32, there: u32| SHORT.powi(i32::try_from(mana.saturating_sub(there)).unwrap_or(9));
    let floating = seen.state().player(player).map_or(0, |p| p.mana().total());
    let now = seen.is_active(player);
    let idle = |draft: &Draft| {
        player != seen.seat() && !now && draft.laid && left_alone(seen, player, bodies, draft)
    };
    let lines = drafts.iter().map(|draft| {
        let there = paid(draft.mana, all);
        let there = if now {
            paid(draft.mana, open + floating).max(NEXT_TURN * there)
        } else {
            there
        };
        let had = match draft.missing {
            Some(card) if !draft.lies => {
                sure.unwrap_or_else(|| soon(seen, player, held.unseen.as_ref(), card))
            }
            _ => 1.0,
        };
        let used = if idle(draft) { IDLE } else { 1.0 };
        Line {
            combo: draft.combo,
            missing: draft.missing,
            mana: draft.mana,
            laid: draft.laid,
            chance: (draft.likely * draft.share * had * there * used).min(SURE),
        }
    });
    Near {
        lines: lines.collect(),
    }
}

/// Whether `player` had every card of `draft` on the battlefield and the mana for it through their whole last turn, and
/// went on without it.
fn left_alone(seen: &Seen<'_>, player: PlayerId, bodies: &[Body], draft: &Draft) -> bool {
    let state = seen.state();
    let there = |body: &&Body| {
        body.controller == player
            && state
                .object(body.id)
                .and_then(|object| object.permanent())
                .is_some_and(|permanent| !permanent.sick_for(player))
    };
    let mana = bodies.iter().filter(there).filter(|b| b.source).count();
    let Some(combo) = combo(draft.combo) else {
        return false;
    };
    let lay = |part: &table::Part| {
        let mut own = bodies.iter().filter(there);
        own.any(|body| seen.card(body.id).and_then(piece) == Some(part.card))
    };
    u32::try_from(mana).unwrap_or(u32::MAX) >= draft.mana && combo.parts.iter().all(lay)
}

/// What the permanent, spell or card `card` of `player` adds to how near they are to a combo, in the points of the
/// evaluation: nothing for a card of no combo, or one that another card replaces.
pub fn piece_worth(
    seen: &Seen<'_>,
    card: &CardDefinition,
    player: PlayerId,
    bodies: &[Body],
) -> f64 {
    piece(card).map_or(0.0, |piece| {
        WORTH * near(seen, player, bodies).hangs_on(piece)
    })
}

/// What a tutor brings `player` who is one card short of a combo, in the points of the evaluation.
pub fn tutor_worth(seen: &Seen<'_>, player: PlayerId, bodies: &[Body]) -> f64 {
    let held = Held::of(seen, player, bodies);
    let before = near_with(seen, player, bodies, &held, None).peril();
    let after = near_with(seen, player, bodies, &held, Some(SURE)).peril();
    WORTH * (after - before).max(0.0)
}

/// What the card `id` would add to the seat's own way to a combo in its hand, or adds there, in the points of the
/// evaluation.
pub fn hand_worth(seen: &Seen<'_>, id: ObjectId, bodies: &[Body]) -> f64 {
    let Some(piece) = seen.card(id).and_then(piece) else {
        return 0.0;
    };
    let seat = seen.seat();
    let mut held = Held::of(seen, seat, bodies);
    held.add(piece, HAND);
    held.cards.sort_unstable();
    if held.unseen.is_none() {
        // Nothing else of a combo shows: one card alone is no way to one.
        return 0.0;
    }
    WORTH * near_with(seen, seat, bodies, &held, None).hangs_on(piece)
}

/// The chance that the card which completes a combo of an opponent comes soon, of the nearest one, from 0 to 1.
pub fn worst(seen: &Seen<'_>, bodies: &[Body]) -> f64 {
    let opponents = seen.opponents().into_iter();
    opponents
        .filter(|player| seen.is_alive(*player))
        .map(|player| near(seen, player, bodies).to_come())
        .fold(0.0, f64::max)
}

/// What the nearness of `player` to a combo adds to their chance to win, on a scale where `scale` points make a player as
/// likely again: Euler's number times.
pub fn odds(peril: f64, scale: f64) -> f64 {
    -scale * (1.0 - peril.clamp(0.0, 0.98)).ln()
}

/// Whether the permanents of `player` count by the combos they are part of: an opponent's by [`Rule::Pieces`], the own
/// side's by [`Rule::Shield`].
pub fn counts(seen: &Seen<'_>, player: PlayerId) -> bool {
    follows(if seen.is_teammate(player) {
        Rule::Shield
    } else {
        Rule::Pieces
    })
}

/// A small count as a float.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}
