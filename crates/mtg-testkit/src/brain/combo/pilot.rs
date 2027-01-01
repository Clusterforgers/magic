//! A pilot for measuring: a seat that knows the combos of its own deck and plays for them as a person who built the deck
//! does. It keeps hands that lead to one, makes mana, finds the missing card, holds what would be spent alone, guards what
//! it has with its counterspells and goes off as soon as it can. No level plays so; `docs/bots.md`, Known combos.

use mtg_core::ids::{ObjectId, PlayerId};
use mtg_engine::choose::{CardsChoice, CardsOptions};
use mtg_engine::decision::{
    Answer, DecisionKind, MulliganChoice, MulliganOptions, PriorityAction, PriorityOptions,
};
use mtg_engine::turn::Step;
use mtg_engine::zones::Zone;
use mtg_engine::{Decision, Engine};

use super::super::knobs::{Knobs, with_knobs};
use super::super::priority::{self, Window};
use super::super::seen::Seen;
use super::super::threat::traits;
use super::super::{HeuristicBot, SeatBrain, Settings};
use super::table::{BATTLEFIELD, COMMAND, COMMANDER, Combo, HAND, Kind, LIBRARY, Table};
use super::{piece, seeks};

/// The sources of mana after which the pilot makes no more of them.
const SOURCES: usize = 8;
/// What a source of mana costs at most to be cast before anything else.
const CHEAP: u32 = 3;
/// How often it asks for a new hand.
const NEW_HANDS: u32 = 2;

/// A seat that plays for the combos of its deck.
pub struct Pilot {
    inner: HeuristicBot,
    seat: PlayerId,
    knobs: Knobs,
}

impl Pilot {
    /// The pilot at `seat`, which answers as `settings` say what has nothing to do with its combos. `knobs` are its
    /// rules, those on its own combos among them.
    pub fn new(seed: u64, seat: PlayerId, settings: Settings, knobs: Knobs) -> Pilot {
        Pilot {
            inner: HeuristicBot::new(seed, seat, settings),
            seat,
            knobs,
        }
    }

    /// The pilot's own answer to `decision`; none where it plays as any bot.
    fn steer(&mut self, decision: &Decision, engine: &Engine) -> Option<Answer> {
        let seen = Seen::new(engine.state(), self.seat);
        match &decision.kind {
            DecisionKind::Mulligan(options) => mulligan(&seen, options),
            DecisionKind::ChooseCards(options) => found(&seen, options),
            DecisionKind::Priority(options) => {
                if self.inner.is_going_off() {
                    return None;
                }
                let play = if let Some(guard) = guards(&seen, options) {
                    guard
                } else {
                    let turn = seen.turn();
                    let main = matches!(turn.step(), Step::Main1 | Step::Main2);
                    if !main || !seen.is_active(self.seat) || !seen.stack().is_empty() {
                        return None;
                    }
                    if let Some(answer) = self.inner.goes_off(decision, engine) {
                        return Some(answer);
                    }
                    next(engine, &seen, options)?
                };
                Some(Answer::Priority(play))
            }
            _ => None,
        }
    }
}

impl SeatBrain for Pilot {
    fn choose(&mut self, decision: &Decision, table: Option<&Engine>) -> Answer {
        with_knobs(self.knobs, || {
            let asked = table.filter(|engine| engine.decision() == Some(decision));
            asked
                .and_then(|engine| self.steer(decision, engine))
                .unwrap_or_else(|| self.inner.choose(decision, table))
        })
    }

    fn holds_priority(&self) -> bool {
        self.inner.holds_priority()
    }
}

/// The combos that win or go on without end and that the cards of `seen`'s seat hold whole, wherever they lie but for
/// exile and the graveyard.
fn combos(seen: &Seen<'_>) -> Vec<&'static Combo> {
    let state = seen.state();
    let seat = seen.seat();
    let zones = [Zone::Hand(seat), Zone::Library(seat), Zone::Command(seat)];
    let away = zones.into_iter().flat_map(|zone| state.zone(zone)).copied();
    let own: Vec<ObjectId> = away.chain(laid(seen)).collect();
    let card = |id: ObjectId| {
        state
            .object(id)
            .and_then(|object| piece(object.whole_card()))
    };
    let mut held: Vec<u16> = own.into_iter().filter_map(card).collect();
    held.sort_unstable();
    held.dedup();
    let table = Table::known();
    let mut found: Vec<u16> = Vec::new();
    for at in held.iter().filter_map(|at| table.card(*at)) {
        found.extend(&at.combos);
    }
    found.sort_unstable();
    found.dedup();
    let whole = |combo: &&Combo| {
        let mut parts = combo.parts.iter();
        combo.kind != Kind::Value && parts.all(|part| held.binary_search(&part.card).is_ok())
    };
    found
        .into_iter()
        .filter_map(|at| table.combo(at))
        .filter(whole)
        .collect()
}

/// The permanents of the seat.
fn laid<'a>(seen: &'a Seen<'_>) -> impl Iterator<Item = ObjectId> + 'a {
    let own = |id: &ObjectId| seen.controller(*id) == Some(seen.seat());
    seen.battlefield().iter().copied().filter(own)
}

/// The pieces in the seat's hand, on its side of the table and in its command zone.
fn ready(seen: &Seen<'_>) -> Vec<u16> {
    let state = seen.state();
    let hand = seen.own_hand().iter().copied();
    let command = state.zone(Zone::Command(seen.seat())).iter().copied();
    let all = hand.chain(command).chain(laid(seen));
    all.filter_map(|id| seen.card(id).and_then(piece)).collect()
}

/// How good the piece `card` is to have beside the pieces `ready`: a whole combo is best, then half a one, cheap ones
/// first.
fn use_of(combos: &[&'static Combo], ready: &[u16], card: u16) -> f64 {
    let table = Table::known();
    let worth = |combo: &&&Combo| {
        let there = |part: &super::table::Part| {
            part.card == card || part.zones & LIBRARY != 0 || ready.contains(&part.card)
        };
        let parts = combo.parts.len();
        let lacking = parts - combo.parts.iter().filter(|part| there(part)).count();
        let cost = combo.parts.iter().filter_map(|part| table.card(part.card));
        let cost: u32 = cost.map(|card| card.cost).sum::<u32>() + combo.mana;
        let kind = if combo.kind == Kind::Wins { 5.0 } else { 0.0 };
        100.0 / f64::from(u8::try_from(lacking + 1).unwrap_or(u8::MAX)) + kind - f64::from(cost)
    };
    let with = combos.iter().filter(|combo| combo.takes(card));
    with.map(|combo| worth(&combo)).fold(0.0, f64::max)
}

/// The card a search of the seat's own library brings; none for any other question.
fn found(seen: &Seen<'_>, options: &CardsOptions) -> Option<Answer> {
    let state = seen.state();
    let library = |id: &ObjectId| {
        let zone = state.object(*id).map(mtg_engine::object::GameObject::zone);
        zone == Some(Zone::Library(seen.seat()))
    };
    if options.max == 0 || options.can_cancel || !options.from.iter().any(library) {
        return None;
    }
    let combos = combos(seen);
    let mut ready = ready(seen);
    let mut chosen = Vec::new();
    // One after the other: what the first brings counts for the next.
    while chosen.len() < options.max as usize {
        let left = options.from.iter().filter(|id| !chosen.contains(*id));
        let read = left.filter_map(|id| {
            let card = piece(state.object(*id)?.whole_card())?;
            let worth = use_of(&combos, &ready, card);
            (worth > 0.0 && !ready.contains(&card)).then_some((*id, card, worth))
        });
        let Some((id, card, _)) = read.max_by(|a, b| a.2.total_cmp(&b.2)) else {
            break;
        };
        chosen.push(id);
        ready.push(card);
    }
    let enough = chosen.len() >= options.min.max(1) as usize;
    enough.then_some(Answer::ChooseCards(CardsChoice(chosen)))
}

/// Whether the pilot keeps its opening hand: two to five lands, and a piece or a way to one.
fn mulligan(seen: &Seen<'_>, options: &MulliganOptions) -> Option<Answer> {
    if !options.can_mulligan || options.mulligans_taken >= NEW_HANDS {
        return None;
    }
    let card = |id: &ObjectId| seen.card(*id);
    let hand: Vec<_> = options.hand.iter().filter_map(card).collect();
    let lands = hand
        .iter()
        .filter(|card| card.is_type(mtg_core::card::CardType::Land))
        .count();
    let leads = hand
        .iter()
        .any(|card| piece(card).is_some() || seeks(card) || traits(card).finds);
    Some(Answer::Mulligan(if (2..=5).contains(&lands) && leads {
        MulliganChoice::Keep
    } else {
        MulliganChoice::Mulligan
    }))
}

/// The counterspell the pilot casts at what an opponent throws at its board or its spells.
fn guards(seen: &Seen<'_>, options: &PriorityOptions) -> Option<PriorityAction> {
    let top = seen.stack().last()?;
    if seen.controller(*top).is_none_or(|by| seen.is_teammate(by)) {
        return None;
    }
    let threat = traits(seen.card(*top)?);
    let at_risk = laid(seen).any(|id| seen.card(id).and_then(piece).is_some())
        || seen
            .stack()
            .iter()
            .any(|id| seen.controller(*id) == Some(seen.seat()));
    if !(threat.counter || threat.removal || threat.wipe) || !at_risk {
        return None;
    }
    let mut own = options.castable.iter();
    own.find(|id| seen.card(**id).is_some_and(|card| traits(card).counter))
        .map(|id| PriorityAction::CastSpell(*id))
}

/// What the pilot does in its main phase short of going off: a land, mana, the card it lacks, a piece that may lie on the
/// table, more cards; none when the bot decides.
fn next(engine: &Engine, seen: &Seen<'_>, options: &PriorityOptions) -> Option<PriorityAction> {
    if !matches!(priority::window(seen), Window::Main) {
        return None;
    }
    if !options.playable_lands.is_empty() {
        return priority::choose_land(engine, &options.playable_lands);
    }
    let bodies = seen.bodies();
    let sources = bodies
        .iter()
        .filter(|b| b.controller == seen.seat() && b.source);
    let sources = sources.count();
    let cards = || {
        let own = options.castable.iter();
        own.filter_map(|id| Some((*id, seen.card(*id)?)))
    };
    let cast = |id: ObjectId| Some(PriorityAction::CastSpell(id));
    if sources < SOURCES {
        let mana = cards().filter(|(id, card)| {
            let makes = card.rules.iter().any(|rule| rule.is_mana_ability());
            traits(card).permanent && makes && seen.mana_value(*id) <= CHEAP
        });
        if let Some((id, _)) = mana.min_by_key(|(id, _)| seen.mana_value(*id)) {
            return cast(id);
        }
    }
    let combos = combos(seen);
    let ready = ready(seen);
    let whole = combos.iter().any(|combo| {
        let mut parts = combo.parts.iter();
        parts.all(|part| part.zones & LIBRARY != 0 || ready.contains(&part.card))
    });
    if !whole && !combos.is_empty() {
        let mut seeking = cards().filter(|(_, card)| seeks(card) && piece(card).is_none());
        if let Some((id, _)) = seeking.next() {
            return cast(id);
        }
    }
    // A piece that works from the table is laid down once its combo lacks nothing, or a card and the mana is there to
    // spare; one that works as it is cast waits.
    let lays = |(id, card): &(ObjectId, &mtg_cards::CardDefinition)| {
        // One with X in its cost is worth casting only to go off.
        let at = piece(card).filter(|_| card.x_in_cost == 0)?;
        let of = combos.iter().filter(|combo| combo.takes(at));
        let mut lies = of.filter(|combo| {
            combo.parts.iter().any(|part| {
                part.card == at
                    && part.zones & (BATTLEFIELD | COMMAND | COMMANDER) != 0
                    && part.zones & (BATTLEFIELD | HAND) != HAND
            })
        });
        lies.next()?;
        Some((*id, use_of(&combos, &ready, at)))
    };
    let mut pieces: Vec<(ObjectId, f64)> = cards().filter_map(|card| lays(&card)).collect();
    pieces.sort_by(|a, b| b.1.total_cmp(&a.1));
    if let Some((id, _)) = pieces.first() {
        return cast(*id);
    }
    let mut finds = cards().filter(|(_, card)| traits(card).finds && piece(card).is_none());
    finds.next().and_then(|(id, _)| cast(id))
}
