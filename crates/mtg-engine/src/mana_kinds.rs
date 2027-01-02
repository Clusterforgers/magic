//! The types of mana an ability picks from when they depend on the game: the colours of a commander's identity
//! (CR 903.4) and the types of mana permanents could produce (CR 106.7).

use mtg_cards::AbilityDef;
use mtg_cards::assemble::{ManaProduced, ManaShape, mana_shape};
use mtg_cards::effect::Produce;
use mtg_cards::refs::Selector;
use mtg_cards::value::Amount;
use mtg_core::color::Color;
use mtg_core::ids::{ObjectId, PlayerId};
use mtg_core::mana::ManaType;

use crate::ability_reader::abilities_of;
use crate::characteristics::controller_of_object;
use crate::choose::Target;
use crate::object::{Chosen, PermanentState};
use crate::resolve::Scope;
use crate::snapshot::Snapshot;
use crate::state::GameState;
use crate::zones::Zone;

/// The five colours, in the order of the wheel.
pub(crate) const COLORS: [ManaType; 5] = [
    ManaType::White,
    ManaType::Blue,
    ManaType::Black,
    ManaType::Red,
    ManaType::Green,
];

/// Every way to pick `count` mana among `types` (all five colors when none are given), the mana of a pick in the order of
/// the types: the combinations of a multiset, so `{W}{U}` and `{U}{W}` are one.
pub(crate) fn combinations(types: &[ManaType], count: u32) -> Vec<Vec<ManaType>> {
    let pool: &[ManaType] = if types.is_empty() { &COLORS } else { types };
    let mut found: Vec<Vec<ManaType>> = vec![Vec::new()];
    for _ in 0..count {
        let mut next = Vec::new();
        for picked in &found {
            // Only a type at or after the last one picked, so each multiset is made once.
            let from = picked
                .last()
                .and_then(|last| pool.iter().position(|t| t == last))
                .unwrap_or(0);
            for kind in &pool[from..] {
                let mut longer = picked.clone();
                longer.push(*kind);
                next.push(longer);
            }
        }
        found = next;
    }
    found
}

/// Every way to pick mana among `types` (all five colors when none are given) for each count in `counts`, the picks of
/// the first count first and no more than `limit` in all. A count with more ways than are left offers only the picks
/// of one type and the picks of one type but one mana, and ends the list: the engine keeps a source for each way.
pub(crate) fn combinations_of(
    types: &[ManaType],
    counts: impl IntoIterator<Item = u32>,
    limit: usize,
) -> Vec<Vec<ManaType>> {
    let pool: &[ManaType] = if types.is_empty() { &COLORS } else { types };
    let mut found: Vec<Vec<ManaType>> = Vec::new();
    for count in counts {
        if found.len() >= limit {
            break;
        }
        let ways = mtg_cards::assemble::combinations(pool.len(), count);
        if ways <= limit - found.len() {
            found.extend(combinations(types, count));
            continue;
        }
        found.extend(pool.iter().map(|kind| vec![*kind; count as usize]));
        for (at, spare) in pool.iter().enumerate() {
            for (other, kind) in pool.iter().enumerate() {
                if at != other {
                    let mut pick = vec![*kind; (count as usize).saturating_sub(1)];
                    pick.push(*spare);
                    pick.sort_by_key(|mana| pool.iter().position(|t| t == mana));
                    found.push(pick);
                }
            }
        }
        found.truncate(limit);
        break;
    }
    found
}

/// The mana of a colour.
pub(crate) const fn mana_of(color: Color) -> ManaType {
    match color {
        Color::White => ManaType::White,
        Color::Blue => ManaType::Blue,
        Color::Black => ManaType::Black,
        Color::Red => ManaType::Red,
        Color::Green => ManaType::Green,
    }
}

/// The colours in the identity of `player`'s commanders, in the order of the wheel; none outside a Commander game.
pub(crate) fn identity_types(state: &GameState, player: PlayerId) -> Vec<ManaType> {
    let mut colors = Vec::new();
    for id in state.commanders() {
        let Some(object) = state.object(id).filter(|o| o.owner() == player) else {
            continue;
        };
        colors.extend(state.commander_identity(object).iter());
    }
    COLORS
        .into_iter()
        .filter(|mana| colors.iter().any(|color| mana_of(*color) == *mana))
        .collect()
}

/// One mana of each colour among the objects `among` picks as `scope` reads it, in the order of the wheel; none while they
/// have no colour.
pub(crate) fn colors_among(scope: &Scope<'_>, among: &Selector) -> Vec<ManaType> {
    let mut colors = mtg_core::color::ColorSet::EMPTY;
    for object in scope.matching(among).unwrap_or_default() {
        if let Some(chars) = crate::characteristics::borrowed(scope.state, object.id) {
            for color in Color::ALL {
                if chars.colors.contains(color) {
                    colors = colors.with(color);
                }
            }
        }
    }
    Color::ALL
        .into_iter()
        .filter(|color| colors.contains(*color))
        .map(mana_of)
        .collect()
}

/// For each colour the controller of `scope` has devotion to, that many mana of it (CR 700.5), in the order of the wheel.
pub(crate) fn devotion_lists(scope: &Scope<'_>) -> Vec<Vec<ManaType>> {
    Color::ALL
        .into_iter()
        .filter_map(|color| {
            let devotion = scope
                .amount(&mtg_cards::value::Amount::Devotion(vec![color]))
                .ok()
                .and_then(|count| usize::try_from(count).ok())
                .filter(|count| *count > 0)?;
            Some(vec![mana_of(color); devotion])
        })
        .collect()
}

/// The types of mana the permanents that match `among` could produce, for the ability `place` of `source` that `player`
/// controls (no `place` means any of its abilities), in the order of the wheel and colourless last: colourless counts
/// only with `colorless`.
///
/// Costs and restrictions are ignored (CR 106.7); an ability that looks at what permanents could produce and depends
/// on itself adds nothing.
pub(crate) fn producible_types(
    state: &GameState,
    player: PlayerId,
    (source, place): (ObjectId, Option<usize>),
    among: &Selector,
    colorless: bool,
) -> Vec<ManaType> {
    let mut visiting = vec![(source, place.unwrap_or(usize::MAX))];
    let mut found = Vec::new();
    let mut all = COLORS.to_vec();
    all.extend(colorless.then_some(ManaType::Colorless));
    collect(
        state,
        (player, source),
        among,
        &all,
        &mut visiting,
        &mut found,
    );
    all.into_iter()
        .filter(|mana| found.contains(mana))
        .collect()
}

/// Adds to `found` the types the permanents that match `among`, as `source` of `player` reads it, could produce, up to the
/// first that leaves no type of `all` out.
fn collect(
    state: &GameState,
    (player, source): (PlayerId, ObjectId),
    among: &Selector,
    all: &[ManaType],
    visiting: &mut Vec<(ObjectId, usize)>,
    found: &mut Vec<ManaType>,
) {
    let Some(origin) = state.object(source) else {
        return;
    };
    let scope = Scope::announcing(state, player, origin.reference());
    for &id in state.zone(Zone::Battlefield) {
        if all.iter().all(|mana| found.contains(mana)) {
            return;
        }
        if state
            .object(id)
            .is_some_and(|o| scope.selects(among, o.reference()).unwrap_or(false))
        {
            types_of(state, id, all, visiting, found);
        }
    }
}

/// The types of mana the permanent `id` could produce with its mana abilities, costs and restrictions ignored (CR 106.7).
pub(crate) fn could_produce(state: &GameState, id: ObjectId) -> Vec<ManaType> {
    let mut found = Vec::new();
    types_of(state, id, &ManaType::ALL, &mut Vec::new(), &mut found);
    found
}

/// The types of mana what the cost took could produce ("one mana of any type the sacrificed land could produce"): as it
/// is while it is in play, as it last was once the cost took it out of its zone (CR 608.2h).
pub(crate) fn paid_types(scope: &Scope<'_>, colorless: bool) -> Vec<ManaType> {
    let state = scope.state;
    let mut found = Vec::new();
    for target in scope.paid() {
        let Target::Object(paid) = target else {
            continue;
        };
        match scope.snapshot_of(paid) {
            Some(shot) => {
                let after = |made: Made, several| {
                    let mut own = Vec::new();
                    left_types(state, shot, made, &mut own);
                    let tap = (shot.controller, shot.id);
                    crate::mana_replace::types_after(state, tap, own, several)
                };
                if state.rules().mana.is_empty() {
                    left_types(state, shot, Made::Any, &mut found);
                } else {
                    found.extend(after(Made::One, false));
                    found.extend(after(Made::Several, true));
                }
            }
            None => types_of(state, paid.id, &ManaType::ALL, &mut Vec::new(), &mut found),
        }
    }
    let all = COLORS
        .into_iter()
        .chain(colorless.then_some(ManaType::Colorless));
    all.filter(|mana| found.contains(mana)).collect()
}

/// Adds the types a permanent that has left could produce: its plain mana abilities as they last were, and those its
/// card prints unless an effect had set its land types, which takes them away (CR 305.7). Those of abilities that add
/// `made` mana, before any replacement changes them.
fn left_types(state: &GameState, shot: &Snapshot, made: Made, found: &mut Vec<ManaType>) {
    if made != Made::Several {
        for AbilityDef::Mana(mana) in &shot.characteristics.abilities {
            found.push(mana.produces);
        }
    }
    if shot.characteristics.land_types_set {
        return;
    }
    unreplaced_types_of(
        state,
        shot.id,
        (&ManaType::ALL, made),
        &mut Vec::new(),
        found,
    );
    if let Some(Chosen::Color(color)) = shot.chosen
        && abilities_of(state, shot.id).iter().any(|(_, rules)| {
            mana_shape(rules).is_some_and(|shape| match shape.produces {
                ManaProduced::ChosenColor(count) => made.takes(Some(u64::from(count))),
                ManaProduced::OrChosenColor(_) => made.takes(Some(1)),
                _ => false,
            })
        })
    {
        found.push(mana_of(color));
    }
}

/// Adds to `found` the types the permanent `id` could produce, with the replacements in force applied to them (CR 106.7).
fn types_of(
    state: &GameState,
    id: ObjectId,
    all: &[ManaType],
    visiting: &mut Vec<(ObjectId, usize)>,
    found: &mut Vec<ManaType>,
) {
    if state.rules().mana.is_empty() {
        return unreplaced_types_of(state, id, (all, Made::Any), visiting, found);
    }
    let Some(object) = state.object(id) else {
        return;
    };
    let tap = (controller_of_object(state, object), id);
    for (made, several) in [(Made::One, false), (Made::Several, true)] {
        // A type left out before the replacements may be what one of them makes another of.
        let mut own = Vec::new();
        unreplaced_types_of(state, id, (&ManaType::ALL, made), visiting, &mut own);
        found.extend(crate::mana_replace::types_after(state, tap, own, several));
    }
}

/// The abilities whose types are asked for, by how much mana each adds: a replacement may change several mana and leave one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Made {
    Any,
    One,
    Several,
}

impl Made {
    /// Whether an ability that adds `count` mana is asked for; one whose amount is not known may add either.
    fn takes(self, count: Option<u64>) -> bool {
        match (self, count) {
            (Made::Any, _) | (_, None) => true,
            (Made::One, Some(count)) => count <= 1,
            (Made::Several, Some(count)) => count > 1,
        }
    }
}

/// How much mana an ability adds as the game stands; `None` when its cost settles it.
fn amount_made(scope: &Scope<'_>, shape: &ManaShape<'_>) -> Option<u64> {
    let counted = |amount: &Amount| known(scope, amount);
    let each = match &shape.produces {
        ManaProduced::Fixed { count, .. }
        | ManaProduced::ChosenColor(count)
        | ManaProduced::CommanderIdentity(count) => u64::from(*count),
        ManaProduced::Mixed(list) => list.len() as u64,
        ManaProduced::AnyColor(count) | ManaProduced::AnyCombination { count, .. } => {
            counted(count)?
        }
        ManaProduced::OneOf(_) | ManaProduced::OrChosenColor(_) => 1,
        _ => return None,
    };
    Some(each * (counted(shape.times)? + u64::from(shape.extra)))
}

/// Whether an ability that adds its mana `amount` times adds none as the game stands; an amount its cost settles is not
/// known before it is paid and counts as some (CR 106.7).
fn adds_none(scope: &Scope<'_>, amount: &Amount) -> bool {
    known(scope, amount) == Some(0)
}

/// An amount of mana as the game stands; `None` for one the cost settles (X, what was sacrificed).
fn known(scope: &Scope<'_>, amount: &Amount) -> Option<u64> {
    if let Amount::Fixed(fixed) = amount {
        return Some(u64::try_from(*fixed).unwrap_or(0));
    }
    let told = serde_json::to_string(amount).unwrap_or_default();
    let settled = ["\"X\"", "Paid", "Bound", "ThisWay"];
    if settled.iter().any(|word| told.contains(word)) {
        return None;
    }
    let amount = scope.amount(amount).ok()?;
    Some(u64::try_from(amount).unwrap_or(0))
}

/// Adds to `found` the types the mana abilities of `id` that add `made` mana add before any replacement changes them.
fn unreplaced_types_of(
    state: &GameState,
    id: ObjectId,
    (all, made): (&[ManaType], Made),
    visiting: &mut Vec<(ObjectId, usize)>,
    found: &mut Vec<ManaType>,
) {
    let (Some(object), Some(chars)) = (
        state.object(id),
        crate::characteristics::borrowed(state, id),
    ) else {
        return;
    };
    if made != Made::Several {
        for def in &chars.abilities {
            let AbilityDef::Mana(mana) = def;
            found.push(mana.produces);
        }
    }
    let controller = controller_of_object(state, object);
    for (place, (_, rules)) in abilities_of(state, id).into_iter().enumerate() {
        let Some(shape) = mana_shape(&rules) else {
            continue;
        };
        let scope = Scope::announcing(state, controller, object.reference());
        let in_play = object.zone() == Zone::Battlefield;
        // An ability that would add no mana now has no type it could produce (CR 106.7).
        if in_play && adds_none(&scope, shape.times) {
            continue;
        }
        if made != Made::Any && !made.takes(amount_made(&scope, &shape)) {
            continue;
        }
        match shape.produces {
            ManaProduced::AnyColor(count) if in_play && adds_none(&scope, count) => {}
            ManaProduced::Fixed { mana, .. } => found.push(mana),
            ManaProduced::Mixed(list) | ManaProduced::OneOf(list) => found.extend_from_slice(list),
            ManaProduced::OneOfLists(lists) => found.extend(lists.iter().flatten().copied()),
            ManaProduced::AnyColor(_) | ManaProduced::AnyCombination { among: [], .. } => {
                found.extend(COLORS);
            }
            // What the game holds now: the colours among the permanents, the colours of some devotion.
            ManaProduced::EachColorAmong(among) | ManaProduced::AnyColorAmong(among) => {
                found.extend(colors_among(&scope, among));
            }
            // No color was chosen without a draft.
            ManaProduced::DraftedColors => {}
            ManaProduced::Circled => {
                found.extend(crate::circled::circled(state, id).into_iter().map(mana_of));
            }
            ManaProduced::Devotion => {
                let scope = Scope::announcing(state, controller, object.reference());
                found.extend(
                    devotion_lists(&scope)
                        .into_iter()
                        .filter_map(|list| list.first().copied()),
                );
            }
            // The branch that holds now; either one of a permanent that has left.
            ManaProduced::Instead {
                base,
                when,
                instead,
            } => {
                let holds = scope.holds(when).ok().filter(|_| in_play);
                let branches = [(base, Some(true)), (instead, Some(false))];
                for (produce, _) in branches.iter().filter(|(_, not)| holds != *not) {
                    match produce {
                        Produce::Fixed(list) | Produce::OneOf(list) => {
                            found.extend_from_slice(list);
                        }
                        Produce::OneOfLists(lists) => {
                            found.extend(lists.iter().flatten().copied());
                        }
                        _ => found.extend(COLORS),
                    }
                }
            }
            ManaProduced::AnyCombination { among, .. } => found.extend_from_slice(among),
            ManaProduced::ChosenColor(_) => {
                if let Some(Chosen::Color(color)) =
                    object.permanent().and_then(PermanentState::chosen)
                {
                    found.push(mana_of(*color));
                }
            }
            ManaProduced::OrChosenColor(printed) => {
                found.push(printed);
                if let Some(Chosen::Color(color)) =
                    object.permanent().and_then(PermanentState::chosen)
                {
                    found.push(mana_of(*color));
                }
            }
            ManaProduced::CommanderIdentity(_) => found.extend(identity_types(state, controller)),
            ManaProduced::ProducedBy {
                among, colorless, ..
            } => {
                if visiting
                    .iter()
                    .any(|(v, p)| *v == id && (*p == place || *p == usize::MAX))
                {
                    continue;
                }
                visiting.push((id, place));
                let mut inner = Vec::new();
                collect(state, (controller, id), among, all, visiting, &mut inner);
                visiting.pop();
                found.extend(
                    inner
                        .into_iter()
                        .filter(|mana| colorless || *mana != ManaType::Colorless),
                );
            }
        }
    }
}
