//! The seat going off: while it plays its own combo it aims its own effects at the pieces (Zealous Conscripts untaps
//! Kiki-Jiki, not the best land of an opponent) and names a card its library no longer holds.

use std::cell::RefCell;

use mtg_core::ids::ObjectId;
use mtg_engine::choose::{NameOptions, Target, TargetOptions};
use mtg_engine::zones::Zone;

use super::super::seen::Seen;
use super::piece;

thread_local! {
    /// The pieces of the combo under way, by their place in the table; none while nothing is under way.
    static PIECES: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
}

/// Runs `work` while the seat plays the combo of `pieces`; with none of them as at any other time.
pub fn with<T>(pieces: &[u16], work: impl FnOnce() -> T) -> T {
    let before = PIECES.with(|kept| kept.replace(pieces.to_vec()));
    let result = work();
    PIECES.with(|kept| kept.replace(before));
    result
}

/// Whether `id` is a card of the combo under way.
fn takes_part(seen: &Seen<'_>, id: ObjectId) -> bool {
    let card = seen.card(id).and_then(piece);
    card.is_some_and(|card| PIECES.with(|kept| kept.borrow().contains(&card)))
}

/// The own pieces an effect of the seat's combo may be aimed at, the tapped ones first; empty where none is under way.
pub fn aimed(seen: &Seen<'_>, options: &TargetOptions) -> Vec<Target> {
    if PIECES.with(|kept| kept.borrow().is_empty()) {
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
    found.sort_by_key(standing);
    found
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
