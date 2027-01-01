//! The seat going off: while it plays its own combo it aims its own effects at the pieces (Zealous Conscripts untaps
//! Kiki-Jiki, not the best land of an opponent) and names a card its library no longer holds.

use std::cell::{Cell, RefCell};

use mtg_core::color::Color;
use mtg_core::ids::ObjectId;

use mtg_engine::choose::{
    CardsOptions, ChoiceOption, NameOptions, OptionOptions, Target, TargetOptions,
};
use mtg_engine::zones::Zone;

use super::super::kept::{lent, lent_ref};
use super::super::knobs::{Rule, follows};
use super::super::needs::works_as_it_enters;
use super::super::seen::Seen;
use super::piece;

thread_local! {
    /// The pieces of the combo under way, by their place in the table; none while nothing is under way.
    static PIECES: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

thread_local! {
    /// Whether the seat has gone round often enough, and its effects let the pieces go.
    static ENOUGH: Cell<bool> = const { Cell::new(false) };
}

/// Runs `work` with the combo under way brought to its end where it is `enough`: one that answers itself goes on for as
/// long as its effects are aimed at the pieces.
pub fn ended<T>(enough: bool, work: impl FnOnce() -> T) -> T {
    lent(&ENOUGH, enough, work)
}

/// Whether the seat lets the pieces of its combo go.
pub fn lets_go() -> bool {
    ENOUGH.with(Cell::get)
}

/// `ranked` with the pieces behind everything else.
pub fn let_go(seen: &Seen<'_>, ranked: Vec<Target>) -> Vec<Target> {
    let piece = |target: &Target| {
        let object = target.object().filter(|object| takes_part(seen, object.id));
        object.is_some()
    };
    let (pieces, mut others): (Vec<Target>, Vec<Target>) = ranked.into_iter().partition(piece);
    others.extend(pieces);
    others
}

/// Runs `work` while the seat plays the combo of `pieces`; with none of them as at any other time.
pub fn with<T>(pieces: &[u16], work: impl FnOnce() -> T) -> T {
    lent_ref(&PIECES, pieces.to_vec(), work)
}

/// Whether `id` is a card of the combo under way.
pub fn takes_part(seen: &Seen<'_>, id: ObjectId) -> bool {
    let card = seen.card(id).and_then(piece);
    card.is_some_and(|card| PIECES.with(|kept| kept.borrow().contains(&card)))
}

/// The own pieces an effect of the seat's combo may be aimed at, the tapped ones first; empty where none is under way.
pub fn aimed(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Target> {
    if PIECES.with(|kept| kept.borrow().is_empty()) || lets_go() {
        return Vec::new();
    }
    let source = seen.state().source_object(options.source);
    if source.is_none_or(|source| source.controller() != seen.seat()) {
        return Vec::new();
    }
    let own = |target: &Target| match target {
        Target::Object(object) => {
            object.id != options.source
                && seen.controller(object.id) == Some(seen.seat())
                && takes_part(seen, object.id)
        }
        Target::Player(_) => false,
    };
    let legal = options.c10_dice_choosable();
    let mut found: Vec<Target> = legal.iter().copied().filter(own).collect();
    let standing = |target: &Target| match target {
        Target::Object(object) => seen.body(object.id).is_none_or(|body| !body.tapped),
        Target::Player(_) => true,
    };
    if !follows(Rule::Circles) || found.is_empty() {
        found.sort_by_key(standing);
        return found;
    }
    // Two triggers of one play reach two pieces, and what does its work as it enters is the one to come back.
    let state = seen.state();
    let waiting = seen.stack().iter().filter_map(|id| state.object(*id));
    let met: Vec<Target> = waiting
        .filter(|object| object.controller() == seen.seat())
        .flat_map(|object| object.choices().targets.iter().flatten().copied())
        .collect();
    // Where every other piece is spoken for, the source comes back itself (Venser).
    let source = |target: &Target| target.object().is_some_and(|at| at.id == options.source);
    if met.iter().any(|target| found.contains(target)) {
        found.extend(legal.iter().copied().filter(source));
    }
    let stays = |target: &Target| {
        let card = target.object().and_then(|object| seen.card(object.id));
        !card.is_some_and(works_as_it_enters)
    };
    found.sort_by_key(|target| (met.contains(target), standing(target), stays(target)));
    found
}

/// Whether the source of a question, `source`, is the seat's own while its combo is under way.
fn asks(seen: &Seen<'_>, source: ObjectId) -> bool {
    follows(Rule::Circles)
        && !lets_go()
        && PIECES.with(|kept| !kept.borrow().is_empty())
        && (seen.state().source_object(source))
            .is_some_and(|source| source.controller() == seen.seat())
}

/// Whether `source` is a piece of the combo under way that asks the seat something.
pub fn piece_asks(seen: &Seen<'_>, source: ObjectId) -> bool {
    asks(seen, source) && takes_part(seen, source)
}

/// The targets of an effect of the seat's combo that takes several (Ghostly Flicker): the pieces, then its tapped lands,
/// its other tapped permanents and its lands as far as the least count needs them; none where none of them is a piece.
pub fn aimed_together(seen: &Seen<'_>, options: &TargetOptions) -> Option<Vec<Target>> {
    if !asks(seen, options.source) {
        return None;
    }
    let mut picked = aimed(seen, options);
    if picked.is_empty() {
        return None;
    }
    let mut others: Vec<(u8, Target)> = Vec::new();
    for target in options.c10_dice_choosable() {
        let own = target.object().and_then(|object| seen.body(object.id));
        let own = own.filter(|body| body.controller == seen.seat() && body.id != options.source);
        if let Some(body) = own.filter(|_| !picked.contains(target)) {
            let place = match (body.is_land(), body.tapped) {
                (true, true) => 0,
                (false, true) => 1,
                (true, false) => 2,
                (false, false) => 3,
            };
            others.push((place, *target));
        }
    }
    others.sort_by_key(|(place, _)| *place);
    let wanted = options.min as usize;
    let more = wanted.saturating_sub(picked.len());
    picked.extend(others.into_iter().take(more).map(|(_, target)| target));
    (picked.len() >= wanted).then_some(picked)
}

/// The colour among `options` that most of the pieces still to be cast have: what a piece of the combo under way makes its
/// mana in (Food Chain for Squee); none where none of them has one.
pub fn color(seen: &Seen<'_>, options: &OptionOptions) -> Option<usize> {
    if !piece_asks(seen, options.source) {
        return None;
    }
    let (state, seat) = (seen.state(), seen.seat());
    let zones = [
        Zone::Hand(seat),
        Zone::Exile,
        Zone::Graveyard(seat),
        Zone::Command(seat),
        Zone::Battlefield,
    ];
    let cards = zones.into_iter().flat_map(|zone| state.zone(zone)).copied();
    let pieces: Vec<ObjectId> = cards
        .filter(|id| *id != options.source && takes_part(seen, *id))
        .collect();
    let wanted = |color: Color| {
        let of = |id: &&ObjectId| {
            seen.chars(**id)
                .is_some_and(|chars| chars.colors.contains(color))
        };
        pieces.iter().filter(of).count()
    };
    let offered = options.options.iter().enumerate();
    let counted = offered.filter_map(|(at, option)| match option {
        ChoiceOption::Color(color) => Some((wanted(*color), std::cmp::Reverse(at))),
        _ => None,
    });
    let best = counted.max().filter(|(wanted, _)| *wanted > 0);
    best.map(|(_, std::cmp::Reverse(at))| at)
}

/// The own pieces among the cards an effect or a cost of the seat's combo takes: as many as it may (the creature Food Chain
/// exiles, the land a land returns); none where none of them is one, or where it would take them from the hand.
pub fn taken(seen: &Seen<'_>, options: &CardsOptions) -> Option<Vec<ObjectId>> {
    if !asks(seen, options.source) {
        return None;
    }
    let from = options.from.iter().copied();
    let own = |id: &ObjectId| {
        let held = matches!(seen.zone(*id), Some(Zone::Hand(_)));
        seen.controller(*id) == Some(seen.seat())
            && takes_part(seen, *id)
            && !(held && options.min > 0)
    };
    let picked: Vec<ObjectId> = from.filter(own).take(options.max as usize).collect();
    (!picked.is_empty() && picked.len() >= options.min as usize).then_some(picked)
}

/// The name of a piece the seat sees among its own cards, which no copy in its library answers to; none where no combo is
/// under way.
pub fn name(seen: &Seen<'_>, options: &NameOptions) -> Option<String> {
    let state = seen.state();
    let seat = seen.seat();
    let own = [
        Zone::Hand(seat),
        Zone::Battlefield,
        Zone::Graveyard(seat),
        Zone::Exile,
    ];
    let mut cards = own.into_iter().flat_map(|zone| state.zone(zone)).copied();
    let library = |name: &str| {
        let left = state.zone(Zone::Library(seat)).iter();
        left.filter_map(|id| state.object(*id))
            .any(|object| object.whole_card().name == name)
    };
    cards.find_map(|id| {
        let card = seen.card(id).filter(|_| takes_part(seen, id))?;
        let name = options.kinds.names(card).into_iter().next()?;
        (!library(&name)).then_some(name)
    })
}
